//! rrtisan on the command line: plan, compare, convert maps, and serve the web app.

mod bench;
mod drill;
mod http;
mod lessons;
mod plug;
mod serve;
mod study;
mod wind;

use clap::{Args, Parser, Subcommand};
use rrtisan_engine::math::v3;
use rrtisan_engine::physics::Wind;
use rrtisan_engine::planner::{PLANNERS, Settings, info, run};
use rrtisan_engine::scene::{Pt, Scene};
use rrtisan_engine::world::{MARGIN, World};
use rrtisan_engine::{fly, image, polygon};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Look into how a path becomes tight, how good it is, and what other methods lose
    Study(study::Lab),
    /// Write what the ranking network learns from (see train/rank.py)
    #[command(hide = true)]
    Lessons(lessons::Lessons),
    /// List the planners
    Planners {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Check, make or convert maps, and list the examples
    Map {
        #[command(subcommand)]
        what: MapWhat,
    },
}

#[derive(Subcommand)]
enum MapWhat {
    /// Tell what is in a map, or what is wrong with it
    Check {
        /// Map file, the name of an example such as city, or - for standard input
        map: PathBuf,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// List the example maps, which every command takes by name
    Examples,
    /// Write a map in the current format; reads .rrtmap and .jgk
    Convert {
        /// Map file, or - for standard input
        map: PathBuf,
        /// File to write, or - for standard output
        out: PathBuf,
    },
    /// Make a map by chance: clutter, maze, traffic, city or forest
    Random {
        /// clutter, maze, traffic, city or forest
        kind: String,
        /// File to write, or - for standard output
        out: PathBuf,
        /// Another seed gives another map, the same one always the same
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// About how many obstacles, or how many cells of a maze
        #[arg(long, default_value_t = 40)]
        count: usize,
        /// Share of them that moves, from 0 to 1, in clutter and city; in traffic all do
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        moving: f64,
    },
    /// Make a flat map from the dark areas of a PGM picture
    Picture {
        /// Binary PGM file (P5), or - for standard input
        picture: PathBuf,
        /// File to write, or - for standard output
        out: PathBuf,
        /// Gray value below which a pixel is an obstacle
        #[arg(long, default_value_t = 128)]
        level: u8,
        /// Pixels by which an outline may differ from the picture
        #[arg(long, default_value_t = 1.0, allow_negative_numbers = true)]
        tolerance: f64,
    },
}

/// Settings of a planner, the same for `run` and `bench`.
#[derive(Args, Clone)]
pub struct Tune {
    /// Greatest number of samples; without it 5000
    #[arg(long)]
    samples: Option<usize>,
    /// Greatest planning time in milliseconds
    #[arg(long, allow_negative_numbers = true)]
    time_ms: Option<f64>,
    /// Use all samples instead of stopping at the first path
    #[arg(long)]
    all_samples: bool,
    /// Greatest length of a new branch
    #[arg(long, allow_negative_numbers = true)]
    step: Option<f64>,
    /// Distance to keep from the obstacles beyond the radius of the vehicle, in place of the one in the map
    #[arg(long, allow_negative_numbers = true)]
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
    /// Another seed gives another run, the same one always the same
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
    /// Mean wind ten meters above the ground, in meters per second; includes --fly
    #[arg(long, value_name = "SPEED")]
    wind: Option<f64>,
    /// Where the wind blows to, in degrees counterclockwise from the x axis
    #[arg(long, value_name = "DEGREES", default_value_t = 0.0, allow_negative_numbers = true, requires = "wind")]
    wind_to: f64,
    /// Strength of the gusts, 1 being usual for the wind
    #[arg(long, value_name = "FACTOR", default_value_t = 1.0, requires = "wind")]
    gusts: f64,
    /// Another seed gives other gusts
    #[arg(long, default_value_t = 1, requires = "wind")]
    wind_seed: u64,
}

impl Air {
    pub fn wind(&self) -> Wind {
        Wind { speed: self.wind.unwrap_or(0.0), to: self.wind_to, gusts: self.gusts, seed: self.wind_seed }
    }
}

/// Seeds of `runs` runs from a first one on.
pub fn seeds(first: u64, runs: u64) -> Result<std::ops::Range<u64>, String> {
    // JSON readers take whole numbers up to this one without loss.
    first.checked_add(runs).filter(|&e| e <= 1 << 53).map(|e| first..e).ok_or_else(|| "the seeds must stay below 2^53".into())
}

/// Middle of a list, or a line where there is nothing to tell.
pub fn told(x: f64, digits: usize) -> String {
    if x.is_nan() { "-".into() } else { format!("{x:.digits$}") }
}

/// A number in a table for other programs, or nothing where there is none.
pub fn cell(x: Option<f64>) -> String {
    x.map_or(String::new(), |x| x.to_string())
}

/// What a run was told beyond the defaults, as `--set` takes it: `post=contact step=9`.
pub fn changed(set: &Settings) -> String {
    let all = |s: &Settings| serde_json::to_value(s).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let usual = all(&Settings::default());
    let mut list: Vec<String> = all(set)
        .iter()
        // The first two have columns of their own, and the threads change no path.
        .filter(|(k, v)| !["planner", "seed", "threads"].contains(&k.as_str()) && !v.is_null() && usual.get(*k) != Some(v))
        .map(|(k, v)| match (v.as_str(), v.as_f64()) {
            (Some(w), _) => format!("{k}={w}"),
            (_, Some(x)) => format!("{k}={x}"),
            _ => format!("{k}={v}"),
        })
        .collect();
    list.sort();
    list.join(" ")
}

/// The planner that somebody means by `RRT*`, `bit_star` or `Taut-RRT*`, by the name that the list has for it.
pub fn planner(name: &str) -> Result<String, String> {
    let name = name.trim();
    let id = name.to_lowercase().replace(['_', ' '], "-").replace('*', "-star");
    // `info` also knows the name that a planner had before.
    if let Some(p) = info(&id).or_else(|| PLANNERS.iter().find(|p| p.name.eq_ignore_ascii_case(name))) {
        return Ok(p.id.into());
    }
    if id.split_once(':').is_some_and(|(p, _)| info(p).is_some()) {
        return Err(format!("\"{name}\" is a way of replanning, which only `rrtisan fly` knows"));
    }
    Err(format!("there is no planner \"{name}\"; choose one of {}", PLANNERS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))
}

/// A number with its noun: `1 obstacle`, `2 obstacles`.
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// How many threads a run has when others run beside it: one, unless a setting says more.
pub fn alone(set: &mut Settings) {
    set.threads = set.threads.max(1);
}

impl Tune {
    /// A setting that none of the planners looks at would change nothing, and nobody would notice. `moving` tells whether
    /// obstacles move.
    pub fn used(&self, planners: &[String], moving: bool) -> Result<(), String> {
        let s = self.settings("taut-rrt-star", 1)?;
        let list: Vec<_> = planners.iter().filter_map(|p| info(p.trim().split(':').next()?)).collect();
        // A planner that does not exist is named elsewhere, and one from outside takes what it takes.
        if list.len() < planners.len() {
            return Ok(());
        }
        let flags =
            [("samples", "--samples", self.samples.is_some()), ("stop_at_goal", "--all-samples", self.all_samples), ("step", "--step", self.step.is_some())];
        let flags = flags.into_iter().filter(|f| f.2).map(|f| (f.0, f.1));
        for (k, said) in flags.chain(self.set.iter().filter_map(|s| s.split_once('=')).map(|(k, _)| (k, k))) {
            let lacks = |what: &str| Err(format!("{said} means nothing without {what}"));
            match k {
                // Every planner has these.
                "time_ms" | "threads" | "post" => {}
                "post_mode" if s.post == "none" => return lacks("post"),
                "epsilon" if !["midpoint", "bisect"].contains(&s.post.as_str()) => return lacks("post=midpoint or post=bisect"),
                "post_mode" | "epsilon" => {}
                _ if !list.iter().any(|p| p.uses.contains(&k)) => {
                    let names: Vec<&str> = list.iter().map(|p| p.name).collect();
                    return Err(format!("{said} means nothing to {}", names.join(", ")));
                }
                "mix" if s.ranking != "network" => return lacks("ranking=network"),
                "pace" if !moving => return lacks("moving obstacles"),
                _ => {}
            }
        }
        Ok(())
    }

