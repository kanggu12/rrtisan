//! Vehicles that need room to turn: whole runs, and the check of their paths by means of their own.

use rrtisan_engine::check::judge;
use rrtisan_engine::flight::fly::fly;
use rrtisan_engine::flight::physics::Wind;
use rrtisan_engine::map::scene::{Obstacle, Pt, Scene};
use rrtisan_engine::map::world::World;
use rrtisan_engine::math::{V3, ev, v3};
use rrtisan_engine::planner::cycle::{Drill, drill};
use rrtisan_engine::planner::{Effort, PLANNERS, Run, Settings, adopt, refuses, run};
use rrtisan_engine::rewire::arcs::Turn;

fn go(s: &Scene, set: &Settings) -> Result<Run, String> {
    let w = World::new(s).unwrap();
    let t = std::time::Instant::now();
    let clock = move || t.elapsed().as_secs_f64() * 1e3;
    run(s, &w, set, false, &clock, &|_, _| true).map(|r| r.0)
}

fn map(text: &str) -> Scene {
    Scene::read(text).unwrap()
}

/// Settings of a planner that looks for the best path with arcs.
fn turning(planner: &str, seed: u64, radius: Option<f64>, accel: Option<f64>) -> Settings {
    Settings { planner: planner.into(), seed, samples: 6000, stop_at_goal: false, turn: true, turn_radius: radius, turn_accel: accel, ..Default::default() }
}

/// The sharpest turn on the way that is flown, seen from its points alone: one over the radius of the circle through three of them, or
/// the change of the velocity over the time.
fn sharpest(moving: bool, p: &[rrtisan_engine::math::Event]) -> f64 {
    let bend = |a: V3, b: V3, c: V3| {
        let (x, y, z) = ((b - a).len(), (c - b).len(), (c - a).len());
        2.0 * (b - a).cross(c - b).len() / (x * y * z)
    };
    p.windows(3)
        .filter(|w| (w[1].q - w[0].q).len() > 1e-7 && (w[2].q - w[1].q).len() > 1e-7)
        .map(|w| {
            if moving {
                let (r, s) = (w[1].t - w[0].t, w[2].t - w[1].t);
                ((w[2].q - w[1].q) / s - (w[1].q - w[0].q) / r).len() / (0.5 * (r + s))
            } else {
                bend(w[0].q, w[1].q, w[2].q)
            }
        })
        .fold(0.0, f64::max)
}

#[test]
fn every_planner_that_takes_turns_finds_a_way_that_can_be_flown() {
    let maps = [
        ("trap", map(include_str!("../../../examples/trap.rrtmap")), Some(8.0), None),
        ("rooms-3d", map(include_str!("../../../examples/rooms-3d.rrtmap")), Some(2.0), None),
        ("low-altitude-traffic", map(include_str!("../../../examples/low-altitude-traffic.rrtmap")), None, Some(30.0)),
    ];
    for (name, s, radius, accel) in &maps {
        let w = World::new(s).unwrap();
        for p in PLANNERS.iter().filter(|p| p.uses.contains(&"turn") && refuses(p, &w).is_none()) {
            let mut found = 0;
            for seed in 1..=3 {
                let r = go(s, &turning(p.id, seed, *radius, *accel)).unwrap();
                let Some(cost) = r.cost else { continue };
                found += 1;
                assert!(r.verdict.ok, "{name} {} seed {seed}: {:?}", p.id, r.verdict);
                // The check measures the arcs in a way of its own.
                let own = r.verdict.action.filter(|_| w.moving).unwrap_or(r.verdict.length);
                assert!((own - cost).abs() < 1e-7 * cost, "{name} {} seed {seed}: {own} {cost}", p.id);
                // And so do the points that are drawn.
                let most = accel.unwrap_or(1.0 / radius.unwrap_or(1.0));
                assert!(sharpest(w.moving, &r.curve) < most * 1.01, "{name} {} seed {seed}: {} of {most}", p.id, sharpest(w.moving, &r.curve));
            }
            assert!(found >= 2, "{name} {}: {found} of 3", p.id);
        }
    }
}

