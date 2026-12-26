//! The maps that come with rrtisan: every one can be read and flown through, and the pairs of the papers belong together.

use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::{Settings, run};

/// Every example by its name, from the folder, so that a new one is never left out.
fn all() -> Vec<(String, Scene)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut out = vec![];
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
        // The folder has planners of one's own as well.
        if f.extension().is_some_and(|e| e == "rrtmap") {
            let name = f.file_stem().unwrap().to_str().unwrap().to_string();
            out.push((name, Scene::read(&std::fs::read_to_string(&f).unwrap()).unwrap()));
        }
    }
    out
}

#[test]
fn every_example_has_a_way_through() {
    let maps = all();
    assert!(maps.len() >= 27, "{} maps", maps.len());
    for (name, s) in maps {
        let w = World::new(&s).unwrap();
        for planner in ["rrt-connect", "apex-rrt-star"] {
            let set = Settings { planner: planner.into(), samples: 50_000, ..Default::default() };
            let r = run(&s, &w, &set, false, &|| 0.0, &|_, _| true).unwrap().0;
            assert!(r.cost.is_some() && r.verdict.ok, "{name} {planner}: {:?}", r.verdict);
        }
    }
}

#[test]
fn what_was_built_on_a_map_of_a_paper_keeps_its_plan() {
    let maps = all();
    let mut pairs = 0;
    for (name, flat) in &maps {
        let Some((_, tall)) = maps.iter().find(|(n, _)| *n == format!("{name}-3d")) else { continue };
        pairs += 1;
        assert_eq!((flat.dim, tall.dim), (2, 3), "{name}");
        // The papers measure in pixels, with a point for a robot; a pixel became 0.2 m.
        assert_eq!((flat.vehicle.radius, flat.vehicle.margin), (0.0, 0.0), "{name}");
        for (a, b) in [(flat.start.0, tall.start.0), (flat.goal.0, tall.goal.0)] {
            assert!((a.x * 0.2 - b.x).abs() < 1e-3 && (a.y * 0.2 - b.y).abs() < 1e-3, "{name}: {a:?} {b:?}");
        }
        // Height is there to be used: the straight way over everything is closed, or it leads around or through something.
        let w = World::new(tall).unwrap();
        assert!(w.hits(w.start, w.goal, 0.0), "{name}: nothing is between the ends");
    }
    assert_eq!(pairs, 10);
}
