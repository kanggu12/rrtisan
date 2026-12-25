//! rrtisan on the command line: plan, compare, convert maps, and serve the web app.

mod bench;
mod drill;
mod http;
mod lessons;
mod plug;
mod serve;
mod wind;

use clap::{Args, Parser, Subcommand};
use rrtisan_engine::physics::Wind;
use rrtisan_engine::planner::{PLANNERS, Settings, info, run};
use rrtisan_engine::scene::Scene;
use rrtisan_engine::world::World;
use rrtisan_engine::{fly, image, polygon};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// The same on every system, so that times can be compared.
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The example maps, which are thus there without the files as well.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../examples"]
struct Examples;

#[derive(Parser)]
#[command(name = "rrtisan", version, about = "Path planning simulator: RRT and its relatives in the plane, in space, and among moving obstacles")]
struct Cli {
    #[command(subcommand)]
    what: Option<What>,
}

#[derive(Subcommand)]
enum What {
    /// Open the simulator in the browser (what happens without any command)
    Serve(serve::Serve),
    /// Plan one path
    Run(RunArgs),
    /// Compare planners over many seeds
    Bench(bench::Bench),
    /// Fly a map whose obstacles change their course, and plan again at every cycle
    Fly(drill::Fly),
    /// Fly the paths of planners in stronger and stronger wind
    Wind(wind::Wind),
    /// Write what the ranking network learns from (see train/rank.py)
    #[command(hide = true)]
    Lessons(lessons::Lessons),
    /// List the planners
    Planners {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Check a map, or convert one to the current format
    Map {
        #[command(subcommand)]
        what: MapWhat,
    },
}

#[derive(Subcommand)]
enum MapWhat {
    /// Tell what is in a map, or what is wrong with it
    Check {
        map: PathBuf,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// List the example maps, which every command takes by name
    Examples,
    /// Write a map in the current format; reads .rrtmap and .jgk
    Convert { map: PathBuf, out: PathBuf },
    /// Make a map by chance: clutter, maze, traffic, city or forest
    Random {
        kind: String,
        out: PathBuf,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// About how many obstacles
        #[arg(long, default_value_t = 40)]
        count: usize,
        /// Share of them that moves, in clutter and city
        #[arg(long, default_value_t = 0.0)]
        moving: f64,
    },
    /// Make a flat map from the dark areas of a PGM picture
    Picture {
        picture: PathBuf,
        out: PathBuf,
        /// Gray value below which a pixel is an obstacle
        #[arg(long, default_value_t = 128)]
        level: u8,
        /// Pixels by which an outline may differ from the picture
        #[arg(long, default_value_t = 1.0)]
        tolerance: f64,
    },
}

/// Settings of a planner, the same for `run` and `bench`.
#[derive(Args, Clone)]
pub struct Tune {
    /// Greatest number of samples
    #[arg(long)]
    samples: Option<usize>,
    /// Greatest planning time in milliseconds
    #[arg(long)]
    time_ms: Option<f64>,
    /// Use all samples instead of stopping at the first path
    #[arg(long)]
    all_samples: bool,
    /// Greatest length of a new branch
    #[arg(long)]
    step: Option<f64>,
    /// Distance to keep from the obstacles beyond the radius of the vehicle, in place of the one in the map
    #[arg(long)]
    pub margin: Option<f64>,
    /// Any other setting, as in `--set depth=2`; see `rrtisan planners`
    #[arg(long = "set", value_name = "NAME=VALUE")]
    set: Vec<String>,
    /// Improvement of the finished path: none, shortcut, midpoint, bisect or contact
    #[arg(long)]
    post: Option<String>,
}

#[derive(Args)]
struct RunArgs {
    /// Map file, the name of an example such as city, or - for standard input
    map: PathBuf,
    /// Name from `rrtisan planners`
    #[arg(short, long, default_value = "rrt-connect")]
    planner: String,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[command(flatten)]
    tune: Tune,
    /// Also fly the path with the vehicle of the map, as a body with mass, rotors and drag
    #[arg(long)]
    fly: bool,
    #[command(flatten)]
    air: Air,
    /// Print the whole result as JSON
    #[arg(long)]
    json: bool,
}

/// Wind for flights.
#[derive(Args)]
pub struct Air {
    /// Mean wind ten metres above the ground, in metres per second; includes --fly
    #[arg(long, value_name = "SPEED")]
    wind: Option<f64>,
    /// Where the wind blows to, in degrees counterclockwise from the x axis
    #[arg(long, value_name = "DEGREES", default_value_t = 0.0, allow_negative_numbers = true)]
    wind_to: f64,
    /// Strength of the gusts, 1 being usual for the wind
    #[arg(long, value_name = "FACTOR", default_value_t = 1.0)]
    gusts: f64,
    #[arg(long, default_value_t = 1)]
    wind_seed: u64,
}

impl Air {
    pub fn wind(&self) -> Wind {
        Wind { speed: self.wind.unwrap_or(0.0), to: self.wind_to, gusts: self.gusts, seed: self.wind_seed }
    }
}

impl Tune {
    pub fn settings(&self, planner: &str, seed: u64) -> Result<Settings, String> {
        let mut v = serde_json::to_value(Settings { planner: planner.into(), seed, ..Default::default() }).map_err(|e| e.to_string())?;
        for s in &self.set {
            let (k, x) = s.split_once('=').ok_or_else(|| format!("\"{s}\" is not of the form name=value"))?;
            // Numbers and true or false are themselves; everything else is a word.
            v[k] = serde_json::from_str(x).unwrap_or_else(|_| serde_json::Value::String(x.into()));
        }
        let mut s: Settings = serde_json::from_value(v).map_err(|e| e.to_string())?;
        s.samples = self.samples.unwrap_or(s.samples);
        s.time_ms = self.time_ms.or(s.time_ms);
        s.step = self.step.or(s.step);
        s.stop_at_goal &= !self.all_samples;
        s.post = self.post.clone().unwrap_or(s.post);
        Ok(s)
    }
}

pub fn with_margin(mut s: Scene, margin: Option<f64>) -> Scene {
    s.vehicle.margin = margin.unwrap_or(s.vehicle.margin);
    s
}

/// What the examples are called, without the ending.
fn examples() -> Vec<String> {
    Examples::iter().filter_map(|f| f.strip_suffix(".rrtmap").map(str::to_string)).collect()
}

/// The example that `city` or `city.rrtmap` names.
fn example(p: &Path) -> Option<Vec<u8>> {
    let name = p.to_str()?;
    Examples::get(&format!("{}.rrtmap", name.strip_suffix(".rrtmap").unwrap_or(name))).map(|f| f.data.into_owned())
}

pub fn read_map(p: &Path) -> Result<Scene, String> {
    let mut text = String::new();
    if p == Path::new("-") {
        std::io::stdin().read_to_string(&mut text).map_err(|e| format!("standard input: {e}"))?;
    } else {
        let bytes = match std::fs::read(p) {
            // A file goes before an example of the same name.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                example(p).ok_or_else(|| format!("there is no file {}, nor an example of that name ({})", p.display(), examples().join(", ")))?
            }
            b => b.map_err(|e| format!("{}: {e}", p.display()))?,
        };
        // Old maps can carry bytes that are not UTF-8 in no place that matters.
        text = String::from_utf8_lossy(&bytes).into_owned();
    }
    Scene::read(&text).map_err(|e| format!("{}: {e}", p.display()))
}

fn main() -> ExitCode {
    let r = match Cli::parse().what {
        None => serve::serve(&serve::Serve::default()),
        Some(What::Serve(s)) => serve::serve(&s),
        Some(What::Run(a)) => plan(&a),
        Some(What::Bench(b)) => bench::bench(&b),
        Some(What::Fly(f)) => drill::fly(&f),
        Some(What::Wind(w)) => wind::wind(&w),
        Some(What::Lessons(l)) => lessons::write(&l),
        Some(What::Planners { json }) => planners(json),
        Some(What::Map { what }) => map(&what),
    };
    match r {
        Ok(good) => ExitCode::from(!good as u8),
        Err(e) => {
            eprintln!("rrtisan: {e}");
            ExitCode::from(2)
        }
    }
}

/// Text to standard output; a reader that has gone away is no error.
pub fn say(s: &str) {
    let _ = std::io::stdout().lock().write_all(s.as_bytes());
}

fn planners(json: bool) -> Result<bool, String> {
    if json {
        say(&format!("{}\n", serde_json::to_string_pretty(PLANNERS).map_err(|e| e.to_string())?));
        return Ok(true);
    }
    for p in PLANNERS {
        let maps = [(p.flat, "2D"), (p.space, "3D"), (p.moving, "moving")].iter().filter(|m| m.0).map(|m| m.1).collect::<Vec<_>>().join(" ");
        say(&format!("{:24}{:18}{}\n{:24}{:18}{}\n", p.id, maps, p.idea, "", "", p.uses.join(" ")));
    }
    Ok(true)
}

fn plan(a: &RunArgs) -> Result<bool, String> {
    let s = with_margin(read_map(&a.map)?, a.tune.margin);
    let set = a.tune.settings(&a.planner, a.seed)?;
    let w = World::new(&s)?;
    let t = Instant::now();
    let (r, _) = run(&s, &w, &set, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_| true)?;
    let flight = if a.fly || a.air.wind.is_some() { fly::fly(&s, &r.path, a.air.wind()) } else { None };
    if a.json {
        let v = serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "run": r, "flight": flight });
        say(&format!("{}\n", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?));
        return Ok(r.verdict.ok);
    }
    let name = info(&a.planner).map_or("", |p| p.name);
    let mut out = String::new();
    let mut line = |k: &str, v: String| out.push_str(&format!("{k:12}{v}\n"));
    line("planner", name.into());
    match r.cost {
        Some(_) => {
            line("length", format!("{:.4}", r.verdict.length));
            if let Some(x) = r.verdict.action {
                line("action", format!("{x:.4}"));
            }
            line("bound", format!("{:.4}", r.bound));
            line("clearance", r.verdict.clearance.map_or("no obstacles".into(), |c| format!("{c:.4}")));
        }
        None => line("length", "no path".into()),
    }
    line("check", if r.verdict.ok { "passed".into() } else { format!("failed: {}", r.verdict.fault) });
    line(
        "time",
        format!("{:.3} ms, first path after {}", r.counts.plan_ms + r.counts.post_ms, r.counts.first_ms.map_or("never".into(), |t| format!("{t:.3} ms"))),
    );
    line("effort", format!("{} samples, {} nodes, {} collision checks", r.counts.samples, r.counts.nodes, r.counts.checks));
    if !r.note.is_empty() {
        line("note", r.note.clone());
    }
    if let Some(f) = flight {
        let near = f.clearance.map_or("no obstacles".into(), |c| format!("clearance {c:.4} at {:.2} s", f.closest_at));
        line("flight", format!("{:.2} s, up to {:.4} off the path, {near}", f.seconds, f.off));
        if let (Some(tilt), Some(e)) = (f.top_tilt, f.energy) {
            line("", format!("tilted by up to {tilt:.1} degrees, {:.1} kJ", e / 1e3));
        }
        line(
            "",
            match f.broken {
                Some(t) => format!("broken by an impact at {t:.2} s"),
                None if f.arrived => format!("arrived, {} contacts", f.contacts.len()),
                None => "not at the goal at the end".into(),
            },
        );
    }
    line("run", r.hash.clone());
    say(&out);
    Ok(r.verdict.ok)
}

