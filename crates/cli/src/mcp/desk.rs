//! What the tools do. Each is a thin layer over the engine, which commands and pages use in the same way, so equal maps and
//! settings give equal runs here too.
//!
//! Maps and runs stay on a desk under short names, so that an agent does not have to repeat a list of points to use it again.

use super::{Tell, Wanted, text, tools};
use crate::drill::Tally;
use crate::wind::{Storm, storm};
use crate::{alone, api, counts, read_map, seeds, with_margin};
use rrtisan_engine::check::blocked;
use rrtisan_engine::flight::fly::Flight;
use rrtisan_engine::flight::physics::Wind;
use rrtisan_engine::map::examples;
use rrtisan_engine::map::scene::{Pt, Scene};
use rrtisan_engine::map::world::World;
use rrtisan_engine::math::{Event, v3};
use rrtisan_engine::planner::cycle::{Drill, drill};
use rrtisan_engine::planner::{Effort, PLANNERS, Run, Settings, adopt, info, refuses, run, stiff, threads};
use rrtisan_engine::record::log::Line;
use rrtisan_engine::record::table::{Row, over};
use rrtisan_engine::rewire::arcs::Turn;
use rrtisan_engine::rewire::exact::each;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// How many maps and how many runs stay. The oldest go first.
const KEPT: usize = 200;
/// How many obstacles all of those maps may have together, which bounds the memory.
const BODIES: usize = 100_000;
/// Maps of one comparison.
const FIELDS: usize = 100;
/// Runs of one comparison: enough for a table of a paper, and not for a day.
const RUNS: usize = 20_000;
/// A run that took longer than this many milliseconds is not made once more only to be shown.
const AGAIN: f64 = 5000.0;

/// A run with the map that it is on.
struct Flown {
    map: String,
    scene: Arc<Scene>,
    run: Run,
    /// What its planner is called.
    by: String,
}

#[derive(Default)]
struct Held {
    maps: Vec<(String, Arc<Scene>)>,
    runs: Vec<(String, Arc<Flown>)>,
    /// How many there have been: no name comes twice.
    count: [usize; 2],
}

pub struct Desk {
    /// Whether the tools may read and write files.
    pub files: bool,
    /// Where the server of the pages is; without it this program is that server.
    at: Option<String>,
    held: Mutex<Held>,
}

type Told = Result<Vec<Value>, String>;

impl Desk {
    /// `at` counts only for a desk with files, which is a program of its own beside the server.
    pub fn new(files: bool, at: Option<String>) -> Desk {
        let at = files.then(|| at.unwrap_or_else(crate::page::usual));
        Desk { files, at, held: Mutex::default() }
    }

