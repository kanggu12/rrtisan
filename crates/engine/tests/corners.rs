//! Maps and settings at the edge of what is allowed: obstacles that touch, gaps without width, late arrivals, and
//! numbers that no planner could work with.

use rrtisan_engine::api::call;
use rrtisan_engine::check::judge;
use rrtisan_engine::map::random::random;
use rrtisan_engine::map::scene::{Key, Motion, Obstacle, Pt, Scene};
use rrtisan_engine::map::world::World;
use rrtisan_engine::math::{ev, v3};
use rrtisan_engine::planner::cycle::{Drill, drill};
use rrtisan_engine::planner::{PLANNERS, Run, Settings, refuses, run};
use std::time::Instant;

fn try_it(s: &Scene, set: &Settings) -> Result<Run, String> {
    let w = World::new(s)?;
    let t = Instant::now();
    Ok(run(s, &w, set, false, &move || t.elapsed().as_secs_f64() * 1e3, &|_, _| true)?.0)
}

/// A flat map of 100 by 100 for a point.
fn flat(from: [f64; 2], to: [f64; 2], boxes: &[[f64; 4]]) -> Scene {
    let mut s = Scene::empty(2, v3(100.0, 100.0, 0.0));
    (s.vehicle.radius, s.vehicle.margin, s.vehicle.speed, s.vehicle.accel) = (0.0, 0.0, 20.0, 20.0);
    (s.start, s.goal) = (Pt(v3(from[0], from[1], 0.0)), Pt(v3(to[0], to[1], 0.0)));
    s.obstacles = boxes.iter().map(|b| Obstacle { outline: vec![[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]], ..Default::default() }).collect();
    s
}

fn contact(prove: bool) -> Settings {
    Settings { planner: "apex-rrt-star".into(), prove, stop_at_goal: false, samples: 4000, ..Default::default() }
}

/// What the planner, its proof and the visibility graph say must be one number.
fn all_say(s: &Scene, cost: f64) {
    let near = |c: Option<f64>| c.is_some_and(|c| (c - cost).abs() < 2e-3);
    let p = try_it(s, &contact(true)).unwrap();
    assert!(near(p.cost) && p.verdict.ok && p.note.contains("exact"), "{:?} for {cost}: {} {:?}", p.cost, p.note, p.verdict);
    // Random samples can miss a gap that is narrow; what they find never costs less.
    let c = try_it(s, &contact(false)).unwrap();
    assert!(c.cost.unwrap() > cost - 2e-3 && c.verdict.ok, "{:?} for {cost}: {:?}", c.cost, c.verdict);
    if s.dim == 2 {
        let g = try_it(s, &Settings { planner: "visibility-graph".into(), ..Default::default() }).unwrap();
        assert!(near(g.cost) && g.verdict.ok, "{:?} for {cost}: {:?}", g.cost, g.verdict);
    }
}

/// Where obstacles overlap, the best path can come back to a face that it has left.
#[test]
fn a_path_may_return_to_a_wall_that_another_obstacle_stands_on() {
    let hall = [[20., 40., 80., 50.], [45., 48., 55., 60.], [45., 18., 55., 42.], [40., 60.05, 60., 100.]];
    all_say(&flat([10., 42.], [90., 42.], &hall), 89.4637);
    // The same in space: over a podium, around a tower on it.
    let mut s = Scene::empty(3, v3(100.0, 100.0, 40.0));
    (s.vehicle.radius, s.vehicle.margin) = (0.0, 0.0);
    (s.start, s.goal) = (Pt(v3(3., 20., 2.)), Pt(v3(97., 20., 2.)));
    let block = |b: [f64; 4], h: f64| Obstacle { z: Some([0., h]), ..flat([0.; 2], [0.; 2], &[b]).obstacles[0].clone() };
    s.obstacles = vec![block([20., 0., 80., 100.], 12.), block([45., 10., 55., 100.], 40.)];
    all_say(&s, 101.6554);
    // And around the notch of one building that is not convex.
    (s.start, s.goal) = (Pt(v3(40., 60., 5.)), Pt(v3(90., 10., 5.)));
    s.obstacles =
        vec![Obstacle { outline: vec![[30., 20.], [70., 20.], [70., 80.], [50., 80.], [50., 50.], [30., 50.]], z: Some([0., 30.]), ..Default::default() }];
    let p = try_it(&s, &contact(true)).unwrap();
    let c = try_it(&s, &contact(false)).unwrap();
    assert!(p.note.contains("exact") && (p.cost.unwrap() - c.cost.unwrap()).abs() < 2e-3, "{} {:?} {:?}", p.note, p.cost, c.cost);
}

