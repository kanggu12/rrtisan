//! The simulated vehicle against what is known without it: weight, drag, impacts, and the size of the steps.

use rrtisan_engine::flight::fly::fly;
use rrtisan_engine::flight::physics::{Aim, DT, G, Sim, Wind};
use rrtisan_engine::map::scene::{Motion, Obstacle, Pt, Scene};
use rrtisan_engine::map::world::World;
use rrtisan_engine::math::{V3, ev, v3};
use rrtisan_engine::planner::{Settings, run};

fn space(radius: f64) -> Scene {
    let mut s = Scene::empty(3, v3(100.0, 60.0, 40.0));
    (s.vehicle.radius, s.vehicle.margin, s.vehicle.speed, s.vehicle.accel) = (radius, 0.5, 12.0, 12.0);
    (s.start, s.goal) = (Pt(v3(10., 30., 20.)), Pt(v3(90., 30., 20.)));
    s
}

fn wall(x: f64) -> Obstacle {
    Obstacle { outline: vec![[x, 0.], [x + 2., 0.], [x + 2., 60.], [x, 60.]], z: Some([0., 40.]), ..Default::default() }
}

#[test]
fn hovering_takes_the_power_that_theory_gives() {
    // Mass, disc area and thus the ideal power of the reference vehicle, over its figure of merit.
    let s = space(0.27);
    let q = s.start.0;
    let mut sim = Sim::new(&s, q, V3::ZERO, Wind::default());
    let n = (10.0 / DT) as usize;
    (0..n).for_each(|_| sim.step(&s, &Aim { q, ..Default::default() }));
    assert!((sim.place() - q).len() < 1e-6, "{:?}", sim.place());
    let thrust = 0.5 * G / 4.0;
    let ideal = 4.0 * thrust * (thrust / (2.0 * 1.225 * std::f64::consts::PI * 0.01)).sqrt();
    assert!((sim.energy / 10.0 / (ideal / 0.6) - 1.0).abs() < 1e-3, "{} W", sim.energy / 10.0);
}

#[test]
fn wind_leans_the_vehicle_and_does_not_carry_it_off() {
    let s = space(0.4);
    let q = s.start.0;
    let wind = Wind { speed: 8.0, to: 90.0, gusts: 0.0, seed: 1 };
    let mut sim = Sim::new(&s, q, V3::ZERO, wind);
    for _ in 0..(6.0 / DT) as usize {
        sim.step(&s, &Aim { q, ..Default::default() });
    }
    assert!((sim.place() - q).len() < 0.01, "{:?}", sim.place());
    // Twenty meters up the wind is stronger than at ten by the power law.
    let air = sim.air();
    assert!((air.y - 8.0 * 2f64.powf(1.0 / 7.0)).abs() < 1e-3 && air.x.abs() < 1e-9, "{air:?}");
    // The body leans against it: the rotors push toward negative y.
    let r = sim.attitude();
    let up = v3(2.0 * (r[0] * r[2] + r[3] * r[1]), 2.0 * (r[1] * r[2] - r[3] * r[0]), 1.0 - 2.0 * (r[0] * r[0] + r[1] * r[1]));
    assert!(up.y < -0.1 && up.x.abs() < 1e-6 && up.z > 0.7, "{up:?}");
}

#[test]
fn a_wall_stops_what_flies_into_it() {
    let mut s = space(0.4);
    s.obstacles.push(wall(50.0));
    let f = fly(&s, &[ev(s.start.0, 0.0), ev(s.goal.0, 0.0)], None, Wind::default()).unwrap().unwrap();
    let hit = &f.contacts[0];
    // The drum of the vehicle is a little narrower than its ball.
    assert!((hit.at[0] - (50.0 - 0.39)).abs() < 0.15 && hit.obstacle == Some(0), "{hit:?}");
    assert!((hit.speed - 12.0).abs() < 1.5 && f.broken == Some(hit.t) && !f.arrived, "{hit:?}");
    assert!(f.track.iter().all(|q| q[1] < 50.0), "it went through the wall");
    // The wreck lies on the ground at the end.
    let end = f.track[f.track.len() - 1];
    assert!(end[3] < 1.0 && v3(end[4], end[5], end[6]).len() < 12.0, "{end:?}");
}

