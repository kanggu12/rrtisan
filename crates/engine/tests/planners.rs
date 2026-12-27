//! Whole runs on whole maps.

use rrtisan_engine::map::random::random;
use rrtisan_engine::map::scene::{Motion, Obstacle, Pt, Scene};
use rrtisan_engine::map::world::World;
use rrtisan_engine::math::v3;
use rrtisan_engine::planner::{PLANNERS, Run, Settings, refuses, run};

fn go(s: &Scene, set: &Settings) -> Run {
    let w = World::new(s).unwrap();
    let t = std::time::Instant::now();
    let clock = move || t.elapsed().as_secs_f64() * 1e3;
    run(s, &w, set, false, &clock, &|_, _| true).unwrap().0
}

/// Three walls with gaps and a block between them.
fn walls() -> Scene {
    let mut s = Scene::empty(2, v3(600.0, 600.0, 0.0));
    let bar = |x: f64, y: f64, w: f64, h: f64| Obstacle { outline: vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], ..Default::default() };
    s.obstacles = vec![bar(150., 0., 30., 420.), bar(300., 180., 30., 420.), bar(450., 0., 30., 400.), bar(200., 450., 60., 60.)];
    // An L that is not convex.
    s.obstacles.push(Obstacle { outline: vec![[350., 60.], [430., 60.], [430., 90.], [380., 90.], [380., 160.], [350., 160.]], ..Default::default() });
    (s.start, s.goal) = (Pt(v3(50., 50., 0.)), Pt(v3(560., 80., 0.)));
    s
}

fn town() -> Scene {
    Scene::read(include_str!("../../../examples/low-altitude-traffic.rrtmap")).unwrap()
}

#[test]
fn every_planner_solves_the_walls_and_none_beats_the_exact_one() {
    let s = walls();
    let best = go(&s, &Settings { planner: "visibility-graph".into(), ..Default::default() });
    assert!(best.verdict.ok, "{:?}", best.verdict);
    let best = best.cost.unwrap();
    for p in PLANNERS {
        if refuses(p, &World::new(&s).unwrap()).is_some() {
            continue;
        }
        for seed in 1..=5 {
            for stop in [true, false] {
                let r = go(&s, &Settings { planner: p.id.into(), seed, samples: if stop { 100_000 } else { 4000 }, stop_at_goal: stop, ..Default::default() });
                let c = r.cost.unwrap_or(f64::NAN);
                assert!(r.verdict.ok, "{} seed {seed}: {:?}", p.id, r.verdict);
                assert!(c >= best * (1.0 - 1e-9), "{} seed {seed}: {c} below {best}", p.id);
                if seed == 1 && !stop {
                    println!("{:24} {:8.2} of {:8.2}  nodes {:6} checks {:7} {:7.2} ms", p.id, c, best, r.counts.nodes, r.counts.checks, r.counts.plan_ms);
                }
            }
        }
    }
}

#[test]
fn contact_rewiring_finds_the_exact_shortest_way() {
    let s = walls();
    let best = go(&s, &Settings { planner: "visibility-graph".into(), ..Default::default() }).cost.unwrap();
    for seed in 1..=10 {
        let r = go(&s, &Settings { planner: "apex-rrt-star".into(), seed, samples: 20_000, stop_at_goal: false, ..Default::default() });
        assert!((r.cost.unwrap() - best).abs() < 1e-6 * best, "seed {seed}: {:?} {best}", r.cost);
    }
}

#[test]
fn every_planner_runs_among_moving_obstacles() {
    let s = town();
    for p in PLANNERS.iter().filter(|p| p.moving && p.space) {
        let mut found = 0;
        for seed in 1..=4 {
            let r = go(&s, &Settings { planner: p.id.into(), seed, samples: 6000, stop_at_goal: false, ..Default::default() });
            if let Some(cost) = r.cost {
                found += 1;
                assert!(r.verdict.ok, "{} seed {seed}: {:?}", p.id, r.verdict);
                assert!(cost > 456.4305, "{} {cost}", p.id);
            }
            if seed == 1 {
                println!("{:24} {:?} nodes {:6} checks {:7} {:7.2} ms", p.id, r.cost, r.counts.nodes, r.counts.checks, r.counts.plan_ms);
            }
        }
        assert!(found >= 3, "{} found {found}", p.id);
    }
}

