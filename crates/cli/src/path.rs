//! A path from a file: checked, measured, improved and flown like one that was planned here.

use crate::{Air, bytes, counts, names, put, read_map, report, with_margin};
use clap::Args;
use rrtisan_engine::api::{points, whole};
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::{Effort, Settings, adopt};
use rrtisan_engine::rewire::arcs::Turn;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Args)]
pub struct PathArgs {
    /// Map file, or the name of an example such as city
    map: PathBuf,
    /// File with the path, or - for standard input: what `run --json` prints, what a planner of your own answers, a list of
    /// points as JSON, or a table with a point in each line
    file: PathBuf,
    /// Improvement of the path: none, shortcut, midpoint, bisect or contact
    #[arg(long)]
    post: Option<String>,
    /// How it is improved or measured: post_mode, epsilon, or turn=true for arcs at its corners, with turn_radius or turn_accel
    #[arg(long = "set", value_name = "NAME=VALUE")]
    set: Vec<String>,
    /// Distance to keep from the obstacles beyond the radius of the vehicle, in place of the one in the map
    #[arg(long, allow_negative_numbers = true)]
    margin: Option<f64>,
    /// Also fly the path with the vehicle of the map, as a body with mass, rotors and drag
    #[arg(long)]
    fly: bool,
    #[command(flatten)]
    air: Air,
    /// Print the whole result as JSON
    #[arg(long)]
    json: bool,
}

/// A path in a file.
#[derive(Debug, Default, PartialEq)]
pub struct Way {
    pub points: Vec<Vec<f64>>,
    /// The planner that it comes from, and the milliseconds that it took, if the file tells them.
    pub name: Option<String>,
    pub ms: f64,
    /// The arcs at its corners, if it was made for a vehicle that needs them.
    pub turn: Option<Turn>,
}

/// The path in a file, as the pages read it. Nothing if there is none, and an error if its arcs are none.
pub fn read(text: &str) -> Result<Option<Way>, String> {
    let Some((mut way, turn)) = parts(text) else { return Ok(None) };
    // Whoever writes arcs wants them to be heeded: a path without them is another one.
    way.turn = serde_json::from_value(turn).map_err(|_| "\"turn\" must be {\"radius\": 5}, or {\"accel\": 9} where obstacles move")?;
    Ok(Some(way))
}

/// The path, and what is said about its arcs.
fn parts(text: &str) -> Option<(Way, Value)> {
    // Some editors begin a file with a mark that nobody sees.
    let text = text.trim_start_matches('\u{feff}');
    let list = |v: &Value| serde_json::from_value::<Vec<Vec<f64>>>(v.clone()).ok();
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        if v.is_array() {
            return Some((Way { points: list(&v)?, ..Default::default() }, Value::Null));
        }
        let of = v.get("run").unwrap_or(&v);
        let name = of["name"].as_str().or(of["settings"]["planner"].as_str());
        let way = Way {
            points: list(&of["path"])?,
            name: name.map(String::from),
            ms: of["ms"].as_f64().or(of["counts"]["plan_ms"].as_f64()).unwrap_or(0.0),
            turn: None,
        };
        return Some((way, of["turn"].clone()));
    }
    let row = |l: &str| l.split([' ', '\t', ',', ';']).filter(|w| !w.is_empty()).map(|w| w.parse().ok()).collect::<Option<Vec<f64>>>();
    let mut rows: Vec<Option<Vec<f64>>> = text.trim().lines().map(row).collect();
    // The first line may name the columns.
    if rows.first().is_some_and(Option::is_none) {
        rows.remove(0);
    }
    Some((Way { points: rows.into_iter().collect::<Option<_>>()?, ..Default::default() }, Value::Null))
}

/// The path of a file, with the name of the file where it has none of its own.
pub fn from_file(f: &Path) -> Result<Way, String> {
    let way = read(&String::from_utf8_lossy(&bytes(f)?)).map_err(|e| format!("{}: {e}", f.display()))?;
    let mut way = way.filter(|w| !w.points.is_empty()).ok_or_else(|| format!("{}: there is no path in it", f.display()))?;
    way.name.get_or_insert_with(|| f.file_stem().filter(|n| *n != "-").map_or("path".into(), |n| n.to_string_lossy().into_owned()));
    Ok(way)
}

pub fn path(a: &PathArgs) -> Result<bool, String> {
    if a.map == Path::new("-") && a.file == Path::new("-") {
        return Err("the map and the path cannot both come from the standard input".into());
    }
    let s = with_margin(read_map(&a.map)?, a.margin);
    let known = ["post_mode", "epsilon", "turn", "turn_radius", "turn_accel"];
    if let Some((k, _)) = names(&a.set).find(|(k, _)| !known.contains(k)) {
        return Err(format!("{k} means nothing to a path that is there already; --set takes {}", known.join(", ")));
    }
    let way = from_file(&a.file)?;
    let name = way.name.unwrap_or_default();
    // A run that was saved with arcs is measured with the same ones, unless something else is asked for.
    let (turn_radius, turn_accel) = match way.turn {
        Some(Turn::Radius(r)) => (Some(r), None),
        Some(Turn::Accel(a)) => (None, Some(a)),
        None => (None, None),
    };
    let usual = Settings { planner: name, seed: 0, turn: way.turn.is_some(), turn_radius, turn_accel, ..Default::default() };
    let set = put(Settings { post: a.post.clone().unwrap_or(usual.post.clone()), ..usual }, &a.set)?;
    counts(names(&a.set), &[(set.clone(), s.moving())])?;
    a.air.wind().check()?;
    let w = World::new(&s)?;
    let t = Instant::now();
    let ms = way.ms;
    let way = points(&s, &way.points)?;
    // A path without times on a map that moves is no path that a check could say something about.
    whole(&s, &way)?;
    let r = adopt(&s, &w, way, set, Effort { ms, ..Default::default() }, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true)?;
    report(&s, &w, &r, a.air.asked(a.fly), a.json)
}
