//! The experiments, against numbers that another program has computed.

use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::planner::Settings;
use rrtisan_engine::study::study;
use serde_json::{Value, json};

/// The scene of those numbers has a point as its vehicle.
fn scene(text: &str) -> Scene {
    let mut s = Scene::read(text).unwrap();
    s.vehicle.margin = 0.0;
    s
}

fn town() -> Scene {
    scene(include_str!("../../../examples/low-altitude-traffic.rrtmap"))
}

fn ask(s: &Scene, samples: usize, what: Value) -> Value {
    let set = Settings { planner: "apex-rrt-star".into(), samples, stop_at_goal: false, ..Default::default() };
    study(s, &set, &serde_json::from_value(what).unwrap(), &|| 0.0, &|_, _| true).unwrap()
}

fn near(v: &Value, x: f64, by: f64) {
    assert!((v.as_f64().unwrap() - x).abs() <= by, "{v} is not {x}");
}

#[test]
fn the_law_holds_at_every_contact_of_the_optimum() {
    let r = ask(&town(), 60_000, json!({ "what": "contacts" }));
    near(&r["cost"], 456.430510, 1e-6);
    // The path that a planner without contacts finds first is told as well. It has the same ends and costs more.
    let (first, path) = (r["first"].as_array().unwrap(), r["path"].as_array().unwrap());
    assert!(first.len() > 2 && first.first() == path.first() && first.last() == path.last() && first != path);
    let all = r["contacts"].as_array().unwrap();
    assert_eq!(all.len(), 13);
    for c in all {
        near(&c["before"], c["after"].as_f64().unwrap(), 1e-6);
        near(&c["along"][0], c["along"][1].as_f64().unwrap(), 1e-6);
        // Seen along the edge both ends lie on one circle, the path passes over the obstacle, and it bends toward it.
        let at = |v: &Value| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()];
        let (s, len) = (&c["section"], |v: [f64; 2]| v[0].hypot(v[1]));
        let (a, b) = (at(&s["before"]), at(&s["after"]));
        near(&json!(len(a)), len(b), 1e-6);
        assert!(a[1] > b[1] && a[0] + b[0] > 0.0, "{s}");
        let turn = |p: [f64; 2], q: [f64; 2]| p[0] * q[1] - p[1] * q[0];
        let mut f = [at(&s["faces"][0]), at(&s["faces"][1])];
        f.sort_by(|p, q| p[0].total_cmp(&q[0]));
        assert!(turn([-a[0], -a[1]], f[0]) > -1e-6 && turn(b, f[1]) < 1e-6, "{s}");
    }
}

#[test]
fn a_grid_of_times_loses_no_more_than_the_bound() {
    let r = ask(&town(), 60_000, json!({ "what": "steps", "most": 400 }));
    // 705 times the square of the step.
    near(&json!(r["trace"].as_f64().unwrap() / 8.0), 705.4, 0.5);
    let rows = r["rows"].as_array().unwrap();
    assert!(rows.len() > 50);
    // The bound leaves out what is of third order, which counts for the coarsest grids.
    for x in rows {
        assert!((-1e-6..x["bound"].as_f64().unwrap()).contains(&x["loss"].as_f64().unwrap()), "{x}");
    }
}

#[test]
fn the_search_ends_at_the_known_optima() {
    let sets = json!([["hill", "tower"], ["hill", "tower", "hall"], ["hill", "tower", "hall", "ship"]]);
    let r = ask(&town(), 20_000, json!({ "what": "search", "sets": sets, "bare": true, "most": 100_000 }));
    // Edges, length of the longest order, and cost.
    for (x, (edges, longest, cost)) in r["sets"].as_array().unwrap().iter().zip([(28, 5, 435.740), (36, 10, 451.062), (56, 13, 453.120)]) {
        assert_eq!((x["edges"].as_u64(), x["ruled"]["open"].as_array().unwrap().len()), (Some(edges), longest));
        assert_eq!(x["ruled"]["done"], true);
        near(&x["cost"], cost, 1e-3);
    }
    // Without the rule there is far more to do, and the last search is given up.
    let last = &r["sets"][2];
    assert!(last["bare"]["done"] == false && last["bare"]["problems"].as_u64() > last["ruled"]["problems"].as_u64());
    assert!(last["fitting"][3].as_f64().unwrap() > last["ruled"]["open"][3].as_f64().unwrap());
}

#[test]
fn a_changed_course_moves_the_contacts_as_another_program_says() {
    let s = scene(include_str!("../../../examples/air-corridor.rrtmap"));
    // A tight path that touches all thirteen drones, which is not the best one.
    let path: Value = serde_json::from_str(include_str!("corridor.json")).unwrap();
    let r = ask(&s, 1000, json!({ "what": "change", "path": path, "contact": 5, "by": [0.04, 0.23, -0.33], "from": 1.7936033 }));
    let moved = [0.1934, 0.4556, 0.6676, 1.0977, 0.7939, 0.3676, 0.3298, 0.2740, 0.2388, 0.1867, 0.1550, 0.1024, 0.0506];
    let bound = [16.4745, 20.3472, 25.1303, 31.0378, 28.8347, 25.9138, 20.9815, 16.9881, 13.7547, 11.1367, 9.0170, 7.3008, 5.9112];
    for (c, (m, b)) in r["contacts"].as_array().unwrap().iter().zip(moved.iter().zip(bound)) {
        near(&c["moved"], *m, 1e-3);
        near(&c["bound"], b, 0.02);
    }
    for (x, share) in r["intervals"].as_array().unwrap().iter().zip([2.5, 78.9, 88.4, 94.4, 98.9]) {
        near(&x["share"], share, 0.1);
    }
}