    pub fn call(&self, name: &str, mut args: Map<String, Value>, tell: &Tell, wanted: &Wanted) -> Told {
        args.values_mut().for_each(whole);
        let a = Args { name, args };
        let out = match name {
            "list_maps" => self.maps(a.read::<Nothing>()?),
            "describe_map" => self.describe_map(a.read()?),
            "make_map" => self.make_map(a.read()?),
            "change_map" => self.change_map(a.read()?),
            "save_map" => self.save_map(a.read()?),
            "list_planners" => self.planners(a.read()?),
            "plan" => self.plan(a.read()?, tell, wanted),
            "describe_run" => self.describe_run(a.read()?),
            "check_path" => self.check_path(a.read()?, wanted),
            "are_free" => self.are_free(a.read()?),
            "compare" => self.compare(a.read()?, tell, wanted),
            "fly" => self.fly(a.read()?),
            "fly_in_wind" => self.wind(a.read()?, tell, wanted),
            "replan" => self.replan(a.read()?, tell, wanted),
            "study" => self.study(a.read()?, tell, wanted),
            "see_page" => return self.see(a.read()?),
            "show_on_page" => return self.show(a.read()?),
            _ => Err(format!("there is no tool {name}")),
        }?;
        Ok(vec![text(&out.to_string())])
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        // A call that broke has left the lists as they were.
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keeps a map and gives its name. One that is there already has one.
    fn keep(&self, s: Scene) -> (String, Arc<Scene>) {
        if let Some(id) = examples::names().into_iter().find(|id| example(id).is_some_and(|e| e == s)) {
            return (id, Arc::new(s));
        }
        let mut h = self.held();
        if let Some((n, s)) = h.maps.iter().find(|m| *m.1 == s) {
            return (n.clone(), s.clone());
        }
        h.count[0] += 1;
        let one = (format!("m{}", h.count[0]), Arc::new(s));
        h.maps.push(one.clone());
        // The newest one stays, however large it is.
        while h.maps.len() > KEPT || h.maps.len() > 1 && h.maps.iter().map(|m| m.1.obstacles.len()).sum::<usize>() > BODIES {
            h.maps.remove(0);
        }
        one
    }

    fn keep_run(&self, f: Flown) -> (String, Arc<Flown>) {
        let mut h = self.held();
        h.count[1] += 1;
        let one = (format!("r{}", h.count[1]), Arc::new(f));
        h.runs.push(one.clone());
        if h.runs.len() > KEPT {
            h.runs.remove(0);
        }
        one
    }

    /// The map that a name means, and the name that it has here.
    fn map(&self, name: &str) -> Result<(String, Arc<Scene>), String> {
        let name = name.trim();
        if let Some(m) = self.held().maps.iter().find(|m| m.0 == name) {
            return Ok(m.clone());
        }
        if name == "page" {
            let v = self.page(&json!({ "do": "see" }))?;
            return self.keep_seen(&v["map"]);
        }
        if gone(name, 'm') {
            return Err(format!("{name} is not here (any more); list_maps has the names"));
        }
        if self.files {
            // The standard input is the line to the agent itself, and a device has no end.
            let is = std::fs::metadata(name).ok();
            if name == "-" || is.as_ref().is_some_and(|f| !f.is_file()) {
                return Err(format!("{name} is no file with a map"));
            }
            // What is no map may be of any size.
            if is.is_some_and(|f| f.len() > super::MOST) {
                return Err(format!("{name} is larger than {} MB", super::MOST >> 20));
            }
            // A file goes before an example of the same name, as with the commands.
            let s = read_map(Path::new(name)).map_err(|e| format!("{e}. Maps made here have names such as m1, and page is the one on the open page"))?;
            return Ok(self.keep(s));
        }
        example(name)
            .map(|s| (name.to_string(), Arc::new(s)))
            .ok_or_else(|| format!("there is no map \"{name}\"; list_maps has the names, and the examples are {}", examples::names().join(", ")))
    }

    fn keep_seen(&self, map: &Value) -> Result<(String, Arc<Scene>), String> {
        Scene::read(&map.to_string()).map(|s| self.keep(s)).map_err(|e| format!("the map on the page: {e}"))
    }

    fn run(&self, name: &str) -> Result<(String, Arc<Flown>), String> {
        let name = name.trim();
        if name == "page" {
            let v = self.page(&json!({ "do": "see" }))?;
            return self.keep_shown(&v)?.ok_or_else(|| "the page shows no run now".into());
        }
        self.held().runs.iter().find(|r| r.0 == name).cloned().ok_or_else(|| match gone(name, 'r') {
            true => format!("{name} is not here (any more); list_maps has the names"),
            false => format!("\"{name}\" is no name of a run; plan and check_path give names such as r1, and page is the one on the open page"),
        })
    }

    /// The run that the page shows. It comes with the map that it was planned on, which may have changed since.
    fn keep_shown(&self, v: &Value) -> Result<Option<(String, Arc<Flown>)>, String> {
        #[derive(Deserialize)]
        struct Seen {
            map: Value,
            path: Vec<Vec<f64>>,
            by: String,
            turn: Option<Turn>,
            #[serde(default)]
            ms: f64,
            /// These are there for a run that was planned on the page.
            settings: Option<Settings>,
            hash: Option<String>,
            #[serde(default)]
            samples: usize,
            first_ms: Option<f64>,
        }
        let Some(r) = v.get("run").filter(|r| !r.is_null()) else { return Ok(None) };
        let r: Seen = serde_json::from_value(r.clone()).map_err(|e| format!("the run on the page: {e}"))?;
        let (map, scene) = self.keep_seen(&r.map)?;
        let path = api::points(&scene, &r.path)?;
        // The same run once more keeps the name that it has.
        let same = |f: &Flown| {
            f.map == map
                && f.run.path == path
                && f.run.turn == r.turn
                && r.settings.as_ref().map_or(f.by == r.by, |s| (&s.planner, s.seed) == (&f.run.settings.planner, f.run.settings.seed))
        };
        if let Some(had) = self.held().runs.iter().find(|h| same(&h.1)) {
            return Ok(Some(had.clone()));
        }
        let mut run = adopted(&scene, path, r.turn, r.by.clone(), None, r.ms, &|| true)?;
        if let Some(set) = r.settings {
            (run.settings, run.counts.samples, run.counts.first_ms) = (set, r.samples, r.first_ms);
            run.hash = r.hash.unwrap_or(run.hash);
        }
        Ok(Some(self.keep_run(Flown { map, scene, run, by: r.by })))
    }

    /// Asks the page that is open.
    fn page(&self, ask: &Value) -> Result<Value, String> {
        match &self.at {
            None => crate::page::ask(ask),
            Some(at) => crate::page::ask_at(at, ask),
        }
    }

    fn maps(&self, _: Nothing) -> Result<Value, String> {
        let one = |id: &str, s: &Scene| {
            let moving = s.obstacles.iter().filter(|o| o.motion.is_some()).count();
            json!({ "map": id, "name": s.name, "dim": s.dim, "obstacles": s.obstacles.len(), "moving": moving })
        };
        let list: Vec<Value> = examples::names().iter().filter_map(|id| Some(one(id, &example(id)?))).collect();
        let h = self.held();
        let mine: Vec<Value> = h.maps.iter().map(|(n, s)| one(n, s)).collect();
        let runs: Vec<Value> = h
            .runs
            .iter()
            .map(|(n, r)| json!({ "run": n, "map": r.map, "planner": r.by, "cost": r.run.cost.filter(|_| r.run.verdict.ok).map(short) }))
            .collect();
        Ok(json!({ "examples": list, "made_here": mine, "runs": runs }))
    }

    fn describe_map(&self, a: DescribeMap) -> Result<Value, String> {
        let (name, s) = self.map(&a.map)?;
        let v = ask(&json!({ "op": "inspect", "map": &*s }), &|_, _| true)?;
        let refused: Map<String, Value> = v["refused"].as_object().cloned().unwrap_or_default();
        let mut out = json!({
            "map": name, "name": s.name, "dim": s.dim, "area": place(&s, &s.area), "start": place(&s, &[s.start])[0], "goal": place(&s, &[s.goal])[0],
            "vehicle": s.vehicle, "obstacles": s.obstacles.len(), "moving": s.obstacles.iter().filter(|o| o.motion.is_some()).count(),
            "no_path_can_cost_less_than": v["floor"], "open": v["open"],
            "usual_turn": if s.moving() { json!({ "accel": v["values"]["turn_accel"] }) } else { json!({ "radius": v["values"]["turn_radius"] }) },
        });
        if let Some(t) = s.duration {
            out["duration"] = t.into();
        }
        if !s.note.is_empty() {
            out["note"] = s.note.clone().into();
        }
        // Only what is wrong is worth a word.
        if v["blocked"].as_array().is_some_and(|b| !b.is_empty()) {
            out["in_an_obstacle_or_too_close_to_one"] = v["blocked"].clone();
        }
        if !v["too_far"].is_null() {
            out["seconds_needed_at_top_speed"] = v["too_far"].clone();
        }
        if !refused.is_empty() {
            out["planners_that_cannot_take_it"] = refused.into();
        }
        if a.obstacles.unwrap_or(true) {
            // As the file has them, each with the number by which the other tools know it.
            let file = serde_json::to_value(&*s).map_err(|e| e.to_string())?;
            let all = file["obstacles"].as_array().cloned().unwrap_or_default();
            let (from, count) = (a.from.unwrap_or(0), a.count.unwrap_or(20));
            let some: Vec<Value> = all
                .into_iter()
                .enumerate()
                .skip(from)
                .take(count)
                .map(|(i, o)| {
                    let mut with = json!({ "index": i });
                    if s.obstacles[i].name.is_empty() {
                        with["called"] = called(&s, i).into();
                    }
                    if let Some((w, o)) = with.as_object_mut().zip(o.as_object()) {
                        w.extend(o.clone());
                    }
                    with
                })
                .collect();
            if from + some.len() < s.obstacles.len() {
                out["next"] = (from + some.len()).into();
            }
            out["list"] = some.into();
        }
        Ok(brief(out))
    }

    fn make_map(&self, a: MakeMap) -> Result<Value, String> {
        let mut s = match (a.random, a.map, a.text) {
            (Some(r), None, None) => rrtisan_engine::map::random::random(&r.kind, r.seed.unwrap_or(1), r.count.unwrap_or(40), r.moving.unwrap_or(0.0))?,
            (None, Some(m), None) => scene(&Value::Object(m))?,
            (None, None, Some(t)) => Scene::read(&t)?,
            _ => return Err("give one of random, map and text".into()),
        };
        s.name = a.name.unwrap_or(s.name);
        self.made(s)
    }

    /// Keeps a new map and says what an agent would ask next.
    fn made(&self, s: Scene) -> Result<Value, String> {
        s.check()?;
        let (name, _) = self.keep(s);
        self.describe_map(DescribeMap { map: name, obstacles: Some(false), from: None, count: None })
    }

    fn change_map(&self, a: ChangeMap) -> Result<Value, String> {
        let (_, s) = self.map(&a.map)?;
        let mut v = serde_json::to_value(&*s).map_err(|e| e.to_string())?;
        for (k, x) in [
            ("name", a.name.map(Value::from)),
            ("start", a.start.map(Value::from)),
            ("goal", a.goal.map(Value::from)),
            ("duration", a.duration.map(Value::from)),
        ] {
            if let Some(x) = x {
                v[k] = x;
            }
        }
        for (k, x) in a.vehicle {
            v["vehicle"][k] = x;
        }
        // By its index or by what it is called, among the obstacles as they are before anything changes.
        let find = |w: &Value| find(&s, w);
        let list = v["obstacles"].as_array_mut().ok_or("the map has no list of obstacles")?;
        for mut c in a.change {
            let i = find(&c.remove("which").unwrap_or_default())?;
            for (k, x) in c {
                match list[i].as_object_mut() {
                    Some(o) if x.is_null() => _ = o.remove(&k),
                    Some(o) => _ = o.insert(k, x),
                    None => {}
                }
            }
        }
        for m in a.moves {
            shift(&mut list[find(&m.which)?], &m.by)?;
        }
        let mut gone: Vec<usize> = a.remove.iter().map(find).collect::<Result<_, _>>()?;
        gone.sort_unstable();
        gone.dedup();
        for i in gone.into_iter().rev() {
            list.remove(i);
        }
        list.extend(a.add.into_iter().map(Value::Object));
        self.made(scene(&v)?)
    }

    fn save_map(&self, a: SaveMap) -> Result<Value, String> {
        let (name, s) = self.map(&a.map)?;
        // Never over a file that is there: what was in it may be nowhere else.
        crate::page::fresh(&a.file, s.write().as_bytes())?;
        // Where it lies, whatever folder the agent thinks that it is in.
        let at = std::fs::canonicalize(&a.file).unwrap_or(a.file);
        Ok(json!({ "map": name, "file": at.display().to_string() }))
    }

    fn planners(&self, a: ListPlanners) -> Result<Value, String> {
        let w = a.map.map(|m| self.map(&m)).transpose()?.map(|(_, s)| World::new(&s)).transpose()?;
        let one = |p: &rrtisan_engine::planner::Info| {
            // The seed is no setting here: tools that need one take it beside them.
            let uses: Vec<&str> = p.uses.iter().copied().filter(|&k| k != "seed").collect();
            let mut v = json!({ "id": p.id, "name": p.name, "source": p.source, "how": p.idea, "settings": uses, "random": p.uses.contains(&"seed"), "turns": stiff(p).is_none() });
            if let Some(why) = w.as_ref().and_then(|w| refuses(p, w)) {
                v["cannot"] = why.into();
            }
            v
        };
        let usual = serde_json::to_value(Settings::default()).map_err(|e| e.to_string())?;
        let mean: Map<String, Value> = tools::SETTINGS
            .iter()
            .map(|(k, what)| {
                // Here a run goes on after its first path, as on the pages.
                let x = if *k == "stop_at_goal" { &Value::Bool(false) } else { &usual[*k] };
                let usually = match (*k, x.is_null()) {
                    ("time_ms", _) => "usually there is no such limit".into(),
                    (_, true) => "usually chosen from the map".into(),
                    _ => format!("usually {x}"),
                };
                (k.to_string(), format!("{what}; {usually}").into())
            })
            .collect();
        Ok(json!({ "planners": PLANNERS.iter().map(one).collect::<Vec<_>>(), "settings": mean, "machine": rrtisan_engine::planner::machine() }))
    }

    fn plan(&self, a: Plan, tell: &Tell, wanted: &Wanted) -> Result<Value, String> {
        let (map, scene) = self.map(&a.map)?;
        let id = crate::planner(a.planner.as_deref().unwrap_or("apex-rrt-star"))?;
        let w = World::new(&scene)?;
        info(&id).and_then(|p| refuses(p, &w)).map_or(Ok(()), Err)?;
        let set = settings(&id, a.seed.unwrap_or(1), &a.settings, w.moving)?;
        let t = Instant::now();
        let ms = || t.elapsed().as_secs_f64() * 1e3;
        let go = |samples: usize, best: f64| {
            let share = (samples as f64 / set.samples as f64).max(set.time_ms.map_or(0.0, |m| ms() / m));
            tell(share.min(1.0), &if best.is_finite() { format!("best cost {best:.6}") } else { "no path yet".into() });
            wanted()
        };
        let run = run(&scene, &w, &set, false, &ms, &go)?.0;
        let by = info(&id).map_or(id.as_str(), |p| p.name).to_string();
        let (name, f) = self.keep_run(Flown { map, scene, run, by });
        Ok(summary(&name, &f))
    }

    fn describe_run(&self, a: DescribeRun) -> Result<Value, String> {
        let (name, f) = self.run(&a.run)?;
        let mut out = summary(&name, &f);
        let r = &f.run;
        let curve = a.curve && !r.curve.is_empty();
        let p = if curve { &r.curve } else { &r.path };
        let (from, count) = (a.from.unwrap_or(0), a.count.unwrap_or(200));
        out[if curve { "curve" } else { "path" }] = way(&f.scene, p.iter().skip(from).take(count));
        if from.saturating_add(count) < p.len() {
            out["next"] = (from + count).into();
        }
        if let Some(i) = r.verdict.nearest {
            out["closest_to"] = json!({ "obstacle": i, "called": called(&f.scene, i), "segment": r.verdict.at.floor() });
        }
        if a.gains {
            out["gains"] = r.gains.iter().map(|g| json!({ "samples": g.samples, "ms": short(g.ms), "cost": short(g.cost) })).collect();
        }
        Ok(out)
    }

    fn check_path(&self, a: CheckPath, wanted: &Wanted) -> Result<Value, String> {
        let (map, scene, path, turn, by) = match (a.run, a.map, a.path) {
            (Some(r), on, None) => {
                let (name, f) = self.run(&r)?;
                // On its own map, or on another one: what becomes of the path if something changes.
                let (map, scene) = on.map(|m| self.map(&m)).transpose()?.unwrap_or((f.map.clone(), f.scene.clone()));
                if scene.moving() && !f.scene.moving() {
                    return Err(format!("the path of {name} has no times, and on {map} obstacles move; give the path with a time at each point"));
                }
                let by = a.name.unwrap_or_else(|| if f.by.ends_with(')') { f.by.clone() } else { format!("{} ({name})", f.by) });
                (map, scene, f.run.path.clone(), a.turn.or(f.run.turn), by)
            }
            (None, Some(m), Some(p)) => {
                let (map, scene) = self.map(&m)?;
                let path = points(&scene, &p)?;
                (map, scene, path, a.turn, a.name.unwrap_or("path".into()))
            }
            _ => return Err("give a run, a run with another map, or a path with its map".into()),
        };
        let improve = a.improve.is_some();
        let run = adopted(&scene, path, turn, by.clone(), a.improve, 0.0, wanted)?;
        let (name, f) = self.keep_run(Flown { map, scene, run, by });
        let mut out = summary(&name, &f);
        if improve {
            // Nothing in the numbers says by itself that nothing came of it.
            let before = Some(&f.run.raw).filter(|raw| !raw.is_empty() && **raw != f.run.path);
            out["improved"] = before.is_some().into();
            if let Some(raw) = before {
                out["cost_before"] = short(cost(&f.scene, raw));
                out["corners_before"] = raw.len().saturating_sub(2).into();
            }
        }
        Ok(out)
    }

    fn are_free(&self, a: AreFree) -> Result<Value, String> {
        let (_, s) = self.map(&a.map)?;
        let free = api::free(&s, &World::new(&s)?, &a.lines)?;
        let mut out = json!({ "free": free });
        // What is in the way is the next question.
        let mut why = Vec::new();
        for (k, l) in a.lines.iter().enumerate().filter(|(k, _)| !free[*k]) {
            let p = points(&s, l)?;
            why.push(match blocked(&s, &p) {
                Some((i, at)) => json!({ "line": k, "obstacle": i, "called": called(&s, i), "at": way(&s, std::iter::once(&at))[0] }),
                None => json!({ "line": k, "why": "it leaves the area, comes too close to the ground, or needs more than the top speed" }),
            });
        }
        if !why.is_empty() {
            out["blocked"] = why.into();
        }
        Ok(brief(out))
    }

    fn compare(&self, a: Compare, tell: &Tell, wanted: &Wanted) -> Result<Value, String> {
        let range = seeds(a.first_seed.unwrap_or(1), many(a.seeds, "seeds")?)?;
        let named: Vec<String> = a.planners.unwrap_or_default().iter().map(|p| crate::planner(p)).collect::<Result<_, _>>()?;
        // A map that is named twice has the same runs twice.
        let mut names: Vec<&str> = Vec::new();
        for m in &a.maps {
            if !names.contains(&m.trim()) {
                names.push(m.trim());
            }
            if names.len() > FIELDS {
                return Err(format!("one comparison has at most {FIELDS} maps"));
            }
        }
        if names.is_empty() {
            return Err("give at least one map".into());
        }
        let maps = names.iter().map(|m| self.map(m)).collect::<Result<Vec<_>, _>>()?;
        let worlds = maps.iter().map(|(n, s)| World::new(s).map_err(|e| format!("{n}: {e}"))).collect::<Result<Vec<_>, _>>()?;
        // Every row: its map and its settings, without the seed.
        let mut rows: Vec<(usize, Settings)> = Vec::new();
        for (i, w) in worlds.iter().enumerate() {
            let turn = a.settings.get("turn") == Some(&Value::Bool(true));
            let all: Vec<&str> = PLANNERS.iter().filter(|p| refuses(p, w).is_none() && !(turn && stiff(p).is_some())).map(|p| p.id).collect();
            for id in if named.is_empty() { all } else { named.iter().map(String::as_str).collect() } {
                info(id).and_then(|p| refuses(p, w)).map_or(Ok(()), |why| Err(format!("{}: {why}", maps[i].0)))?;
                let mut set = put(id, 1, &a.settings)?;
                set.check(w).map_err(|e| format!("{}: {e}", maps[i].0))?;
                alone(&mut set);
                rows.push((i, set));
            }
        }
        // A setting counts if it counts for any of them.
        counts(a.settings.keys().map(|k| (k.as_str(), k.as_str())), &rows.iter().map(|(i, s)| (s.clone(), worlds[*i].moving)).collect::<Vec<_>>())?;
        // A planner without a seed gives the same path every time.
        let once = |id: &str| info(id).is_some_and(|p| !p.uses.contains(&"seed"));
        let jobs: Vec<(usize, u64)> = rows
            .iter()
            .enumerate()
            .flat_map(|(k, (_, set))| range.clone().take(if once(&set.planner) { 1 } else { usize::MAX }).map(move |s| (k, s)))
            .collect();
        if jobs.len() > RUNS {
            return Err(format!("these are {} runs, and one comparison has at most {RUNS}", jobs.len()));
        }
        let done = AtomicUsize::new(0);
        let lines = each(&jobs, threads().div_ceil(2), |&(k, seed)| {
            let ((i, set), t) = (&rows[k], Instant::now());
            // Whoever does not want the answer any more does not wait for the rest either.
            if !wanted() {
                return Err("given up".to_string());
            }
            let r = run(&maps[*i].1, &worlds[*i], &Settings { seed, ..set.clone() }, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| wanted())?.0;
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            tell(n as f64 / jobs.len() as f64, &format!("{n} of {} runs", jobs.len()));
            Ok(Line::from(&r))
        });
        let mut all: Vec<Vec<Line>> = vec![Vec::new(); rows.len()];
        for ((k, _), l) in jobs.iter().zip(lines) {
            all[*k].push(l?);
        }
        // A map with its planners, and a planner with its runs.
        type Runs = (String, Vec<Line>);
        let mut fields: Vec<(String, Vec<Runs>)> = maps.iter().map(|m| (m.0.clone(), Vec::new())).collect();
        for ((i, set), l) in rows.iter().zip(all) {
            fields[*i].1.push((set.planner.clone(), l));
        }
        let table: Vec<Value> = fields
            .iter()
            .map(|(name, rows)| {
                let mut of: Vec<(&str, &[Line], Row)> = rows.iter().map(|(p, l)| (p.as_str(), l.as_slice(), Row::of(l))).collect();
                let best = of.iter().map(|r| r.2.cost.min).fold(f64::INFINITY, f64::min);
                // The best first, and those without any path last.
                of.sort_by(|a, b| a.2.cost.median.total_cmp(&b.2.cost.median));
                let line = |(p, l, r): &(&str, &[Line], Row)| {
                    // How often the best path of all came out, equal to a millionth.
                    let hits = l.iter().filter(|l| l.cost.is_some_and(|c| c <= best * (1.0 + 1e-6))).count();
                    // The seed of the best one, for whoever wants to see it.
                    let first = (0..l.len()).filter(|&i| l[i].cost.is_some()).min_by(|&i, &j| l[i].cost.unwrap_or(f64::NAN).total_cmp(&l[j].cost.unwrap_or(f64::NAN)));
                    let mut v = json!({
                        "planner": p, "solved": format!("{}/{}", r.solved, r.runs), "best_path_found": format!("{hits}/{}", r.runs),
                        "seed_of_its_best": first.map(|i| range.start + i as u64),
                        "cost": near(r.cost.median), "quarters": [near(r.cost.q1), near(r.cost.q3)], "above_best_percent": near((r.cost.median / best - 1.0) * 100.0), "first_path_ms": near(r.first_ms.median), "time_ms": near(r.time_ms.median), "checks": near(r.checks.median),
                    });
                    if r.wrong > 0 {
                        v["failed_the_check"] = r.wrong.into();
                    }
                    v
                };
                json!({ "map": name, "planners": of.iter().map(line).collect::<Vec<_>>() })
            })
            .collect();
        let mut out = json!({ "seeds": range.end - range.start, "maps": table });
        if fields.len() > 1 {
            out["over_all_maps"] =
                over(&fields, false).iter().map(|o| json!({ "planner": o.name, "maps": o.maps, "solved": format!("{}/{}", o.solved, o.runs), "above_best_percent": near(o.over_best * 100.0) })).collect();
        }
        Ok(out)
    }

    fn fly(&self, a: Fly) -> Result<Value, String> {
        let (name, f) = self.run(&a.run)?;
        if f.run.path.is_empty() {
            return Err(format!("{name} has no path"));
        }
        let Some(mut flight) = api::flight(&f.scene, &f.run.path, f.run.turn, a.wind.unwrap_or_default())? else {
            return Err(format!("the path of {name} cannot be flown"));
        };
        let track = std::mem::take(&mut flight.track);
        let left = track.last().map(|e| (v3(e[1], e[2], e[3]) - f.scene.goal.0).len());
        flight.forget();
        let mut v = serde_json::to_value(&flight).map_err(|e| e.to_string())?;
        // What was told for every moment is empty now, and says nothing.
        if let Some(o) = v.as_object_mut() {
            o.retain(|_, x| !x.as_array().is_some_and(Vec::is_empty) && !x.is_null());
        }
        if let Some(n) = a.track.filter(|&n| n > 0 && !track.is_empty()) {
            // Evenly spread, with the first and the last one.
            let n = n.min(track.len());
            let at = |i: usize| if n < 2 { 0 } else { i * (track.len() - 1) / (n - 1) };
            v["track"] = (0..n).map(|i| track[at(i)][..4].iter().map(|x| short(*x)).collect::<Value>()).collect();
        }
        // Many small touches are one fact.
        shorten(&mut v["contacts"], 5);
        if v["contacts"].is_null() {
            v.as_object_mut().map(|o| o.remove("contacts"));
        }
        v["from_goal_at_end"] = left.map_or(Value::Null, short);
        v["run"] = name.into();
        Ok(brief(v))
    }

    fn wind(&self, a: InWind, tell: &Tell, wanted: &Wanted) -> Result<Value, String> {
        let (map, s) = self.map(&a.map)?;
        let planners = a.planners.unwrap_or(vec!["apex-rrt-star".into(), "rrt-connect".into()]);
        let speeds = a.speeds.unwrap_or(vec![0.0, 4.0, 8.0, 12.0]);
        let n = many(a.flights, "flights")?;
        let margins: Vec<Option<f64>> = a.margins.map_or(vec![None], |m| m.into_iter().map(Some).collect());
        let all = (planners.len() * margins.len() * (1 + speeds.len())).saturating_mul(n as usize);
        if all > RUNS {
            return Err(format!("these are {all} plans and flights, and one comparison has at most {RUNS}"));
        }
        let (mut rows, mut plans) = (Vec::new(), Vec::new());
        for p in &planners {
            let id = crate::planner(p)?;
            for &m in &margins {
                let s = with_margin((*s).clone(), m);
                let of = |e: String| m.map_or(e.clone(), |m| format!("margin {m}: {e}"));
                let w = World::new(&s).map_err(of)?;
                info(&id).and_then(|p| refuses(p, &w)).map_or(Ok(()), Err)?;
                for seed in seeds(1, n)? {
                    let mut set = put(&id, seed, &a.settings)?;
                    set.check(&w).map_err(of)?;
                    alone(&mut set);
                    set.stop_at_goal = false;
                    plans.push((rows.len(), set));
                }
                rows.push((id.clone(), s));
            }
        }
        counts(a.settings.keys().map(|k| (k.as_str(), k.as_str())), &plans.iter().map(|p| (p.1.clone(), s.moving())).collect::<Vec<_>>())?;
        let storm = storm(&rows, &plans, &Storm { speeds: &speeds, to: a.to, gusts: a.gusts.unwrap_or(1.0) }, threads().div_ceil(2), &|share| {
            if !share.is_nan() {
                tell(share, "flying");
            }
            wanted()
        })?;
        let told: Vec<Value> = rows
            .iter()
            .enumerate()
            .map(|(k, (id, s))| {
                let of = |is: &dyn Fn(&Flight) -> bool| (0..speeds.len()).map(|j| storm.count(&plans, k, j, is)).collect::<Vec<_>>();
                // The middle one of the lengths of its paths.
                let mut long: Vec<f64> = plans.iter().zip(&storm.paths).filter(|(p, w)| p.0 == k && !w.is_empty()).map(|(_, w)| w.windows(2).map(|w| (w[1].q - w[0].q).len()).sum()).collect();
                long.sort_by(f64::total_cmp);
                json!({ "planner": id, "margin": s.vehicle.margin, "arrive": of(&|f| f.arrived), "crash": of(&|f| f.broken.is_some()),
                    "not_there_in_time": of(&|f| !f.arrived && f.broken.is_none()), "length": long.get(long.len() / 2).map_or(Value::Null, |x| short(*x)), "different_paths": storm.paths(&plans, k) })
            })
            .collect();
        Ok(json!({ "map": map, "flights": n, "speeds": speeds, "planners": told }))
    }

    fn replan(&self, a: Replan, tell: &Tell, wanted: &Wanted) -> Result<Value, String> {
        let (map, s) = self.map(&a.map)?;
        let n = many(a.flights, "flights")?;
        let usual = Drill::default();
        let mut jobs = Vec::new();
        let names = a.planners.unwrap_or(vec!["apex-rrt-star".into(), "apex-rrt-star:again".into()]);
        if names.len().saturating_mul(n as usize) > RUNS {
            return Err(format!("these are {} flights, and one comparison has at most {RUNS}", names.len().saturating_mul(n as usize)));
        }
        for (row, name) in names.iter().enumerate() {
            let (id, how) = name.split_once(':').unwrap_or((name, ""));
            let id = crate::planner(id)?;
            for seed in seeds(1, n)? {
                let mut set = put(&id, seed, &a.settings)?;
                alone(&mut set);
                jobs.push((
                    row,
                    set,
                    Drill { how: how.into(), every: a.every.unwrap_or(usual.every), change: a.change, share: a.share.unwrap_or(usual.share), seed },
                ));
            }
        }
        // A setting counts if it counts for any of them.
        counts(a.settings.keys().map(|k| (k.as_str(), k.as_str())), &jobs.iter().map(|j| (j.1.clone(), s.moving())).collect::<Vec<_>>())?;
        let done = AtomicUsize::new(0);
        let all = each(&jobs, threads().div_ceil(2), |(_, set, d)| {
            if !wanted() {
                return Err("given up".to_string());
            }
            let t = Instant::now();
            let f = drill(&s, set, d, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| wanted());
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            tell(n as f64 / jobs.len() as f64, &format!("{n} of {} flights", jobs.len()));
            f
        });
        let all = all.into_iter().collect::<Result<Vec<_>, _>>()?;
        let told: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(row, name)| {
                let t = Tally::of(&jobs.iter().zip(&all).filter(|(j, _)| j.0 == row).map(|(_, f)| f).collect::<Vec<_>>());
                let share = (t.corners > 0).then(|| short(100.0 * t.rewired as f64 / t.corners as f64));
                json!({ "planner": name, "arrived": format!("{}/{}", t.arrived, t.flights), "cost": near(t.cost), "above_hindsight_percent": near(t.over), "cycle_ms": near(t.ms), "longest_ms": near(t.longest), "corners_rewired_percent": share })
            })
            .collect();
        Ok(json!({ "map": map, "flights": n, "planners": told }))
    }