/// Two boxes that share a side leave no way between them, not even for a point.
#[test]
fn nothing_passes_between_obstacles_that_touch() {
    let s = flat([10., 50.], [90., 50.], &[[40., 20., 60., 50.], [40., 50., 60., 80.]]);
    all_say(&s, 104.853);
    let through = judge(&s, &[ev(v3(10., 50., 0.), 0.0), ev(v3(90., 50., 0.), 0.0)], None);
    assert!(!through.ok, "the referee let a path through a gap without width");
    // Nor between an obstacle and the border.
    let s = flat([10., 50.], [90., 50.], &[[40., 0., 60., 100.]]);
    let p = try_it(&s, &Settings { time_ms: Some(100.0), ..contact(true) }).unwrap();
    assert!(p.cost.is_none() && p.counts.plan_ms < 5000.0, "{:?} after {} ms", p.cost, p.counts.plan_ms);
}

#[test]
fn many_boxes_side_by_side() {
    let boxes = [
        [60., 60., 90., 90.],
        [60., 30., 70., 50.],
        [30., 60., 60., 70.],
        [70., 40., 100., 70.],
        [50., 50., 70., 60.],
        [40., 40., 70., 60.],
        [50., 70., 70., 100.],
        [10., 50., 30., 70.],
        [50., 30., 60., 40.],
        [20., 50., 40., 70.],
        [40., 20., 50., 30.],
    ];
    let s = flat([5., 40.], [95., 27.], &boxes);
    let g = try_it(&s, &Settings { planner: "visibility-graph".into(), ..Default::default() }).unwrap();
    all_say(&s, g.cost.unwrap());
}

/// Nobody has arrived who is run over at the goal afterwards.
#[test]
fn an_arrival_before_something_crosses_the_goal_does_not_count() {
    let mut s = flat([10., 50.], [60., 50.], &[[90., 20., 95., 80.]]);
    s.vehicle.radius = 1.0;
    s.duration = Some(20.0);
    s.obstacles[0].motion = Some(Motion::Velocity(Pt(v3(-4., 0., 0.))));
    let early = judge(&s, &[ev(v3(10., 50., 0.), 0.0), ev(v3(60., 50., 0.), 4.0)], None);
    assert!(!early.ok, "{early:?}");
    for planner in ["st-rrt-star", "si-rrt", "sipp", "rrtx", "apex-rrt-star"] {
        for seed in 1..=5 {
            let r = try_it(&s, &Settings { planner: planner.into(), seed, samples: 5000, stop_at_goal: false, ..Default::default() }).unwrap();
            assert!(r.verdict.ok && r.cost.is_some(), "{planner} seed {seed}: {:?} {:?}", r.cost, r.verdict);
        }
    }
}

/// With a limit of time every cycle ends by the clock. That is the end of the search, and not of the flight.
#[test]
fn a_flight_with_a_limit_of_time_arrives() {
    let s = Scene::read(include_str!("../../../examples/low-altitude-traffic.rrtmap")).unwrap();
    for planner in ["rrt-star", "bit-star", "si-rrt", "rrtx", "apex-rrt-star"] {
        let set = Settings { planner: planner.into(), samples: 20_000_000, stop_at_goal: false, time_ms: Some(10.0), threads: 1, ..Default::default() };
        let clock = Instant::now();
        let f = drill(&s, &set, &Drill { every: 5.0, ..Default::default() }, &move || clock.elapsed().as_secs_f64() * 1e3, &|_, _| true);
        let f = f.unwrap_or_else(|e| panic!("{planner}: {e}"));
        assert!(f.path.last().unwrap().q == v3(s.goal.0.x, s.goal.0.y, s.goal.0.z), "{planner}");
    }
}

