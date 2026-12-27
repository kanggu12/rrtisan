//! What the graphics card says, held against what the cores say. Without a card there is nothing to hold, and the tests pass at once;
//! with RRTISAN_CARD=1 in the environment that is an error.

use rrtisan_engine::map::random::random;
use rrtisan_engine::map::world::{MARGIN, World};
use rrtisan_engine::map::{examples, scene::Scene};
use rrtisan_engine::math::{Event, Rng, V3, ev, v3};
use rrtisan_gpu::{Ask, Got, Helper, Loan};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

/// The card, for one test after the other.
fn card() -> Option<(MutexGuard<'static, ()>, Loan)> {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    rrtisan_gpu::helper(Helper::Program(env!("CARGO_BIN_EXE_rrtisan-gpu").into()));
    match rrtisan_gpu::borrow(&|| true) {
        Some(c) => Some((one, c)),
        None => {
            let why = rrtisan_gpu::look();
            assert!(std::env::var_os("RRTISAN_CARD").is_none(), "{why:?}");
            println!("no card: {why:?}");
            None
        }
    }
}

/// Every example, and larger maps of every kind.
fn maps() -> Vec<(String, World)> {
    let own = examples::names().into_iter().map(|n| (examples::text(&n).unwrap(), n)).map(|(t, n)| (n, Scene::read(&t).unwrap()));
    let made = [("clutter", 2000, 0.0), ("clutter", 800, 0.5), ("maze", 900, 0.0), ("traffic", 60, 0.0), ("city", 1500, 0.3), ("forest", 1500, 0.0)]
        .map(|(kind, n, moving)| (format!("{kind} of {n}"), random(kind, 7, n, moving).unwrap()));
    own.chain(made).chain([("far from zero".into(), abroad()), ("beside a long wall".into(), walled())]).map(|(n, s)| (n, World::new(&s).unwrap())).collect()
}

/// A map in the coordinates of a country, where single precision tells no two places in the same half meter apart.
fn abroad() -> Scene {
    let mut s = random("clutter", 7, 1500, 0.0).unwrap();
    let by = [4.0e5, 5.5e6];
    let all = s.area.iter_mut().chain([&mut s.start, &mut s.goal]);
    all.for_each(|p| (p.0.x, p.0.y) = (p.0.x + by[0], p.0.y + by[1]));
    s.obstacles.iter_mut().flat_map(|o| &mut o.outline).for_each(|p| *p = [p[0] + by[0], p[1] + by[1]]);
    s
}

/// A map with an obstacle that is a thousand times as large.
fn walled() -> Scene {
    let mut s = random("clutter", 7, 30, 0.0).unwrap();
    let mut wall = s.obstacles[0].clone();
    // It leaves a gap at its slanted end.
    wall.outline = vec![[500.0, 200.0], [480.0, 190.0], [9e5, -1e6], [1e6, -9e5]];
    s.obstacles.push(wall);
    s
}

/// A state of the card, which sees the map from an origin of its own.
fn event(x: [f32; 4], o: V3) -> Event {
    ev(v3(x[0] as f64, x[1] as f64, x[2] as f64) + o, x[3] as f64)
}

#[test]
fn every_line_is_free_there_if_it_is_free_here() {
    let Some((_one, mut card)) = card() else { return };
    for (name, w) in maps() {
        let mut r = Rng::new(3);
        let (size, o) = (w.hi - w.lo, w.origin());
        let lo = w.lo - o;
        // Not on the border itself, where rounding decides which side a place is on.
        let mut within = |lo: f64, size: f64| (lo + size * (1e-4 + r.unit() * 0.9998)) as f32;
        let mut place = || {
            let q = [within(lo.x, size.x), within(lo.y, size.y), if w.dim == 3 { within(lo.z, size.z) } else { 0.0 }];
            [q[0], q[1], q[2], if w.moving { within(0.0, w.goal.t) } else { 0.0 }]
        };
        let lines: Vec<[[f32; 4]; 2]> = (0..40_000)
            .map(|i| {
                let (a, b) = (place(), place());
                // Lines of every length, down to a thousandth of the map.
                let k = [1.0, 0.3, 0.05, 0.001][i % 4];
                let b = [0, 1, 2, 3].map(|j| a[j] + (b[j] - a[j]) * k);
                if w.moving && b[3] < a[3] { [b, a] } else { [a, b] }
            })
            .filter(|l| !w.moving || l[1][3] > l[0][3])
            .collect();
        card.hold(w.id, || w.flat(), &|| true).unwrap();
        let there = card.free(lines.clone()).unwrap();
        let free = there.iter().filter(|&&x| x != 0).count();
        assert!(free > 0 && free < lines.len(), "{name}: {free} of {} lines are free", lines.len());
        for (l, x) in lines.iter().zip(&there) {
            assert_eq!(*x == 0, w.hits(event(l[0], o), event(l[1], o), MARGIN), "{name}: {l:?}");
        }
    }
}

fn round(card: &mut Loan, w: &World, samples: u32, seed: u64) -> Got {
    let dim = (w.dim + w.moving as usize) as f64;
    // Twice the radius of RRT*, by the volume of the map and that of the ball: more than enough for a path of nearly any graph.
    let size = w.hi - w.lo;
    let pace = 10.0;
    let all = size.x * size.y * if w.dim == 3 { size.z } else { 1.0 } * if w.moving { w.goal.t * pace } else { 1.0 };
    let ball = [0.0, 2.0, std::f64::consts::PI, 4.18879, 4.93480][w.dim + w.moving as usize];
    let reach = 2.0 * (2.0 * (1.0 + 1.0 / dim) * all / ball).powf(1.0 / dim);
    card.round(&Ask { samples, seed, best: f64::INFINITY, reach, pace, left: 5000.0 }, &|| true).unwrap()
}

