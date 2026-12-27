//! Many runs of several planners, and what they have in common.

use crate::plug::{Plug, guard};
use crate::{Tune, alone, cell, count, counts, gone, names, planner, read_map, say, seeds, told, with_margin};
use clap::{Args, ValueEnum};
use rrtisan_engine::map::examples::group;
use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::{PLANNERS, Run, Settings, Values, info, refuses, run, stiff, uses};
use rrtisan_engine::record::log::{Line, Log, log};
use rrtisan_engine::record::table::{Field as Seen, Form, Row, Spread, duels, over, text};
use rrtisan_engine::rewire::exact::each;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Args)]
pub struct Bench {
    /// Map files, or names of examples such as city; `papers`, `papers-3d` and `papers-moving` stand for ten each
    #[arg(required = true)]
    maps: Vec<PathBuf>,
    /// Planners, separated by commas; `all` for every one that suits the map. Settings of one planner alone stand behind it, as
    /// in `rrt-star,rrt-star:gamma=390+reach=72`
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
    /// Print the least, average and greatest cost, samples and time in place of the middle ones, also with `--table`
    #[arg(long, conflicts_with_all = ["csv", "json"])]
    spread: bool,
    /// Also print who beats whom: the share of seeds on which one planner finds the better path
    #[arg(long, conflicts_with_all = ["csv", "json", "table"])]
    duels: bool,
    /// Print a table for a paper: of the planners for one map, of maps and planners for several
    #[arg(long, value_name = "FORM", conflicts_with_all = ["csv", "json"])]
    table: Option<Paper>,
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

/// What a table can be written in.
#[derive(Clone, Copy, ValueEnum)]
enum Paper {
    Latex,
    Markdown,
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

/// A row of the comparison: a planner, with the settings that it has alone.
#[derive(Clone)]
struct Pick<'a> {
    id: String,
    /// What it is called in the table, together with those settings.
    label: String,
    tune: Tune,
    plug: Option<&'a Plug>,
}

/// The planner that `rrt-star`, `Mine` or `rrt-star:gamma=390+reach=72` means.
fn pick<'a>(b: &'a Bench, said: &str) -> Result<Pick<'a>, String> {
    let outside = |name: &str| b.plug.iter().find(|p| p.name == name.trim());
    // A name from outside may have a colon of its own.
    let (name, more) = match said.split_once(':') {
        Some((name, more)) if outside(said).is_none() && more.contains('=') => (name, Some(more)),
        _ => (said, None),
    };
    let mut own: Vec<String> = Vec::new();
    for part in more.into_iter().flat_map(|m| m.split('+')) {
        match own.last_mut() {
            // This sign belonged to a number such as 1e+3.
            Some(last) if !part.contains('=') => *last = format!("{last}+{part}"),
            _ => own.push(part.trim().into()),
        }
    }
    let plug = outside(name);
    let id = plug.map_or_else(|| planner(name), |p| Ok(p.name.clone()))?;
    let label = [info(&id).map_or(id.as_str(), |i| i.name)].into_iter().chain(own.iter().map(String::as_str)).collect::<Vec<_>>().join(" ");
    Ok(Pick { id, label, tune: Tune { own, ..b.tune.clone() }, plug })
}

/// A map that planners are compared on, and those that can take it.
struct Field<'a> {
    /// What it is called in the table, and what the file with its log is called.
    name: String,
    stem: String,
    scene: Scene,
    world: World,
    picks: Vec<Pick<'a>>,
}