#[test]
fn a_start_that_is_the_goal_costs_nothing() {
    let s = flat([20., 20.], [20., 20.], &[[40., 20., 60., 50.]]);
    for planner in ["apex-rrt-star", "rrt", "rrt-connect", "a-star", "visibility-graph"] {
        let r = try_it(&s, &Settings { planner: planner.into(), ..Default::default() }).unwrap();
        assert!(r.cost == Some(0.0) && r.verdict.ok, "{planner}: {:?} {:?}", r.cost, r.verdict);
    }
}

#[test]
fn what_is_no_map_is_refused_with_a_reason() {
    let says = |s: &Scene, word: &str| {
        let e = World::new(s).err().unwrap_or_else(|| panic!("no refusal that says {word}"));
        assert!(e.contains(word), "{e}");
    };
    let s = flat([5., 50.], [95., 50.], &[[20., 20., 40., 40.]]);
    let mut hole = s.clone();
    hole.obstacles[0].holes = vec![vec![[60., 30.], [80., 30.], [80., 70.], [60., 70.]]];
    says(&hole, "outside");
    let mut wide = s.clone();
    wide.vehicle.radius = 1e300;
    says(&wide, "greater than the map");
    wide.vehicle.radius = f64::NAN;
    says(&wide, "radius");
    let mut far = s.clone();
    far.obstacles[0].outline[0] = [1e300, 0.];
    says(&far, "usable number");
    // One outline with more corners than can be taken apart in reasonable time.
    let mut fine = s.clone();
    let turn = |i: usize| i as f64 / 6000.0 * std::f64::consts::TAU;
    fine.obstacles[0].outline = (0..6000).map(|i| [50. + 9. * turn(i).cos(), 50. + 9. * turn(i).sin()]).collect();
    says(&fine, "corners");
    // A start at a wall: no planner could leave it.
    let mut wall = s;
    wall.start = Pt(v3(20., 30., 0.));
    let e = try_it(&wall, &contact(false)).err().unwrap();
    assert!(e.contains("start"), "{e}");
}

#[test]
fn an_outline_with_many_corners_is_taken_apart_quickly() {
    let mut s = flat([2., 2.], [98., 98.], &[]);
    let n = 2000;
    let at = |i: usize| (i as f64 / n as f64 * std::f64::consts::TAU, if i.is_multiple_of(2) { 40.0 } else { 25.0 });
    s.obstacles = vec![Obstacle { outline: (0..n).map(at).map(|(a, r)| [50. + r * a.cos(), 50. + r * a.sin()]).collect(), ..Default::default() }];
    let t = Instant::now();
    World::new(&s).unwrap();
    assert!(t.elapsed().as_secs_f64() < 10.0, "{:?}", t.elapsed());
}

#[test]
fn settings_that_no_planner_could_work_with_are_refused() {
    let s = flat([5., 50.], [95., 50.], &[[20., 20., 40., 80.]]);
    let base = Settings::default();
    for (set, word) in [
        (Settings { batch: 1_000_000_000_000, ..contact(false) }, "batch"),
        (Settings { batch: 0, ..contact(false) }, "batch"),
        (Settings { per_batch: 0, planner: "bit-star".into(), ..base.clone() }, "per_batch"),
        (Settings { samples: 0, ..base.clone() }, "samples"),
        (Settings { step: Some(1e-9), ..base.clone() }, "step"),
        (Settings { goal_bias: 7.0, ..base.clone() }, "goal_bias"),
        (Settings { post: "nope".into(), ..base.clone() }, "post"),
        (Settings { pace: Some(-1.0), ..base.clone() }, "pace"),
    ] {
        let e = try_it(&s, &set).err().unwrap_or_else(|| panic!("{word} was taken"));
        assert!(e.contains(word), "{e}");
    }
    // The same for flights that plan again and again.
    let mut moving = s;
    moving.duration = Some(10.0);
    moving.obstacles[0].motion = Some(Motion::Velocity(Pt(v3(1., 0., 0.))));
    let bad = Settings { per_batch: 0, planner: "bit-star".into(), ..base };
    let d = Drill { how: "again".into(), every: 1.0, change: None, share: 0.3, seed: 1 };
    assert!(drill(&moving, &bad, &d, &|| 0.0, &|_, _| true).err().unwrap().contains("per_batch"));
}