    fn study(&self, a: Study, tell: &Tell, wanted: &Wanted) -> Result<Value, String> {
        let (map, s) = self.map(&a.map)?;
        let mut study = a.options;
        study.insert("what".into(), a.what.into());
        // Here an obstacle is meant as everywhere in these tools; the engine counts from 1, as on the pages.
        for x in study.get_mut("sets").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_array_mut).flatten() {
            *x = (find(&s, x)? + 1).to_string().into();
        }
        let t = Instant::now();
        let set = settings("apex-rrt-star", a.seed.unwrap_or(1), &a.settings, s.moving())?;
        let go = |_: usize, _: f64| {
            // Nobody knows how long it takes; it goes on, and that is told.
            let s = t.elapsed().as_secs_f64();
            tell(s / (s + 20.0), "working");
            wanted()
        };
        let mut v = ask(&json!({ "op": "study", "map": &*s, "settings": set, "study": study }), &go)?["study"].take();
        shorten(&mut v, MANY);
        v["map"] = map.into();
        Ok(brief(v))
    }

    fn see(&self, a: See) -> Told {
        self.seen(self.page(&json!({ "do": "see", "picture": a.picture.unwrap_or(true) }))?)
    }

    /// What is on the page, with names for its map and its run in place of all their points.
    fn seen(&self, mut v: Value) -> Told {
        let (map, s) = self.keep_seen(&v["map"])?;
        let run = self.keep_shown(&v)?;
        let image = v.as_object_mut().and_then(|o| o.remove("picture"));
        v["map"] = json!({ "map": map, "name": s.name, "dim": s.dim, "obstacles": s.obstacles.len() });
        v["run"] = run.map_or(Value::Null, |(n, f)| summary(&n, &f));
        let mut out = vec![text(&brief(v).to_string())];
        if let Some(Value::String(data)) = image {
            out.push(json!({ "type": "image", "data": data, "mimeType": "image/png" }));
        }
        Ok(out)
    }

    fn show(&self, a: Show) -> Told {
        let mut ask = json!({ "do": "show" });
        let run = a.run.as_deref().map(|r| self.run(r)).transpose()?;
        if let Some((_, f)) = &run {
            if a.page.as_deref().is_some_and(|p| p != "plan") {
                return Err("a run is shown on the page plan".into());
            }
            let r = &f.run;
            ask["run"] =
                json!({ "path": r.path.iter().map(|e| [e.q.x, e.q.y, e.q.z, e.t]).collect::<Vec<_>>(), "turn": r.turn, "by": f.by, "ms": r.counts.plan_ms });
            // The page makes one of our own runs again, with the record of its search. That is the same run unless the time ended it.
            if info(&r.settings.planner).is_some() && r.settings.time_ms.is_none() && r.counts.plan_ms + r.counts.post_ms < AGAIN {
                ask["run"]["settings"] = serde_json::to_value(&r.settings).map_err(|e| e.to_string())?;
                ask["run"]["hash"] = r.hash.clone().into();
            }
        }
        // A run stands on its map.
        let map = a.map.as_deref().map(|m| self.map(m).map(|m| m.1)).transpose()?.or_else(|| run.as_ref().map(|r| r.1.scene.clone()));
        if let (Some((n, f)), Some(m)) = (&run, &map)
            && *f.scene != **m
        {
            return Err(format!("{n} is on another map, {}", f.map));
        }
        if let Some(m) = map {
            ask["map"] = serde_json::to_value(&*m).map_err(|e| e.to_string())?;
        }
        if let Some(n) = a.seed {
            ask["seed"] = n.into();
        }
        if let Some(p) = a.planner {
            ask["planner"] = crate::planner(&p)?.into();
        }
        if !a.settings.is_empty() {
            // Wrong ones are named here; the page would not say much about them.
            put("apex-rrt-star", 1, &a.settings)?;
            ask["settings"] = a.settings.into();
        }
        for (k, x) in
            [("page", a.page.map(Value::from)), ("view", a.view.map(Value::from)), ("time", a.time.map(Value::from)), ("plan", a.plan.map(Value::from))]
        {
            if let Some(x) = x {
                ask[k] = x;
            }
        }
        if ask.as_object().is_some_and(|o| o.len() < 2) {
            return Err("say what to show: a map, a run, a page, a planner, a seed, settings, a time or a view".into());
        }
        self.seen(self.page(&ask)?)
    }
}