fn map(w: &MapWhat) -> Result<bool, String> {
    match w {
        MapWhat::Check { map, json } => {
            let s = read_map(map)?;
            let w = World::new(&s)?;
            let blocked: Vec<&str> = [("start", w.start), ("goal", w.goal)].iter().filter(|e| !w.free_at(e.1, -1e-6)).map(|e| e.0).collect();
            let edges: usize = w.bodies.iter().map(|b| b.edges.len()).sum();
            let open = rrtisan_engine::open::open(&w);
            if *json {
                say(&format!(
                    "{}\n",
                    serde_json::json!({ "ok": blocked.is_empty(), "dim": s.dim, "obstacles": s.obstacles.len(), "moving": s.moving(), "edges": edges, "blocked": blocked, "open": open })
                ));
            } else {
                let moving = s.obstacles.iter().filter(|o| o.motion.is_some()).count();
                say(&format!("{}D, {} obstacles, {moving} of them moving, {edges} edges\n", s.dim, s.obstacles.len()));
                say(&format!(
                    "{:.1} % of it is blocked for the vehicle; a mean free way of {:.4}, {:.1} % of that in an empty map\n",
                    open.blocked * 100.0,
                    open.way,
                    open.share * 100.0
                ));
                blocked.iter().for_each(|b| say(&format!("the {b} lies inside an obstacle\n")));
            }
            Ok(blocked.is_empty())
        }
        MapWhat::Examples => {
            for name in examples() {
                let s = read_map(Path::new(&name))?;
                let moving = if s.moving() { ", moving" } else { "" };
                say(&format!("{:24}{} ({}D, {} obstacles{moving})\n", name, s.name, s.dim, s.obstacles.len()));
            }
            Ok(true)
        }
        MapWhat::Convert { map, out } => {
            let s = read_map(map)?;
            std::fs::write(out, s.write()).map_err(|e| format!("{}: {e}", out.display()))?;
            Ok(true)
        }
        MapWhat::Random { kind, out, seed, count, moving } => {
            let s = rrtisan_engine::random::random(kind, *seed, *count, *moving)?;
            std::fs::write(out, s.write()).map_err(|e| format!("{}: {e}", out.display()))?;
            Ok(true)
        }
        MapWhat::Picture { picture, out, level, tolerance } => {
            let (w, h, gray) = pgm(&std::fs::read(picture).map_err(|e| format!("{}: {e}", picture.display()))?)?;
            let mut s = Scene::empty(2, rrtisan_engine::math::v3(w as f64, h as f64, 0.0));
            s.obstacles = image::trace(w, h, &gray, *level, *tolerance)
                .into_iter()
                .map(|polygon::Region { outer, holes }| rrtisan_engine::scene::Obstacle { outline: outer, holes, ..Default::default() })
                .collect();
            std::fs::write(out, s.write()).map_err(|e| format!("{}: {e}", out.display()))?;
            say(&format!("{} obstacles\n", s.obstacles.len()));
            Ok(true)
        }
    }
}

/// Binary PGM (P5) with one byte per pixel, the simplest picture that every tool can write.
fn pgm(b: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut at = 0;
    let mut word = || -> Option<&[u8]> {
        loop {
            while b.get(at)?.is_ascii_whitespace() {
                at += 1;
            }
            if b[at] != b'#' {
                break;
            }
            while *b.get(at)? != b'\n' {
                at += 1;
            }
        }
        let from = at;
        while !b.get(at)?.is_ascii_whitespace() {
            at += 1;
        }
        Some(&b[from..at])
    };
    let bad = || "not a binary PGM picture with one byte per pixel".to_string();
    if word() != Some(b"P5") {
        return Err(bad());
    }
    let mut number = || word().and_then(|w| std::str::from_utf8(w).ok()).and_then(|w| w.parse::<usize>().ok());
    let (Some(w), Some(h), Some(255)) = (number(), number(), number()) else {
        return Err(bad());
    };
    let gray = b.get(at + 1..).filter(|g| w.checked_mul(h) == Some(g.len())).ok_or_else(bad)?;
    Ok((w, h, gray.to_vec()))
}