/// The limit of time holds inside a single long branch as well.
#[test]
fn a_small_step_does_not_outrun_the_limit_of_time() {
    let s = Scene::read(include_str!("../../../examples/clutter.rrtmap")).unwrap();
    for planner in ["rrt-connect", "rrt-star-connect", "quick-rrt-star-connect", "rrtx"] {
        let set = Settings { planner: planner.into(), step: Some(0.002), samples: 100_000, time_ms: Some(100.0), ..Default::default() };
        let t = Instant::now();
        try_it(&s, &set).unwrap();
        assert!(t.elapsed().as_secs_f64() < 3.0, "{planner} {:?}", t.elapsed());
    }
}

#[test]
fn random_maps_come_to_an_end_for_every_count() {
    for kind in ["clutter", "maze", "traffic", "city", "forest"] {
        for count in [1, 40, 5000] {
            let t = Instant::now();
            let s = random(kind, 1, count, 0.3).unwrap_or_else(|e| panic!("{kind} {count}: {e}"));
            World::new(&s).unwrap();
            assert!(t.elapsed().as_secs_f64() < 30.0, "{kind} {count} {:?}", t.elapsed());
        }
    }
}

/// Whoever arrives early waits at the goal while the cycles go on.
#[test]
fn a_flight_that_plans_once_and_arrives_early_goes_on() {
    let s = Scene::read(include_str!("../../../examples/lanes.rrtmap")).unwrap();
    for seed in 1..=6 {
        let set = Settings { planner: "st-rrt-star".into(), seed, ..Default::default() };
        drill(&s, &set, &Drill { how: "once".into(), every: 1.0, change: None, share: 0.3, seed }, &|| 0.0, &|_, _| true).unwrap();
    }
}

/// The referee looks at the map before it looks at the path.
#[test]
fn judging_a_path_checks_the_map() {
    let map = serde_json::to_value(flat([5., 50.], [95., 50.], &[])).unwrap();
    for (key, x) in [("dim", serde_json::json!(9_223_372_036_854_775_808u64)), ("dim", serde_json::json!(9)), ("version", serde_json::json!(9))] {
        let mut m = map.clone();
        m[key] = x;
        let ask = serde_json::json!({ "op": "judge", "map": m, "path": [[5, 50, 0, 0], [95, 50, 0, 0]] });
        assert!(call(&ask.to_string(), &[], &|| 0.0, &|_, _| true).is_err(), "{key} was taken");
    }
}

