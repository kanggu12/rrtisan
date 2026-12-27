//! Equal settings give equal runs on every machine: every planner and its flight against hashes that are written down.

use rrtisan_engine::flight::fly::fly;
use rrtisan_engine::flight::physics::Wind;
use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::{PLANNERS, Settings, hash, refuses, run, stiff};

const MAPS: &[(&str, &str)] = &[
    ("clutter", include_str!("../../../examples/clutter.rrtmap")),
    ("forest", include_str!("../../../examples/forest.rrtmap")),
    ("city", include_str!("../../../examples/city.rrtmap")),
    ("lanes", include_str!("../../../examples/lanes.rrtmap")),
    ("low-altitude-traffic", include_str!("../../../examples/low-altitude-traffic.rrtmap")),
    ("maze", include_str!("../../../examples/maze.rrtmap")),
    ("drifting-clutter", include_str!("../../../examples/drifting-clutter.rrtmap")),
    // A point for a robot, as in the papers.
    ("slit", include_str!("../../../examples/slit.rrtmap")),
    // Bodies that taper, lean and span a gap.
    ("rubble-3d", include_str!("../../../examples/rubble-3d.rrtmap")),
    ("columns-3d", include_str!("../../../examples/columns-3d.rrtmap")),
];

/// One line for each run: the map, the planner, the hash of the run and that of its flight in wind. After the runs with sharp corners
/// come those with arcs, for the planners that have any.
fn told() -> String {
    let mut out = String::new();
    for (name, text) in MAPS {
        let s = Scene::read(text).unwrap();
        let w = World::new(&s).unwrap();
        let can = |arcs: bool| PLANNERS.iter().filter(move |p| !(arcs && stiff(p).is_some())).map(move |p| (p, arcs));
        for (p, turn) in can(false).chain(can(true)).filter(|(p, _)| refuses(p, &w).is_none()) {
            // The release plans with as many samples to see that its archives give the same (release.yml).
            let set = Settings { planner: p.id.into(), samples: 4000, stop_at_goal: false, turn, ..Default::default() };
            // The clock stands still: it must not have a say.
            let r = run(&s, &w, &set, false, &|| 0.0, &|_, _| true).unwrap().0;
            let wind = Wind { speed: 5.0, to: 137.5, gusts: 1.0, seed: 3 };
            // The last place, speed and attitude depend on every step before them.
            let f = fly(&s, &r.path, r.turn, wind).unwrap().map(|f| hash(f.track.last().unwrap().iter().chain([&f.jerk, &f.seconds]).map(|x| x.to_bits())));
            out += &format!("{name}{} {} {} {}\n", if turn { " arcs" } else { "" }, p.id, r.hash, f.unwrap_or("-".into()));
        }
    }
    out
}

#[test]
fn runs_and_flights_are_the_ones_that_are_written_down() {
    let now = told();
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/hashes.txt");
    if std::env::var_os("RRTISAN_WRITE_HASHES").is_some() {
        return std::fs::write(file, now).unwrap();
    }
    // A checkout may have changed the line ends.
    let then = std::fs::read_to_string(file).unwrap().replace('\r', "");
    let other: Vec<&str> = now.lines().filter(|l| !then.lines().any(|t| t == *l)).collect();
    assert!(other.is_empty() && now.lines().count() == then.lines().count(), "these differ from tests/hashes.txt:\n{}", other.join("\n"));
}