fn cost(w: &World, p: &[Event]) -> f64 {
    p.windows(2).map(|q| if w.moving { (q[1].q - q[0].q).len().powi(2) / (2.0 * (q[1].t - q[0].t)) } else { (q[1].q - q[0].q).len() }).sum()
}

#[test]
fn paths_are_free_and_as_good_as_the_graph_allows() {
    let Some((_one, mut card)) = card() else { return };
    let mut found = 0;
    for (name, w) in maps() {
        card.hold(w.id, || w.flat(), &|| true).unwrap();
        let mut last = None;
        for samples in [4_000, 60_000] {
            let got = round(&mut card, &w, samples, 11);
            assert!(got.done && !got.full && got.states <= samples + 2, "{name}: {got:?}");
            if got.path.is_empty() {
                continue;
            }
            let mut p: Vec<Event> = got.path.iter().map(|&x| event(x, w.origin())).collect();
            let end = p.len() - 1;
            // Rounded there, and that is all.
            assert!((p[0].q - w.start.q).len() < 1e-3 && (p[end].q - w.goal.q).len() < 1e-3, "{name}");
            (p[0], p[end]) = (w.start, w.goal);
            assert!(w.path_free(&p, MARGIN), "{name}: {p:?}");
            assert!(p.windows(2).all(|q| w.reachable(q[0], q[1])), "{name}");
            let c = cost(&w, &p);
            // Threads race each other on the card, and still there is one least cost of a graph.
            for _ in 0..4 {
                let again = round(&mut card, &w, samples, 11);
                let q: Vec<Event> = again.path.iter().map(|&x| event(x, w.origin())).collect();
                assert!((cost(&w, &q) / c - 1.0).abs() < 1e-5, "{name}: {c} and {}", cost(&w, &q));
                assert_eq!((again.states, again.lines), (got.states, got.lines), "{name}");
            }
            // A graph of many states has a path that is hardly worse, and mostly a better one.
            assert!(last.is_none_or(|l| c < 1.05 * l), "{name}: {last:?} and then {c}");
            last = Some(c);
        }
        found += last.is_some() as usize;
    }
    // A few examples have ways too narrow for random states.
    assert!(found >= 30, "only {found} maps have a path");
}

/// A short way on a large map: what could be better lies in a small part of it, and that is where the states are.
#[test]
fn a_short_way_on_a_large_map_is_quick() {
    let Some((_one, mut card)) = card() else { return };
    for moving in [0.0, 0.3] {
        let mut s = random("city", 7, 3000, moving).unwrap();
        let (a, b) = (s.start.0, s.goal.0);
        // A hundredth of the way from the start.
        (s.goal.0.x, s.goal.0.y) = (a.x + (b.x - a.x) / 100.0, a.y + (b.y - a.y) / 100.0);
        s.obstacles.retain(|o| o.motion.is_some() || o.outline.iter().all(|p| (p[0] - a.x).hypot(p[1] - a.y) > 12.0));
        let w = World::new(&s).unwrap();
        card.hold(w.id, || w.flat(), &|| true).unwrap();
        let near = cost(&w, &[w.start, w.goal]);
        let t = Instant::now();
        let ask = Ask { samples: 200_000, seed: 1, best: near * 1.2, reach: near * 2.0, pace: near / w.goal.t.max(1.0), left: 5000.0 };
        let got = card.round(&ask, &|| true).unwrap();
        assert!(got.done && got.states > 10_000, "{got:?}");
        assert!(t.elapsed().as_millis() < 600, "{} ms for {} states and {} lines", t.elapsed().as_millis(), got.states, got.lines);
        println!("moving {moving}: {} states, {} lines, {:.1} ms", got.states, got.lines, got.ms);
    }
}

#[test]
fn a_round_ends_when_nobody_wants_it() {
    let Some((_one, mut card)) = card() else { return };
    let w = World::new(&random("city", 7, 4000, 0.3).unwrap()).unwrap();
    card.hold(w.id, || w.flat(), &|| true).unwrap();
    let ask = Ask { samples: 4_000_000, seed: 1, best: f64::INFINITY, reach: 150.0, pace: 10.0, left: 60_000.0 };
    let t = Instant::now();
    let got = card.round(&ask, &|| t.elapsed().as_millis() < 30).unwrap();
    assert!(t.elapsed().as_millis() < 1000 && !got.done, "{} ms: {got:?}", t.elapsed().as_millis());
    // So does one whose time is over, and the card goes on.
    let t = Instant::now();
    let got = card.round(&Ask { left: 30.0, ..ask }, &|| true).unwrap();
    assert!(t.elapsed().as_millis() < 1000 && !got.done, "{} ms: {got:?}", t.elapsed().as_millis());
    assert!(round(&mut card, &w, 20_000, 1).done);
}

/// Everybody is a neighbor of everybody here: more lines than fit on any card, and more than 32 bits can count.
#[test]
fn a_graph_without_room_is_refused() {
    let Some((_one, mut card)) = card() else { return };
    let w = World::new(&random("clutter", 7, 5, 0.0).unwrap()).unwrap();
    card.hold(w.id, || w.flat(), &|| true).unwrap();
    let ask = Ask { samples: 105_000, seed: 1, best: f64::INFINITY, reach: 1e9, pace: 0.0, left: 20_000.0 };
    let got = card.round(&ask, &|| true).unwrap();
    assert!(got.full && !got.done && got.path.is_empty(), "{got:?}");
    assert!(round(&mut card, &w, 20_000, 1).done);
}