/// Two that come together leave a way until that moment, and the best path can use the last of it.
#[test]
fn a_gap_is_open_until_the_moment_in_which_it_closes() {
    let mut s = flat([5., 50.], [95., 50.], &[[45., 0., 55., 50.], [45., 60., 55., 100.]]);
    s.duration = Some(10.0);
    s.obstacles[1].motion = Some(Motion::Velocity(Pt(v3(0., -2., 0.))));
    let r = try_it(&s, &contact(false)).unwrap();
    // Around the far corner of the lower one at the fifth second.
    let last = ev(v3(55., 50., 0.), 5.0);
    let best = 0.5 * (50.0f64.powi(2) + 40.0f64.powi(2)) / 5.0;
    assert!(r.verdict.ok && (r.cost.unwrap() - best).abs() < 1e-6, "{:?} {:?}", r.cost, r.verdict);
    let way = |t: f64| [ev(s.start.0, 0.0), ev(last.q, t), ev(s.goal.0, 10.0)];
    assert!(judge(&s, &way(5.0), None).ok && !judge(&s, &way(5.01), None).ok);
    // A pair that touches all the time leaves none, whether it moves or not.
    for v in [0.0, -2.0] {
        let mut s = flat([5., 50.], [95., 50.], &[[45., 0., 55., 60.], [45., 60., 55., 120.]]);
        s.duration = Some(10.0);
        s.obstacles.iter_mut().for_each(|o| o.motion = Some(Motion::Velocity(Pt(v3(0., v, 0.)))));
        let y = |t: f64| v3(9.0 * t + 5.0, 60.0 + v * t, 0.0);
        s.goal = Pt(y(10.0));
        s.start = Pt(y(0.0));
        assert!(judge(&s, &[ev(y(0.0), 0.0), ev(y(10.0), 10.0)], None).fault.contains("gap without width"), "{v}");
    }
}

/// A body without a lower and an upper end has none either while it rises.
#[test]
fn nothing_passes_below_a_wall_without_end_that_rises() {
    let mut s = Scene::empty(3, v3(100.0, 60.0, 30.0));
    (s.vehicle.speed, s.duration) = (40.0, Some(8.0));
    (s.start, s.goal) = (Pt(v3(4., 30., 8.)), Pt(v3(96., 30., 8.)));
    let wall = Obstacle { outline: vec![[45., 10.], [55., 10.], [55., 50.], [45., 50.]], ..Default::default() };
    let up = |z: f64| Some(Motion::Velocity(Pt(v3(0., 0., z))));
    for m in [up(1.0), up(-6.0), Some(Motion::Path(vec![key(0.0, 0.0), key(4.0, 50.0), key(8.0, -50.0)]))] {
        s.obstacles = vec![Obstacle { motion: m, ..wall.clone() }];
        let r = try_it(&s, &contact(false)).unwrap();
        assert!(r.verdict.ok && r.verdict.length > 98.0, "{} {:?}", r.verdict.length, r.verdict);
        // Also after its course has changed.
        let f = drill(&s, &contact(false), &Drill { change: Some(9.0), every: 2.0, ..Default::default() }, &|| 0.0, &|_, _| true).unwrap();
        assert!(f.verdict.ok, "{:?}", f.verdict);
    }
}

fn key(t: f64, z: f64) -> Key {
    Key { t, by: Pt(v3(0., 0., z)) }
}

/// A path that is none gets an answer, not a crash, and one on a flat map stays in its plane.
#[test]
fn a_path_from_elsewhere_can_be_anything() {
    let mut s = flat([5., 5.], [95., 95.], &[[40., 40., 60., 60.]]);
    s.duration = Some(10.0);
    s.obstacles[0].motion = Some(Motion::Velocity(Pt(v3(1., 0., 0.))));
    let ask = |op: &str, path: serde_json::Value, more: serde_json::Value| {
        let mut q = serde_json::json!({ "op": op, "map": s, "path": path });
        q.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        call(&q.to_string(), &[], &|| 0.0, &|_, _| true).map(|r| r.json)
    };
    let none = serde_json::json!({});
    for op in ["tighten", "fly"] {
        for path in [serde_json::json!([]), serde_json::json!([[5, 5, 0, 0]]), serde_json::json!([[5, 5], [95, 95]])] {
            assert!(ask(op, path.clone(), none.clone()).is_err(), "{op} {path}");
        }
    }
    let way = serde_json::json!([[5, 5, 7, 0], [95, 5, 3, 5], [95, 95, 1, 10]]);
    assert!((ask("judge", way.clone(), none.clone()).unwrap()["verdict"]["length"].as_f64().unwrap() - 180.0).abs() < 1e-9);
    for speed in [-1.0, 1e9] {
        assert!(ask("fly", way.clone(), serde_json::json!({ "wind": { "speed": speed } })).is_err());
    }
    // Samples beside an edge stay in the plane as well.
    let s = random("clutter", 4, 60, 0.5).unwrap();
    assert!(try_it(&s, &contact(false)).unwrap().path.iter().all(|e| e.q.z == 0.0));
}