    pub fn settings(&self, planner: &str, seed: u64) -> Result<Settings, String> {
        let usual = serde_json::to_value(Settings { planner: planner.into(), seed, ..Default::default() }).map_err(|e| e.to_string())?;
        let mut v = usual.clone();
        for s in &self.set {
            let (k, x) = s.split_once('=').ok_or_else(|| format!("\"{s}\" is not of the form name=value"))?;
            // These name the runs. Here they would only change what a row stands for.
            if k == "planner" || k == "seed" {
                return Err(format!("{k} is not for --set; use --{k}{}", if k == "planner" { " or --planners" } else { "" }));
            }
            // Numbers and true or false are themselves; everything else is a word.
            v[k] = serde_json::from_str(x).unwrap_or_else(|_| serde_json::Value::String(x.into()));
            // Each on its own, so that the message can name the one that is wrong. Those without a default are numbers.
            let mut one = usual.clone();
            one[k] = v[k].clone();
            if let Err(e) = serde_json::from_value::<Settings>(one) {
                let want = match usual.get(k) {
                    _ if e.to_string().contains("unknown field") => {
                        // Each planner names what it looks at; the others are for all of them.
                        let mut all: Vec<&str> =
                            PLANNERS.iter().flat_map(|p| p.uses).copied().chain(["time_ms", "threads", "post", "post_mode", "epsilon"]).collect();
                        all.sort_unstable();
                        all.dedup();
                        all.retain(|&x| x != "seed");
                        return Err(format!("there is no setting \"{k}\"; choose one of {}", all.join(", ")));
                    }
                    Some(d) if d.is_boolean() => "true or false",
                    Some(d) if d.is_string() => "a word",
                    Some(d) if d.is_u64() => "a whole number from 0 on",
                    _ => "a number",
                };
                return Err(format!("{k} is \"{x}\", but must be {want}"));
            }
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
    let mut names: Vec<String> = Examples::iter().filter_map(|f| f.strip_suffix(".rrtmap").map(str::to_string)).collect();
    // The files come in the order of their whole names, in which spiral-3d is before spiral.
    names.sort();
    names
}

/// The example that `city` or `city.rrtmap` names.
fn example(p: &Path) -> Option<Vec<u8>> {
    let name = p.to_str()?;
    Examples::get(&format!("{}.rrtmap", name.strip_suffix(".rrtmap").unwrap_or(name))).map(|f| f.data.into_owned())
}

/// All of a file, or of the standard input if it is called -.
fn bytes(p: &Path) -> Result<Vec<u8>, String> {
    if p != Path::new("-") {
        return std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    }
    let mut b = Vec::new();
    std::io::stdin().read_to_end(&mut b).map_err(|e| format!("standard input: {e}"))?;
    Ok(b)
}

pub fn read_map(p: &Path) -> Result<Scene, String> {
    let bytes = if p == Path::new("-") {
        bytes(p)?
    } else {
        match std::fs::read(p) {
            // A file goes before an example of the same name.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound || p.is_dir() => example(p).ok_or_else(|| {
                let not = if p.is_dir() { format!("{} is a folder", p.display()) } else { format!("there is no file {}", p.display()) };
                format!("{not}, and no example has that name; those are {}", examples().join(", "))
            })?,
            b => b.map_err(|e| format!("{}: {e}", p.display()))?,
        }
    };
    // Old maps can carry bytes that are not UTF-8 in no place that matters.
    let name = if p == Path::new("-") { "standard input".into() } else { p.display().to_string() };
    Scene::read(&String::from_utf8_lossy(&bytes)).map_err(|e| format!("{name}: {e}"))
}

fn main() -> ExitCode {
    // The first process of a container gets no signal that it has not asked for: Ctrl+C would do nothing there.
    #[cfg(target_os = "linux")]
    if std::process::id() == 1 {
        let _ = ctrlc::set_handler(|| std::process::exit(130));
    }
    let r = match Cli::parse().what {
        None => serve::serve(&serve::Serve::default()),
        Some(What::Serve(s)) => serve::serve(&s),
        Some(What::Run(a)) => plan(&a),
        Some(What::Bench(b)) => bench::bench(&b),
        Some(What::Fly(f)) => drill::fly(&f),
        Some(What::Wind(w)) => wind::wind(&w),
        Some(What::Study(w)) => study::lab(&w),
        Some(What::Lessons(l)) => lessons::write(&l),
        Some(What::Planners { json }) => planners(json),
        Some(What::Map { what }) => map(&what),
    };
    // What waits in the buffer can be lost as well.
    lost(std::io::stdout().flush());
    let r = match LOST.lock().ok().and_then(|mut l| l.take()) {
        Some(e) if r.is_ok() => Err(format!("standard output: {e}")),
        _ => r,
    };
    match r {
        Ok(good) => ExitCode::from(!good as u8),
        Err(e) => {
            eprintln!("rrtisan: {e}");
            ExitCode::from(2)
        }
    }
}

/// The first fault of the standard output. The program ends with it, so that nobody takes half a file for a whole one.
static LOST: Mutex<Option<String>> = Mutex::new(None);

/// Whether nobody reads what is written any more.
static GONE: AtomicBool = AtomicBool::new(false);
pub fn gone() -> bool {
    GONE.load(Ordering::Relaxed)
}

/// Keeps a fault; a reader that has gone away, as `head` does, is none.
fn lost(r: std::io::Result<()>) {
    match r {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => GONE.store(true, Ordering::Relaxed),
        Err(e) => {
            if let Ok(mut l) = LOST.lock() {
                l.get_or_insert(e.to_string());
            }
        }
        Ok(()) => {}
    }
}

/// Text to standard output.
pub fn say(s: &str) {
    lost(std::io::stdout().lock().write_all(s.as_bytes()));
}

/// Text to a file, or to standard output if that is called -.
fn write(to: &Path, text: &str) -> Result<(), String> {
    if to == Path::new("-") {
        say(text);
        return Ok(());
    }
    std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))
}

