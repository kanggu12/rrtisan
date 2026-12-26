//! What the ranking network learns from: rounds of candidates on random maps, with what rewiring made of each.

use clap::Args;
use rrtisan_engine::map::random::random;
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::apex_rrt::lessons;
use rrtisan_engine::planner::{Settings, threads};
use rrtisan_engine::rewire::exact::each;
use rrtisan_engine::rewire::net::{HEAD, TOKEN, guess, heads};
use std::path::PathBuf;

#[derive(Args)]
pub struct Lessons {
    out: PathBuf,
    /// Number of maps
    #[arg(long, default_value_t = 1000)]
    maps: u64,
    /// Seed of the first map
    #[arg(long, default_value_t = 1_000_000)]
    first: u64,
    /// Rounds per map
    #[arg(long, default_value_t = 3)]
    rounds: usize,
    /// Candidates per round
    #[arg(long, default_value_t = 32)]
    batch: usize,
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
        _ => ("maze", 30 + 10 * n, 0.0),
    }
}

pub fn write(a: &Lessons) -> Result<bool, String> {
    let seeds: Vec<u64> = (a.first..a.first + a.maps).collect();
    let n = if a.threads == 0 { threads() } else { a.threads };
    let all = each(&seeds, n, |&s| -> Vec<u8> {
        let (kind, count, moving) = map(s);
        let mut out = Vec::new();
        // A few random maps have no free start or no way through; they teach nothing.
        let Ok(scene) = random(kind, s, count, moving) else { return out };
        let Ok(w) = World::new(&scene) else { return out };
        let set = Settings { planner: "apex-rrt-star".into(), seed: s, samples: 4000, batch: a.batch, ..Settings::default() };
        for l in lessons(&w, &set, a.rounds).unwrap_or_default() {
            let mut put = |v: f32| out.extend(v.to_le_bytes());
            put(l.seen.len() as f32);
            put((s % 7) as f32);
            let mine = guess(&l.seen).unwrap_or_else(|| vec![f64::NAN; l.seen.len()]);
            for (((x, left), h), g) in l.seen.iter().zip(&l.left).zip(heads(&l.seen)).zip(mine) {
                put(x.tokens.len() as f32);
                put(x.excess as f32);
                put(*left as f32);
                put(g as f32);
                h.iter().for_each(|&v| put(v));
                x.tokens.iter().flatten().for_each(|&v| put(v));
            }
        }
        out
    });
    let mut file = format!("{{\"token\":{TOKEN},\"head\":{HEAD}}}\n").into_bytes();
    all.iter().for_each(|v| file.extend(v));
    std::fs::write(&a.out, file).map_err(|e| format!("{}: {e}", a.out.display()))?;
    Ok(true)
}
