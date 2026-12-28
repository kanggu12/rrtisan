//! Contact rewiring on many random maps: its result must always be free, and tight nearly always.

use rrtisan_engine::map::examples;
use rrtisan_engine::map::random::random;
use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::map::world::{Probe, TOUCH, World};
use rrtisan_engine::math::{Event, V3};
use rrtisan_engine::planner::{self, Settings};
use rrtisan_engine::rewire::taut::{Rewirer, chain_of, events};
use std::cell::Cell;

/// Rewires paths from RRT-Connect; returns how many there were and how many did not end tight.
fn rewire(kind: &str, count: usize, moving: f64) -> (usize, usize) {
    let (mut all, mut loose) = (0, 0);
    for seed in 1..=14u64 {
        let s = random(kind, seed, count, moving).unwrap();
        let w = World::new(&s).unwrap();
        for r in 0..4 {
            let set = Settings { planner: "rrt-connect".into(), samples: 20_000, seed: r, ..Default::default() };
            let (run, _) = planner::run(&s, &w, &set, false, &|| 0.0, &|_, _| true).unwrap();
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

/// Aircraft that fly through a building leave corners that belong to both; a path may stand there short of the end.
#[test]
fn between_buildings_and_aircraft() {
    let (all, loose) = rewire("city", 48, 0.3);
    assert!(all > 45 && loose <= 5, "{loose} of {all} not tight");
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

/// Bodies that drive through each other: one of them covers the corner that a path touches on the other.
#[test]
fn between_bodies_that_overlap() {
    let (all, loose) = rewire("clutter", 46, 0.5);
    assert!(all > 45 && loose <= 2, "{loose} of {all} not tight");
}

/// After a change of course, rewiring only the interval that it has reached gives the path that rewiring all of it
/// gives.
#[test]
fn an_interval_is_enough() {
    use rrtisan_engine::map::scene::{Motion, Pt};
    use rrtisan_engine::math::{Rng, V3, ev};
    let (mut same, mut all, mut short) = (0, 0, 0);
    for seed in 1..=60u64 {
        let s = random("clutter", seed, 60, 0.6).unwrap();
        let w = World::new(&s).unwrap();
        let set = Settings { planner: "rrt-connect".into(), samples: 20_000, seed, ..Default::default() };
        let (run, _) = planner::run(&s, &w, &set, false, &|| 0.0, &|_, _| true).unwrap();
        let probe = Probe::new(&w);
        let mut x = chain_of(&run.path);
        if run.path.len() < 3 || !Rewirer::new(&probe).rewire(&mut x, false).taut {
            continue;
        }
        // One of the touched obstacles turns a little, in the middle of what it has done so far.
        let mut g = Rng::new(seed);
        let Some(n) = (1..x.len() - 1).find(|&n| x[n].touches() && w.bodies[x[n].body].u != V3::ZERO) else { continue };
        let o = w.bodies[x[n].body].obstacle;
        let mut s2 = s.clone();
        let by = g.ball(2) * 0.4;
        let Some(Motion::Velocity(v)) = &mut s2.obstacles[o].motion else { continue };
        *v = Pt(v.0 + by);
        let w2 = World::new(&s2).unwrap();
        let probe = Probe::new(&w2);
        let mut r = Rewirer::new(&probe);
        let mut y = x.clone();
        for c in y.iter_mut().filter(|c| c.touches()) {
            let i = w.bodies[c.body].obstacle;
            let d = if i == o { by * c.y.t } else { V3::ZERO };
            *c = r.touch(i, ev(c.y.q + d, c.y.t), 1e-3);
        }
        let mut z = y.clone();
        let Some(k) = r.interval(&mut y, &|c| w2.bodies[c.body].obstacle == o) else { continue };
        if !w2.path_free(&events(&z), -TOUCH) || !r.rewire(&mut z, true).taut {
            continue;
        }
        assert!(w2.path_free(&events(&y), -TOUCH), "{seed}: the path is not free");
        let (a, b) = (w2.path_cost(&events(&y)), w2.path_cost(&events(&z)));
        all += 1;
        same += usize::from((a - b).abs() <= 1e-6 * b);
        short += usize::from(k < x.len() - 2);
    }
    assert!(all >= 5 && same == all, "{same} of {all} the same");
    println!("{short} of {all} changed less than the whole path");
    assert!(short > 0, "never less than the whole path");
}

/// A flight with changes ends at the goal, and equal seeds give equal flights.
#[test]
fn a_flight_with_changes() {
    use rrtisan_engine::planner::cycle::{Drill, drill};
    let s = random("clutter", 123, 46, 0.4).unwrap();
    for how in ["cycle", "again", "once"] {
        let set = Settings { planner: "apex-rrt-star".into(), samples: 600, ..Default::default() };
        let d = Drill { how: how.into(), ..Default::default() };
        let a = drill(&s, &set, &d, &|| 0.0, &|_, _| true).unwrap();
        assert_eq!(a.hash, drill(&s, &Settings { threads: 3, ..set.clone() }, &d, &|| 0.0, &|_, _| true).unwrap().hash);
        let end = a.path[a.path.len() - 1];
        assert!((end.q - s.goal.0).len() < 1e-9 && (end.t - s.duration.unwrap()).abs() < 1e-9);
        assert_eq!(a.steps.len(), 10);
        if how == "cycle" {
            assert!(a.verdict.ok, "{}", a.verdict.fault);
            assert!(a.steps.iter().any(|s| s.kept > 0 && s.rewired < s.corners), "nothing was kept");
        }
    }
}

/// The obstacles beside an edge move, so what is open of it changes from cycle to cycle. A kept path has to be told: this flight
/// ended in a panic because a contact was on a part of its edge that was gone.
#[test]
fn kept_paths_know_what_is_open_now() {
    use rrtisan_engine::planner::cycle::{Drill, drill};
    let s = Scene::read(include_str!("../../../examples/spiral-moving.rrtmap")).unwrap();
    // So few samples are not enough for every flight to find a way through, but none may panic.
    let flights: Vec<_> = (1..=3)
        .map(|seed| {
            let set = Settings { planner: "apex-rrt-star".into(), seed, samples: 1500, threads: 1, stop_at_goal: false, ..Default::default() };
            drill(&s, &set, &Drill::default(), &|| 0.0, &|_, _| true).unwrap()
        })
        .filter(|f| f.verdict.ok)
        .collect();
    assert!(!flights.is_empty(), "no flight arrived");
    assert!(flights.iter().all(|f| f.steps.iter().filter(|s| s.kept > 0).count() > f.steps.len() / 2), "hardly anything was kept");
}

/// A path through the slit whose corner between two bodies moves on by next to nothing, thousands of times: that took one and a half
/// minutes. The path is worth some hundredths of a second.
#[test]
fn a_creeping_corner_is_left_alone() {
    let s = Scene::read(&examples::text("slit-moving").unwrap()).unwrap();
    let w = World::new(&s).unwrap();
    let p = [
        [52.2, 4.8, 3.0, 0.0],
        [36.1114, 14.1344, 1.8799, 2.7975],
        [22.1243, 17.1676, 8.3001, 4.9519],
        [20.3026, 28.2327, 12.3922, 6.4285],
        [19.8982, 49.2652, 18.0854, 8.8987],
        [25.7135, 62.5755, 20.0785, 10.7785],
        [36.7746, 80.4479, 12.5908, 12.5232],
        [42.4, 95.4, 3.0, 14.5],
    ]
    .map(|[x, y, z, t]| Event { q: V3 { x, y, z }, t });
    assert!(w.path_free(&p, 0.0));
    let (probe, turns) = (Probe::new(&w), Cell::new(0));
    // `more` is asked once for every repetition.
    let more = || {
        turns.set(turns.get() + 1);
        turns.get() < 1000
    };
    let (q, _) = Rewirer::new(&probe).paths(&p, &more);
    assert!(w.path_free(&q, -TOUCH));
    assert!(w.path_cost(&q) < 500.0, "the path costs {}", w.path_cost(&q));
    assert!(turns.get() < 50, "the work was repeated {} times", turns.get());
}
