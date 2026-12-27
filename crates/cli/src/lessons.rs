//! What the network of ApexRRT* learns from: ways around obstacles on random maps, and which of them the best path takes.

use clap::Args;
use rrtisan_engine::map::random::random;
use rrtisan_engine::map::world::World;
use rrtisan_engine::math::Rng;
use rrtisan_engine::planner::apex_rrt::{ID, lessons};
use rrtisan_engine::planner::{Settings, threads};
use rrtisan_engine::rewire::exact::each;
use rrtisan_engine::rewire::sides::LOOK;
use std::path::PathBuf;

/// Samples for the path from which is learned. On a large map a good one takes longer.
const SAMPLES: usize = 4000;
const CROWDED: usize = 30_000;

#[derive(Args)]
pub struct Lessons {
    out: PathBuf,
    /// Number of maps
    #[arg(long, default_value_t = 1000)]
    maps: u64,
    /// Seed of the first map
    #[arg(long, default_value_t = 1_000_000)]
    first: u64,
    /// Drafts per map from which it goes to the best path
    #[arg(long, default_value_t = 24)]
    tries: usize,
    /// Share of the maps that have hundreds or thousands of obstacles
    #[arg(long, default_value_t = 0.0)]
    crowded: f64,
    #[arg(long, default_value_t = 0)]
    threads: usize,
}

/// Kinds of maps in turn, with sizes and shares of moving obstacles that go round at other paces.
fn map(k: u64) -> (&'static str, usize, f64) {
    let m = [0.0, 0.2, 0.4, 0.6][(k / 7 % 4) as usize];
    let n = (k / 28 % 5) as usize;
    match k % 7 {
        0 => ("clutter", 25 + 12 * n, m),
        1 => ("traffic", 24 + 10 * n, 0.0),
        2 | 3 => ("city", 24 + 14 * n, m),
        4 => ("city", 40 + 20 * n, 0.5),
        5 => ("forest", 60 + 30 * n, 0.0),
        _ => ("forest", 40 + 20 * n, 0.0),
    }
}

/// The same with so many obstacles that a path passes dozens of them.
fn crowd(k: u64) -> (&'static str, usize, f64) {
    let m = [0.2, 0.0, 0.4, 0.1][(k / 5 % 4) as usize];
    let n = [300, 600, 1200, 2400, 4000][(k / 20 % 5) as usize];
    match k % 5 {
        0 | 1 => ("city", n, m),
        2 => ("clutter", n / 3, m),
        3 => ("city", n, 0.2),
        _ => ("forest", n / 2, 0.0),
    }
}

pub fn write(a: &Lessons) -> Result<bool, String> {
    let seeds: Vec<u64> = (a.first..a.first + a.maps).collect();
    let n = if a.threads == 0 { threads() } else { a.threads };
    let all = each(&seeds, n, |&s| -> Vec<u8> {
        let crowded = Rng::new(s).unit() < a.crowded;
        let (kind, count, moving) = if crowded { crowd(s) } else { map(s) };
        let mut out = Vec::new();
        // A few random maps have no free start or no way through; they teach nothing.
        let Ok(scene) = random(kind, s, count, moving) else { return out };
        let Ok(w) = World::new(&scene) else { return out };
        let set =
            Settings { planner: ID.into(), seed: s, samples: if crowded { CROWDED } else { SAMPLES }, stop_at_goal: false, threads: 1, ..Settings::default() };
        for (ways, right) in lessons(&w, &set, if crowded { 3 * a.tries } else { a.tries }).unwrap_or_default() {
            // The number of ways, the right one, and what is seen of each.
            [ways.len() as f32, right as f32].iter().chain(ways.iter().flatten()).for_each(|v| out.extend(v.to_le_bytes()));
        }
        out
    });
    let mut file = format!("{{\"look\":{LOOK}}}\n").into_bytes();
    all.iter().for_each(|v| file.extend(v));
    std::fs::write(&a.out, file).map_err(|e| format!("{}: {e}", a.out.display()))?;
    Ok(true)
}
