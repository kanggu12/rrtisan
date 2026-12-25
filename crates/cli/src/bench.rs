//! Many runs of several planners, and what they have in common.

use crate::plug::{Plug, guard};
use crate::{Tune, alone, cell, changed, gone, planner, read_map, say, seeds, told, with_margin};
use clap::Args;
use rrtisan_engine::exact::each;
use rrtisan_engine::log::{Line, Log, log};
use rrtisan_engine::planner::{PLANNERS, Run, Values, adopt, info, refuses, run};
use rrtisan_engine::scene::Scene;
use rrtisan_engine::world::World;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Args)]
pub struct Bench {
    /// Map files, or names of examples such as city
    #[arg(required = true)]
    maps: Vec<PathBuf>,
    /// Planners, separated by commas; `all` for every one that suits the map
    #[arg(short, long, default_value = "all", value_delimiter = ',')]
    planners: Vec<String>,
    /// A planner of your own: any command that reads a request as JSON and prints a path; may be given more than once
    #[arg(long, value_name = "NAME=COMMAND")]
    plug: Vec<Plug>,
    /// Seeds per planner and map
    #[arg(short, long, default_value_t = 50, value_parser = clap::value_parser!(u64).range(1..=1_000_000))]
    runs: u64,
    /// First seed
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[command(flatten)]
    tune: Tune,
    /// Runs at the same time; more than the machine has cores spoil the times [default: half of the logical processors]
    #[arg(short, long, value_parser = clap::value_parser!(u64).range(1..=1024))]
    jobs: Option<u64>,
    /// Print the least, average and greatest cost, samples and time in place of the middle ones
    #[arg(long, conflicts_with_all = ["csv", "json"])]
    spread: bool,
    /// Print one line per run as CSV
    #[arg(long, conflicts_with = "json")]
    csv: bool,
    /// Also write a benchmark log in the format of OMPL for each map, into this folder
    #[arg(long, value_name = "FOLDER")]
    ompl_log: Option<PathBuf>,
    /// Print all runs and the table as JSON
    #[arg(long)]
    json: bool,
}

/// Value below which the share `p` of a sorted list lies.
pub fn quantile(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let x = p * (v.len() - 1) as f64;
    let (i, r) = (x.floor() as usize, x.fract());
    if i + 1 < v.len() { v[i] + (v[i + 1] - v[i]) * r } else { v[i] }
}

pub fn sorted(v: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = v.collect();
    v.sort_by(f64::total_cmp);
    v
}

/// The time in Greenwich as `2026-12-25 14:03:00`, by the calendar of Hinnant's `civil_from_days`.
fn now() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let z = s / 86400 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

/// A map that planners are compared on, and those that can take it.
struct Field {
    /// What it is called in the table, and what the file with its log is called.
    name: String,
    stem: String,
    scene: Scene,
    world: World,
    planners: Vec<String>,
}

/// The maps with their planners. All that can be wrong with them is found here, before anything runs.
fn fields(b: &Bench) -> Result<Vec<Field>, String> {
    let every = b.planners.iter().any(|p| p.trim() == "all");
    let named: Vec<String> = if every { Vec::new() } else { b.planners.iter().map(|p| planner(p)).collect::<Result<_, _>>()? };
    let short = |p: &Path| p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut all: Vec<Field> = Vec::new();
    for path in &b.maps {
        let scene = with_margin(read_map(path)?, b.tune.margin);
        // Two files of the same name are told apart by their folders.
        let twins = b.maps.iter().filter(|p| short(p) == short(path)).count() > 1;
        let name = if twins { path.display().to_string() } else { short(path) };
        let world = World::new(&scene).map_err(|e| format!("{name}: {e}"))?;
        let planners = if every { PLANNERS.iter().filter(|p| refuses(p, &world).is_none()).map(|p| p.id.into()).collect() } else { named.clone() };
        for p in &planners {
            let info = info(p).ok_or_else(|| format!("there is no planner \"{p}\""))?;
            let set = b.tune.settings(p, 1)?;
            let fault = refuses(info, &world).or_else(|| set.check(&world).and_then(|_| Values::of(&world, &set)).err());
            if let Some(why) = fault {
                return Err(format!("{name}: {why}"));
            }
        }
        let stem = if path == Path::new("-") { "map".into() } else { path.file_stem().map_or("map".into(), |n| n.to_string_lossy().into_owned()) };
        if b.ompl_log.is_some() && all.iter().any(|f| f.stem == stem) {
            return Err(format!("two maps would write the log {stem}.log; give them different names"));
        }
        all.push(Field { name, stem, scene, world, planners });
    }
    if !every {
        b.tune.used(&named, all.iter().any(|f| f.world.moving))?;
    }
    Ok(all)
}

