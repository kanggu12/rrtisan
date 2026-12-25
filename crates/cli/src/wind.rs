//! How much wind the paths of a planner stand: the same flights in stronger and stronger wind.

use crate::{Tune, read_map, say, with_margin};
use clap::Args;
use rrtisan_engine::exact::each;
use rrtisan_engine::fly::{Flight, fly};
use rrtisan_engine::math::Event;
use rrtisan_engine::physics::Wind as Air;
use rrtisan_engine::planner::{run, threads};
use rrtisan_engine::world::World;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Args)]
pub struct Wind {
    map: PathBuf,
    /// Planners, separated by commas
    #[arg(short, long, default_value = "contact,quick-rrt-star-connect,rrt-connect", value_delimiter = ',')]
    planners: Vec<String>,
    /// Mean winds in metres per second
    #[arg(long, default_value = "0,2,4,6,8,10,12", value_delimiter = ',')]
    speeds: Vec<f64>,
    /// Distances to the obstacles beyond the radius that planners keep, in place of the one in the map
    #[arg(long, value_delimiter = ',')]
    margins: Vec<f64>,
    /// Flights for each planner, margin and wind, each with another path, direction and gusts
    #[arg(short, long, default_value_t = 20)]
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
    let margins: Vec<Option<f64>> = if a.margins.is_empty() { vec![a.tune.margin] } else { a.margins.iter().copied().map(Some).collect() };
    let mut plans = Vec::new();
    for p in &a.planners {
        for &m in &margins {
            for k in 0..a.runs {
                let mut set = a.tune.settings(p, a.seed + k)?;
                set.threads = 1;
                plans.push((p.clone(), with_margin(map.clone(), m), set));
            }
        }
    }
    let n = threads().div_ceil(2);
    let paths: Vec<Vec<Event>> = each(&plans, n, |(_, s, set)| {
        let t = Instant::now();
        let w = World::new(s)?;
        Ok(run(s, &w, set, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_| true)?.0.path)
    })
    .into_iter()
    .collect::<Result<_, String>>()?;
    let mut jobs = Vec::new();
    for (i, p) in plans.iter().enumerate() {
        for &speed in &a.speeds {
            let seed = p.2.seed;
            jobs.push((i, Air { speed, to: a.wind_to.unwrap_or_else(|| direction(seed)), gusts: a.gusts, seed }));
        }
    }
    let all: Vec<Option<Flight>> = each(&jobs, n, |&(i, w)| {
        let mut f = fly(&plans[i].1, &paths[i], w);
        if let Some(f) = &mut f {
            f.forget();
        }
        f
    });
    if a.json {
        let list: Vec<_> = jobs
            .iter()
            .zip(&all)
            .map(|((i, w), f)| serde_json::json!({ "planner": plans[*i].0, "margin": plans[*i].1.vehicle.margin, "seed": plans[*i].2.seed, "wind": w, "flight": f }))
            .collect();
        say(&serde_json::to_string(&list).map_err(|e| e.to_string())?);
        return Ok(true);
    }
    say(&format!("flights that arrive, of {}\n{:26}{:>8}", a.runs, "wind", "margin"));
    a.speeds.iter().for_each(|w| say(&format!("{w:>7}")));
    say("\n");
    for p in &a.planners {
        for m in &margins {
            let m = with_margin(map.clone(), *m).vehicle.margin;
            say(&format!("{p:26}{m:>8}"));
            for &w in &a.speeds {
                let n = jobs
                    .iter()
                    .zip(&all)
                    .filter(|((i, x), f)| plans[*i].0 == *p && plans[*i].1.vehicle.margin == m && x.speed == w && f.as_ref().is_some_and(|f| f.arrived))
                    .count();
                say(&format!("{n:>7}"));
            }
            say("\n");
        }
    }
    Ok(true)
}