/// Pulling a path tight once can leave a corner that a longer straight line goes past; repeating it does not.
#[test]
fn a_repeated_pull_leaves_nothing_to_pull() {
    let mut gained = 0;
    for seed in 1..=60 {
        let s = random("city", seed, 40, 0.25).unwrap();
        let set = |mode: &str| Settings {
            planner: "rrt".into(),
            seed,
            samples: 3000,
            stop_at_goal: false,
            post: "contact".into(),
            post_mode: mode.into(),
            ..Default::default()
        };
        let (once, again) = (try_it(&s, &set("once")).unwrap(), try_it(&s, &set("repeat")).unwrap());
        let (Some(a), Some(b)) = (once.cost, again.cost) else { continue };
        assert!(b <= a + 1e-9 && again.verdict.ok, "seed {seed}: {a} {b} {:?}", again.verdict);
        gained += (b < a * (1.0 - 1e-6)) as usize;
    }
    assert!(gained > 0, "none of these paths had anything left, so the test shows nothing");
}

/// A cell that is far too small is refused in words, whatever its size.
#[test]
fn a_tiny_cell_is_refused() {
    let s = flat([10., 50.], [90., 50.], &[[40., 20., 60., 80.]]);
    for cell in [1e-4, 1e-9, 1e-300] {
        for id in ["a-star", "theta-star"] {
            let r = try_it(&s, &Settings { planner: id.into(), cell: Some(cell), ..Default::default() }).unwrap();
            assert!(r.cost.is_none() && r.note.contains("choose a larger cell"), "{id} {cell}: {}", r.note);
        }
    }
}

/// The radius of BIT* follows its setting.
#[test]
fn bit_star_looks_as_far_as_it_is_told() {
    let s = flat([10., 50.], [90., 50.], &[[40., 20., 60., 80.]]);
    let of = |gamma: Option<f64>| try_it(&s, &Settings { planner: "bit-star".into(), gamma, stop_at_goal: false, ..Default::default() }).unwrap();
    let usual = of(None);
    let wide = of(Some(2.0 * usual.values.gamma));
    assert!(wide.counts.checks > usual.counts.checks && wide.cost.unwrap() < usual.cost.unwrap() * 1.01, "{:?} {:?}", usual.counts, wide.counts);
    assert_eq!(of(Some(usual.values.gamma)).hash, usual.hash);
}

/// What was flown is never better than the best way in hindsight, as long as it keeps the margin.
#[test]
fn hindsight_is_not_beaten() {
    let s = Scene::read(include_str!("../../../examples/city.rrtmap")).unwrap();
    let set = Settings { samples: 500, ..contact(false) };
    let t = Instant::now();
    let d = Drill { how: "cycle".into(), every: 100.0, change: None, share: 0.0, seed: 1 };
    let f = drill(&s, &set, &d, &move || t.elapsed().as_secs_f64() * 1e3, &|_, _| true).unwrap();
    assert!(f.verdict.clearance.unwrap() > s.vehicle.margin - 1e-6, "the first cycle gave away some of the margin: {:?}", f.verdict);
    assert!(f.cost >= f.hindsight.unwrap(), "{} {:?}", f.cost, f.hindsight);
}

/// A long and narrow way has a reference as well: the usual number of samples finds none in the spiral.
#[test]
fn a_flight_through_the_spiral_has_a_reference() {
    let s = Scene::read(include_str!("../../../examples/spiral-moving.rrtmap")).unwrap();
    let set = Settings { samples: 40_000, stop_at_goal: true, ..contact(false) };
    // The obstacles keep their course, and the first path is flown to its end.
    let d = Drill { how: "once".into(), every: 100.0, change: None, share: 0.0, seed: 1 };
    let f = drill(&s, &set, &d, &|| 0.0, &|_, _| true).unwrap();
    assert!(f.verdict.ok, "{:?}", f.verdict);
    assert!(f.cost >= f.hindsight.expect("no reference"), "{} {:?}", f.cost, f.hindsight);
}