/// The maps with their planners. All that can be wrong with them is found here, before anything runs.
fn fields(b: &Bench) -> Result<Vec<Field<'_>>, String> {
    let every = b.planners.iter().any(|p| p.trim() == "all");
    let mut named: Vec<Pick> = b.planners.iter().filter(|p| p.trim() != "all").map(|p| pick(b, p)).collect::<Result<_, _>>()?;
    // One from outside takes part whether it is named or not.
    for p in &b.plug {
        if !named.iter().any(|k| k.id == p.name) {
            named.push(pick(b, &p.name)?);
        }
    }
    // A file or a folder goes before the group of that name, as with a single example.
    let maps = b.maps.iter().flat_map(|p| match p.to_str().and_then(group).filter(|_| !p.exists()) {
        Some(all) => all.iter().map(PathBuf::from).collect(),
        None => vec![p.clone()],
    });
    let maps: Vec<PathBuf> = maps.collect();
    let short = |p: &Path| p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut all: Vec<Field> = Vec::new();
    // Every row with its settings, and whether obstacles move on its map.
    let mut runs: Vec<(Settings, bool)> = Vec::new();
    for path in &maps {
        let scene = with_margin(read_map(path)?, b.tune.margin);
        // Two files of the same name are told apart by their folders.
        let twins = maps.iter().filter(|p| short(p) == short(path)).count() > 1;
        let name = if twins { path.display().to_string() } else { short(path) };
        let world = World::new(&scene).map_err(|e| format!("{name}: {e}"))?;
        let mut picks: Vec<Pick> = Vec::new();
        for p in PLANNERS.iter().filter(|p| every && refuses(p, &world).is_none()) {
            // One that is named beside `all` is still one.
            if !named.iter().any(|k| k.label == p.name) {
                let one = pick(b, p.id)?;
                // All that can take the map, and the arcs if the vehicle needs them.
                if !(one.tune.settings(p.id, 1)?.turn && stiff(p).is_some()) {
                    picks.push(one);
                }
            }
        }
        picks.extend(named.iter().cloned());
        for p in &picks {
            let set = p.tune.settings(&p.id, 1)?;
            let fault = info(&p.id).and_then(|i| refuses(i, &world)).or_else(|| set.check(&world).and_then(|_| Values::of(&world, &set)).err());
            if let Some(why) = fault {
                return Err(format!("{name}: {why}"));
            }
            runs.push((set, world.moving));
        }
        let stem = if path == Path::new("-") { "map".into() } else { path.file_stem().map_or("map".into(), |n| n.to_string_lossy().into_owned()) };
        if b.ompl_log.is_some() && all.iter().any(|f| f.stem == stem) {
            return Err(format!("two maps would write the log {stem}.log; give them different names"));
        }
        all.push(Field { name, stem, scene, world, picks });
    }
    b.tune.used(&runs)?;
    // What was said for one planner has to count for that one.
    for p in named.iter().filter(|p| !p.tune.own.is_empty()) {
        let set = p.tune.settings(&p.id, 1)?;
        counts(names(&p.tune.own), &all.iter().map(|f| (set.clone(), f.world.moving)).collect::<Vec<_>>())?;
    }
    Ok(all)
}

/// The runs of a planner from outside. A seed that fails has not found a path, and the other planners keep their results.
fn ask(p: &Plug, f: &Field, set: &Settings, seeds: &[u64], jobs: usize) -> Result<Vec<Run>, String> {
    let with = |seed| Settings { seed, ..set.clone() };
    // What went wrong, each fault once: the seed that had it first, and how many more.
    let mut faults: Vec<(String, u64, usize)> = Vec::new();
    let runs = seeds.iter().zip(each(seeds, jobs, |&seed| p.run(&f.scene, &f.world, &with(seed)))).map(|(&seed, r)| {
        r.or_else(|e| {
            match faults.iter_mut().find(|f| f.0 == e) {
                Some(f) => f.2 += 1,
                None => faults.push((e.clone(), seed, 0)),
            }
            p.failed(&f.scene, &f.world, &with(seed), e)
        })
    });
    let runs = runs.collect::<Result<Vec<_>, _>>()?;
    for (e, seed, more) in &faults {
        eprintln!("rrtisan: {e} (seed {seed}{})", if *more > 0 { format!(" and {more} more") } else { String::new() });
    }
    Ok(runs)
}