pub fn bench(b: &Bench) -> Result<bool, String> {
    // Half of the logical processors: two runs on one core would slow each other down.
    let jobs = b.jobs.map_or(std::thread::available_parallelism().map_or(1, |n| n.get()).div_ceil(2), |j| j as usize);
    let mut tables = Vec::new();
    let mut all_ok = true;
    // Planners from outside that never gave an answer of any use.
    let mut silent: Vec<String> = Vec::new();
    let range = seeds(b.seed, b.runs)?;
    let fields = fields(b)?;
    if !b.plug.is_empty() {
        guard();
    }
    if let Some(to) = &b.ompl_log {
        std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    if b.csv {
        say("map,planner,seed,solved,cost,length,clearance,first_ms,plan_ms,post_ms,samples,nodes,checks,hash,settings\n");
    }
    for Field { name, stem, scene: s, world: w, planners } in &fields {
        // Nobody waits for the other maps.
        if gone() {
            break;
        }
        let mut rows = Vec::new();
        for p in planners {
            // A planner without a seed gives the same path every time.
            let seeded = info(p).ok_or_else(|| format!("there is no planner \"{p}\""))?.uses.contains(&"seed");
            let seeds: Vec<u64> = range.clone().take(if seeded { usize::MAX } else { 1 }).collect();
            let mut set = b.tune.settings(p, 1)?;
            alone(&mut set);
            let runs: Vec<Result<Run, String>> = each(&seeds, jobs, |&seed| {
                let t = Instant::now();
                let set = rrtisan_engine::planner::Settings { seed, ..set.clone() };
                run(s, w, &set, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true).map(|r| r.0)
            });
            rows.push((p.clone(), runs.into_iter().collect::<Result<Vec<_>, _>>()?));
        }
        for p in &b.plug {
            let set = b.tune.settings(&p.name, 1)?;
            let seeds: Vec<u64> = range.clone().collect();
            let runs = each(&seeds, jobs, |&seed| p.run(s, w, &rrtisan_engine::planner::Settings { seed, ..set.clone() }));
            // What went wrong, each fault once: the seed that had it first, and how many more.
            let mut faults: Vec<(String, u64, usize)> = Vec::new();
            // A seed that fails has not found a path. The other planners keep their results.
            let runs = seeds.iter().zip(runs).map(|(&seed, r)| {
                r.or_else(|e| {
                    match faults.iter_mut().find(|f| f.0 == e) {
                        Some(f) => f.2 += 1,
                        None => faults.push((e.clone(), seed, 0)),
                    }
                    let mut none = adopt(s, w, Vec::new(), &p.name, seed, 0.0)?;
                    // It took no time that would say anything about the planner.
                    none.counts.plan_ms = f64::NAN;
                    Ok::<Run, String>(Run { note: e, ..none })
                })
            });
            let runs = runs.collect::<Result<Vec<_>, _>>()?;
            for (e, seed, more) in &faults {
                eprintln!("rrtisan: {e} (seed {seed}{})", if *more > 0 { format!(" and {more} more") } else { String::new() });
            }
            if runs.iter().all(|r| r.counts.plan_ms.is_nan()) {
                silent.push(p.name.clone());
            }
            rows.push((p.name.clone(), runs));
        }
        if b.csv {
            for r in rows.iter().flat_map(|r| &r.1) {
                let c = &r.counts;
                let word = |w: &str| format!("\"{}\"", w.replace('"', "\"\""));
                say(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    word(name),
                    if info(&r.settings.planner).is_some() { r.settings.planner.clone() } else { word(&r.settings.planner) },
                    r.settings.seed,
                    r.verdict.ok,
                    cell(r.cost),
                    r.verdict.length,
                    cell(r.verdict.clearance),
                    cell(c.first_ms),
                    cell(Some(c.plan_ms).filter(|t| !t.is_nan())),
                    c.post_ms,
                    c.samples,
                    c.nodes,
                    c.checks,
                    r.hash,
                    changed(&r.settings)
                ));
            }
        } else if !b.json {
            say(&format!("{name}, {} seeds, {jobs} at a time\n", b.runs));
            if b.spread {
                say(&format!("{:26}{:>8}{:>36}{:>30}{:>30}\n", "", "solved", "cost: least, average, greatest", "samples", "time ms"));
            } else {
                say(&format!("{:26}{:>8}{:>12}{:>12}{:>12}{:>11}{:>11}{:>10}\n", "", "solved", "cost", "quarter", "three q.", "first ms", "time ms", "checks"));
            }
        }
        if let Some(to) = &b.ompl_log {
            let text = log(&Log {
                name: stem.clone(),
                date: now(),
                seed: b.seed,
                samples: rows.iter().flat_map(|r| &r.1).map(|r| r.settings.samples).max().unwrap_or(0),
                setup: format!("{}D, {} obstacles, {} moving", s.dim, s.obstacles.len(), s.obstacles.iter().filter(|o| o.motion.is_some()).count()),
                planners: rows.iter().map(|(p, runs)| (info(p).map_or(p.clone(), |i| i.name.into()), runs.iter().map(Line::from).collect())).collect(),
            });
            let to = to.join(format!("{stem}.log"));
            std::fs::write(&to, text).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        for (p, runs) in &rows {
            let ok = runs.iter().filter(|r| r.verdict.ok).count();
            // A path that fails the check is a defect of the planner and must not hide among the others.
            let wrong = runs.iter().filter(|r| r.cost.is_some() && !r.verdict.ok).count();
            all_ok &= wrong == 0;
            let cost = sorted(runs.iter().filter(|r| r.verdict.ok).filter_map(|r| r.cost));
            let first = sorted(runs.iter().filter_map(|r| r.counts.first_ms));
            let time = sorted(runs.iter().map(|r| r.counts.plan_ms + r.counts.post_ms).filter(|t| !t.is_nan()));
            let checks = sorted(runs.iter().map(|r| r.counts.checks as f64));
            let samples = sorted(runs.iter().map(|r| r.counts.samples as f64));
            let mean = |v: &[f64]| if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 };
            if b.json {
                let q = |v: &[f64]| serde_json::json!({ "min": quantile(v, 0.0), "q1": quantile(v, 0.25), "median": quantile(v, 0.5), "q3": quantile(v, 0.75), "max": quantile(v, 1.0), "mean": mean(v) });
                tables.push(serde_json::json!({ "map": name, "planner": p, "runs": runs.len(), "solved": ok, "wrong": wrong, "cost": q(&cost), "first_ms": q(&first), "time_ms": q(&time), "samples": q(&samples), "checks": q(&checks), "all": runs }));
            } else if b.spread {
                // As many digits as the middle values below have.
                let three = |v: &[f64], digits: usize, wide: usize| {
                    [quantile(v, 0.0), mean(v), quantile(v, 1.0)].map(|x| format!("{:>wide$}", told(x, digits))).concat()
                };
                say(&format!(
                    "{:26}{:>8}{}{}{}{}\n",
                    info(p).map_or(p.as_str(), |i| i.name),
                    format!("{ok}/{}", runs.len()),
                    three(&cost, 3, 12),
                    three(&samples, 0, 10),
                    three(&time, 3, 10),
                    if wrong > 0 { format!("  {wrong} wrong") } else { String::new() }
                ));
            } else if !b.csv {
                say(&format!(
                    "{:26}{:>8}{:>12}{:>12}{:>12}{:>11}{:>11}{:>10}{}\n",
                    info(p).map_or(p.as_str(), |i| i.name),
                    format!("{ok}/{}", runs.len()),
                    told(quantile(&cost, 0.5), 3),
                    told(quantile(&cost, 0.25), 3),
                    told(quantile(&cost, 0.75), 3),
                    told(quantile(&first, 0.5), 3),
                    told(quantile(&time, 0.5), 3),
                    told(quantile(&checks, 0.5), 0),
                    if wrong > 0 { format!("  {wrong} wrong") } else { String::new() }
                ));
            }
            // Why a path does not count: whoever wrote the planner has to know it.
            if let Some(r) = runs.iter().find(|r| !r.verdict.ok && !r.path.is_empty()) {
                let why = format!("seed {}: {}", r.settings.seed, r.verdict.fault);
                if b.csv || b.json { eprintln!("rrtisan: {p}: {why}") } else { say(&format!("  {why}\n")) }
            }
        }
    }
    if b.json {
        say(&format!("{}\n", serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "jobs": jobs, "rows": tables })));
    }
    if !silent.is_empty() {
        return Err(format!("no usable answer from {}", silent.join(", ")));
    }
    Ok(all_ok)
}