#[test]
fn equal_seeds_give_equal_runs() {
    for s in [walls(), town()] {
        for p in ["rrt-star", "quick-rrt-star-connect", "apex-rrt-star"] {
            let set = Settings { planner: p.into(), samples: 1500, stop_at_goal: false, ..Default::default() };
            assert_eq!(go(&s, &set).hash, go(&s, &set).hash);
        }
    }
}

#[test]
fn a_flat_map_can_move_too() {
    let mut s = walls();
    s.duration = Some(10.0);
    s.vehicle.speed = 400.0;
    s.obstacles[3].motion = Some(Motion::Velocity(Pt(v3(10.0, -8.0, 0.0))));
    for p in PLANNERS.iter().filter(|p| p.moving && p.flat) {
        let r = go(&s, &Settings { planner: p.id.into(), samples: 30_000, stop_at_goal: false, ..Default::default() });
        println!("{:24} {:?} {:7.2} ms", p.id, r.cost, r.counts.plan_ms);
        assert!(r.verdict.ok, "{}: {:?}", p.id, r.verdict);
    }
}

#[test]
fn the_proof_confirms_the_best_path() {
    let mut s = walls();
    let set = Settings { planner: "apex-rrt-star".into(), prove: true, stop_at_goal: false, samples: 8000, ..Default::default() };
    let r = go(&s, &set);
    assert!(r.note.contains("exact") && (r.bound - r.cost.unwrap()).abs() < 3e-6 * r.bound, "{} {:?} {}", r.note, r.cost, r.bound);
    // And among two moving obstacles.
    s = town();
    s.obstacles.retain(|o| ["hill", "tower", "uav2"].contains(&o.name.as_str()));
    let r = go(&s, &set);
    println!("{} {:?} {} {} ms", r.note, r.cost, r.bound, r.counts.plan_ms);
    assert!(r.note.contains("exact") && (r.bound - r.cost.unwrap()).abs() < 5e-3, "{} {:?} {}", r.note, r.cost, r.bound);
}

/// A branch at the very limit of the speed may end where rounding leaves no way on. Two trees that run toward each
/// other once put the same node there for ever; these seeds did.
#[test]
fn trees_that_meet_at_the_limit_of_the_speed_come_to_an_end() {
    let s = Scene::read(include_str!("../../../examples/lanes.rrtmap")).unwrap();
    for planner in ["rrt-connect", "tri-rrt-connect", "rrt-star-connect", "quick-rrt-star-connect", "st-rrt-star", "si-rrt", "rrtx", "apex-rrt-star"] {
        for seed in [5, 19, 27] {
            let set = Settings { planner: planner.into(), seed, samples: 5000, stop_at_goal: false, time_ms: Some(2000.0), ..Default::default() };
            let r = go(&s, &set);
            // More nodes than samples come only from branches that lead somewhere.
            assert!(r.counts.nodes < 400_000 && r.verdict.ok, "{planner} seed {seed}: {:?} {:?}", r.counts, r.verdict);
        }
    }
}