/// One wall that ends in a point, right in the middle between the start and the goal.
fn spike(h: f64) -> Scene {
    let mut s = Scene::empty(2, v3(200.0, 200.0, 0.0));
    s.obstacles = vec![Obstacle { outline: vec![[99.0, 0.0], [101.0, 0.0], [100.0, 60.0 + h]], ..Default::default() }];
    (s.start, s.goal) = (Pt(v3(40.0, 60.0, 0.0)), Pt(v3(160.0, 60.0, 0.0)));
    s.vehicle.radius = 0.0;
    s.vehicle.margin = 0.0;
    s
}

#[test]
fn the_way_around_a_point_is_the_one_from_the_textbook() {
    // The circle touches the point from below, and the straight ways touch the circle.
    for (h, r) in [(30.0, 5.0), (30.0, 20.0), (50.0, 30.0), (10.0, 40.0)] {
        let s = spike(h);
        let far = f64::hypot(60.0, r - h);
        let line = (far * far - r * r).sqrt();
        // Seen from the middle of the circle, half of the arc lies between straight up and where the line touches it.
        let half = libm::acos((r - h) / far) - libm::acos(r / far);
        let best = 2.0 * (line + r * half);
        let got = go(&s, &turning("apex-rrt-star", 1, Some(r), None)).unwrap();
        assert!(got.verdict.ok, "{:?}", got.verdict);
        assert!((got.cost.unwrap() - best).abs() < 1e-6 * best, "h {h} r {r}: {} instead of {best}", got.cost.unwrap());
    }
}

#[test]
fn no_planner_finds_a_better_way_than_apex_rrt_star() {
    for (text, radius, accel) in [
        (include_str!("../../../examples/maze.rrtmap"), Some(25.0), None),
        (include_str!("../../../examples/drifting-clutter.rrtmap"), None, Some(800.0)),
        (include_str!("../../../examples/rubble-3d.rrtmap"), Some(3.0), None),
    ] {
        let s = map(text);
        let w = World::new(&s).unwrap();
        let mine = go(&s, &turning("apex-rrt-star", 1, radius, accel)).unwrap().cost.unwrap();
        for p in PLANNERS.iter().filter(|p| p.uses.contains(&"turn") && refuses(p, &w).is_none()) {
            let other = go(&s, &turning(p.id, 2, radius, accel)).unwrap().cost.unwrap_or(f64::INFINITY);
            assert!(mine <= other * (1.0 + 1e-6), "{}: {other} is less than {mine}", p.id);
        }
    }
}

#[test]
fn every_way_of_improving_a_path_keeps_it_flyable() {
    for (text, radius, accel) in
        [(include_str!("../../../examples/maze.rrtmap"), Some(25.0), None), (include_str!("../../../examples/lanes.rrtmap"), None, Some(40.0))]
    {
        let s = map(text);
        for post in ["shortcut", "midpoint", "bisect", "contact"] {
            for seed in 1..=4 {
                let set = Settings { post: post.into(), stop_at_goal: true, samples: 50_000, ..turning("rrt-connect", seed, radius, accel) };
                let r = go(&s, &set).unwrap();
                let Some(cost) = r.cost else { continue };
                assert!(r.verdict.ok, "{post} seed {seed}: {:?}", r.verdict);
                // With what it was made from beside it, never a worse one.
                if r.raw.len() > 1 {
                    let turn = r.turn.unwrap();
                    let before = turn.cost(&World::new(&s).unwrap(), &r.raw);
                    assert!(cost <= before * (1.0 + 1e-9), "{post} seed {seed}: {before} became {cost}");
                }
            }
        }
    }
}

