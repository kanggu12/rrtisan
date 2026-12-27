//! What a planner in C++ needs of a map: its free space, start and goal, and the final check of its path.
//! Every planner of a comparison asks the same function whether a line is free, and is measured by the same check.

use rrtisan_engine::check::judge;
use rrtisan_engine::map::{examples, random::random};
use rrtisan_engine::math::{Event, ev, v3};
use rrtisan_engine::planner::{Settings, Values, run};
use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::rewire::taut::Rewirer;
use rrtisan_engine::map::world::{Probe, World};
use std::cell::RefCell;
use std::ffi::{CStr, c_char};
use std::time::Instant;

pub struct Map {
    s: Scene,
    w: &'static World,
    probe: Probe<'static>,
}

fn at(p: *const f64) -> Event {
    // Always four numbers: the third is zero on a flat map, and the fourth is the time, zero where nothing moves.
    let p = unsafe { std::slice::from_raw_parts(p, 4) };
    ev(v3(p[0], p[1], p[2]), p[3])
}

fn way(p: *const f64, n: usize) -> Vec<Event> {
    (0..n).map(|k| at(unsafe { p.add(4 * k) })).collect()
}

fn word<'a>(p: *const c_char) -> &'a str {
    unsafe { CStr::from_ptr(p) }.to_str().unwrap_or_default()
}

/// An example by its name, a random map as `kind:seed:count:share that moves`, or null.
#[unsafe(no_mangle)]
pub extern "C" fn rr_open(name: *const c_char) -> *mut Map {
    let name = word(name);
    let made = || {
        let w: Vec<&str> = name.split(':').collect();
        let [kind, seed, count, moving] = w[..] else { return None };
        random(kind, seed.parse().ok()?, count.parse().ok()?, moving.parse().ok()?).ok()
    };
    let Some(s) = examples::text(name).and_then(|t| Scene::read(&t).ok()).or_else(made) else { return std::ptr::null_mut() };
    // It lives as long as the program does.
    let Ok(w) = World::new(&s) else { return std::ptr::null_mut() };
    let w: &'static World = Box::leak(Box::new(w));
    Box::into_raw(Box::new(Map { s, w, probe: Probe::new(w) }))
}

/// Dimensions, then lower and upper corner, start and goal, each with three numbers, and then the time of the map, or zero if nothing
/// moves, the greatest speed, and the length that counts as much as a second where events are compared.
#[unsafe(no_mangle)]
pub extern "C" fn rr_shape(m: &Map, out: *mut f64) -> i32 {
    let out = unsafe { std::slice::from_raw_parts_mut(out, 15) };
    for (k, p) in [m.w.lo, m.w.hi, m.w.start.q, m.w.goal.q].iter().enumerate() {
        out[3 * k..3 * k + 3].copy_from_slice(&[p.x, p.y, p.z]);
    }
    let val = Values::of(m.w, &Settings::default()).map_or(0.0, |v| v.pace);
    out[12..].copy_from_slice(&if m.w.moving { [m.w.goal.t, m.w.vmax, val] } else { [0.0; 3] });
    m.s.dim as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn rr_line(m: &Map, a: *const f64, b: *const f64) -> bool {
    m.probe.free(at(a), at(b))
}

#[unsafe(no_mangle)]
pub extern "C" fn rr_point(m: &Map, a: *const f64) -> bool {
    m.probe.free_at(at(a))
}

/// What a path costs that passes the check: its action where things move and its length elsewhere. Infinity if it does not pass.
fn cost(m: &Map, p: &[Event]) -> f64 {
    let v = judge(&m.s, p, None);
    if v.ok { v.action.unwrap_or(v.length) } else { f64::INFINITY }
}

#[unsafe(no_mangle)]
pub extern "C" fn rr_judge(m: &Map, p: *const f64, n: usize) -> f64 {
    cost(m, &way(p, n))
}

/// The cost of a path after it was pulled tight, and the milliseconds that this took.
#[unsafe(no_mangle)]
pub extern "C" fn rr_tight(m: &Map, p: *const f64, n: usize, took: &mut f64) -> f64 {
    let t = Instant::now();
    let mut r = Rewirer::new(&m.probe);
    let mut q = r.path(&way(p, n)).0;
    // As the program does it: again, until a longer straight line leaves out no corner any more.
    loop {
        let next = r.path(&q).0;
        if m.w.path_cost(&next) >= m.w.path_cost(&q) * (1.0 - 1e-9) {
            break;
        }
        q = next;
    }
    *took = t.elapsed().as_secs_f64() * 1e3;
    cost(m, &q)
}

thread_local! {
    // The corners of the path of the last run, four numbers for each.
    static LAST: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

/// Copies the first `most` numbers of the path of the last `rr_run` and returns how many there are; none if it found no path.
#[unsafe(no_mangle)]
pub extern "C" fn rr_path(out: *mut f64, most: usize) -> usize {
    LAST.with_borrow(|p| {
        for (k, x) in p.iter().take(most).enumerate() {
            unsafe { *out.add(k) = *x };
        }
        p.len()
    })
}

/// Runs a planner of rrtisan on one thread for some milliseconds; the time of its first path goes to `first`. With `+informed` at its
/// name it draws only samples that can make its path better, as with the setting of that name.
#[unsafe(no_mangle)]
pub extern "C" fn rr_run(m: &Map, planner: *const c_char, seed: u64, limit: f64, first: &mut f64) -> f64 {
    let (planner, more) = word(planner).split_once('+').unwrap_or((word(planner), ""));
    let set = Settings {
        planner: planner.into(),
        informed: more == "informed",
        seed,
        time_ms: Some(limit),
        samples: 20_000_000,
        stop_at_goal: false,
        post: "none".into(),
        threads: 1,
        ..Default::default()
    };
    LAST.with_borrow_mut(|p| p.clear());
    let t = Instant::now();
    let r = run(&m.s, m.w, &set, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true);
    match r {
        Ok((r, _)) => {
            *first = r.counts.first_ms.unwrap_or(f64::INFINITY);
            LAST.with_borrow_mut(|p| p.extend(r.path.iter().flat_map(|e| [e.q.x, e.q.y, e.q.z, e.t])));
            if r.verdict.ok { r.verdict.action.unwrap_or(r.verdict.length) } else { f64::INFINITY }
        }
        Err(e) => {
            eprintln!("{e}");
            f64::INFINITY
        }
    }
}