#[test]
fn without_a_limit_one_branch_reaches_the_goal() {
    // Nothing is in the way, so the first branch toward the goal is the straight way.
    let mut s = Scene::empty(2, v3(600.0, 600.0, 0.0));
    (s.start, s.goal) = (Pt(v3(50., 50., 0.)), Pt(v3(550., 550., 0.)));
    let set = |unlimited| Settings { planner: "rrt".into(), goal_bias: 1.0, unlimited, ..Default::default() };
    let (free, short) = (go(&s, &set(true)), go(&s, &set(false)));
    assert_eq!((free.counts.nodes, free.path.len()), (2, 2));
    assert!(short.counts.nodes > 20 && free.verdict.ok);
    // Among moving obstacles the speed is still a limit.
    let r = go(&town(), &Settings { planner: "rrt-star-connect".into(), unlimited: true, samples: 3000, stop_at_goal: false, ..Default::default() });
    assert!(r.verdict.ok, "{:?}", r.verdict);
}

#[test]
fn neighbors_that_rewire_each_other_shorten_the_tree() {
    let s = walls();
    for id in ["rrt-star", "rrt-star-connect", "quick-rrt-star", "quick-rrt-star-connect", "informed-rrt-star"] {
        let sum = |mutual| -> f64 {
            (1..=20)
                .map(|seed| {
                    let r = go(&s, &Settings { planner: id.into(), seed, samples: 2000, stop_at_goal: false, mutual, ..Default::default() });
                    assert!(r.verdict.ok, "{id} seed {seed}: {:?}", r.verdict);
                    r.cost.unwrap()
                })
                .sum()
        };
        let (without, with) = (sum(false), sum(true));
        println!("{id:24} {:8.2} {:8.2}", without / 20.0, with / 20.0);
        assert!(with < without, "{id}: {with} against {without}");
    }
}

/// Pulling tight took away what it had won when the last step left the path a little too deep in an obstacle.
#[test]
fn a_path_that_is_pulled_tight_gets_shorter() {
    let rocks = Scene::read(include_str!("../../../examples/cobbles-3d.rrtmap")).unwrap();
    let drift = Scene::read(include_str!("../../../examples/drifting-clutter.rrtmap")).unwrap();
    for (s, seeds) in [(&rocks, [2, 5, 7]), (&drift, [26, 40, 41])] {
        for seed in seeds {
            let set = |post: &str| Settings { planner: "rrt-connect".into(), seed, post: post.into(), ..Default::default() };
            let (raw, tight) = (go(s, &set("none")), go(s, &set("contact")));
            assert!(tight.verdict.ok, "seed {seed}: {:?}", tight.verdict);
            assert!(tight.cost.unwrap() < raw.cost.unwrap() * 0.99, "seed {seed}: {:?} of {:?}", tight.cost, raw.cost);
        }
    }
}

/// The way through the core of the spiral is narrow. Restarts miss it, the graph beside them does not.
#[test]
fn the_graph_finds_the_way_that_restarts_miss() {
    let s = Scene::read(include_str!("../../../examples/spiral-3d.rrtmap")).unwrap();
    let cost = |graph: f64| {
        let set = Settings { planner: "apex-rrt-star".into(), seed: 3, samples: 20_000, stop_at_goal: false, graph, weave: 0.0, ..Default::default() };
        go(&s, &set).cost.unwrap()
    };
    let (with, without) = (cost(0.33), cost(0.0));
    assert!(with < 0.95 * without, "{with} {without}");
}

/// The best known cost of every example, and how many samples it takes at most to come there with three seeds.
#[test]
fn weaving_finds_the_best_path_of_the_examples() {
    for (name, text, best) in [
        ("forest", include_str!("../../../examples/forest.rrtmap"), 148.514694),
        ("slit-3d", include_str!("../../../examples/slit-3d.rrtmap"), 97.555345),
        ("rooms-3d", include_str!("../../../examples/rooms-3d.rrtmap"), 89.640891),
        ("city", include_str!("../../../examples/city.rrtmap"), 2669.960266),
        ("lanes", include_str!("../../../examples/lanes.rrtmap"), 2405.296579),
    ] {
        let s = Scene::read(text).unwrap();
        for seed in 1..4 {
            let set = Settings { planner: "apex-rrt-star".into(), seed, samples: 30_000, stop_at_goal: false, ..Default::default() };
            let c = go(&s, &set).cost.unwrap();
            assert!((c / best - 1.0).abs() < 1e-6, "{name} with seed {seed}: {c}");
        }
    }
}