/// The arguments of a call.
struct Args<'a> {
    name: &'a str,
    args: Map<String, Value>,
}

impl Args<'_> {
    fn read<T: DeserializeOwned>(&self) -> Result<T, String> {
        let known = tools::takes(self.name);
        if let Some(odd) = self.args.keys().find(|k| !known.contains_key(*k)) {
            let all: Vec<&str> = known.keys().map(String::as_str).collect();
            return Err(format!("{} takes no \"{odd}\"; it takes {}", self.name, if all.is_empty() { "nothing".into() } else { all.join(", ") }));
        }
        serde_json::from_value(self.args.clone().into()).map_err(|e| format!("{}: {}", self.name, api::plainly(&e.to_string())))
    }
}

#[derive(Deserialize)]
struct Nothing {}

#[derive(Deserialize)]
struct DescribeMap {
    map: String,
    obstacles: Option<bool>,
    from: Option<usize>,
    count: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Random {
    kind: String,
    seed: Option<u64>,
    count: Option<usize>,
    moving: Option<f64>,
}

#[derive(Deserialize)]
struct MakeMap {
    random: Option<Random>,
    map: Option<Map<String, Value>>,
    text: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    which: Value,
    by: Vec<f64>,
}

#[derive(Deserialize)]
struct ChangeMap {
    map: String,
    name: Option<String>,
    start: Option<Vec<f64>>,
    goal: Option<Vec<f64>>,
    duration: Option<f64>,
    #[serde(default)]
    vehicle: Map<String, Value>,
    #[serde(default)]
    add: Vec<Map<String, Value>>,
    #[serde(default)]
    change: Vec<Map<String, Value>>,
    #[serde(default, rename = "move")]
    moves: Vec<Move>,
    #[serde(default)]
    remove: Vec<Value>,
}

#[derive(Deserialize)]
struct SaveMap {
    map: String,
    file: PathBuf,
}

#[derive(Deserialize)]
struct ListPlanners {
    map: Option<String>,
}

#[derive(Deserialize)]
struct Plan {
    map: String,
    planner: Option<String>,
    seed: Option<u64>,
    #[serde(default)]
    settings: Map<String, Value>,
}

#[derive(Deserialize)]
struct DescribeRun {
    run: String,
    #[serde(default)]
    curve: bool,
    #[serde(default)]
    gains: bool,
    from: Option<usize>,
    count: Option<usize>,
}

#[derive(Deserialize)]
struct CheckPath {
    map: Option<String>,
    path: Option<Vec<Vec<f64>>>,
    run: Option<String>,
    turn: Option<Turn>,
    improve: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct AreFree {
    map: String,
    lines: Vec<Vec<Vec<f64>>>,
}

#[derive(Deserialize)]
struct Compare {
    maps: Vec<String>,
    planners: Option<Vec<String>>,
    seeds: Option<u64>,
    first_seed: Option<u64>,
    #[serde(default)]
    settings: Map<String, Value>,
}

#[derive(Deserialize)]
struct Fly {
    run: String,
    wind: Option<Wind>,
    track: Option<usize>,
}

#[derive(Deserialize)]
struct InWind {
    map: String,
    planners: Option<Vec<String>>,
    speeds: Option<Vec<f64>>,
    margins: Option<Vec<f64>>,
    flights: Option<u64>,
    gusts: Option<f64>,
    to: Option<f64>,
    #[serde(default)]
    settings: Map<String, Value>,
}

#[derive(Deserialize)]
struct Replan {
    map: String,
    planners: Option<Vec<String>>,
    flights: Option<u64>,
    every: Option<f64>,
    change: Option<f64>,
    share: Option<f64>,
    #[serde(default)]
    settings: Map<String, Value>,
}

#[derive(Deserialize)]
struct Study {
    map: String,
    what: String,
    #[serde(default)]
    options: Map<String, Value>,
    seed: Option<u64>,
    #[serde(default)]
    settings: Map<String, Value>,
}

#[derive(Deserialize)]
struct See {
    picture: Option<bool>,
}

#[derive(Deserialize)]
struct Show {
    map: Option<String>,
    run: Option<String>,
    page: Option<String>,
    planner: Option<String>,
    seed: Option<u64>,
    #[serde(default)]
    settings: Map<String, Value>,
    plan: Option<bool>,
    time: Option<f64>,
    view: Option<String>,
}

/// Whole numbers that are written with a point are whole numbers all the same.
fn whole(v: &mut Value) {
    match v {
        // Beyond this the numbers with a point have gaps between them.
        Value::Number(n) if n.is_f64() => {
            if let Some(x) = n.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 9e15) {
                *v = (x as i64).into();
            }
        }
        Value::Array(all) => all.iter_mut().for_each(whole),
        Value::Object(all) => all.values_mut().for_each(whole),
        _ => {}
    }
}

/// Points that an agent gives. A height would not count on a flat map: there it is a point of another map, or a time in the wrong
/// place, and whoever gave it should know.
fn points(s: &Scene, p: &[Vec<f64>]) -> Result<Vec<Event>, String> {
    if s.dim == 2 && p.iter().any(|q| q.get(2).is_some_and(|h| *h != 0.0)) {
        return Err("on a flat map the third number of a point is its height, which is 0".into());
    }
    api::points(s, p)
}

/// A map from an object. Where in its text something is wrong says nothing to those who never saw it as a text.
fn scene(v: &Value) -> Result<Scene, String> {
    Scene::read(&v.to_string()).map_err(|e| {
        let e = api::plainly(&e);
        match e.split_once(" at line ") {
            Some((what, rest)) => format!("{what}{}", rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || "column".contains(c))),
            None => e,
        }
    })
}