#[test]
fn rewiring_beats_the_rules_that_draw_straight_lines() {
    for s in
        [town(), Scene::read(include_str!("../../../examples/hooks.rrtmap")).unwrap(), Scene::read(include_str!("../../../examples/lanes.rrtmap")).unwrap()]
    {
        let r = ask(&s, 20_000, json!({ "what": "rules", "runs": 40, "tries": 500 }));
        let runs = r["runs"].as_array().unwrap();
        assert!(runs.len() > 30, "{} runs", runs.len());
        for x in runs {
            let c = |k: &str| x[k].as_f64().unwrap();
            assert!(
                c("tight") <= c("contracted") * (1.0 + 1e-6) && c("contracted") <= c("first") * (1.0 + 1e-9) && c("shortcut") <= c("first") * (1.0 + 1e-9),
                "{x}"
            );
        }
        // Equal orders have equal costs, so every order stands there once, the cheapest first.
        let costs: Vec<f64> = r["orders"].as_array().unwrap().iter().map(|o| o["cost"].as_f64().unwrap()).collect();
        assert!(costs.windows(2).all(|w| w[0] <= w[1]));
    }
}

#[test]
fn more_points_lose_less_and_the_action_has_one_valley() {
    let r = ask(&town(), 60_000, json!({ "what": "samples", "most": 10_000, "repeats": 40 }));
    let rows = r["rows"].as_array().unwrap();
    let m = |k: usize| rows[k]["middle"].as_f64().unwrap();
    // From a hundred to ten thousand by the power of -1/3: about a fifth.
    assert!((0.1..0.4).contains(&(m(rows.len() - 1) / m(0))), "{rows:?}");
    let r = ask(&town(), 60_000, json!({ "what": "action", "contact": 4 }));
    assert!(r["more"].as_array().unwrap().iter().flat_map(|r| r.as_array().unwrap()).all(|x| x.as_f64().unwrap() > -1e-9));
    // A flat map leaves only the time of a contact open.
    let lanes = Scene::read(include_str!("../../../examples/lanes.rrtmap")).unwrap();
    assert_eq!(ask(&lanes, 5000, json!({ "what": "action" }))["s"].as_array().unwrap().len(), 1);
    ask(&lanes, 5000, json!({ "what": "steps", "most": 100 }));
    ask(&lanes, 5000, json!({ "what": "change" }));
}

#[test]
fn weaving_comes_to_the_path() {
    let r = ask(&town(), 60_000, json!({ "what": "ways" }));
    let (turns, best) = (r["turns"].as_array().unwrap(), r["cost"].as_f64().unwrap());
    let cost = |v: &Value| v["cost"].as_f64().unwrap();
    // Every path is better than the one before, and the last one is the best.
    assert!(turns.is_sorted_by(|a, b| cost(a) > cost(b)) && cost(turns.last().unwrap()) <= best * (1.0 + 1e-6), "{best}");
    // The first draft of a stretch leaves out what the path has to go around, so it costs less. One that joins two paths may cost more.
    let less = turns.iter().filter(|t| cost(&t["rows"][0]) < cost(t)).count();
    assert!(2 * less > turns.len(), "{less} of {}", turns.len());
    for t in turns {
        let rows = t["rows"].as_array().unwrap();
        for x in rows {
            let ways = x["ways"].as_array().unwrap();
            assert!(x["right"].as_u64().unwrap() < ways.len() as u64);
            assert!((ways.iter().map(|w| w["share"].as_f64().unwrap()).sum::<f64>() - 1.0).abs() < 1e-9);
        }
    }
}

#[test]
fn what_cannot_be_asked_is_refused() {
    let s = Scene::read(include_str!("../../../examples/hooks.rrtmap")).unwrap();
    let set = Settings { samples: 5000, stop_at_goal: false, ..Default::default() };
    let no = |what: Value| study(&s, &set, &serde_json::from_value(what).unwrap(), &|| 0.0, &|_, _| true).err().unwrap();
    assert!(no(json!({ "what": "steps" })).contains("move"));
    assert!(no(json!({ "what": "rules", "runs": 0 })).contains("runs"));
    assert!(no(json!({ "what": "search", "sets": [["nobody"]] })).contains("nobody"));
    assert!(
        study(&town(), &set, &serde_json::from_value(json!({ "what": "action", "contact": 99 })).unwrap(), &|| 0.0, &|_, _| true)
            .err()
            .unwrap()
            .contains("contact")
    );
}