#[test]
fn a_moving_wall_hits_with_its_own_speed() {
    let mut s = space(0.4);
    s.duration = Some(10.0);
    s.obstacles.push(Obstacle { motion: Some(Motion::Velocity(Pt(v3(-6., 0., 0.)))), ..wall(70.0) });
    let f = fly(&s, &[ev(s.start.0, 0.0), ev(s.goal.0, 10.0)], None, Wind::default()).unwrap().unwrap();
    let hit = &f.contacts[0];
    // Eight meters per second against six: they meet after (70 - 10 - 0.4) / 14 seconds.
    assert!((hit.t - 59.6 / 14.0).abs() < 0.05 && (hit.speed - 14.0).abs() < 0.5, "{hit:?}");
    assert!(f.broken.is_some());
}

#[test]
fn half_the_step_gives_the_same_flight() {
    let mut s = space(0.4);
    s.obstacles.push(Obstacle { outline: vec![[45., 28.], [55., 28.], [55., 60.], [45., 60.]], z: Some([0., 40.]), ..Default::default() });
    let run = |dt: f64| {
        let mut sim = Sim::with_step(&s, s.start.0, V3::ZERO, Wind::default(), dt);
        for k in 0..(4.0 / dt).round() as usize {
            // A steady turn with a change of the height.
            let t = k as f64 * dt;
            let (c, z) = (v3((t * 1.2).cos(), (t * 1.2).sin(), 0.0), v3(0.0, 0.0, 1.0));
            let u = z.cross(c);
            let r = 5.0;
            let q = s.start.0 + c * r - v3(r, 0.0, 0.0) + z * (0.5 * t);
            sim.step(&s, &Aim { q, v: u * (r * 1.2) + z * 0.5, a: c * (-r * 1.44), j: u * (-r * 1.728) });
        }
        sim.place()
    };
    let (a, b) = (run(DT), run(DT / 2.0));
    assert!((a - b).len() < 0.01, "{:?}", a - b);
}

#[test]
fn gusts_have_the_strength_of_the_model() {
    let s = space(0.4);
    let q = v3(10., 30., 10.0);
    let wind = Wind { speed: 10.0, to: 0.0, gusts: 1.0, seed: 3 };
    let mut sim = Sim::new(&s, q, V3::ZERO, wind);
    let (mut sum, mut sq, n) = (0.0, 0.0, (400.0 / DT) as usize);
    for _ in 0..n {
        sim.step(&s, &Aim { q, ..Default::default() });
        let x = sim.air().x;
        (sum, sq) = (sum + x, sq + x * x);
    }
    let mean = sum / n as f64;
    let sigma = (sq / n as f64 - mean * mean).sqrt();
    // At ten meters Dryden's model has 1.76 m/s along a wind of ten there, which is 9.32 m/s at 20 feet.
    assert!((mean - 10.0).abs() < 0.6 && (sigma - 1.76).abs() < 0.35, "{mean} {sigma}");
}

/// At the start the rotors turn as they must against the wind, but no faster than they can.
#[test]
fn a_flight_starts_within_the_thrust_that_there_is() {
    let mut s = space(0.27);
    s.vehicle.accel = 5.0;
    for speed in [0.0, 14.0, 25.0] {
        let wind = Wind { speed, to: 90.0, gusts: 0.0, seed: 1 };
        let f = fly(&s, &[ev(s.start.0, 0.0), ev(s.goal.0, 0.0)], None, wind).unwrap().unwrap();
        let first = f.thrust[0].into_iter().fold(0.0, f64::max);
        assert!(first > 0.0 && first <= 1.0 + 1e-9, "{speed}: {first}");
    }
}

/// A vehicle with the thrust for it holds its place against a strong steady wind.
#[test]
fn a_strong_vehicle_keeps_its_way_in_a_steady_wind() {
    let mut s = space(0.27);
    // Slow, so that the flight is long enough to settle.
    (s.vehicle.speed, s.vehicle.accel) = (4.0, 30.0);
    let wind = Wind { speed: 14.0, to: 90.0, gusts: 0.0, seed: 1 };
    let f = fly(&s, &[ev(s.start.0, 0.0), ev(s.goal.0, 0.0)], None, wind).unwrap().unwrap();
    // The start from rest shakes it; after that nothing is left.
    let rest = &f.apart[f.apart.len() / 2..f.apart.len() * 9 / 10];
    assert!(rest.iter().all(|&d| d < 0.01), "{} off the path", rest.iter().copied().fold(0.0, f64::max));
}

