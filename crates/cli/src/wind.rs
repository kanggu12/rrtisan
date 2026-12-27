//! How much wind the paths of a planner stand: the same flights in stronger and stronger wind.

use crate::{Tune, alone, cell, planner, read_map, say, seeds, with_margin};
use clap::Args;
use rrtisan_engine::flight::fly::{Flight, fly};
use rrtisan_engine::flight::physics::Wind as Air;
use rrtisan_engine::map::world::World;
use rrtisan_engine::math::Event;
use rrtisan_engine::planner::{info, refuses, run, threads};
use rrtisan_engine::rewire::arcs::Turn;
use rrtisan_engine::rewire::exact::each;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Args)]
pub struct Wind {
    /// Map file, the name of an example such as city, or - for standard input
    map: PathBuf,
    /// Planners, separated by commas
    #[arg(short, long, default_value = "apex-rrt-star,quick-rrt-star-connect,rrt-connect", value_delimiter = ',')]
    planners: Vec<String>,
    /// Mean winds in meters per second
    #[arg(long, default_value = "0,2,4,6,8,10,12", value_delimiter = ',')]
    speeds: Vec<f64>,
    /// Distances to the obstacles beyond the radius that planners keep, in place of the one in the map
    #[arg(long, value_delimiter = ',', conflicts_with = "margin", allow_negative_numbers = true)]
    margins: Vec<f64>,
    /// Flights for each planner, margin and wind, each with another path, direction and gusts
    #[arg(short, long, default_value_t = 20, value_parser = clap::value_parser!(u64).range(1..=100_000))]
    runs: u64,
    /// Where the wind blows to, in degrees; without it every flight has another direction
    #[arg(long, value_name = "DEGREES", allow_negative_numbers = true)]
    wind_to: Option<f64>,
    /// Strength of the gusts, 1 being usual for the wind
    #[arg(long, default_value_t = 1.0)]
    gusts: f64,
    /// First seed
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Print one line per flight as CSV
    #[arg(long, conflicts_with = "json")]
    csv: bool,
    /// Print JSON with every flight
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    tune: Tune,
}

/// Directions that cover the circle evenly for any number of seeds: steps of the golden angle.
pub fn direction(seed: u64) -> f64 {
    (seed as f64 * 137.507_764_050_037_85) % 360.0
}

