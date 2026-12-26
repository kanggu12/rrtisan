//! How open a map is, for a comparison of maps with each other.
//!
//! The measure is the traversability of Nous et al. (2016), which benchmarks of obstacle avoidance use: from a free
//! place chosen by chance, how far one gets in a direction chosen by chance before something is in the way. It is
//! also given as a share of what the same map would allow without obstacles, so that maps of any size compare.

use crate::map::world::World;
use crate::math::{Rng, V3, ev};
use serde::Serialize;

/// Enough for one per cent.
const RAYS: usize = 4096;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Open {
    /// Share of the area, or of the volume, in which the vehicle cannot be.
    pub blocked: f64,
    /// Mean way from a free place to the first obstacle or to the edge of the map.
    pub way: f64,
    /// The same as a share of the mean way to the edge alone.
    pub share: f64,
}

pub fn open(w: &World) -> Open {
    // The same places for every map of one shape: a change of the map changes the number, and nothing else does.
    let mut rng = Rng::new(1);
    let (mut free, mut way, mut empty) = (0usize, 0.0, 0.0);
    for _ in 0..RAYS {
        let mut at = |lo: f64, hi: f64| if hi > lo { rng.range(lo, hi) } else { lo };
        let q = V3 { x: at(w.lo.x, w.hi.x), y: at(w.lo.y, w.hi.y), z: at(w.lo.z, w.hi.z) };
        // Moving obstacles are met where they are at one moment.
        let t = if w.moving { rng.range(0.0, w.goal.t) } else { 0.0 };
        let d = rng.ball(w.dim).unit();
        if !w.free_at(ev(q, t), 0.0) {
            continue;
        }
        // To the edge of the map.
        let far = [(q.x, d.x, w.lo.x, w.hi.x), (q.y, d.y, w.lo.y, w.hi.y), (q.z, d.z, w.lo.z, w.hi.z)]
            .into_iter()
            .filter(|a| a.1 != 0.0)
            .map(|(p, d, lo, hi)| (if d > 0.0 { hi - p } else { lo - p }) / d)
            .fold(f64::INFINITY, f64::min);
        if !far.is_finite() {
            continue;
        }
        let (a, b) = (ev(q, t), ev(q + d * far, t));
        let mut first = 1.0f64;
        w.near(a, b, |i| {
            if let Some((s, _)) = w.parts[i].cut(a, b, 0.0) {
                first = first.min(s);
            }
            false
        });
        free += 1;
        way += far * first;
        empty += far;
    }
    let n = free.max(1) as f64;
    Open { blocked: 1.0 - free as f64 / RAYS as f64, way: way / n, share: if empty > 0.0 { way / empty } else { 0.0 } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::scene::Scene;
    use crate::math::v3;

    fn world(obstacles: &str) -> World {
        let mut s = Scene::empty(2, v3(100.0, 100.0, 0.0));
        s.obstacles = serde_json::from_str(obstacles).unwrap();
        World::new(&s).unwrap()
    }

    #[test]
    fn an_empty_map_is_open() {
        let o = open(&world("[]"));
        assert_eq!((o.blocked, o.share), (0.0, 1.0));
        // Mean way from a place in a square to its edge: (4 ln(1 + √2) + 4/3 (1 - √2)) / 2π of its side.
        let exact = 100.0 * (4.0 * (1.0 + 2f64.sqrt()).ln() + 4.0 / 3.0 * (1.0 - 2f64.sqrt())) / std::f64::consts::PI / 2.0;
        assert!((o.way - exact).abs() < 0.03 * exact, "{} {exact}", o.way);
    }

    #[test]
    fn a_wall_blocks_its_share_and_halves_the_way_across() {
        // A wall over the whole height that takes a fifth of the square.
        let o = open(&world(r#"[{"outline":[[40,0],[60,0],[60,100],[40,100]]}]"#));
        assert!((o.blocked - 0.2).abs() < 0.02, "{}", o.blocked);
        assert!(o.share < 0.75 && o.share > 0.4, "{}", o.share);
    }
}