/// A flight that would take hours is refused, and not cut off in silence.
#[test]
fn a_flight_without_end_is_refused() {
    let mut s = Scene::empty(3, v3(100_000.0, 1000.0, 100.0));
    (s.vehicle.speed, s.vehicle.accel) = (10.0, 5.0);
    let why = fly(&s, &[ev(v3(10.0, 500.0, 50.0), 0.0), ev(v3(99_990.0, 500.0, 50.0), 0.0)], None, Wind::default()).err();
    assert!(why.as_ref().is_some_and(|w| w.contains("4000 s")), "{why:?}");
}

#[test]
fn the_air_never_makes_a_vehicle_faster() {
    // A tenth of a millimeter: for something so light a step of the simulation is a long time.
    let mut s = space(1e-4);
    s.obstacles.push(wall(50.0));
    let f = fly(&s, &[ev(s.start.0, 0.0), ev(s.goal.0, 0.0)], None, Wind { speed: 20.0, to: 30.0, gusts: 3.0, seed: 1 }).unwrap().unwrap();
    assert!(f.top_speed < 200.0 && f.contacts.iter().all(|c| c.speed < 200.0), "{} m/s, {:?}", f.top_speed, f.contacts.first());
}

#[test]
fn a_plan_asks_for_no_more_than_the_rotors_have() {
    // At this speed most of the thrust goes into the drag. A plan that forgets it leaves the vehicle a meter behind and below.
    let mut s = space(0.4);
    (s.vehicle.speed, s.vehicle.accel) = (15.0, 15.0);
    for to in [v3(90., 30., 20.), v3(60., 30., 38.), v3(50., 30., 2.), v3(90., 55., 35.)] {
        s.goal = Pt(to);
        let f = fly(&s, &[ev(s.start.0, 0.0), ev(to, 0.0)], None, Wind::default()).unwrap().unwrap();
        assert!(f.arrived && f.off < 0.25 && f.top_speed < 15.8, "{to:?}: {} {} {}", f.arrived, f.off, f.top_speed);
    }
}

#[test]
fn short_paths_around_many_corners_are_flown_without_a_touch() {
    for text in [
        include_str!("../../../examples/hooks-3d.rrtmap"),
        include_str!("../../../examples/pass-3d.rrtmap"),
        include_str!("../../../examples/rooms-3d.rrtmap"),
        include_str!("../../../examples/trap-3d.rrtmap"),
    ] {
        let s = Scene::read(text).unwrap();
        let w = World::new(&s).unwrap();
        for seed in 1..=3 {
            let set = Settings { planner: "apex-rrt-star".into(), stop_at_goal: false, seed, ..Default::default() };
            let r = run(&s, &w, &set, false, &|| 0.0, &|_, _| true).unwrap().0;
            if r.path.is_empty() {
                continue;
            }
            let f = fly(&s, &r.path, None, Wind::default()).unwrap().unwrap();
            assert!(f.arrived && f.off < 0.5 && !f.hit, "{} with seed {seed}: {} {} {:?}", s.name, f.arrived, f.off, f.clearance);
        }
    }
}

#[test]
fn an_acceleration_without_limit_does_no_harm() {
    let mut s = Scene::empty(2, v3(100.0, 100.0, 0.0));
    (s.vehicle.radius, s.vehicle.speed, s.vehicle.accel) = (1.0, 10.0, 1e9);
    (s.start, s.goal) = (Pt(v3(10., 30., 0.)), Pt(v3(90., 30., 0.)));
    let p = [ev(s.start.0, 0.0), ev(v3(50., 72., 0.), 0.0), ev(s.goal.0, 0.0)];
    let f = fly(&s, &p, None, Wind::default()).unwrap().unwrap();
    assert!(f.arrived && f.off < 1.5, "{} {}", f.arrived, f.off);
}