fn example(id: &str) -> Option<Scene> {
    Scene::read(&examples::text(id)?).ok()
}

/// What the pages call an obstacle: by its name, or by what it is and its place in the list, counted from 1.
fn called(s: &Scene, i: usize) -> String {
    let o = &s.obstacles[i];
    if !o.name.is_empty() {
        return o.name.clone();
    }
    let kind = match o.kind.as_str() {
        "building" => "Building",
        "drone" => "Drone",
        "airship" => "Airship",
        "car" => "Car",
        "trunk" => "Trunk",
        "crown" => "Crown",
        _ => "Obstacle",
    };
    format!("{kind} {}", i + 1)
}

/// An obstacle by its index or by what it is called.
fn find(s: &Scene, w: &Value) -> Result<usize, String> {
    let n = s.obstacles.len();
    if let Some(i) = w.as_u64() {
        return usize::try_from(i).ok().filter(|&i| i < n).ok_or_else(|| format!("there is no obstacle {i}; they are counted from 0 to {}", n.max(1) - 1));
    }
    let name = w.as_str().ok_or("an obstacle is meant by its index or by what it is called")?;
    let mut all = (0..n).filter(|&i| called(s, i).eq_ignore_ascii_case(name));
    match (all.next(), all.next()) {
        (Some(i), None) => Ok(i),
        (None, _) => {
            let some: Vec<String> = (0..n.min(12)).map(|i| called(s, i)).collect();
            Err(format!("no obstacle is called \"{name}\"; those are {}{}", some.join(", "), if n > some.len() { " and so on" } else { "" }))
        }
        _ => Err(format!("more than one obstacle is called \"{name}\"; use its index")),
    }
}

