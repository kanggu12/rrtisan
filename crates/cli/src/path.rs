//! A path from a file: checked, measured, improved and flown like one that was planned here.

use crate::{Air, bytes, counts, names, put, read_map, report, with_margin};
use clap::Args;
use rrtisan_engine::api::{points, whole};
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::{Effort, Settings, adopt};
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
    /// How it is improved: post_mode or epsilon, as in `--set post_mode=fine`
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

/// The points in a file, with the name and the time of the planner if it tells them, as the pages read it.
pub fn read(text: &str) -> Option<(Vec<Vec<f64>>, Option<String>, f64)> {
    // Some editors begin a file with a mark that nobody sees.
    let text = text.trim_start_matches('\u{feff}');
    let list = |v: &Value| serde_json::from_value::<Vec<Vec<f64>>>(v.clone()).ok();
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        if v.is_array() {
            return Some((list(&v)?, None, 0.0));
        }
        let of = v.get("run").unwrap_or(&v);
        let name = of["name"].as_str().or(of["settings"]["planner"].as_str());
        return Some((list(&of["path"])?, name.map(String::from), of["ms"].as_f64().or(of["counts"]["plan_ms"].as_f64()).unwrap_or(0.0)));
    }
    let row = |l: &str| l.split([' ', '\t', ',', ';']).filter(|w| !w.is_empty()).map(|w| w.parse().ok()).collect::<Option<Vec<f64>>>();
    let mut rows: Vec<Option<Vec<f64>>> = text.trim().lines().map(row).collect();
    // The first line may name the columns.
    if rows.first().is_some_and(Option::is_none) {
        rows.remove(0);
    }
    Some((rows.into_iter().collect::<Option<_>>()?, None, 0.0))
}

pub fn path(a: &PathArgs) -> Result<bool, String> {
    if a.map == Path::new("-") && a.file == Path::new("-") {
        return Err("the map and the path cannot both come from the standard input".into());
    }
    let s = with_margin(read_map(&a.map)?, a.margin);
    if let Some((k, _)) = names(&a.set).find(|(k, _)| !["post_mode", "epsilon"].contains(k)) {
        return Err(format!("{k} means nothing to a path that is there already; --set takes post_mode and epsilon"));
    }
    let (way, name, ms) =
        read(&String::from_utf8_lossy(&bytes(&a.file)?)).filter(|p| !p.0.is_empty()).ok_or_else(|| format!("{}: there is no path in it", a.file.display()))?;
    let name = name.unwrap_or_else(|| a.file.file_stem().filter(|n| *n != "-").map_or("path".into(), |n| n.to_string_lossy().into_owned()));
    let usual = Settings { planner: name, seed: 0, ..Default::default() };
    let set = put(Settings { post: a.post.clone().unwrap_or(usual.post.clone()), ..usual }, &a.set)?;
    counts(names(&a.set), &[(set.clone(), s.moving())])?;
    a.air.wind().check()?;
    let w = World::new(&s)?;
    let t = Instant::now();
    let way = points(&s, &way)?;
    // A path without times on a map that moves is no path that a check could say something about.
    whole(&s, &way)?;
    let r = adopt(&s, &w, way, set, Effort { ms, ..Default::default() }, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true)?;
    report(&s, &w, &r, a.air.asked(a.fly), a.json)
}