pub fn wind(a: &Wind) -> Result<bool, String> {
    let map = read_map(&a.map)?;
    let planners: Vec<String> = a.planners.iter().map(|p| planner(p)).collect::<Result<_, _>>()?;
    a.tune.used(&planners.iter().map(|p| Ok((a.tune.settings(p, 1)?, map.moving()))).collect::<Result<Vec<_>, String>>()?)?;
    for &speed in &a.speeds {
        Air { speed, to: a.wind_to.unwrap_or(0.0), gusts: a.gusts, seed: 1 }.check()?;
    }
    let margins: Vec<Option<f64>> = if a.margins.is_empty() { vec![a.tune.margin] } else { a.margins.iter().copied().map(Some).collect() };
    // One that leaves no room at the start or the goal is named before anything is planned.
    for &m in &margins {
        let label = |e: String| m.map_or(e.clone(), |m| format!("margin {m}: {e}"));
        let w = World::new(&with_margin(map.clone(), m)).map_err(label)?;
        for p in &planners {
            info(p).and_then(|i| refuses(i, &w)).map_or(Ok(()), Err)?;
            a.tune.settings(p, 1)?.check(&w).map_err(label)?;
        }
    }
    // A row for every planner and margin, with a path for every seed in it.
    let mut rows = Vec::new();
    for p in &planners {
        for &m in &margins {
            rows.push((p.clone(), with_margin(map.clone(), m)));
        }
    }
    let mut plans = Vec::new();
    for (k, (p, _)) in rows.iter().enumerate() {
        for seed in seeds(a.seed, a.runs)? {
            let mut set = a.tune.settings(p, seed)?;
            alone(&mut set);
            // What the planners can do, and not the first path that comes along.
            set.stop_at_goal = false;
            plans.push((k, set));
        }
    }
    let n = threads().div_ceil(2);
    let paths: Vec<(Vec<Event>, Option<Turn>)> = each(&plans, n, |(k, set)| {
        let t = Instant::now();
        let s = &rows[*k].1;
        let r = run(s, &World::new(s)?, set, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true)?.0;
        Ok((r.path, r.turn))
    })
    .into_iter()
    .collect::<Result<_, String>>()?;
    let mut jobs = Vec::new();
    for (i, (_, set)) in plans.iter().enumerate() {
        for (j, &speed) in a.speeds.iter().enumerate() {
            let seed = set.seed;
            jobs.push((i, j, Air { speed, to: a.wind_to.unwrap_or_else(|| direction(seed)), gusts: a.gusts, seed }));
        }
    }
    let all: Vec<Option<Flight>> = each(&jobs, n, |&(i, _, w)| {
        let mut f = fly(&rows[plans[i].0].1, &paths[i].0, paths[i].1, w)?;
        if let Some(f) = &mut f {
            f.forget();
        }
        Ok(f)
    })
    .into_iter()
    .collect::<Result<_, String>>()?;
    if a.json {
        let one = |((i, _, w), f): (&(usize, usize, Air), &Option<Flight>)| {
            let (k, set) = &plans[*i];
            serde_json::json!({ "planner": rows[*k].0, "margin": rows[*k].1.vehicle.margin, "seed": set.seed, "wind": w, "flight": f })
        };
        let list: Vec<_> = jobs.iter().zip(&all).map(one).collect();
        say(&format!("{}\n", serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "flights": list })));
        return Ok(true);
    }
    if a.csv {
        say("planner,margin,seed,wind,wind_to,gusts,arrived,touched,crashed_at,clearance,off,tilt,energy_j,seconds,settings\n");
        for ((i, _, w), f) in jobs.iter().zip(&all) {
            let (k, set) = &plans[*i];
            say(&format!("{},{},{},{},{},{},", rows[*k].0, rows[*k].1.vehicle.margin, set.seed, w.speed, w.to, w.gusts));
            // Without a path there is no flight, and that is a row as well: it has not arrived.
            say(&f.as_ref().map_or("false,,,,,,,,".into(), |f| {
                let [broken, near, tilt, energy] = [f.broken, f.clearance, f.top_tilt, f.energy].map(cell);
                format!("{},{},{broken},{near},{},{tilt},{energy},{},", f.arrived, f.hit, f.off, f.seconds)
            }));
            say(&format!("{}\n", set.told(map.moving())));
        }
        return Ok(true);
    }
    // A planner that always finds the best path flies the same one each time.
    say(&format!("flights that arrive, of {}\n{:26}{:>8}{:>8}", a.runs, "wind", "margin", "paths"));
    a.speeds.iter().for_each(|w| say(&format!("{w:>7}")));
    say("\n");
    for (k, (p, s)) in rows.iter().enumerate() {
        let mut own: Vec<Vec<[u64; 4]>> = Vec::new();
        for (_, path) in plans.iter().zip(&paths).filter(|(x, path)| x.0 == k && !path.0.is_empty()) {
            // Equal to a millionth, as the order of the last operations may differ.
            let r = |x: f64| (x * 1e6).round().to_bits();
            own.push(path.0.iter().map(|e| [r(e.q.x), r(e.q.y), r(e.q.z), r(e.t)]).collect());
        }
        own.sort_unstable();
        own.dedup();
        say(&format!("{:26}{:>8}{:>8}", info(p).map_or(p.as_str(), |i| i.name), s.vehicle.margin, own.len()));
        for j in 0..a.speeds.len() {
            let n = jobs.iter().zip(&all).filter(|((i, at, _), f)| plans[*i].0 == k && *at == j && f.as_ref().is_some_and(|f| f.arrived)).count();
            say(&format!("{n:>7}"));
        }
        say("\n");
    }
    Ok(true)
}