#[test]
fn the_check_knows_what_an_arc_runs_into() {
    // A tight path bends at the point itself, and an arc in place of that corner goes through the wall.
    let s = spike(30.0);
    let p = [ev(s.start.0, 0.0), ev(v3(100.0, 90.0, 0.0), 0.0), ev(s.goal.0, 0.0)];
    assert!(judge(&s, &p, None).ok);
    assert!(judge(&s, &p, Some(Turn::Radius(5.0))).fault.contains("meets obstacle 1"));
    // Farther out there is room, but not for any arc.
    let p = [p[0], ev(v3(100.0, 95.0, 0.0), 0.0), p[2]];
    assert!(judge(&s, &p, Some(Turn::Radius(5.0))).ok);
    assert!(judge(&s, &p, Some(Turn::Radius(500.0))).fault.contains("no room"));
    // Whoever turns on the spot can go back the way that it came, and nobody else.
    let p = [p[0], ev(v3(40.0, 100.0, 0.0), 0.0), ev(v3(40.0, 70.0, 0.0), 0.0), ev(v3(40.0, 150.0, 0.0), 0.0), p[2]];
    assert!(judge(&s, &p, None).ok);
    assert!(judge(&s, &p, Some(Turn::Radius(1.0))).fault.contains("turns back"));
}

#[test]
fn a_corner_that_is_there_twice_is_one_corner() {
    let s = spike(30.0);
    let p = [ev(s.start.0, 0.0), ev(v3(100.0, 90.0, 0.0), 0.0), ev(v3(100.0, 90.0, 0.0), 7.0), ev(s.goal.0, 0.0)];
    let v = judge(&s, &p, Some(Turn::Radius(5.0)));
    // The place is on the side that has the corner at one end, by the numbers of the points that were given.
    assert!(v.fault.contains("meets obstacle 1") && (v.at < 1.0 || v.at >= 2.0), "{v:?}");
    assert!(judge(&s, &p, None).ok);
    // As a run it is measured like the one without the second point.
    let w = World::new(&s).unwrap();
    let set = || Settings { planner: "x".into(), turn: true, turn_radius: Some(5.0), ..Default::default() };
    let run = |p: &[_], set| adopt(&s, &w, p.to_vec(), set, Effort::default(), &|| 0.0, &|_, _| true).unwrap();
    let (twice, once) = (run(&p, set()), run(&[p[0], p[1], p[3]], set()));
    assert_eq!((twice.cost, twice.path.len(), &twice.hash), (once.cost, 3, &once.hash));
    // Another arc makes another path, and one that cannot be flown is as long as its corners.
    assert_ne!(once.hash, run(&once.path, Settings { turn_radius: Some(6.0), ..set() }).hash);
    let wide = run(&once.path, Settings { turn_radius: Some(500.0), ..set() });
    assert!(wide.curve.is_empty() && (wide.cost.unwrap() - wide.verdict.length).abs() < 1e-9, "{wide:?}");
}

#[test]
fn a_large_arc_through_a_wall_is_judged_at_once() {
    // As long as the curve was cut into lines until each was as close to it as the rounding, this took a minute and three gigabytes.
    for size in [1e3, 1e7] {
        let mut s = Scene::empty(2, v3(size, size, 0.0));
        (s.vehicle.radius, s.vehicle.margin) = (0.0, 0.0);
        let round = |i: usize| (0.5 + 0.3 * (i as f64 * 0.157).cos(), 0.5 + 0.3 * (i as f64 * 0.157).sin());
        s.obstacles.push(Obstacle { outline: (0..40).map(round).map(|p| [p.0 * size, p.1 * size]).collect(), ..Default::default() });
        (s.start, s.goal) = (Pt(v3(0.05 * size, 0.3 * size, 0.0)), Pt(v3(0.7 * size, 0.95 * size, 0.0)));
        let p = [ev(s.start.0, 0.0), ev(v3(0.7 * size, 0.3 * size, 0.0), 0.0), ev(s.goal.0, 0.0)];
        let t = std::time::Instant::now();
        let v = judge(&s, &p, Some(Turn::Radius(0.6 * size)));
        assert!(v.fault.contains("meets obstacle 1") && t.elapsed().as_secs_f64() < 2.0, "{v:?} {:?}", t.elapsed());
        // The arc passes 0.1649 of the map beside the middle, and the deepest that a line can be is told.
        assert!(v.clearance.unwrap() < -0.1 * size, "{v:?}");
    }
}