fn planners(json: bool) -> Result<bool, String> {
    if json {
        say(&format!("{}\n", serde_json::to_string_pretty(PLANNERS).map_err(|e| e.to_string())?));
        return Ok(true);
    }
    for p in PLANNERS {
        let maps = [(p.flat, "2D"), (p.space, "3D"), (p.moving, "moving")].iter().filter(|m| m.0).map(|m| m.1).collect::<Vec<_>>().join(" ");
        say(&format!("{:24}{:18}{}\n", p.id, maps, p.idea));
        if !p.uses.is_empty() {
            say(&format!("{:42}{}\n", "", p.uses.join(" ")));
        }
    }
    Ok(true)
}

fn plan(a: &RunArgs) -> Result<bool, String> {
    let id = planner(&a.planner)?;
    let s = with_margin(read_map(&a.map)?, a.tune.margin);
    a.tune.used(std::slice::from_ref(&id), s.moving())?;
    let set = a.tune.settings(&id, seeds(a.seed, 1)?.start)?;
    a.air.wind().check()?;
    let w = World::new(&s)?;
    let t = Instant::now();
    let (r, _) = run(&s, &w, &set, false, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true)?;
    let flight = if a.fly || a.air.wind.is_some() { fly::fly(&s, &r.path, a.air.wind())? } else { None };
    if a.json {
        let v = serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "run": r, "flight": flight });
        say(&format!("{}\n", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?));
        return Ok(r.verdict.ok);
    }
    let name = info(&id).map_or("", |p| p.name);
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
    if let Some(why) = w.too_far().filter(|_| r.cost.is_none()) {
        line("note", why);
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
            let blocked: Vec<&str> = [("start", w.start), ("goal", w.goal)].iter().filter(|e| !w.free_at(e.1, MARGIN)).map(|e| e.0).collect();
            // What keeps every planner from an answer, and what is said in vain.
            let (far, idle) = (w.too_far(), s.idle());
            let edges: usize = w.bodies.iter().map(|b| b.edges.len()).sum();
            let open = rrtisan_engine::open::open(&w);
            if *json {
                say(&format!(
                    "{}\n",
                    serde_json::json!({ "ok": blocked.is_empty() && far.is_none(), "dim": s.dim, "obstacles": s.obstacles.len(), "moving": s.moving(), "edges": edges, "blocked": blocked, "too_far": far, "without_effect": idle, "open": open })
                ));
            } else {
                let moving = s.obstacles.iter().filter(|o| o.motion.is_some()).count();
                say(&format!("{}D, {}, {moving} of them moving, {edges} edges\n", s.dim, count(s.obstacles.len(), "obstacle")));
                say(&format!(
                    "{:.1} % of it is blocked for the vehicle; a mean free way of {:.4}, {:.1} % of that in an empty map\n",
                    open.blocked * 100.0,
                    open.way,
                    open.share * 100.0
                ));
                blocked.iter().for_each(|b| say(&format!("the {b} lies inside an obstacle, or nearer to one than the radius of the vehicle and its margin\n")));
                far.iter().chain(&idle).for_each(|why| say(&format!("{why}\n")));
            }
            Ok(blocked.is_empty() && far.is_none())
        }
        MapWhat::Examples => {
            for name in examples() {
                let s = read_map(Path::new(&name))?;
                let moving = if s.moving() { ", moving" } else { "" };
                say(&format!("{:24}{} ({}D, {}{moving})\n", name, s.name, s.dim, count(s.obstacles.len(), "obstacle")));
            }
            Ok(true)
        }
        MapWhat::Convert { map, out } => {
            let s = read_map(map)?;
            write(out, &s.write())?;
            Ok(true)
        }
        MapWhat::Random { kind, out, seed, count: n, moving } => {
            if *moving != 0.0 && !["clutter", "city"].contains(&kind.as_str()) {
                return Err(format!("--moving is for clutter and city, and changes nothing in a map of the kind {kind}"));
            }
            let s = rrtisan_engine::random::random(kind, *seed, *n, *moving)?;
            write(out, &s.write())?;
            if out != Path::new("-") {
                say(&format!("{}\n", count(s.obstacles.len(), "obstacle")));
            }
            Ok(true)
        }
        MapWhat::Picture { picture, out, level, tolerance } => {
            if !(*tolerance >= 0.0 && tolerance.is_finite()) {
                return Err("--tolerance must be a number from 0 on".into());
            }
            let (w, h, gray) = pgm(&bytes(picture)?)?;
            let mut s = Scene::empty(2, v3(w as f64, h as f64, 0.0));
            s.obstacles = image::trace(w, h, &gray, *level, *tolerance)
                .into_iter()
                .map(|polygon::Region { outer, holes }| rrtisan_engine::scene::Obstacle { outline: outer, holes, ..Default::default() })
                .collect();
            if let Some((from, to)) = ends(w, h, |x, y| gray[(h - 1 - y) * w + x] >= *level) {
                (s.start, s.goal) = (from, to);
            }
            // A picture full of noise gives more than a map may have.
            s.check()?;
            write(out, &s.write())?;
            if out != Path::new("-") {
                say(&format!("{}\n", count(s.obstacles.len(), "obstacle")));
            }
            Ok(true)
        }
    }
}