/// How many seeds or flights each planner gets. What is too many is said before a list of them is made.
fn many(n: Option<u64>, what: &str) -> Result<u64, String> {
    match n.unwrap_or(10) {
        0 => Err(format!("{what} is at least 1")),
        n if n > RUNS as u64 => Err(format!("{n} {what} are more than the {RUNS} runs that one comparison has at most")),
        n => Ok(n),
    }
}

/// What a path costs on a map.
fn cost(s: &Scene, p: &[Event]) -> f64 {
    p.windows(2).map(|w| if s.moving() { rrtisan_engine::math::action(w[0], w[1]) } else { (w[1].q - w[0].q).len() }).sum()
}

/// Whether this looks like a name that was given here.
fn gone(name: &str, kind: char) -> bool {
    name.strip_prefix(kind).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// An object with others of its values, or more.
fn settings_with(mut v: Value, more: &Map<String, Value>) -> Value {
    v.as_object_mut().into_iter().for_each(|o| o.extend(more.clone()));
    v
}

/// Asks the engine as a script would.
fn ask(v: &Value, go: &rrtisan_engine::planner::Go) -> Result<Value, String> {
    let t = Instant::now();
    Ok(api::call(&v.to_string(), &[], &|| t.elapsed().as_secs_f64() * 1e3, go)?.json)
}

/// Settings for a planner. Without anything else a run goes on after its first path, as on the pages.
fn put(planner: &str, seed: u64, more: &Map<String, Value>) -> Result<Settings, String> {
    if let Some(k) = ["planner", "seed"].into_iter().find(|k| more.contains_key(*k)) {
        return Err(format!("{k} is no setting here; tools that need one take it beside the settings"));
    }
    let known = |k: &str| tools::SETTINGS.iter().any(|s| s.0 == k);
    if let Some(k) = more.keys().find(|k| !known(k)) {
        return Err(format!("there is no setting \"{k}\"; those are {}", tools::SETTINGS.iter().map(|s| s.0).collect::<Vec<_>>().join(", ")));
    }
    // Nothing in place of a value stands for the usual one.
    let more = more.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect::<Map<_, _>>();
    let said = more.contains_key("samples");
    let v = settings_with(json!({ "planner": planner, "seed": seed, "stop_at_goal": false }), &more);
    let s: Settings = serde_json::from_value(v).map_err(|e| format!("settings: {}", api::plainly(&e.to_string())))?;
    Ok(s.timed(said))
}

/// The same for one planner alone, which refuses what would change nothing: nobody would notice.
fn settings(planner: &str, seed: u64, more: &Map<String, Value>, moving: bool) -> Result<Settings, String> {
    let s = put(planner, seed, more)?;
    counts(more.keys().map(|k| (k.as_str(), k.as_str())), &[(s.clone(), moving)])?;
    Ok(s)
}

/// A path from anywhere as a run.
fn adopted(s: &Scene, path: Vec<Event>, turn: Option<Turn>, by: String, improve: Option<String>, ms: f64, wanted: &Wanted) -> Result<Run, String> {
    let (radius, accel) = match turn {
        Some(Turn::Radius(r)) => (Some(r), None),
        Some(Turn::Accel(a)) => (None, Some(a)),
        None => (None, None),
    };
    turn.map_or(Ok(()), |t| t.check(s.moving()))?;
    api::whole(s, &path)?;
    let set = Settings {
        planner: by,
        seed: 0,
        post: improve.unwrap_or("none".into()),
        turn: turn.is_some(),
        turn_radius: radius,
        turn_accel: accel,
        ..Default::default()
    };
    let t = Instant::now();
    let mut run = adopt(s, &World::new(s)?, path, set, Effort { ms, ..Default::default() }, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| wanted())?;
    // The engine says of every path that it did not search that another program did.
    if run.note == rrtisan_engine::planner::ELSEWHERE {
        run.note.clear();
    }
    Ok(run)
}

/// Six digits say enough about a result, and short numbers are read faster.
fn short(x: f64) -> Value {
    if x == 0.0 || !x.is_finite() {
        return if x == 0.0 { json!(0) } else { Value::Null };
    }
    let y: f64 = format!("{x:.5e}").parse().unwrap_or(x);
    if y.fract() == 0.0 && y.abs() < 1e15 { json!(y as i64) } else { json!(y) }
}

/// The same for a number that may be missing.
fn near(x: f64) -> Value {
    short(x)
}

/// All numbers in there with six digits.
fn brief(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => n.as_f64().map_or(Value::Null, short),
        Value::Array(a) => a.into_iter().map(brief).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, brief(v))).collect::<Map<_, _>>().into(),
        v => v,
    }
}

/// Lists with more than this many entries come with the first ones and a word about the others.
const MANY: usize = 40;

fn shorten(v: &mut Value, most: usize) {
    match v {
        Value::Array(a) => {
            // A table of numbers is a picture for the page; its corner is enough to see what it is.
            let table = a.len() > 9 && a.iter().all(|x| x.as_array().is_some_and(|x| x.len() > 9));
            let most = if table { most.min(3) } else { most };
            if a.len() > most {
                let more = a.len() - most;
                a.truncate(most);
                a.push(format!("and {more} more").into());
            }
            a.iter_mut().for_each(|x| shorten(x, most));
        }
        Value::Object(o) => o.values_mut().for_each(|x| shorten(x, most)),
        _ => {}
    }
}