/// Pillars from both sides of a long corridor, so that a path has two corners at each of them.
fn pillars(n: usize) -> Scene {
    let mut s = Scene::empty(2, v3(2000.0, 200.0, 0.0));
    (s.vehicle.radius, s.vehicle.margin) = (0.0, 0.0);
    for k in 0..n {
        let (x, (lo, hi)) = (50.0 + 1900.0 * k as f64 / n as f64, if k % 2 == 0 { (0.0, 120.0) } else { (80.0, 200.0) });
        s.obstacles.push(Obstacle { outline: vec![[x, lo], [x + 3.0, lo], [x + 3.0, hi], [x, hi]], ..Default::default() });
    }
    (s.start, s.goal) = (Pt(v3(5.0, 100.0, 0.0)), Pt(v3(1995.0, 100.0, 0.0)));
    s
}

#[test]
fn a_path_with_many_corners_is_pulled_tight_in_pieces() {
    let s = pillars(40);
    // What the same way costs with corners that are points: no arc can take less.
    let sharp = go(&s, &Settings { turn: false, samples: 5000, ..turning("apex-rrt-star", 1, None, None) }).unwrap().cost.unwrap();
    for radius in [0.5, 3.0] {
        let r = go(&s, &Settings { samples: 5000, ..turning("apex-rrt-star", 1, Some(radius), None) }).unwrap();
        assert!(r.verdict.ok && r.cost.unwrap() < 1.003 * sharp, "{radius}: {:?} of {sharp}", r.cost);
    }
    // One that comes from elsewhere has as many corners as its planner likes.
    let wave = |x: f64| 100.0 + 60.0 * ((x - 51.5) / 47.5 * std::f64::consts::PI).cos();
    let mut p: Vec<_> = (0..800).map(|i| 5.0 + 1990.0 * i as f64 / 799.0).map(|x| ev(v3(x, wave(x), 0.0), 0.0)).collect();
    (p[0].q, p[799].q) = (s.start.0, s.goal.0);
    let set = Settings { planner: "x".into(), post: "contact".into(), turn: true, turn_radius: Some(0.5), ..Default::default() };
    let r = adopt(&s, &World::new(&s).unwrap(), p, set, Effort::default(), &|| 0.0, &|_, _| true).unwrap();
    assert!(r.verdict.ok && r.cost.unwrap() < 1.003 * sharp, "{:?} of {sharp}, {}", r.cost, r.verdict.fault);
}

#[test]
fn a_vehicle_without_measure_is_refused_and_does_not_break_anything() {
    let mut s = map(include_str!("../../../examples/lanes.rrtmap"));
    s.vehicle.accel = 1e-200;
    let why = go(&s, &turning("apex-rrt-star", 1, None, None)).unwrap_err();
    assert!(why.contains("turn_accel"), "{why}");
    // Without arcs nobody asks for them.
    assert!(go(&s, &Settings { turn: false, ..turning("apex-rrt-star", 1, None, None) }).is_ok());
}

#[test]
fn improving_leaves_the_arcs_beside_a_corner_their_room() {
    // The arcs of these paths take more than half of some sides, so a corner that is cut has to ask its neighbors.
    for (text, seed) in [(include_str!("../../../examples/rubble-3d.rrtmap"), 4), (include_str!("../../../examples/spiral-3d.rrtmap"), 2)] {
        let s = map(text);
        for post in ["shortcut", "midpoint", "bisect"] {
            let set = Settings { samples: 2000, post: post.into(), ..turning("apex-rrt-star", seed, None, None) };
            let r = go(&s, &set).unwrap();
            assert!(r.verdict.ok, "{post}: {:?}", r.verdict);
        }
    }
}

