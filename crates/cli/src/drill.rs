//! Flights in which the obstacles change their course, for one planner or several over many seeds.

use crate::{Tune, alone, cell, planner, read_map, say, seeds, told, with_margin};
use clap::Args;
use rrtisan_engine::planner::cycle::{Drill, Flown, drill};
use rrtisan_engine::planner::{info, threads};
use rrtisan_engine::record::table::{quantile, sorted};
use rrtisan_engine::rewire::exact::each;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Args)]
pub struct Fly {
    /// Map file, the name of an example such as city, or - for standard input
    map: PathBuf,
    /// Planners, separated by commas. `apex-rrt-star` keeps its paths from cycle to cycle, the others start again;
    /// `apex-rrt-star:again` and `apex-rrt-star:once` fly it without that
    #[arg(short, long, default_value = "apex-rrt-star,apex-rrt-star:again,rrt-connect", value_delimiter = ',')]
    planners: Vec<String>,
    /// Flights per planner, each with other changes
    #[arg(short, long, default_value_t = 1, value_parser = clap::value_parser!(u64).range(1..=100_000))]
    runs: u64,
    /// Seconds between two cycles
    #[arg(long, default_value_t = 1.0)]
    every: f64,
    /// Greatest change of the velocity of an obstacle at a cycle [default: 0.06 of the top speed of the vehicle]
    #[arg(long)]
    change: Option<f64>,
    /// Share of the moving obstacles that change at a cycle
    #[arg(long, default_value_t = 0.3)]
    share: f64,
    /// Seed of the changes of the first flight
    #[arg(long, default_value_t = 1)]
    changes: u64,
    /// Seed of the planner in the first flight
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Print one line per flight as CSV
    #[arg(long, conflicts_with = "json")]
    csv: bool,
    /// Print JSON with every cycle
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    tune: Tune,
}

fn middle(v: Vec<f64>) -> f64 {
    quantile(&sorted(v.into_iter()), 0.5)
}

pub fn fly(a: &Fly) -> Result<bool, String> {
    let s = with_margin(read_map(&a.map)?, a.tune.margin);
    let mut jobs = Vec::new();
    seeds(a.changes, a.runs)?;
    let first = seeds(a.seed, a.runs)?;
    // `apex-rrt-star:again` is a planner and a way of flying it.
    let named = |p: &String| match p.trim().split_once(':') {
        Some((id, how)) => planner(id).map(|id| format!("{id}:{how}")),
        None => planner(p),
    };
    let planners: Vec<String> = a.planners.iter().map(named).collect::<Result<_, _>>()?;
    let parts = |name: &'_ str| match name.split_once(':') {
        Some((id, how)) => (id.to_string(), how.to_string()),
        None => (name.to_string(), if name == "apex-rrt-star" { "cycle" } else { "again" }.to_string()),
    };
    let kinds: Vec<_> = planners.iter().map(|p| Ok((a.tune.settings(&parts(p).0, 1)?, s.moving()))).collect::<Result<_, String>>()?;
    a.tune.used(&kinds)?;
    for name in &planners {
        let (id, how) = parts(name);
        for (k, seed) in first.clone().enumerate() {
            let k = k as u64;
            let mut set = a.tune.settings(&id, seed)?;
            // Flights run side by side, so that each planner has one thread.
            if a.runs > 1 {
                alone(&mut set);
            }
            jobs.push((name.clone(), set, Drill { how: how.clone(), every: a.every, change: a.change, share: a.share, seed: a.changes + k }));
        }
    }
    let n = if a.runs > 1 { threads().div_ceil(2) } else { 1 };
    let all = each(&jobs, n, |(_, set, d)| {
        let t = Instant::now();
        drill(&s, set, d, &|| t.elapsed().as_secs_f64() * 1000.0, &|_, _| true)
    });
    let all: Vec<Flown> = all.into_iter().collect::<Result<_, _>>()?;
    let good = all.iter().any(|r| r.verdict.ok);
    if a.json {
        // Each with the name that it was asked for by: the settings know the planner and not the way of flying it.
        let flights: Vec<_> = jobs.iter().zip(&all).map(|((name, ..), f)| serde_json::json!({ "name": name, "flown": f })).collect();
        say(&format!("{}\n", serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "flights": flights })));
        return Ok(good);
    }
    if a.csv {
        say("planner,seed,changes,arrived,cost,hindsight,clearance,cycles,cycle_ms,longest_ms,rewired,corners,settings\n");
        for ((name, set, d), f) in jobs.iter().zip(&all) {
            let steps = &f.steps[1..];
            let ms = || steps.iter().map(|s| s.ms);
            let (some, of) = steps.iter().filter(|s| s.kept > 0).fold((0, 0), |x, s| (x.0 + s.rewired, x.1 + s.corners));
            say(&format!(
                "{name},{},{},{},{},{},{},{},{},{},{some},{of},{}\n",
                set.seed,
                d.seed,
                f.verdict.ok,
                cell(f.verdict.ok.then_some(f.cost)),
                cell(f.hindsight),
                cell(f.verdict.clearance),
                steps.len(),
                cell(Some(middle(ms().collect())).filter(|x| x.is_finite())),
                cell(ms().max_by(f64::total_cmp)),
                set.told(true)
            ));
        }
        return Ok(good);
    }
    let shown = |id: &str| info(id).map_or(id, |p| p.name).to_string();
    say(&format!("{:24} {:>10} {:>11} {:>10} {:>12} {:>10} {:>9}\n", "planner", "cost", "% over best", "ms/cycle", "longest ms", "rewired", "arrived"));
    for name in &planners {
        let r: Vec<&Flown> = jobs.iter().zip(&all).filter(|(j, _)| j.0 == *name).map(|(_, r)| r).collect();
        let ok: Vec<&&Flown> = r.iter().filter(|r| r.verdict.ok).collect();
        let steps: Vec<_> = r.iter().flat_map(|r| &r.steps[1..]).collect();
        let (some, of): (usize, usize) = steps.iter().filter(|s| s.kept > 0).fold((0, 0), |x, s| (x.0 + s.rewired, x.1 + s.corners));
        say(&format!(
            "{:24} {:>10} {:>11} {:>10} {:>12.2} {:>10} {:>9}\n",
            // By the name that it has everywhere, with the way that was asked for.
            name.split_once(':').map_or(shown(name), |(id, how)| format!("{}:{how}", shown(id))),
            told(middle(ok.iter().map(|r| r.cost).collect()), 2),
            told(middle(ok.iter().filter_map(|r| r.hindsight.map(|h| (r.cost / h - 1.0) * 100.0)).collect()), 2),
            told(middle(steps.iter().map(|s| s.ms).collect()), 2),
            steps.iter().map(|s| s.ms).fold(0.0, f64::max),
            if of > 0 { format!("{:.0} %", 100.0 * some as f64 / of as f64) } else { "-".into() },
            format!("{}/{}", ok.len(), r.len())
        ));
    }
    Ok(good)
}
