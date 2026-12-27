//! One entry for everything that a program can ask of the server, the pages and scripts alike. The commands call the same
//! functions without it, so that equal maps and settings give equal runs in all three.
//!
//! A request is a JSON object with the name of the operation in `op`. The answer is JSON too, and the record of a
//! run follows as plain numbers, because it can have millions of them.

use crate::check::judge;
use crate::flight::fly::{Flight, fly};
use crate::flight::physics::Wind;
use crate::geometry::polygon::{Region, split, union, untangle};
use crate::map::scene::{Obstacle, Scene};
use crate::map::world::{Probe, TOUCH, World};
use crate::math::{Event, ev, v3};
use crate::planner::cycle::{Drill, drill};
use crate::planner::{Clock, Effort, Gain, Go, PLANNERS, Settings, Values, adopt, graph, machine, refuses, run, stiff};
use crate::rewire::arcs::Turn;
use crate::{geometry::hull, map::examples, map::image, map::random, record::table, rewire::taut};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default)]
pub struct Reply {
    pub json: Value,
    /// Arrays in the order in which `json.arrays` names them.
    pub arrays: Vec<Vec<f32>>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Ask {
    /// The list of planners, and the settings that they have if nothing is said.
    Planners {},
    /// The threads and the graphics card of this machine.
    Machine {},
    /// The example maps, or one of them.
    Examples {
        id: Option<String>,
    },
    /// Text of a map file, of either kind, to a map.
    Read {
        text: String,
    },
    /// A map to the text of its file.
    Write {
        map: Scene,
    },
    /// A map by chance.
    Random {
        kind: String,
        seed: u64,
        #[serde(default = "forty")]
        count: usize,
        #[serde(default)]
        moving: f64,
    },
    /// Results as a benchmark log of OMPL, for its statistics and Planner Arena.
    OmplLog(crate::record::log::Log),
    /// What the runs of several planners have in common, on one map or many, and a table of it for a paper.
    Table {
        maps: Vec<table::Field>,
        #[serde(default = "markdown")]
        form: table::Form,
        /// Averages in place of medians.
        #[serde(default)]
        mean: bool,
    },
    /// Mistakes of a map, the settings that suit it, and why some planners cannot take it.
    Inspect {
        map: Scene,
        #[serde(default)]
        settings: Settings,
    },
    Run {
        map: Scene,
        #[serde(default)]
        settings: Settings,
        #[serde(default)]
        trace: bool,
    },
    /// Checks a path from anywhere.
    Judge {
        map: Scene,
        path: Vec<Vec<f64>>,
        /// How sharp the vehicle can turn, if the path has an arc at every corner.
        #[serde(default)]
        turn: Option<Turn>,
    },
    /// Whether points and lines are free, as the planners test it.
    Free {
        map: Scene,
        lines: Vec<Vec<Vec<f64>>>,
    },
    /// Makes a run of a path from anywhere, checked and measured like the others, and improved if the settings say so.
    Adopt {
        map: Scene,
        path: Vec<Vec<f64>>,
        #[serde(default)]
        name: String,
        /// How long its planner took, and what else it tells of its search.
        #[serde(default)]
        ms: f64,
        #[serde(default)]
        samples: usize,
        #[serde(default)]
        nodes: usize,
        #[serde(default)]
        checks: u64,
        #[serde(default)]
        gains: Vec<Gain>,
        #[serde(default)]
        settings: Settings,
    },
    /// Pulls a path from anywhere tight.
    Tighten {
        map: Scene,
        path: Vec<Vec<f64>>,
    },
    /// A flight in which the obstacles change their course and the vehicle plans again.
    Drill {
        map: Scene,
        #[serde(default)]
        settings: Settings,
        #[serde(default)]
        drill: Drill,
    },
    /// One of the experiments behind ApexRRT*.
    Study {
        map: Scene,
        #[serde(default)]
        settings: Settings,
        study: crate::study::Study,
    },
    Fly {
        map: Scene,
        path: Vec<Vec<f64>>,
        #[serde(default)]
        turn: Option<Turn>,
        #[serde(default)]
        wind: Wind,
        /// Only what the flight came to, without its course.
        #[serde(default)]
        brief: bool,
    },
    Union {
        obstacles: Vec<Obstacle>,
    },
    /// The same shapes from outlines that do not cross themselves.
    Untangle {
        obstacles: Vec<Obstacle>,
    },
    /// The first obstacles without the area of the others, and the area that they have in common with them.
    Subtract {
        from: Vec<Obstacle>,
        cut: Vec<Obstacle>,
    },
    /// Corners and faces of the hull of points.
    Hull {
        points: Vec<[f64; 3]>,
    },
    /// Outlines of the dark areas of a picture whose gray values follow the request.
    Picture {
        width: usize,
        height: usize,
        #[serde(default = "half")]
        level: u8,
        #[serde(default = "pixel")]
        tolerance: f64,
    },
}

fn forty() -> usize {
    40
}

fn markdown() -> table::Form {
    table::Form::Markdown
}

fn half() -> u8 {
    128
}

fn pixel() -> f64 {
    1.0
}

/// Points as other programs give them: with or without a height, and with a time where obstacles move. A flat map has no
/// heights, so they are left out there.
pub fn points(map: &Scene, p: &[Vec<f64>]) -> Result<Vec<Event>, String> {
    let z = |z: f64| if map.dim == 3 { z } else { 0.0 };
    p.iter()
        .map(|q| match q[..] {
            [x, y] => Ok(ev(v3(x, y, 0.0), 0.0)),
            [x, y, h] => Ok(ev(v3(x, y, z(h)), 0.0)),
            [x, y, h, t] => Ok(ev(v3(x, y, z(h)), t)),
            _ => Err("a point of a path has two to four numbers".to_string()),
        })
        .collect()
}

/// Refuses what is no whole path: it leads from somewhere to somewhere, and forward in time where obstacles move.
pub fn whole(map: &Scene, p: &[Event]) -> Result<(), String> {
    if p.len() < 2 {
        return Err("a path has two points or more".into());
    }
    if map.moving() && p.windows(2).any(|w| w[1].t <= w[0].t) {
        return Err("on a map with moving obstacles every point of a path needs a time, as the last of four numbers, later than the one before".into());
    }
    Ok(())
}

/// Flies a path from anywhere, if it is one that can be flown.
pub fn flight(map: &Scene, p: &[Event], turn: Option<Turn>, wind: Wind) -> Result<Option<Flight>, String> {
    map.check()?;
    wind.check()?;
    turn.map_or(Ok(()), |t| t.check(map.moving()))?;
    whole(map, p)?;
    // Far outside there is nothing to fly past, only time to spend.
    let (lo, hi) = (map.area[0].0, map.area[1].0);
    let mid = (lo + hi) * 0.5;
    if p.iter().any(|e| (e.q - mid).len() > 2.0 * (hi - lo).len()) {
        return Err("the path leaves the map".into());
    }
    fly(map, p, turn, wind)
}

/// Whether each of these is free: a point where the vehicle can be, or a line or a whole path that it can take in the time that it has.
/// What only touches is free, as it is for the check of a path: the best paths do.
pub fn free(map: &Scene, w: &World, lines: &[Vec<Vec<f64>>]) -> Result<Vec<bool>, String> {
    let one = |l: &Vec<Vec<f64>>| {
        let p = points(map, l)?;
        if let [e] = p[..] {
            if map.moving() && l[0].len() < 4 {
                return Err("on a map with moving obstacles a point needs its time, as the last of four numbers".into());
            }
            return Ok(w.free_at(e, -TOUCH));
        }
        whole(map, &p)?;
        Ok(p.windows(2).all(|e| w.reachable(e[0], e[1])) && w.path_free(&p, -TOUCH))
    };
    lines.iter().map(one).collect()
}

/// An example as a list shows it.
fn example(id: &str) -> Result<(Value, Scene), String> {
    let text = examples::text(id).ok_or_else(|| format!("there is no example \"{id}\"; those are {}", examples::names().join(", ")))?;
    let s = Scene::read(&text)?;
    Ok((json!({ "id": id, "name": s.name, "dim": s.dim, "obstacles": s.obstacles.len(), "moving": s.moving() }), s))
}

fn out(p: &[Event]) -> Value {
    json!(p.iter().map(|e| [e.q.x, e.q.y, e.q.z, e.t]).collect::<Vec<_>>())
}

/// Flat outlines and upright bodies as regions; bodies from points have none.
fn regions(o: &[Obstacle]) -> Result<Vec<Region>, String> {
    o.iter().map(|o| o.region().ok_or_else(|| "only obstacles with an outline can be joined".to_string())).collect()
}

fn shapes(r: Vec<Region>) -> Value {
    json!(
        r.into_iter()
            .map(|r| if r.holes.is_empty() { json!({ "outline": r.outer }) } else { json!({ "outline": r.outer, "holes": r.holes }) })
            .collect::<Vec<_>>()
    )
}

/// An error of the reader of JSON in words for the one who asks, to whom the names of types of this program mean nothing.
pub fn plainly(e: &str) -> String {
    let mut s = e.replace("internally tagged enum Ask", "an object with the name of an operation in \"op\"");
    for (from, to) in [
        ("unknown variant", "unknown name"),
        ("variant identifier", "a name"),
        ("struct Scene with 11 elements", "a map"),
        ("struct Scene", "a map"),
        ("struct Settings", "an object with settings"),
        ("struct ", "an object with "),
    ] {
        s = s.replace(from, to);
    }
    // The kinds of numbers have names of their own there.
    let word = |w: &str| match w.trim_end_matches([',', ';', ')']) {
        "u8" | "u32" | "u64" | "usize" => Some("a whole number"),
        "f32" | "f64" => Some("a number"),
        _ => None,
    };
    s.split(' ')
        .map(|w| word(w).map_or(w.to_string(), |to| to.to_string() + w.trim_start_matches(|c: char| c.is_ascii_alphanumeric())))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Answers a request. `bytes` follow the request where an operation takes them.
pub fn call(text: &str, bytes: &[u8], clock: &Clock, go: &Go) -> Result<Reply, String> {
    let ask: Ask = serde_json::from_str(text).map_err(|e| format!("not a request: {}", plainly(&e.to_string())))?;
    let plain = |json: Value| Ok(Reply { json, arrays: Vec::new() });
    match ask {
        Ask::Planners {} => plain(json!({ "planners": PLANNERS, "settings": Settings::default() })),
        Ask::Machine {} => plain(json!(machine())),
        Ask::Examples { id: Some(id) } => plain(json!({ "map": example(&id)?.1 })),
        Ask::Examples { id: None } => plain(json!({ "examples": examples::names().iter().map(|n| Ok(example(n)?.0)).collect::<Result<Vec<_>, String>>()? })),
        Ask::Read { text } => plain(json!({ "map": Scene::read(&text)? })),
        Ask::Write { map } => {
            map.check()?;
            plain(json!({ "text": map.write() }))
        }
        Ask::OmplLog(l) => plain(json!({ "text": crate::record::log::log(&l) })),
        Ask::Table { maps, form, mean } => {
            let rows = |f: &table::Field| json!({ "map": f.0, "rows": f.1.iter().map(|p| table::Row::of(&p.1)).collect::<Vec<_>>(), "duels": table::duels(f) });
            plain(json!({ "text": table::text(&maps, form, mean), "maps": maps.iter().map(rows).collect::<Vec<_>>(), "over": table::over(&maps, mean) }))
        }
        Ask::Random { kind, seed, count, moving } => plain(json!({ "map": random::random(&kind, seed, count, moving)? })),
        Ask::Inspect { map, settings } => {
            let w = World::new(&map)?;
            let ends = [("start", w.start), ("goal", w.goal)];
            let blocked: Vec<&str> = ends.iter().filter(|e| !w.free_at(e.1, crate::map::world::MARGIN)).map(|e| e.0).collect();
            // What a planner cannot do comes from the map, and from what the vehicle is asked to do on it.
            let no = |p| refuses(p, &w).or_else(|| if settings.turn { stiff(p) } else { None });
            let refused: serde_json::Map<String, Value> = PLANNERS.iter().filter_map(|p| no(p).map(|r| (p.id.to_string(), json!(r)))).collect();
            plain(json!({
                "values": Values::of(&w, &settings)?,
                "blocked": blocked,
                "too_far": w.too_far(),
                "refused": refused,
                "moving": w.moving,
                "bodies": w.bodies.len(),
                "parts": w.parts.len(),
                "edges": w.bodies.iter().map(|b| b.edges.len()).sum::<usize>(),
                "floor": w.floor(),
                "open": crate::map::open::open(&w),
            }))
        }
        Ask::Run { map, settings, trace } => {
            let w = World::new(&map)?;
            let (r, t) = run(&map, &w, &settings, trace, clock, go)?;
            let mut json = json!({ "run": r });
            let mut arrays = Vec::new();
            if let Some(t) = t {
                // The search looks at a few of the lines of sight; the picture shows them all.
                let sights = if settings.planner == "visibility-graph" { graph::sights(&w) } else { Vec::new() };
                json["moments"] = json!(t.now);
                // Paths of the record: where each begins, its moment, cost and kind.
                let mut points = Vec::new();
                let mut list = Vec::new();
                for p in &t.paths {
                    list.push(json!([points.len() / 4, p.p.len(), p.at, p.cost, p.kind]));
                    points.extend(p.p.iter().flat_map(|e| [e.q.x as f32, e.q.y as f32, e.q.z as f32, e.t as f32]));
                }
                json["paths"] = json!(list);
                json["arrays"] = json!(["ends", "life", "samples", "sampled", "checks", "checked", "rings", "ringed", "points", "clocked", "sights"]);
                arrays =
                    vec![t.ends, t.life, t.samples, t.sampled, t.checks.into_inner(), t.checked.into_inner(), t.rings, t.ringed, points, t.clocked, sights];
            }
            Ok(Reply { json, arrays })
        }
        Ask::Judge { map, path: p, turn } => {
            map.check()?;
            turn.map_or(Ok(()), |t| t.check(map.moving()))?;
            plain(json!({ "verdict": judge(&map, &points(&map, &p)?, turn) }))
        }
        Ask::Free { map, lines } => plain(json!({ "free": free(&map, &World::new(&map)?, &lines)? })),
        Ask::Adopt { map, path: p, name, ms, samples, nodes, checks, gains, settings } => {
            // Only the improvement is still to come: what the search was told is not known here.
            let Settings { post, post_mode, epsilon, turn, turn_radius, turn_accel, .. } = settings;
            let set = Settings { planner: name, seed: 0, post, post_mode, epsilon, turn, turn_radius, turn_accel, ..Default::default() };
            let by = Effort { ms, samples, nodes, checks, gains };
            plain(json!({ "run": adopt(&map, &World::new(&map)?, points(&map, &p)?, set, by, clock, go)? }))
        }
        Ask::Tighten { map, path: p } => {
            let w = World::new(&map)?;
            let p = points(&map, &p)?;
            whole(&map, &p)?;
            if !w.path_free(&p, -crate::map::world::TOUCH) {
                return Err("the path is not free, so it cannot be pulled tight".into());
            }
            let probe = Probe::new(&w);
            let mut r = taut::Rewirer::new(&probe);
            let (mut q, mut o) = r.path(&p);
            // A tight path can still have a corner that a longer straight line leaves out.
            loop {
                let (x, y) = r.path(&q);
                if w.path_cost(&x) >= w.path_cost(&q) * (1.0 - 1e-9) {
                    break;
                }
                (q, o) = (x, y);
            }
            plain(
                json!({ "path": out(&q), "cost": w.path_cost(&q), "taut": o.taut, "gradient": if o.gradient.is_finite() { json!(o.gradient) } else { Value::Null }, "verdict": judge(&map, &q, None) }),
            )
        }
        Ask::Drill { map, settings, drill: d } => plain(json!({ "flown": drill(&map, &settings, &d, clock, go)? })),
        Ask::Study { map, settings, study } => plain(json!({ "study": crate::study::study(&map, &settings, &study, clock, go)? })),
        Ask::Fly { map, path: p, turn, wind, brief } => {
            let mut f = flight(&map, &points(&map, &p)?, turn, wind)?;
            if let Some(f) = f.as_mut().filter(|_| brief) {
                f.forget();
            }
            plain(json!({ "flight": f }))
        }
        Ask::Union { obstacles } => plain(json!({ "obstacles": shapes(union(&regions(&obstacles)?)) })),
        Ask::Untangle { obstacles } => {
            let mut all = Vec::new();
            for o in &obstacles {
                all.extend(untangle(&o.region().ok_or("only outlines can be untangled")?));
            }
            plain(json!({ "obstacles": shapes(all) }))
        }
        Ask::Subtract { from, cut } => {
            let [left, common] = split(&regions(&from)?, &regions(&cut)?);
            plain(json!({ "obstacles": shapes(left), "common": shapes(common) }))
        }
        Ask::Hull { points } => {
            let h = hull::hull(&points.iter().map(|p| v3(p[0], p[1], p[2])).collect::<Vec<_>>()).ok_or("the points enclose no volume")?;
            plain(json!({ "corners": h.verts, "faces": h.faces }))
        }
        Ask::Picture { width, height, level, tolerance } => {
            if width.checked_mul(height).is_none_or(|n| n != bytes.len() || n > 1 << 26) {
                return Err("the picture does not have the size that was given".into());
            }
            plain(json!({ "obstacles": shapes(image::trace(width, height, bytes, level, tolerance.max(0.1))?) }))
        }
    }
}

/// Request and answer as bytes: the length of the JSON, the JSON, and what follows it. The answer pads the JSON to
/// a multiple of four, then gives every array with its length in front. Errors are `{"error": ...}`.
pub fn call_bytes(input: &[u8], clock: &Clock, go: &Go) -> Vec<u8> {
    let parse = || -> Result<Reply, String> {
        let n = input.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("an empty request")?;
        let text = input.get(4..4 + n).and_then(|b| std::str::from_utf8(b).ok()).ok_or("a broken request")?;
        call(text, &input[4 + n..], clock, go)
    };
    let r = parse().unwrap_or_else(|e| Reply { json: json!({ "error": e }), arrays: Vec::new() });
    let mut text = r.json.to_string().into_bytes();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut out = Vec::with_capacity(8 + text.len() + r.arrays.iter().map(|a| 4 + a.len() * 4).sum::<usize>());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text);
    for a in &r.arrays {
        out.extend((a.len() as u32).to_le_bytes());
        out.extend(a.iter().flat_map(|x| x.to_le_bytes()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(v: Value) -> Result<Reply, String> {
        call(&v.to_string(), &[], &|| 0.0, &|_, _| true)
    }

    #[test]
    fn a_run_through_the_api() {
        let map = json!({ "format": "rrtmap", "version": 1, "dim": 2, "area": [[0, 0], [10, 10]], "start": [1, 1], "goal": [9, 9],
            "obstacles": [{ "outline": [[4, 0], [6, 0], [6, 7], [4, 7]] }] });
        let r = ask(json!({ "op": "run", "map": map, "settings": { "planner": "rrt-star", "samples": 500, "stop_at_goal": false }, "trace": true })).unwrap();
        assert_eq!(r.json["run"]["verdict"]["ok"], true);
        assert_eq!(r.arrays.len(), r.json["arrays"].as_array().unwrap().len());
        assert_eq!(r.arrays[0].len() / 8, r.arrays[1].len() / 3);
        let i = ask(json!({ "op": "inspect", "map": map })).unwrap().json;
        assert_eq!(i["refused"]["sipp"], "SIPP needs moving obstacles");
        assert_eq!(i["values"]["step"], 0.5);
        assert!(ask(json!({ "op": "run", "map": map, "settings": { "planer": "rrt" } })).err().unwrap().contains("planer"));
        assert!(ask(json!({ "op": "fly", "map": map, "path": r.json["run"]["path"] })).unwrap().json["flight"]["seconds"].as_f64().unwrap() > 0.5);
    }

    #[test]
    fn the_whole_visibility_graph_comes_with_the_record() {
        let map = json!({ "format": "rrtmap", "version": 1, "dim": 2, "area": [[0, 0], [10, 10]], "start": [1, 5], "goal": [9, 5],
            "obstacles": [{ "outline": [[4, 4], [6, 4], [6, 6], [4, 6]] }] });
        let lines = |planner: &str| {
            let r = ask(json!({ "op": "run", "map": map, "settings": { "planner": planner }, "trace": true })).unwrap();
            let i = r.json["arrays"].as_array().unwrap().iter().position(|a| a == "sights").unwrap();
            r.arrays[i].len() / 8
        };
        // Two lines from each end to the corners on its side, and the four sides of the square.
        assert_eq!(lines("visibility-graph"), 8);
        assert_eq!(lines("rrt"), 0);
    }

    #[test]
    fn examples_are_listed_and_given() {
        let all = ask(json!({ "op": "examples" })).unwrap().json["examples"].as_array().unwrap().clone();
        assert!(all.iter().any(|e| e["id"] == "city" && e["name"] == "City crossing" && e["moving"] == true && e["dim"] == 3), "{all:?}");
        assert_eq!(ask(json!({ "op": "examples", "id": "city" })).unwrap().json["map"]["name"], "City crossing");
        assert!(ask(json!({ "op": "examples", "id": "nowhere" })).err().unwrap().contains("city"));
        // The pages take the usual settings from here, to name the others.
        assert_eq!(ask(json!({ "op": "planners" })).unwrap().json["settings"]["post_mode"], "repeat");
    }

    /// A square in the middle that is 2 wide, with a robot of radius 0.5 around it.
    fn square() -> Value {
        json!({ "format": "rrtmap", "version": 1, "dim": 2, "area": [[0, 0], [10, 10]], "start": [1, 5], "goal": [9, 5],
            "vehicle": { "radius": 0.5, "margin": 0.0, "speed": 1.0, "accel": 1.0 }, "obstacles": [{ "outline": [[4, 4], [6, 4], [6, 6], [4, 6]] }] })
    }

    #[test]
    fn lines_are_tested_as_the_planners_do_it() {
        let lines = json!([[[1, 5], [9, 5]], [[1, 3.499], [9, 3.499]], [[1, 3.501], [9, 3.501]], [[5, 5]], [[1, 1]], [[1, 5], [1, 1], [9, 1], [9, 5]]]);
        assert_eq!(ask(json!({ "op": "free", "map": square(), "lines": lines })).unwrap().json["free"], json!([false, true, false, false, true, true]));
        assert!(ask(json!({ "op": "free", "map": square(), "lines": [[]] })).is_err());
    }

    #[test]
    fn a_path_from_outside_keeps_what_is_known_of_its_search() {
        let far = json!([[1, 5], [1, 1], [9, 1], [9, 5]]);
        let r = ask(
            json!({ "op": "adopt", "map": square(), "path": far, "name": "Mine", "ms": 7, "samples": 90, "checks": 30, "gains": [{ "samples": 5, "ms": 2, "cost": 20 }] }),
        );
        let r = r.unwrap().json["run"].clone();
        assert_eq!((&r["counts"]["first_ms"], &r["counts"]["samples"], &r["counts"]["post_ms"]), (&json!(2.0), &json!(90), &json!(0.0)));
        assert_eq!(r["gains"].as_array().unwrap().iter().map(|g| g["cost"].as_f64().unwrap()).collect::<Vec<_>>(), [20.0, 16.0]);
        // Improved it is shorter, and the one from before is there as well.
        let q = ask(json!({ "op": "adopt", "map": square(), "path": far, "settings": { "post": "contact" } })).unwrap().json["run"].clone();
        assert!(q["cost"].as_f64().unwrap() < 9.0 && q["verdict"]["ok"] == true && q["raw"].as_array().unwrap().len() == 4, "{q}");
        // One through the square stays what it is.
        let q = ask(json!({ "op": "adopt", "map": square(), "path": [[1, 5], [9, 5]], "settings": { "post": "contact" } })).unwrap().json["run"].clone();
        assert!(q["verdict"]["ok"] == false && q["cost"] == 8.0, "{q}");
    }

    #[test]
    fn an_outline_that_crosses_itself_is_untangled() {
        let tie = json!([{ "outline": [[0, 0], [4, 4], [4, 0], [0, 4]] }]);
        assert_eq!(ask(json!({ "op": "untangle", "obstacles": tie })).unwrap().json["obstacles"].as_array().unwrap().len(), 2);
        // The holes stay, also where the outline crosses itself.
        let holed = json!([{ "outline": [[0, 0], [9, 9], [9, 0], [0, 9]], "holes": [[[1, 4], [2, 4], [2, 5], [1, 5]]] }]);
        let r = ask(json!({ "op": "untangle", "obstacles": holed })).unwrap().json;
        assert_eq!(r["obstacles"].as_array().unwrap().iter().filter(|o| o["holes"].is_array()).count(), 1);
        assert!(ask(json!({ "op": "untangle", "obstacles": [{ "points": [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]] }] })).is_err());
    }

    #[test]
    fn outlines_join_and_part() {
        let bar = |x: f64| json!({ "outline": [[x, 0], [x + 4.0, 0], [x + 4.0, 2], [x, 2]] });
        assert_eq!(ask(json!({ "op": "union", "obstacles": [bar(0.0), bar(3.0)] })).unwrap().json["obstacles"].as_array().unwrap().len(), 1);
        assert_eq!(
            ask(json!({ "op": "subtract", "from": [bar(0.0)], "cut": [{ "outline": [[1, -1], [2, -1], [2, 3], [1, 3]] }] })).unwrap().json["obstacles"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
}