#[test]
fn a_record_calls_nothing_a_path_that_cannot_be_flown() {
    let s = map(include_str!("../../../examples/maze.rrtmap"));
    let w = World::new(&s).unwrap();
    let set = Settings { samples: 2000, ..turning("apex-rrt-star", 1, Some(900.0), None) };
    let (r, t) = run(&s, &w, &set, true, &|| 0.0, &|_, _| true).unwrap();
    let best = |p: &&rrtisan_engine::record::trace::PathAt| p.kind == rrtisan_engine::record::trace::BEST;
    assert_eq!((r.cost, t.unwrap().paths.iter().filter(best).count()), (None, 0));
    // And where there is one, the record has the costs that the run tells.
    let s = map(include_str!("../../../examples/city.rrtmap"));
    let (w, set) = (World::new(&s).unwrap(), Settings { samples: 3000, ..turning("apex-rrt-star", 1, None, None) });
    let (r, t) = run(&s, &w, &set, true, &|| 0.0, &|_, _| true).unwrap();
    let t = t.unwrap();
    let first = t.paths.iter().find(best).unwrap().cost;
    assert!((first - r.gains[0].cost).abs() < 1e-6 * first, "{first} {:?}", r.gains[0]);
}

#[test]
fn a_flight_has_the_arcs_of_its_path() {
    // Soft arcs lie far inside of the corners, and a vehicle that made sharp ones would not be on them.
    let s = map(include_str!("../../../examples/city.rrtmap"));
    let set = Settings { samples: 6000, ..turning("apex-rrt-star", 1, None, Some(12.0)) };
    let r = go(&s, &set).unwrap();
    let f = fly(&s, &r.path, r.turn, Wind::default()).unwrap().unwrap();
    assert!(f.arrived && f.off < 1.0, "{}", f.off);
}

#[test]
fn a_flight_along_arcs_stays_closer_to_the_path() {
    let s = map(include_str!("../../../examples/city.rrtmap"));
    let off = |turn: bool| {
        let set = Settings { turn, ..turning("apex-rrt-star", 1, None, None) };
        let r = go(&s, &set).unwrap();
        let f = fly(&s, &r.path, r.turn, Wind::default()).unwrap().unwrap();
        assert!(f.arrived && !f.hit);
        (f.off, f.clearance.unwrap())
    };
    let (sharp, round) = (off(false), off(true));
    assert!(round.0 < 0.5 * sharp.0 && round.1 > sharp.1, "{sharp:?} {round:?}");
}

#[test]
fn what_cannot_take_a_turn_says_so() {
    let s = spike(30.0);
    for p in ["a-star", "theta-star", "visibility-graph"] {
        let why = go(&s, &turning(p, 1, None, None)).unwrap_err();
        assert!(why.contains("room to turn"), "{why}");
    }
    for (set, want) in [
        (turning("rrt", 1, Some(0.0), None), "turn_radius"),
        (turning("rrt", 1, Some(f64::NAN), None), "turn_radius"),
        (turning("rrt", 1, Some(1e-155), None), "1e-12"),
    ] {
        let why = go(&s, &set).unwrap_err();
        assert!(why.contains(want), "{why}");
    }
    let moving = map(include_str!("../../../examples/lanes.rrtmap"));
    let set = turning("apex-rrt-star", 1, None, None);
    let why = drill(&moving, &set, &Drill::default(), &|| 0.0, &|_, _| true).err().unwrap();
    assert!(why.contains("turn"), "{why}");
}

#[test]
fn the_same_settings_give_the_same_path_with_arcs() {
    for text in [include_str!("../../../examples/cobbles.rrtmap"), include_str!("../../../examples/lanes.rrtmap")] {
        let s = map(text);
        for p in ["rrt-star", "rrt-connect", "bit-star", "apex-rrt-star"] {
            let set = turning(p, 5, None, None);
            let (a, b) = (go(&s, &set).unwrap(), go(&s, &Settings { threads: 1, ..set }).unwrap());
            assert_eq!(a.path, b.path, "{p}");
        }
    }
}