pub fn bench(b: &Bench) -> Result<bool, String> {
    // Half of the logical processors: two runs on one core would slow each other down.
    let jobs = b.jobs.map_or(std::thread::available_parallelism().map_or(1, |n| n.get()).div_ceil(2), |j| j as usize);
    let (mut tables, mut beaten) = (Vec::new(), Vec::new());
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
    // The first column is as wide as the longest name.
    let wide = fields.iter().flat_map(|f| &f.picks).map(|p| p.label.chars().count() + 2).max().unwrap_or(0).max(26);
    let plain = !b.csv && !b.json && b.table.is_none();
    let born = Instant::now();
    let mut seen: Vec<Seen> = Vec::new();
    for f in &fields {
        // Nobody waits for the other maps.
        if gone() {
            break;
        }
        let Field { name, scene: s, world: w, .. } = f;
        let mut rows: Vec<(&Pick, Vec<Run>)> = Vec::new();
        for p in &f.picks {
            // A planner without a seed gives the same path every time.
            let seeds: Vec<u64> = range.clone().take(if uses(&p.id).contains(&"seed") { usize::MAX } else { 1 }).collect();
            let mut set = p.tune.settings(&p.id, 1)?;
            alone(&mut set);
            let from = Instant::now();
            let runs = match p.plug {
                Some(plug) => ask(plug, f, &set, &seeds, jobs)?,
                None => each(&seeds, jobs, |&seed| {
                    let t = Instant::now();
                    run(s, w, &Settings { seed, ..set.clone() }, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true).map(|r| r.0)
                })
                .into_iter()
                .collect::<Result<_, _>>()?,
            };
            // Whoever waits longer than a moment sees how far it is.
            if born.elapsed().as_secs() >= 2 && std::io::stderr().is_terminal() {
                eprintln!("rrtisan: {name}: {}, {} in {:.1} s", p.label, count(runs.len(), "run"), from.elapsed().as_secs_f64());
            }
            if p.plug.is_some() && runs.iter().all(|r| r.counts.plan_ms.is_nan()) && !silent.contains(&p.id) {
                silent.push(p.id.clone());
            }
            rows.push((p, runs));
        }
        let lines: Seen = (name.clone(), rows.iter().map(|(p, runs)| (p.label.clone(), runs.iter().map(Line::from).collect())).collect());
        if b.csv {
            let word = |w: &str| format!("\"{}\"", w.replace('"', "\"\""));
            for (r, l) in rows.iter().zip(&lines.1).flat_map(|((_, runs), (_, l))| runs.iter().zip(l)) {
                // What a planner from outside did not tell stays empty, and so does the length of no path.
                let whole = |n: Option<u64>| n.map_or(String::new(), |n| n.to_string());
                say(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    word(name),
                    if info(&r.settings.planner).is_some() { r.settings.planner.clone() } else { word(&r.settings.planner) },
                    r.settings.seed,
                    l.ok,
                    cell(r.cost),
                    cell((l.segments > 0).then_some(l.length)),
                    cell(l.clearance),
                    cell(l.first_ms),
                    cell(Some(l.plan_ms).filter(|t| !t.is_nan())),
                    l.post_ms,
                    whole(l.samples.map(|n| n as u64)),
                    whole(l.nodes.map(|n| n as u64)),
                    whole(l.checks),
                    r.hash,
                    r.settings.told(w.moving)
                ));
            }
        } else if plain {
            say(&format!("{name}, {}, {jobs} at a time\n", count(b.runs as usize, "seed")));
            if b.spread {
                say(&format!("{:wide$}{:>8}{:>36}{:>30}{:>30}\n", "", "solved", "cost: least, average, greatest", "samples", "time ms"));
            } else {
                say(&format!(
                    "{:wide$}{:>8}{:>12}{:>12}{:>12}{:>11}{:>11}{:>10}\n",
                    "", "solved", "cost", "quarter", "three q.", "first ms", "time ms", "checks"
                ));
            }
        }
        if let Some(to) = &b.ompl_log {
            let text = log(&Log {
                name: f.stem.clone(),
                date: now(),
                seed: b.seed,
                samples: rows.iter().flat_map(|r| &r.1).map(|r| r.settings.samples).max().unwrap_or(0),
                setup: format!("{}D, {} obstacles, {} moving", s.dim, s.obstacles.len(), s.obstacles.iter().filter(|o| o.motion.is_some()).count()),
                planners: lines.1.clone(),
            });
            let to = to.join(format!("{}.log", f.stem));
            std::fs::write(&to, text).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        for ((p, runs), (label, l)) in rows.iter().zip(&lines.1) {
            let r = Row::of(l);
            // A path that fails the check is a defect of the planner and must not hide among the others.
            all_ok &= r.wrong == 0;
            let wrong = if r.wrong > 0 { format!("  {} wrong", r.wrong) } else { String::new() };
            let solved = format!("{}/{}", r.solved, r.runs);
            if b.json {
                let mut row = serde_json::to_value(&r).map_err(|e| e.to_string())?;
                row["map"] = name.as_str().into();
                row["planner"] = p.id.as_str().into();
                row["name"] = label.as_str().into();
                row["all"] = serde_json::to_value(runs).map_err(|e| e.to_string())?;
                tables.push(row);
            } else if plain && b.spread {
                // As many digits as the middle values below have.
                let three = |v: &Spread, digits: usize, wide: usize| [v.min, v.mean, v.max].map(|x| format!("{:>wide$}", told(x, digits))).concat();
                say(&format!("{label:wide$}{solved:>8}{}{}{}{wrong}\n", three(&r.cost, 3, 12), three(&r.samples, 0, 10), three(&r.time_ms, 3, 10)));
            } else if plain {
                say(&format!(
                    "{label:wide$}{solved:>8}{:>12}{:>12}{:>12}{:>11}{:>11}{:>10}{wrong}\n",
                    told(r.cost.median, 3),
                    told(r.cost.q1, 3),
                    told(r.cost.q3, 3),
                    told(r.first_ms.median, 3),
                    told(r.time_ms.median, 3),
                    told(r.checks.median, 0),
                ));
            }
            // Why a path does not count: whoever wrote the planner has to know it.
            if let Some(r) = runs.iter().find(|r| !r.verdict.ok && !r.path.is_empty()) {
                let why = format!("seed {}: {}", r.settings.seed, r.verdict.fault);
                if plain { say(&format!("  {why}\n")) } else { eprintln!("rrtisan: {label}: {why}") }
            }
        }
        if b.json {
            beaten.push(serde_json::json!({ "map": name, "names": lines.1.iter().map(|l| &l.0).collect::<Vec<_>>(), "share": duels(&lines) }));
        }
        if b.duels {
            say(&format!("{:wide$}{}\n", "% of seeds won against", (1..=lines.1.len()).map(|i| format!("{i:>7}")).collect::<String>()));
            for (i, (row, (label, _))) in duels(&lines).iter().zip(&lines.1).enumerate() {
                let cells: String = row.iter().map(|x| format!("{:>7}", told(x.map_or(f64::NAN, |x| x * 100.0), 0))).collect();
                say(&format!("{:wide$}{cells}\n", format!("{} {label}", i + 1)));
            }
        }
        seen.push(lines);
    }
    if let Some(form) = b.table {
        say(&text(&seen, if matches!(form, Paper::Latex) { Form::Latex } else { Form::Markdown }, b.spread));
    }
    let all = over(&seen, b.spread);
    if plain && seen.len() > 1 {
        say(&format!("all {} maps\n{:wide$}{:>8}{:>12}{:>12}\n", seen.len(), "", "maps", "solved", "% over best"));
        for o in &all {
            say(&format!("{:wide$}{:>8}{:>12}{:>12}\n", o.name, o.maps, format!("{}/{}", o.solved, o.runs), told(o.over_best * 100.0, 2)));
        }
    }
    if b.json {
        say(&format!("{}\n", serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "jobs": jobs, "rows": tables, "duels": beaten, "over": all })));
    }
    if !silent.is_empty() {
        return Err(format!("no usable answer from {}", silent.join(", ")));
    }
    Ok(all_ok)
}
