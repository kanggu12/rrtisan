//! What a planner in C++ needs of a map: its free space, start and goal, and the final check of its path.
//! Every planner of a comparison asks the same function whether a line is free, and is measured by the same check.

use rrtisan_engine::check::judge;
use rrtisan_engine::map::examples;
use rrtisan_engine::math::{Event, ev, v3};
use rrtisan_engine::planner::{Settings, run};
use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::rewire::taut::Rewirer;
use rrtisan_engine::map::world::{Probe, World};
use std::ffi::{CStr, c_char};
use std::time::Instant;

pub struct Map {
    s: Scene,
    w: &'static World,
    probe: Probe<'static>,
}

fn at(p: *const f64) -> Event {
    // Always three numbers; the third is zero on a flat map.
    let p = unsafe { std::slice::from_raw_parts(p, 3) };
    ev(v3(p[0], p[1], p[2]), 0.0)
}

fn way(p: *const f64, n: usize) -> Vec<Event> {
    (0..n).map(|k| at(unsafe { p.add(3 * k) })).collect()
}

fn word<'a>(p: *const c_char) -> &'a str {
    unsafe { CStr::from_ptr(p) }.to_str().unwrap_or_default()
}

/// An example by its name, or null.
#[unsafe(no_mangle)]
pub extern "C" fn rr_open(name: *const c_char) -> *mut Map {
    let Some(s) = examples::text(word(name)).and_then(|t| Scene::read(&t).ok()) else { return std::ptr::null_mut() };
    // It lives as long as the program does.
    let Ok(w) = World::new(&s) else { return std::ptr::null_mut() };
    let w: &'static World = Box::leak(Box::new(w));
    Box::into_raw(Box::new(Map { s, w, probe: Probe::new(w) }))
}

/// Dimensions, then lower and upper corner, start and goal, each with three numbers.
#[unsafe(no_mangle)]
pub extern "C" fn rr_shape(m: &Map, out: *mut f64) -> i32 {
    let out = unsafe { std::slice::from_raw_parts_mut(out, 12) };
    for (k, p) in [m.w.lo, m.w.hi, m.w.start.q, m.w.goal.q].iter().enumerate() {
        out[3 * k..3 * k + 3].copy_from_slice(&[p.x, p.y, p.z]);
    }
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

/// The length of a path that passes the check, or infinity.
#[unsafe(no_mangle)]
pub extern "C" fn rr_judge(m: &Map, p: *const f64, n: usize) -> f64 {
    let v = judge(&m.s, &way(p, n));
    if v.ok { v.length } else { f64::INFINITY }
}

/// The length of a path after it was pulled tight, and the milliseconds that this took.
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
    let v = judge(&m.s, &q);
    if v.ok { v.length } else { f64::INFINITY }
}

/// Runs a planner of rrtisan on one thread for some milliseconds; the time of its first path goes to `first`.
#[unsafe(no_mangle)]
pub extern "C" fn rr_run(m: &Map, planner: *const c_char, seed: u64, limit: f64, first: &mut f64) -> f64 {
    let set = Settings {
        planner: word(planner).into(),
        seed,
        time_ms: Some(limit),
        samples: 20_000_000,
        stop_at_goal: false,
        post: "none".into(),
        threads: 1,
        ..Default::default()
    };
    let t = Instant::now();
    let r = run(&m.s, m.w, &set, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true);
    match r {
        Ok((r, _)) => {
            *first = r.counts.first_ms.unwrap_or(f64::INFINITY);
            if r.verdict.ok { r.verdict.length } else { f64::INFINITY }
        }
        Err(e) => {
            eprintln!("{e}");
            f64::INFINITY
        }
    }
}
