//! Contact rewiring on many random maps: its result must always be free, and tight nearly always.

use rrtisan_engine::planner::{self, Settings};
use rrtisan_engine::random::random;
use rrtisan_engine::taut::{Rewirer, chain_of, events};
use rrtisan_engine::world::{Probe, TOUCH, World};

/// Rewires paths from RRT-Connect; returns how many there were and how many did not end tight.
fn rewire(kind: &str, count: usize, moving: f64) -> (usize, usize) {
    let (mut all, mut loose) = (0, 0);
    for seed in 1..=14u64 {
        let s = random(kind, seed, count, moving).unwrap();
        let w = World::new(&s).unwrap();
        for r in 0..4 {
            let set = Settings { planner: "rrt-connect".into(), samples: 20_000, seed: r, ..Default::default() };
            let (run, _) = planner::run(&s, &w, &set, false, &|| 0.0, &|_| true).unwrap();
            if run.path.len() < 3 {
                continue;
            }
            let probe = Probe::new(&w);
            let mut x = chain_of(&run.path);
            if !w.moving {
                // The arc length takes the place of the time.
                let mut t = 0.0;
                for k in 1..x.len() {
                    t += (x[k].y.q - x[k - 1].y.q).len();
                    x[k].y.t = t;
                }
            }
            let out = Rewirer::new(&probe).rewire(&mut x, false);
            assert!(w.path_free(&events(&x), -TOUCH), "{kind} {seed}, run {r}: the path is not free");
            assert!(w.path_cost(&events(&x)) <= w.path_cost(&run.path) + 1e-9, "{kind} {seed}, run {r}: the path got worse");
            all += 1;
            loose += usize::from(!out.taut);
        }
    }
    (all, loose)
}

#[test]
fn between_buildings_and_aircraft() {
    let (all, loose) = rewire("city", 48, 0.3);
    assert!(all > 45 && loose <= 1, "{loose} of {all} not tight");
}

#[test]
fn between_buildings() {
    let (all, loose) = rewire("city", 40, 0.0);
    assert!(all > 45 && loose <= 1, "{loose} of {all} not tight");
}

#[test]
fn between_trees() {
    let (all, loose) = rewire("forest", 90, 0.0);
    assert!(all > 45 && loose <= 1, "{loose} of {all} not tight");
}

#[test]
fn in_the_plane() {
    for (kind, count) in [("clutter", 46), ("maze", 54), ("traffic", 44)] {
        let (all, loose) = rewire(kind, count, 0.0);
        assert!(all > 45 && loose <= 1, "{kind}: {loose} of {all} not tight");
    }
}

/// Bodies that drive through each other leave corners between two of them, at which a tight path may stand without
/// obeying the law for a contact with one.
#[test]
fn between_bodies_that_overlap() {
    let (all, loose) = rewire("clutter", 46, 0.5);
    assert!(all > 45 && loose <= 6, "{loose} of {all} not tight");
}