#[test]
fn a_thin_post_far_from_the_origin_is_an_obstacle() {
    // Five centimeters in the coordinates of a web map, where the products of two of them have fourteen digits.
    let (x, y) = (1_489_000.3, 6_894_000.7);
    let mut s = flat([x + 5.0, y + 30.0], [x + 95.0, y + 30.0], &[[x + 50.74, y + 29.97, x + 50.79, y + 30.02]]);
    s.area = [Pt(v3(x, y, 0.0)), Pt(v3(x + 100.0, y + 60.0, 0.0))];
    (s.vehicle.radius, s.vehicle.margin) = (0.3, 0.1);
    // Around it, and not through it.
    let r = try_it(&s, &Settings { planner: "visibility-graph".into(), ..Default::default() }).unwrap();
    assert!(r.verdict.ok && r.cost.unwrap() > 90.0001, "{:?} {:?}", r.verdict, r.cost);
}

#[test]
fn a_faster_vehicle_finds_its_way_as_well() {
    let mut s = Scene::read(include_str!("../../../examples/city.rrtmap")).unwrap();
    // A hundred times as fast as the map was made for: time must not count for everything then.
    s.vehicle.speed = 3200.0;
    for planner in ["rrt-star", "bit-star", "apex-rrt-star"] {
        for seed in 1..=3 {
            let r = try_it(&s, &Settings { planner: planner.into(), seed, samples: 5000, stop_at_goal: false, ..Default::default() }).unwrap();
            // The straight way costs about 2480, and a path among the buildings not twice as much.
            assert!(r.verdict.ok && r.cost.unwrap() < 5000.0, "{planner} seed {seed}: {:?} {:?}", r.cost, r.verdict);
        }
    }
}

#[test]
fn pulling_a_path_tight_keeps_the_limit_of_the_speed() {
    let mut s = Scene::read(include_str!("../../../examples/lanes.rrtmap")).unwrap();
    // Hardly more than the straight way needs, so that a shorter way around the last vehicle would be too fast.
    s.vehicle.speed = 27.0;
    for seed in [1, 12] {
        let set = Settings { planner: "rrt-connect".into(), post: "contact".into(), seed, samples: 3000, ..Default::default() };
        let r = try_it(&s, &set).unwrap();
        assert!(r.verdict.ok, "seed {seed}: {:?}", r.verdict);
    }
}

#[test]
fn the_limit_of_time_holds_for_all_restarts_together() {
    // The goal is walled in, so every restart uses all that it is given.
    let s = flat([10., 10.], [80., 80.], &[[60., 60., 100., 65.], [60., 95., 100., 100.], [60., 60., 65., 100.], [95., 60., 100., 100.]]);
    let set = Settings { samples: 20_000_000, time_ms: Some(200.0), threads: 1, ..contact(false) };
    let t = Instant::now();
    try_it(&s, &set).unwrap();
    assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());
}

#[test]
fn waiting_for_a_goal_that_is_the_start_is_a_path() {
    let mut s = flat([20., 20.], [20., 20.], &[[40., 20., 60., 50.]]);
    s.duration = Some(5.0);
    s.obstacles[0].motion = Some(Motion::Velocity(Pt(v3(1.0, 0.0, 0.0))));
    for p in PLANNERS {
        if refuses(p, &World::new(&s).unwrap()).is_some() {
            continue;
        }
        let r = try_it(&s, &Settings { planner: p.id.into(), samples: 20_000, ..Default::default() }).unwrap();
        assert!(r.verdict.ok, "{}: {:?}", p.id, r.verdict);
    }
}