/// Places with as many numbers as the map has dimensions.
fn place(s: &Scene, p: &[Pt]) -> Vec<Vec<f64>> {
    p.iter().map(|p| [p.0.x, p.0.y, p.0.z][..s.dim].to_vec()).collect()
}

/// Points of a path as the tools take them: with a height where the map has one, and with a time where obstacles move.
fn way<'a>(s: &Scene, p: impl Iterator<Item = &'a Event>) -> Value {
    // Nine digits: a path that touches would run into the wall with fewer.
    let nine = |x: f64| format!("{x:.8e}").parse::<f64>().unwrap_or(x);
    p.map(|e| {
        let q = [e.q.x, e.q.y, e.q.z, e.t].map(nine);
        // With a time there is always a height, so that nobody takes one for the other.
        if s.moving() { json!(q) } else { json!(q[..s.dim]) }
    })
    .collect()
}

/// What an agent wants to know of a run first.
fn summary(name: &str, f: &Flown) -> Value {
    let (r, v) = (&f.run, &f.run.verdict);
    let mut out = json!({ "run": name, "map": f.map, "planner": f.by });
    match r.cost {
        None => out["found"] = false.into(),
        Some(cost) => {
            out["found"] = true.into();
            out["cost"] = short(cost);
            if v.action.is_some() {
                out["length"] = short(v.length);
            }
            out["above_bound_percent"] = short((cost / r.bound - 1.0) * 100.0);
            out["clearance"] = v.clearance.map_or(Value::Null, short);
            out["check"] = if v.ok { "passed" } else { "failed" }.into();
            if !v.ok {
                // Under the name that the page has for it, and with the index that the other tools take.
                out["fault"] = match v.fault_by.filter(|&k| f.scene.obstacles[k].name.is_empty()) {
                    Some(k) => v.fault.replace(&format!("obstacle {}", k + 1), &called(&f.scene, k)).into(),
                    None => v.fault.clone().into(),
                };
            }
            if let Some(k) = v.fault_by {
                out["obstacle_in_the_way"] = k.into();
            }
            out["corners"] = r.path.len().saturating_sub(2).into();
        }
    }
    if let Some(t) = r.turn {
        out["turn"] = json!(t);
    }
    // A path that came from elsewhere was not searched here.
    if info(&r.settings.planner).is_some() {
        out["seed"] = r.settings.seed.into();
        out["samples"] = r.counts.samples.into();
        out["time_ms"] = short(r.counts.plan_ms + r.counts.post_ms);
        out["first_path_ms"] = r.counts.first_ms.map_or(Value::Null, short);
    }
    if !r.note.is_empty() {
        out["note"] = r.note.clone().into();
    }
    out
}