#[test]
fn a_run_ends_where_there_is_nothing_to_weave() {
    let block = |low: f64, high: f64| Obstacle { outline: vec![[40., low], [50., low], [50., high], [40., high]], ..Default::default() };
    let mut s = Scene::empty(2, v3(100.0, 60.0, 0.0));
    (s.start, s.goal) = (Pt(v3(5., 30., 0.)), Pt(v3(95., 30., 0.)));
    // It reaches into the straight way by less than what counts as a touch.
    s.obstacles = vec![block(30.0 - 1.5e-8, 50.0)];
    let r = go(&s, &Settings { planner: "apex-rrt-star".into(), stop_at_goal: false, ..Default::default() });
    assert!(r.verdict.ok && (r.cost.unwrap() - 90.0).abs() < 1e-6, "{:?} {:?}", r.cost, r.verdict);
    // Not even the top speed is enough for the straight way.
    s.obstacles = vec![Obstacle { motion: Some(Motion::Velocity(Pt(v3(0., 0.1, 0.)))), ..block(50.0, 55.0) }];
    (s.duration, s.vehicle.speed) = (Some(2.0), 20.0);
    for p in PLANNERS.iter().filter(|p| refuses(p, &World::new(&s).unwrap()).is_none()) {
        let r = go(&s, &Settings { planner: p.id.into(), ..Default::default() });
        assert!(r.cost.is_none() && r.counts.samples == 0, "{}: {:?}", p.id, r.cost);
    }
}

#[test]
fn searches_side_by_side_give_the_best_path_of_all() {
    let s = town();
    let set = Settings { planner: "apex-rrt-star".into(), samples: 1_000_000, stop_at_goal: false, time_ms: Some(150.0), ..Default::default() };
    for seed in 1..=4 {
        let r = go(&s, &Settings { seed, threads: 6, ..set.clone() });
        assert!(r.verdict.ok, "{:?}", r.verdict);
        assert!(r.note.ends_with("the best of 6 searches"), "{}", r.note);
        // One cost after the other, each better than the last and none before it, and the last is that of the path.
        assert!(r.gains.is_sorted_by(|a, b| a.ms <= b.ms && a.samples <= b.samples && a.cost > b.cost), "{:?}", r.gains);
        assert_eq!(r.gains.last().unwrap().cost, r.cost.unwrap());
        // They look for no longer than one would.
        assert!(r.counts.plan_ms < 1500.0, "{} ms", r.counts.plan_ms);
    }
}

#[test]
fn a_run_that_ends_with_its_samples_does_not_ask_how_many_threads_there_are() {
    let mazes = [301, 305].map(|seed| random("maze", seed, 120, 0.0).unwrap());
    for s in [town()].iter().chain(&mazes) {
        let one = |threads| go(s, &Settings { planner: "apex-rrt-star".into(), threads, stop_at_goal: false, ..Default::default() }).hash;
        assert_eq!(one(1), one(6));
        // Nor does it with a limit of time that it does not come to.
        let late = |threads, stop_at_goal| {
            let set = Settings { planner: "apex-rrt-star".into(), threads, stop_at_goal, time_ms: Some(60_000.0), ..Default::default() };
            go(s, &set).hash
        };
        assert_eq!(late(1, false), late(6, false));
        assert_eq!(late(1, true), late(6, true));
    }
    // In these mazes the restarts use up a small number of samples without a path, and then the graph has the rest.
    for s in &mazes {
        let found = (1..=10).filter(|&seed| go(s, &Settings { planner: "apex-rrt-star".into(), seed, ..Default::default() }).verdict.ok).count();
        assert!(found >= 9, "{found} of 10");
    }
}