/// A start and a goal on a picture: in the middle of the first free places from the left and from the right, as the pages
/// choose them. None if there is no free place.
fn ends(w: usize, h: usize, free: impl Fn(usize, usize) -> bool) -> Option<(Pt, Pt)> {
    // From the middle of a column up and down by turns.
    let seek =
        |x: usize| (0..h / 2).step_by(3).flat_map(|d| [h / 2 + d, h / 2 - d]).find(|&y| y > 0 && y < h && free(x, y)).map(|y| Pt(v3(x as f64, y as f64, 0.0)));
    let edge = (w as f64 * 0.04).round() as usize;
    Some(((edge.max(1)..w).step_by(4).find_map(seek)?, (1..w.saturating_sub(edge)).rev().step_by(4).find_map(seek)?))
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
    let (Some(w), Some(h), Some(most)) = (number(), number(), number()) else {
        return Err(bad());
    };
    if most != 255 {
        return Err(format!("the greatest value of the picture is {most}, but only 255 is read"));
    }
    if w == 0 || h == 0 {
        return Err("the picture has no size".into());
    }
    // Some programs end the file with a line break.
    let end = w.checked_mul(h).and_then(|n| n.checked_add(at + 1));
    let gray = end.and_then(|e| b.get(at + 1..e)).ok_or("the picture ends before its last row")?;
    Ok((w, h, gray.to_vec()))
}