/// Moves an obstacle, as a map file has it.
fn shift(o: &mut Value, by: &[f64]) -> Result<(), String> {
    if !(2..=3).contains(&by.len()) {
        return Err("\"by\" has a number for each axis".into());
    }
    let point = |p: &mut Value| {
        for (x, d) in p.as_array_mut().into_iter().flatten().zip(by) {
            *x = json!(x.as_f64().unwrap_or(0.0) + d);
        }
    };
    let all = |v: Option<&mut Value>| v.and_then(Value::as_array_mut).into_iter().flatten().for_each(point);
    all(o.get_mut("outline"));
    all(o.get_mut("points"));
    for h in o.get_mut("holes").and_then(Value::as_array_mut).into_iter().flatten() {
        all(Some(h));
    }
    if let Some(up) = by.get(2) {
        for x in o.get_mut("z").and_then(Value::as_array_mut).into_iter().flatten() {
            *x = json!(x.as_f64().unwrap_or(0.0) + up);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Calls a tool and reads its answer.
    fn call(d: &Desk, name: &str, args: Value) -> Result<Value, String> {
        let out = d.call(name, args.as_object().cloned().unwrap_or_default(), &|_, _| {}, &|| true)?;
        Ok(serde_json::from_str(out[0]["text"].as_str().unwrap()).unwrap())
    }

    #[test]
    fn a_path_is_planned_described_improved_and_flown_by_its_name() {
        let d = Desk::new(false, None);
        let r = call(&d, "plan", json!({ "map": "clutter", "planner": "RRT-Connect", "settings": { "stop_at_goal": true } })).unwrap();
        assert_eq!((&r["run"], &r["map"], &r["check"]), (&json!("r1"), &json!("clutter"), &json!("passed")));
        let better = call(&d, "check_path", json!({ "run": "r1", "improve": "contact" })).unwrap();
        assert!(better["cost"].as_f64() < r["cost"].as_f64());
        let whole = call(&d, "describe_run", json!({ "run": better["run"] })).unwrap();
        // Its points are good enough to be given back.
        let again = call(&d, "check_path", json!({ "map": "clutter", "path": whole["path"] })).unwrap();
        assert_eq!((&again["check"], &again["cost"]), (&json!("passed"), &better["cost"]));
        let f = call(&d, "fly", json!({ "run": "r2", "track": 5 })).unwrap();
        assert_eq!((&f["arrived"], f["track"].as_array().map(Vec::len)), (&json!(true), Some(5)));
        assert!(call(&d, "fly", json!({ "run": "r9" })).unwrap_err().contains("list_maps"));
    }

    #[test]
    fn a_map_is_made_and_changed_without_losing_the_one_before() {
        let d = Desk::new(false, None);
        let wall = json!({ "name": "wall", "outline": [[40, 0], [45, 0], [45, 40], [40, 40]] });
        let map = json!({ "format": "rrtmap", "version": 1, "dim": 2, "area": [[0, 0], [100, 60]], "vehicle": { "radius": 1, "margin": 0, "speed": 20, "accel": 40 }, "start": [5, 30], "goal": [95, 30], "obstacles": [wall] });
        let m = call(&d, "make_map", json!({ "map": map, "name": "One wall" })).unwrap();
        assert_eq!((&m["map"], &m["name"], &m["obstacles"]), (&json!("m1"), &json!("One wall"), &json!(1)));
        let n = call(&d, "change_map", json!({ "map": "m1", "move": [{ "which": "wall", "by": [10, 0] }], "add": [{ "outline": [[70, 20], [75, 20], [75, 60], [70, 60]] }], "goal": [95, 50] })).unwrap();
        assert_eq!((&n["map"], &n["obstacles"], &n["goal"]), (&json!("m2"), &json!(2), &json!([95, 50])));
        let list = call(&d, "describe_map", json!({ "map": "m2" })).unwrap();
        assert_eq!(list["list"][0]["outline"][0], json!([50, 0]));
        assert_eq!(call(&d, "describe_map", json!({ "map": "m1" })).unwrap()["list"][0]["outline"][0], json!([40, 0]));
        let less = call(
            &d,
            "change_map",
            json!({ "map": "m2", "remove": [1], "move": [{ "which": 0, "by": [-10, 0] }], "goal": [95, 30], "change": [{ "which": 0, "kind": null }] }),
        )
        .unwrap();
        // It is the first one again, and has its name.
        assert_eq!(less["map"], "m1");
        assert!(call(&d, "change_map", json!({ "map": "m1", "remove": ["door"] })).unwrap_err().contains("door"));
        assert!(call(&d, "change_map", json!({ "map": "m1", "remove": [4] })).unwrap_err().contains("0 to 0"));
    }

    #[test]
    fn planners_are_compared_and_the_best_comes_first() {
        let d = Desk::new(false, None);
        let c = call(
            &d,
            "compare",
            json!({ "maps": ["clutter", "lanes"], "planners": ["rrt-connect", "apex-rrt-star"], "seeds": 3, "settings": { "samples": 2000 } }),
        )
        .unwrap();
        for m in c["maps"].as_array().unwrap() {
            assert_eq!((&m["planners"][0]["planner"], &m["planners"][0]["solved"]), (&json!("apex-rrt-star"), &json!("3/3")));
            assert!(m["planners"][0]["best_path_found"] != "0/3" && m["planners"][0]["seed_of_its_best"].is_u64());
        }
        assert_eq!(c["over_all_maps"].as_array().map(Vec::len), Some(2));
        // What would change nothing is not swallowed.
        assert!(call(&d, "plan", json!({ "map": "city", "settings": { "gamma": 3 } })).unwrap_err().contains("gamma"));
        assert!(call(&d, "plan", json!({ "map": "city", "settings": { "sampels": 3 } })).unwrap_err().contains("samples"));
        assert!(call(&d, "plan", json!({ "map": "city", "seeds": 3 })).unwrap_err().contains("it takes map, planner"));
        assert!(call(&d, "plan", json!({ "map": "city", "planner": "visibility-graph" })).is_err());
        assert_eq!(call(&d, "plan", json!({ "map": "clutter", "settings": { "samples": null } })).unwrap()["samples"], 5000);
        // A time ends the search, and not the samples that it would have without one.
        let r = call(&d, "plan", json!({ "map": "clutter", "planner": "rrt", "settings": { "time_ms": 60 } })).unwrap();
        assert!(r["samples"].as_u64() > Some(5000) && r["time_ms"].as_f64() >= Some(60.0), "{r}");
    }

    /// Who reads that a path meets an obstacle takes that one away, and no other.
    #[test]
    fn an_obstacle_in_the_way_is_told_by_its_index_and_its_name() {
        let d = Desk::new(false, None);
        let straight = json!({ "map": "city", "path": [[8, 78, 8, 0], [252, 84, 10, 12]] });
        let r = call(&d, "check_path", straight).unwrap();
        let k = r["obstacle_in_the_way"].as_u64().unwrap() as usize;
        let list = call(&d, "describe_map", json!({ "map": "city", "from": k, "count": 1 })).unwrap();
        let name = list["list"][0]["called"].as_str().unwrap().to_string();
        assert!(r["check"] == "failed" && r["fault"].as_str().unwrap().contains(&name), "{r}");
        let free = call(&d, "are_free", json!({ "map": "city", "lines": [[[8, 78, 8, 0], [252, 84, 10, 12]], [[8, 78, 8, 0]]] })).unwrap();
        assert_eq!((&free["free"], &free["blocked"][0]["line"]), (&json!([false, true]), &json!(0)));
        // Both ways of naming it lead to the same map, on which something else is in the way or nothing.
        let [a, b] = [json!(k), json!(name)].map(|w| call(&d, "change_map", json!({ "map": "city", "remove": [w] })).unwrap());
        assert_eq!(a["map"], b["map"]);
        let then = call(&d, "check_path", json!({ "map": a["map"], "run": r["run"] })).unwrap();
        assert!(then["fault"].as_str().is_none_or(|f| !f.contains(&name)), "{then}");
        assert!(call(&d, "change_map", json!({ "map": "city", "remove": ["Tower"] })).unwrap_err().contains("Building 1"));
    }

    #[test]
    fn what_would_have_no_end_is_refused_at_once() {
        let d = Desk::new(true, None);
        for n in [0u64, 1 << 40] {
            assert!(call(&d, "compare", json!({ "maps": ["maze"], "seeds": n })).unwrap_err().contains("seeds"));
            assert!(call(&d, "fly_in_wind", json!({ "map": "city", "flights": n })).unwrap_err().contains("flights"));
            assert!(call(&d, "replan", json!({ "map": "city", "flights": n })).unwrap_err().contains("flights"));
        }
        // The standard input is the line to the agent.
        assert!(call(&d, "describe_map", json!({ "map": "-" })).unwrap_err().contains("no file"));
        #[cfg(unix)]
        assert!(call(&d, "describe_map", json!({ "map": "/dev/zero" })).unwrap_err().contains("no file"));
        assert!(call(&d, "check_path", json!({ "map": "maze", "path": [[1, 1, 5], [2, 2, 5]] })).unwrap_err().contains("flat"));
        // The same map again and again is one map, and there is an end to different ones.
        let v = call(&d, "compare", json!({ "maps": vec!["maze"; 20_000], "planners": ["rrt"], "seeds": 1, "settings": { "samples": 100 } })).unwrap();
        assert_eq!(v["maps"].as_array().map(Vec::len), Some(1), "{v}");
        let many: Vec<String> = (0..101).map(|k| format!("m{k}")).collect();
        assert!(call(&d, "compare", json!({ "maps": many, "seeds": 1 })).unwrap_err().contains("100 maps"));
    }

    #[test]
    fn whole_numbers_may_have_a_point() {
        let d = Desk::new(false, None);
        let of = |seed: Value| call(&d, "plan", json!({ "map": "maze", "seed": seed, "settings": { "samples": 300.0 } }));
        let v = of(json!(3.0)).unwrap();
        assert_eq!((&v["seed"], &v["cost"]), (&json!(3), &of(json!(3)).unwrap()["cost"]));
        assert!(of(json!(3.5)).is_err());
    }

    #[test]
    fn the_oldest_maps_make_room() {
        let d = Desk::new(false, None);
        for seed in 1..=22 {
            d.keep(rrtisan_engine::map::random::random("clutter", seed, 5000, 0.0).unwrap());
        }
        let h = d.held();
        assert!(h.maps.len() < 22 && h.maps.last().unwrap().0 == "m22", "{}", h.maps.len());
    }

    #[test]
    fn flights_with_wind_and_with_changes_are_counted() {
        let d = Desk::new(false, None);
        let w = call(&d, "fly_in_wind", json!({ "map": "city", "speeds": [0, 6], "flights": 2, "settings": { "samples": 1000 } })).unwrap();
        assert_eq!((w["planners"].as_array().map(Vec::len), &w["planners"][0]["arrive"][0]), (Some(2), &json!(2)));
        let w = call(&d, "fly_in_wind", json!({ "map": "city", "planners": ["apex-rrt-star"], "speeds": [12], "margins": [0.8, 2], "flights": 3 })).unwrap();
        for r in w["planners"].as_array().unwrap() {
            // Every flight ends in one of three ways.
            assert_eq!(["arrive", "crash", "not_there_in_time"].iter().map(|k| r[k][0].as_u64().unwrap()).sum::<u64>(), 3, "{r}");
        }
        assert!(w["planners"][0]["length"].as_f64() < w["planners"][1]["length"].as_f64());
        let r = call(&d, "replan", json!({ "map": "lanes", "flights": 2, "settings": { "samples": 500 } })).unwrap();
        assert_eq!((&r["planners"][0]["planner"], &r["planners"][0]["arrived"]), (&json!("apex-rrt-star"), &json!("2/2")));
        let s = call(&d, "study", json!({ "map": "lanes", "what": "contacts", "settings": { "samples": 2000 } })).unwrap();
        assert!(!s["contacts"].as_array().unwrap().is_empty());
        let s = call(&d, "study", json!({ "map": "city", "what": "search", "options": { "sets": [[0, "Building 3"]], "most": 10000 } })).unwrap();
        assert!(s["sets"].is_array(), "{s}");
        // A field of numbers for a picture is no answer to an agent.
        let s = call(&d, "study", json!({ "map": "city", "what": "action" })).unwrap();
        assert!(s.to_string().len() < 4000, "{}", s.to_string().len());
    }

    #[test]
    fn every_tool_says_what_it_takes_and_takes_what_it_says() {
        for files in [false, true] {
            for t in tools::list(files) {
                let name = t["name"].as_str().unwrap();
                assert!(t["description"].as_str().is_some_and(|d| d.len() > 30), "{name}");
                // Clients that turn a schema into the one of their model know a single kind in each place.
                assert!(!t.to_string().contains("\"type\":["), "{name}");
                // An argument of a wrong kind is refused as one that the tool knows.
                let d = Desk::new(false, None);
                for (k, about) in t["inputSchema"]["properties"].as_object().unwrap() {
                    // If the tool did not read it, it would miss another one or miss nothing at all.
                    let odd = if about["type"] == "object" { json!("odd") } else { json!({ "odd": [] }) };
                    let e = call(&d, name, json!({ k: odd })).unwrap_err();
                    assert!(e.contains("invalid type") || e.contains("unknown name"), "{name}, {k}: {e}");
                }
            }
        }
        // Every setting has its meaning.
        for k in serde_json::to_value(Settings {
            time_ms: Some(1.0),
            step: Some(1.0),
            gamma: Some(1.0),
            reach: Some(1.0),
            epsilon: Some(1.0),
            cell: Some(1.0),
            speed: Some(1.0),
            pace: Some(1.0),
            turn_radius: Some(1.0),
            turn_accel: Some(1.0),
            ..Default::default()
        })
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        {
            assert!(["planner", "seed"].contains(&k.as_str()) || tools::SETTINGS.iter().any(|s| s.0 == k), "{k}");
        }
    }

    #[test]
    fn files_are_for_those_on_this_machine() {
        let d = Desk::new(false, None);
        assert!(!tools::known("save_map", false) && tools::known("save_map", true));
        assert!(call(&d, "describe_map", json!({ "map": "Cargo.toml" })).unwrap_err().contains("there is no map"));
    }
}
