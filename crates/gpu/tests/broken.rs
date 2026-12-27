//! A run whose helper dies on the way goes on without it.
#![cfg(target_os = "linux")]

use rrtisan_engine::map::random::random;
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::{Settings, run};
use rrtisan_gpu::Helper;
use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

#[test]
fn a_run_outlives_its_helper() {
    // A real one that ends in the middle of the run.
    let script = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("short-lived");
    std::fs::write(&script, format!("#!/bin/sh\nexec timeout -s KILL 1 {}\n", env!("CARGO_BIN_EXE_rrtisan-gpu"))).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    rrtisan_gpu::helper(Helper::Program(script.to_str().unwrap().into()));
    if let Err(why) = rrtisan_gpu::look() {
        assert!(std::env::var_os("RRTISAN_CARD").is_none(), "{why}");
        return println!("no card: {why}");
    }
    let s = random("clutter", 7, 2500, 0.0).unwrap();
    let w = World::new(&s).unwrap();
    let set = Settings { planner: "apex-rrt-star".into(), time_ms: Some(1500.0), stop_at_goal: false, samples: 20_000_000, threads: 4, ..Settings::default() };
    let plan = || {
        let t = Instant::now();
        let clock = move || t.elapsed().as_secs_f64() * 1e3;
        let (r, _) = run(&s, &w, &set, false, &clock, &|_, _| true).unwrap();
        assert!(r.verdict.ok, "{:?}", r.verdict);
        (r, clock())
    };
    let (first, ms) = plan();
    // It took part, and nobody waited for it when it was gone.
    assert!(first.note.contains("and the graphics card, which failed"), "{}", first.note);
    assert!(ms < 1500.0 + 1500.0, "{ms} ms");
    // Then it rests, and the cores plan alone.
    let (second, ms) = plan();
    assert!(!second.note.contains("graphics card"), "{}", second.note);
    assert!(ms < 1500.0 + 500.0, "{ms} ms");
    assert!(rrtisan_gpu::look().unwrap_err().contains("has failed"));
}