#[test]
fn stop_ends_the_pulling_of_a_long_path_as_well() {
    let s = Scene::read(include_str!("../../../examples/clutter.rrtmap")).unwrap();
    let w = World::new(&s).unwrap();
    // A small step makes a path of many corners, and the first question after the search is answered with no.
    let set = Settings { planner: "rrt".into(), post: "contact".into(), step: Some(1.0), samples: 200_000, ..Default::default() };
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let go = |_: usize, best: f64| best.is_infinite() || asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0;
    let r = run(&s, &w, &set, false, &|| 0.0, &go).unwrap().0;
    let whole = run(&s, &w, &set, false, &|| 0.0, &|_, _| true).unwrap().0;
    assert!(r.verdict.ok && r.raw.len() > 500, "{:?}, {} corners", r.verdict, r.raw.len());
    // The same search, and hardly any work after it.
    assert!(r.raw == whole.raw && r.cost > whole.cost && r.counts.checks + 1000 < whole.counts.checks, "{:?} {:?}", r.counts, whole.counts);
}

#[test]
fn no_path_leads_into_the_ground() {
    let mut s = Scene::empty(3, v3(100.0, 40.0, 30.0));
    (s.vehicle.radius, s.vehicle.margin) = (1.0, 0.5);
    (s.start, s.goal) = (Pt(v3(10., 20., 3.)), Pt(v3(90., 20., 3.)));
    let beam = |low: f64| Obstacle { outline: vec![[45., 0.], [55., 0.], [55., 40.], [45., 40.]], z: Some([low, 30.]), ..Default::default() };
    // The middle of the ball would fit below this one, and half of the ball would be in the ground.
    s.obstacles = vec![beam(1.6)];
    assert!(try_it(&s, &contact(false)).unwrap().path.is_empty());
    let low = [ev(s.start.0, 0.0), ev(v3(45., 20., 0.05), 0.0), ev(v3(55., 20., 0.05), 0.0), ev(s.goal.0, 0.0)];
    assert!(judge(&s, &low, None).fault.contains("ground"));
    // Here there is room for all of it.
    s.obstacles = vec![beam(4.0)];
    let r = try_it(&s, &contact(false)).unwrap();
    assert!(r.verdict.ok && r.path.iter().all(|e| e.q.z > 1.5 - 1e-6), "{:?}", r.path);
    // Who starts on the ground may.
    s.start = Pt(v3(10., 20., 0.));
    assert!(try_it(&s, &contact(false)).unwrap().verdict.ok);
}

#[test]
fn a_point_finds_no_way_through_a_point() {
    // The gaps between these four end in one common corner.
    let s = Scene::read(
        r#"{"format":"rrtmap","version":1,"dim":3,"area":[[0,0,0],[8,8,5]],"vehicle":{"radius":0,"margin":0,"speed":5,"accel":5},
        "start":[0.37,0.37,0.37],"goal":[7.63,7.63,4.63],"obstacles":[{"outline":[[3,2],[5,2],[5,3],[3,3]],"z":[3,5]},
        {"outline":[[2,3],[4,3],[4,4],[2,4]],"z":[2,3]},{"outline":[[4,4],[5,4],[5,6],[4,6]],"z":[1,4]},{"outline":[[4,2],[7,2],[7,4],[4,4]],"z":[1,3]}]}"#,
    )
    .unwrap();
    let r = try_it(&s, &contact(true)).unwrap();
    // It was 11.3151 through that corner.
    assert!(r.note.contains("exact") && (r.cost.unwrap() - 11.4390).abs() < 1e-3, "{:?} {}", r.cost, r.note);
}

#[test]
fn a_proof_gets_its_part_of_the_time() {
    let s = Scene::read(include_str!("../../../examples/rocks-3d.rrtmap")).unwrap();
    let r = try_it(&s, &Settings { time_ms: Some(2000.0), samples: 20_000_000, ..contact(true) }).unwrap();
    assert!(r.note.contains("exact"), "{}", r.note);
}
