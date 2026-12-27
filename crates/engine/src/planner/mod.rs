//! What all planners share: settings, samples, trees, the record of a run, and the list of planners.

pub mod apex_rrt;
pub mod batch;
pub mod bulk;
pub mod cycle;
pub mod graph;
pub mod post;
pub mod rrt;
pub mod rrtx;
pub mod si;
mod ways;

use crate::check::{Verdict, judge};
use crate::geometry::kd::{Kd, P4};
use crate::map::scene::Scene;
use crate::map::world::{MARGIN, Probe, World};
use crate::math::{Event, Rng, V3, ev, v3};
use crate::record::trace::Trace;
use crate::rewire::arcs::Turn;
use rrtisan_gpu::Loan;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const NONE: u32 = u32::MAX;

/// Settings of a run as the user gives them. What is left out is chosen from the map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Name from the list of planners.
    pub planner: String,
    pub seed: u64,
    /// Greatest number of samples.
    pub samples: usize,
    /// Greatest planning time in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<f64>,
    /// Stop at the first path instead of using all samples.
    pub stop_at_goal: bool,
    /// Greatest length of a new branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// Factor of the shrinking radius in which a new node looks for neighbors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f64>,
    /// Upper limit of that radius.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reach: Option<f64>,
    /// How many generations of ancestors Quick-RRT* tries; 0 stands for all.
    pub depth: usize,
    /// Share of samples that are the goal itself.
    pub goal_bias: f64,
    /// Draw again if a sample falls into an obstacle.
    pub skip_blocked: bool,
    /// No limit on the length of a branch and on the radius of the search for neighbors.
    pub unlimited: bool,
    /// After a new node the neighbors are also tried as parents of each other.
    pub mutual: bool,
    /// Draw only samples that can shorten the best path.
    pub informed: bool,
    /// Improvement of the finished path: `none`, `shortcut`, `midpoint`, `bisect` or `contact`.
    pub post: String,
    /// `once`, `repeat`, or `fine` to repeat also after every new corner.
    pub post_mode: String,
    /// Triangles lower than this are left alone by `midpoint` and `bisect`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub epsilon: Option<f64>,
    /// Cell size of the grid planners.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<f64>,
    /// Speed of the vehicle on the grid of SIPP.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    /// Length that counts as much as one second when planners look for the events nearby.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pace: Option<f64>,
    /// The vehicle needs room to turn: every corner of a path becomes an arc that it can fly.
    pub turn: bool,
    /// Least radius of such an arc on maps without motion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_radius: Option<f64>,
    /// Greatest acceleration on such an arc where obstacles move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_accel: Option<f64>,
    /// Search for a proof that no better path exists, after ApexRRT* is done.
    pub prove: bool,
    /// Restarts per round of ApexRRT*.
    pub batch: usize,
    /// Samples per batch of BIT*.
    pub per_batch: usize,
    /// Threads for one run; 0 takes all. The result does not depend on it, the time does.
    pub threads: usize,
    /// Whether a run of ApexRRT* that a limit of time ends uses the graphics card beside the cores, if there is one.
    pub gpu: bool,
    /// Share of the work of ApexRRT* that goes into weaving paths from contacts alone.
    pub weave: f64,
    /// Share of the tries at weaving in which a network says which way around an obstacle comes first.
    pub guess: f64,
    /// Share of the restarts of ApexRRT* that sample beside the edges at which a better path can bend.
    pub edges: f64,
    /// Share of the work of ApexRRT* that goes into a graph beside the restarts.
    pub graph: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            planner: "rrt-connect".into(),
            seed: 1,
            samples: 5000,
            time_ms: None,
            stop_at_goal: true,
            step: None,
            gamma: None,
            reach: None,
            depth: 1,
            goal_bias: 0.05,
            skip_blocked: false,
            unlimited: false,
            mutual: false,
            informed: false,
            post: "none".into(),
            post_mode: "repeat".into(),
            epsilon: None,
            cell: None,
            speed: None,
            pace: None,
            turn: false,
            turn_radius: None,
            turn_accel: None,
            prove: false,
            batch: 8,
            per_batch: 100,
            threads: 0,
            gpu: true,
            weave: 0.5,
            guess: 0.5,
            edges: 0.5,
            graph: 0.33,
        }
    }
}

/// The most samples that a run can have. No limit of time that anyone waits for is enough for so many.
pub const MANY: usize = 20_000_000;

impl Settings {
    /// What is missing for a setting to change anything in this run: another setting, or nothing that has a name if the
    /// planner does not look at it at all. `moving` tells whether obstacles move.
    pub fn idle(&self, name: &str, moving: bool) -> Option<&'static str> {
        match name {
            // They are about every run, whoever plans.
            "planner" | "time_ms" | "threads" | "post" => None,
            // A planner that has no arcs refuses them itself, and says so.
            "turn" => None,
            "post_mode" => (self.post == "none").then_some("post"),
            "epsilon" => (!["midpoint", "bisect"].contains(&self.post.as_str())).then_some("post=midpoint or post=bisect"),
            _ if !uses(&self.planner).contains(&name) => Some(""),
            "guess" => (self.weave == 0.0).then_some("weave"),
            // The card stands beside the searches of several cores, and those there are only for as long as a time says.
            "gpu" if self.time_ms.is_none() => Some("a limit of time"),
            "gpu" if self.stop_at_goal => Some("a search that goes on after the first path"),
            "gpu" if self.threads == 1 => Some("several threads"),
            "gpu" => self.turn.then_some("turn=false"),
            "pace" => (!moving).then_some("moving obstacles"),
            "turn_radius" => moving.then_some("a map that stands still; where obstacles move it is turn_accel").or((!self.turn).then_some("turn")),
            "turn_accel" => (!moving).then_some("moving obstacles; where nothing moves it is turn_radius").or((!self.turn).then_some("turn")),
            // The proof is one about paths whose corners are points.
            "prove" => self.turn.then_some("turn=false"),
            _ => None,
        }
    }

    /// What differs from the usual settings and counts in this run, as `--set` takes it: `post=contact step=9`.
    pub fn told(&self, moving: bool) -> String {
        let all = |s: &Settings| serde_json::to_value(s).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
        let usual = all(&Settings::default());
        let mut list: Vec<String> = all(self)
            .iter()
            // The first two have columns of their own, and the threads change no path.
            .filter(|(k, v)| !["planner", "seed", "threads"].contains(&k.as_str()) && !v.is_null() && usual.get(*k) != Some(v))
            .filter(|(k, _)| self.idle(k, moving).is_none())
            .map(|(k, v)| match (v.as_str(), v.as_f64()) {
                (Some(w), _) => format!("{k}={w}"),
                (_, Some(x)) => format!("{k}={x}"),
                _ => format!("{k}={v}"),
            })
            .collect();
        list.sort();
        list.join(" ")
    }

    /// Leaves the end of the search to its limit of time, for whoever has not said a number of samples.
    pub fn timed(mut self, said: bool) -> Self {
        if self.time_ms.is_some() && !said {
            self.samples = MANY;
        }
        self
    }

    /// The first setting that no planner could work with, and whether start and goal are free.
    pub fn check(&self, w: &World) -> Result<(), String> {
        let whole = |name: &str, x: usize, most: usize| if (1..=most).contains(&x) { Ok(()) } else { Err(format!("{name} must lie between 1 and {most}")) };
        whole("samples", self.samples, MANY)?;
        whole("batch", self.batch, 4096)?;
        whole("per_batch", self.per_batch, 1_000_000)?;
        for (name, x) in [("guess", self.guess), ("edges", self.edges), ("goal_bias", self.goal_bias)] {
            if !(0.0..=1.0).contains(&x) {
                return Err(format!("{name} must lie between 0 and 1"));
            }
        }
        for (name, x) in [("graph", self.graph), ("weave", self.weave)] {
            // The restarts always have something left.
            if !(0.0..=0.9).contains(&x) {
                return Err(format!("{name} must lie between 0 and 0.9"));
            }
        }
        if self.time_ms.is_some_and(|m| m.is_nan() || m < 0.0) {
            return Err("time_ms must not be negative".into());
        }
        for (name, x, all) in
            [("post", &self.post, &["none", "shortcut", "midpoint", "bisect", "contact"][..]), ("post_mode", &self.post_mode, &["once", "repeat", "fine"])]
        {
            if !all.contains(&x.as_str()) {
                return Err(format!("{name} is \"{x}\", but must be one of {}", all.join(", ")));
            }
        }
        if let Some(why) = info(&self.planner).filter(|_| self.turn).and_then(stiff) {
            return Err(why);
        }
        // Branches of no length would never arrive.
        let least = 1e-6 * (w.hi - w.lo).len();
        if self.step.is_some_and(|x| x < least) {
            return Err(format!("step must be at least {least:.3e}, a millionth of the map"));
        }
        for (what, e) in [("start", w.start), ("goal", w.goal)] {
            // Planners take the obstacles that much larger, so none of them could leave a place at a wall.
            if !w.free_at(e, MARGIN) {
                return Err(format!("the {what} lies inside an obstacle, or not farther from one than the radius of the vehicle and its margin"));
            }
        }
        Ok(())
    }
}

/// The settings with every gap filled.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Values {
    pub step: f64,
    pub gamma: f64,
    pub reach: f64,
    pub epsilon: f64,
    pub cell: f64,
    pub speed: f64,
    /// Length that counts as much as one second when distances between events are compared.
    pub pace: f64,
    /// Least radius of a turn, and greatest acceleration in one.
    pub turn_radius: f64,
    pub turn_accel: f64,
}

impl Values {
    pub fn of(w: &World, s: &Settings) -> Result<Values, String> {
        let d = w.hi - w.lo;
        let side = d.x.max(d.y);
        let positive = |v: Option<f64>, name: &str| match v {
            Some(x) if !(x > 0.0 && x.is_finite()) => Err(format!("{name} must be positive")),
            v => Ok(v),
        };
        // An arc has limits of its own. What comes from the vehicle has to keep them only if there are arcs.
        let arc = |name: &str, asked: Option<f64>, own: f64, accel: bool| {
            let x = asked.unwrap_or(own);
            let good = if accel { Turn::Accel(x) } else { Turn::Radius(x) }.check(accel).is_ok();
            if good || (asked.is_none() && !(s.turn && accel == w.moving)) {
                Ok(x)
            } else {
                Err(format!("{name} must be between 1e-12 and 1e12, and is {x:e}"))
            }
        };
        let step = positive(s.step, "step")?.unwrap_or(round(side * 0.05));
        // A second counts as a small part of the way that the vehicle makes in it: events that are near in space
        // are good parents even if they are some time apart.
        let pace = positive(s.pace, "pace")?.unwrap_or(round(w.brisk() * 0.2));
        let pace = if w.moving { pace } else { 0.0 };
        let dim = (w.dim + w.moving as usize) as f64;
        // The bound for asymptotic optimality of RRT* with the volume of the whole map, and a tenth more.
        let ball = [0.0, 2.0, std::f64::consts::PI, 4.18879020478639, 4.93480220054468][dim as usize];
        let volume = w.volume * if w.moving { pace } else { 1.0 };
        // BIT* connects a random graph, whose bound is another one: 2 outside of the root instead of inside.
        let graph = s.planner == "bit-star";
        // The bounds hold for lengths. For the action twice the radius finds much better paths, with few samples and with
        // many. Quick-RRT* looks at ancestors as well and gains nothing from it.
        let wide = if w.moving && ["rrt-star", "rrt-star-connect", "informed-rrt-star", "bit-star", "rrtx"].contains(&s.planner.as_str()) { 2.0 } else { 1.0 };
        let gamma = 1.1 * wide * if graph { 2.0 } else { 1.0 } * libm::pow(if graph { 1.0 } else { 2.0 } * (1.0 + 1.0 / dim) * volume / ball, 1.0 / dim);
        // Without a limit both reach over everything.
        let far = everywhere(w, pace);
        let limit = |x: f64| if s.unlimited && info(&s.planner).is_some_and(|p| p.uses.contains(&"unlimited")) { far } else { x };
        Ok(Values {
            step: limit(step),
            gamma: positive(s.gamma, "gamma")?.unwrap_or(round(gamma)),
            reach: limit(positive(s.reach, "reach")?.unwrap_or(2.0 * wide * step)),
            epsilon: positive(s.epsilon, "epsilon")?.unwrap_or(round(step / 3.0)),
            cell: positive(s.cell, "cell")?.unwrap_or(round(side / if w.dim == 3 { 40.0 } else { 80.0 })),
            // Fast enough for a detour of a third of the way.
            speed: positive(s.speed, "speed")?.unwrap_or(if w.moving { round(1.35 * w.floor_length() / w.goal.t).min(w.vmax) } else { 1.0 }).min(w.vmax),
            pace,
            // Those of the vehicle.
            turn_radius: arc("turn_radius", s.turn_radius, round(w.tightest), false)?,
            turn_accel: arc("turn_accel", s.turn_accel, w.accel, true)?,
        })
    }
}

/// A distance that reaches over a whole map, in time as well as in space.
fn everywhere(w: &World, pace: f64) -> f64 {
    2.0 * ((w.hi - w.lo).len() + if w.moving { w.goal.t * w.vmax.max(pace) } else { 0.0 })
}

/// Three significant digits: a proposal that people can read.
pub(crate) fn round(x: f64) -> f64 {
    let k = libm::pow(10.0, libm::floor(libm::log10(x)) - 2.0);
    (x / k).round() * k
}

/// What a planner is, for menus, tables and documents.
#[derive(Clone, Debug, Serialize)]
pub struct Info {
    pub id: &'static str,
    pub name: &'static str,
    /// Where it comes from.
    pub source: &'static str,
    /// One sentence about how it works.
    pub idea: &'static str,
    /// Works with flat maps, with space, without and with moving obstacles.
    pub flat: bool,
    pub space: bool,
    pub still: bool,
    pub moving: bool,
    /// Settings that it uses.
    pub uses: &'static [&'static str],
}

const TREE: &[&str] =
    &["seed", "samples", "stop_at_goal", "step", "unlimited", "goal_bias", "skip_blocked", "informed", "pace", "turn", "turn_radius", "turn_accel"];
const PAIR: &[&str] = &["seed", "samples", "stop_at_goal", "step", "unlimited", "skip_blocked", "informed", "pace", "turn", "turn_radius", "turn_accel"];
const STAR: &[&str] = &[
    "seed",
    "samples",
    "stop_at_goal",
    "step",
    "gamma",
    "reach",
    "unlimited",
    "mutual",
    "goal_bias",
    "skip_blocked",
    "informed",
    "pace",
    "turn",
    "turn_radius",
    "turn_accel",
];
const STAR_PAIR: &[&str] = &[
    "seed",
    "samples",
    "stop_at_goal",
    "step",
    "gamma",
    "reach",
    "unlimited",
    "mutual",
    "skip_blocked",
    "informed",
    "pace",
    "turn",
    "turn_radius",
    "turn_accel",
];
const QUICK: &[&str] = &[
    "seed",
    "samples",
    "stop_at_goal",
    "step",
    "gamma",
    "reach",
    "unlimited",
    "mutual",
    "depth",
    "goal_bias",
    "skip_blocked",
    "informed",
    "pace",
    "turn",
    "turn_radius",
    "turn_accel",
];
const QUICK_PAIR: &[&str] = &[
    "seed",
    "samples",
    "stop_at_goal",
    "step",
    "gamma",
    "reach",
    "unlimited",
    "mutual",
    "depth",
    "skip_blocked",
    "informed",
    "pace",
    "turn",
    "turn_radius",
    "turn_accel",
];

macro_rules! info {
    ($id:literal, $name:literal, $source:literal, $idea:literal, $flat:literal $space:literal $still:literal $moving:literal, $uses:expr) => {
        Info { id: $id, name: $name, source: $source, idea: $idea, flat: $flat == 1, space: $space == 1, still: $still == 1, moving: $moving == 1, uses: $uses }
    };
}

pub const PLANNERS: &[Info] = &[
    info!("rrt", "RRT", "LaValle 1998", "Grows a tree from the start toward random samples.", 1 1 1 1, TREE),
    info!("rrt-connect", "RRT-Connect", "Kuffner and LaValle 2000", "Grows two trees, from start and goal, that run toward each other.", 1 1 1 1, PAIR),
    info!("tri-rrt", "Triangular RRT", "after Kang et al. 2021", "RRT whose new nodes hang from the farthest ancestor they can see.", 1 1 1 1, TREE),
    info!("tri-rrt-connect", "Triangular RRT-Connect", "Kang et al. 2021", "RRT-Connect whose new nodes hang from the farthest ancestor they can see.", 1 1 1 1, PAIR),
    info!("rrt-star", "RRT*", "Karaman and Frazzoli 2011", "RRT that picks the best parent nearby and rewires its neighbors.", 1 1 1 1, STAR),
    info!("rrt-star-connect", "RRT*-Connect", "Klemm et al. 2015", "Two RRT* trees that run toward each other.", 1 1 1 1, STAR_PAIR),
    info!("quick-rrt-star", "Quick-RRT*", "Jeong, Lee and Kim 2019", "RRT* that also tries the ancestors of its neighbors as parents.", 1 1 1 1, QUICK),
    info!("quick-rrt-star-connect", "Quick-RRT*-Connect", "Jeong, Lee and Kim 2019; Klemm et al. 2015", "Two Quick-RRT* trees that run toward each other.", 1 1 1 1, QUICK_PAIR),
    info!("informed-rrt-star", "Informed RRT*", "Gammell et al. 2014", "RRT* that samples only where a better path can pass.", 1 1 1 1, STAR),
    info!("rrtx", "RRTX", "Otte and Frazzoli 2016", "Hangs a graph from the goal, and repairs it where obstacles change instead of building it again.", 1 1 1 1, &["seed", "samples", "stop_at_goal", "step", "gamma", "reach", "goal_bias", "skip_blocked", "informed", "pace"]),
    info!("bit-star", "BIT*", "Gammell et al. 2015", "Draws samples in batches and checks their lines in the order of the cost they promise.", 1 1 1 1, &["seed", "samples", "per_batch", "stop_at_goal", "gamma", "pace", "turn", "turn_radius", "turn_accel"]),
    info!("visibility-graph", "Visibility Graph", "Lozano-Pérez and Wesley 1979", "Searches the lines between corners that see each other. Exact on flat maps.", 1 0 1 0, &[]),
    info!("a-star", "A*", "Hart et al. 1968", "Searches a grid with straight and diagonal steps.", 1 1 1 0, &["cell"]),
    info!("theta-star", "Theta*", "Nash et al. 2007", "A* whose nodes hang from any ancestor in sight.", 1 1 1 0, &["cell"]),
    info!("st-rrt-star", "ST-RRT*", "Grothe et al. 2022", "Two trees in space-time that look for the earliest arrival.", 1 1 0 1, &["seed", "samples", "stop_at_goal", "step", "gamma", "reach", "unlimited", "pace", "turn", "turn_accel"]),
    info!("si-rrt", "SI-RRT", "Kerimov et al. 2024", "RRT-Connect over the periods in which places stay free, from one after the other.", 1 1 0 1, &["seed", "samples", "stop_at_goal", "step", "speed"]),
    info!("sipp", "SIPP", "Phillips and Likhachev 2011", "A* over the periods in which the cells of a grid stay free.", 1 1 0 1, &["cell", "speed"]),
    info!("apex-rrt-star", "ApexRRT*", "Kang 2026", "Weaves paths that bend exactly where they touch, and pulls those of RRT-Connect and of a growing graph tight.", 1 1 1 1, &["seed", "samples", "stop_at_goal", "step", "batch", "weave", "guess", "edges", "graph", "gpu", "pace", "turn", "turn_radius", "turn_accel", "prove"]),
];

/// The planner with this name. Until 0.4.0 ApexRRT* was `contact`, and what was saved then still counts.
pub fn info(id: &str) -> Option<&'static Info> {
    let id = if id == "contact" { "apex-rrt-star" } else { id };
    PLANNERS.iter().find(|p| p.id == id)
}

/// The settings that a planner looks at. One from outside is told these.
pub fn uses(id: &str) -> &'static [&'static str] {
    info(id).map_or(&["seed", "samples", "stop_at_goal", "turn", "turn_radius", "turn_accel"], |p| p.uses)
}

/// Why a planner cannot take a map, or `None`.
pub fn refuses(p: &Info, w: &World) -> Option<String> {
    let name = p.name;
    if w.dim == 3 && !p.space {
        return Some(format!("{name} works on flat maps only"));
    }
    if w.dim == 2 && !p.flat {
        return Some(format!("{name} needs a map with height"));
    }
    if w.moving && !p.moving {
        return Some(format!("{name} cannot plan around moving obstacles"));
    }
    if !w.moving && !p.still {
        return Some(format!("{name} needs moving obstacles"));
    }
    None
}

/// Why a planner cannot take a vehicle that needs room to turn; `None` if it can.
pub fn stiff(p: &Info) -> Option<String> {
    (!p.uses.contains(&"turn")).then(|| format!("{} cannot plan for a vehicle that needs room to turn", p.name))
}

/// One point of the curve of cost over effort.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Gain {
    pub samples: usize,
    pub ms: f64,
    pub cost: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Counts {
    pub samples: usize,
    pub nodes: usize,
    /// Lines and points that were tested against the obstacles.
    pub checks: u64,
    /// Until the first path.
    pub first_samples: Option<usize>,
    pub first_ms: Option<f64>,
    pub plan_ms: f64,
    pub post_ms: f64,
}

/// A finished run.
#[derive(Clone, Debug, Serialize)]
pub struct Run {
    pub settings: Settings,
    pub values: Values,
    /// Hash of the map, so that a result can be matched with its map.
    pub map: String,
    /// `x, y, z, t` per point; the time is absent on maps without motion.
    #[serde(serialize_with = "points")]
    pub path: Vec<Event>,
    /// How sharp the vehicle turns, if the path has an arc at every corner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<Turn>,
    /// The way that the vehicle flies then, as many points that lie close to each other.
    #[serde(serialize_with = "points", skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<Event>,
    /// The path before its improvement, if there was one.
    #[serde(serialize_with = "points")]
    pub raw: Vec<Event>,
    pub cost: Option<f64>,
    /// No path of the map can cost less than this.
    pub bound: f64,
    pub gains: Vec<Gain>,
    pub counts: Counts,
    pub verdict: Verdict,
    /// Remark of the planner, such as a certificate or why it stopped.
    pub note: String,
    /// Hash of path and counts: equal on every machine for equal settings.
    pub hash: String,
}

fn points<S: serde::Serializer>(p: &[Event], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(p.iter().map(|e| [e.q.x, e.q.y, e.q.z, e.t]))
}

/// FNV-1a over 64 bits.
pub fn hash(words: impl IntoIterator<Item = u64>) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for w in words {
        for b in w.to_le_bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

pub fn map_hash(s: &Scene) -> String {
    // The name and the note do not change what is planned.
    let mut t = s.clone();
    (t.name, t.note) = (String::new(), String::new());
    hash(t.write().bytes().map(u64::from))
}

/// An edge at which a path can bend, and the best place and time on it for a path that bends nowhere else.
#[derive(Clone, Copy, Debug)]
pub struct Hint {
    pub body: usize,
    pub edge: usize,
    pub s: f64,
    pub t: f64,
}

/// Tells the milliseconds.
pub type Clock<'a> = dyn Fn() -> f64 + Sync + 'a;

/// Asked now and then with the samples so far and the best cost; a planner stops when it answers false.
pub type Go<'a> = dyn Fn(usize, f64) -> bool + Sync + 'a;

/// Everything around a planner while it runs.
pub struct Ctx<'a> {
    pub w: &'a World,
    pub probe: Probe<'a>,
    pub set: Settings,
    pub val: Values,
    /// How sharp the vehicle can turn, if that is a limit.
    pub turn: Option<Turn>,
    pub rng: Rng,
    /// Samples so far.
    pub samples: usize,
    pub nodes: usize,
    pub best: Vec<Event>,
    pub best_cost: f64,
    pub bound: f64,
    pub gains: Vec<Gain>,
    pub trace: Option<Trace>,
    pub note: String,
    /// Threads that a planner may use; the result does not depend on them.
    pub threads: usize,
    /// The graphics card, if the run has it.
    pub card: Option<Loan>,
    /// Edges beside which most samples are drawn, if there are any.
    pub hints: Arc<Vec<Hint>>,
    /// The share of the samples that have a time at which a good way would come by.
    pub even: f64,
    /// A path among moving obstacles near which some of the samples are drawn, if there is one.
    pub line: Vec<Event>,
    /// Whether every sample from the whole map gets a time at which the vehicle can be there and still arrive, as ST-RRT* does it.
    pub window: bool,
    clock: &'a Clock<'a>,
    born: f64,
    go: &'a Go<'a>,
    stopped: bool,
    frame: Frame,
    /// What the paths of this search are in the record.
    kind: u32,
}

/// How sharp the vehicle can turn, if these settings ask for that.
pub fn turn_of(w: &World, set: &Settings, val: &Values) -> Option<Turn> {
    set.turn.then_some(if w.moving { Turn::Accel(val.turn_accel) } else { Turn::Radius(val.turn_radius) })
}

/// What runs have on this machine.
#[derive(Serialize)]
pub struct Machine {
    pub threads: usize,
    /// The name of the graphics card, or why none is used.
    pub gpu: Option<String>,
    pub why: Option<String>,
}

pub fn machine() -> Machine {
    let card = rrtisan_gpu::look();
    Machine { threads: threads(), why: card.as_ref().err().cloned(), gpu: card.ok() }
}

/// Threads of this machine.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Axes of the ellipsoid in which a shorter path can pass.
struct Frame {
    mid: V3,
    axes: [V3; 3],
}

/// Up to so many of the samples have the time that fits a way at one speed, give or take this share of the whole time. A path among moving
/// obstacles bends in three directions but hardly ever hurries or waits, so these samples search a space of one dimension less. The others
/// are drawn from all of it: no way stays out of reach.
const EVEN: f64 = 0.8;
const EARLY: f64 = 0.02;

/// With so many obstacles it is half of that share. Among few of them samples are not what a search lacks, and on a flat map it can be
/// right to wait for a gap.
const SOME: f64 = 100.0;

/// The share of samples with an even speed for a map.
fn evenly(w: &World) -> f64 {
    let n = w.bodies.len() as f64;
    EVEN * n / (n + SOME)
}

/// So many samples of a graph lie near the best path, no further away than this share of the straight way, and down to `exp(-SCALES)` of
/// that.
const NEAR: f64 = 0.15;
const WIDTH: f64 = 0.15;
const SCALES: f64 = 3.0;

impl<'a> Ctx<'a> {
    /// From here on branches reach all the way to their samples, and every node is a neighbor.
    pub fn boundless(&mut self) {
        let far = everywhere(self.w, self.val.pace);
        self.set.unlimited = true;
        (self.val.step, self.val.reach) = (far, far);
    }

    pub fn new(w: &'a World, set: Settings, val: Values, seed: u64, trace: bool, clock: &'a Clock<'a>, go: &'a Go<'a>) -> Ctx<'a> {
        let d = (w.goal.q - w.start.q).unit();
        // Any two directions that are square to the line from start to goal.
        let side = if w.dim == 2 { v3(-d.y, d.x, 0.0) } else { d.cross(if d.x.abs() < 0.6 { v3(1., 0., 0.) } else { v3(0., 1., 0.) }).unit() };
        Ctx {
            w,
            probe: Probe::new(w),
            threads: if set.threads == 0 { threads() } else { set.threads.min(256) },
            turn: turn_of(w, &set, &val),
            set,
            val,
            rng: Rng::new(seed),
            samples: 0,
            nodes: 0,
            best: Vec::new(),
            best_cost: f64::INFINITY,
            bound: w.floor(),
            gains: Vec::new(),
            trace: trace.then(Trace::default),
            note: String::new(),
            card: None,
            hints: Arc::default(),
            even: 0.0,
            line: Vec::new(),
            window: false,
            clock,
            born: clock(),
            go,
            stopped: false,
            frame: Frame { mid: (w.start.q + w.goal.q) * 0.5, axes: [d, side, d.cross(side)] },
            kind: crate::record::trace::BEST,
        }
    }

    /// What a path costs, with its arcs if the vehicle needs them.
    pub fn cost(&self, p: &[Event]) -> f64 {
        self.turn.map_or_else(|| self.w.path_cost(p), |t| t.cost(self.w, p))
    }

    pub fn clock_ms(&self) -> f64 {
        (self.clock)() - self.born
    }

    /// Counts a sample; false if the run is over.
    pub fn another(&mut self) -> bool {
        if self.samples >= self.set.samples || self.stopped {
            return false;
        }
        // Looking at the clock costs more than a small step of a planner. On a large map no step is small.
        let often = if self.w.parts.len() < 300 { 64 } else { 8 };
        if self.samples.is_multiple_of(often) && self.samples > 0 && !self.pause() {
            return false;
        }
        if self.samples.is_multiple_of(16) {
            self.mark();
        }
        self.samples += 1;
        if let Some(t) = &mut self.trace {
            t.now += 1;
        }
        true
    }

    /// Notes in the record what the clock says now.
    pub fn mark(&mut self) {
        let (clock, born, samples) = (self.clock, self.born, self.samples as f32);
        // Without a record the clock is not even read.
        if let Some(t) = &mut self.trace {
            t.clocked.extend([t.now as f32, (clock() - born) as f32, samples]);
        }
    }

    /// Lets the outside look in and checks the time limit.
    pub fn pause(&mut self) -> bool {
        if !self.keep_going() {
            self.stopped = true;
        }
        !self.stopped
    }

    /// Like `pause`, for work that cannot change the run while it goes on.
    pub fn keep_going(&self) -> bool {
        self.set.time_ms.is_none_or(|m| self.clock_ms() < m) && (self.go)(self.samples, self.best_cost)
    }

    pub fn stopped(&self) -> bool {
        self.stopped
    }

    pub fn point(&self, e: Event) -> P4 {
        [e.q.x, e.q.y, e.q.z, e.t * self.val.pace]
    }

    /// A random event of the map, or of the part of it that can still improve the best path.
    pub fn sample(&mut self) -> Event {
        let mut e = self.draw();
        if self.set.skip_blocked {
            for _ in 0..1000 {
                if self.probe.free_at(e) {
                    break;
                }
                e = self.draw();
            }
        }
        if let Some(t) = &mut self.trace {
            t.sample(e);
        }
        e
    }

    fn draw(&mut self) -> Event {
        let w = self.w;
        if self.line.len() > 1
            && self.rng.unit() < NEAR
            && let Some(e) = self.draw_near()
        {
            return e;
        }
        let e = self.draw_any();
        // Who does not ask for it draws no number more than before.
        if !(w.moving && self.even > 0.0 && self.rng.unit() < self.even) {
            return e;
        }
        // At one speed all the way, it would be there after this share of the time. Of all ways over this place that one costs least.
        let (a, b) = ((e.q - w.start.q).len(), (w.goal.q - e.q).len());
        let share = a / (a + b).max(1e-300) + self.rng.range(-EARLY, EARLY);
        ev(e.q, w.goal.t * share.clamp(0.0, 1.0))
    }

    /// An event near the path that is known, at a distance of any scale.
    fn draw_near(&mut self) -> Option<Event> {
        let w = self.w;
        // Any moment, and where the path is then. Paths among moving obstacles have a time at every corner.
        let (p, t) = (&self.line, self.rng.unit() * w.goal.t);
        let k = p.partition_point(|e| e.t <= t).clamp(1, p.len() - 1);
        let (a, b) = (p[k - 1], p[k]);
        let e = ev(a.q.lerp(b.q, ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0)), t);
        let far = w.floor_length() * WIDTH * libm::exp(-SCALES * self.rng.unit());
        let q = e.q + self.rng.ball(w.dim) * far;
        w.inside(q, 0.0).then_some(ev(q, e.t))
    }

    fn draw_any(&mut self) -> Event {
        let w = self.w;
        if !self.hints.is_empty() && self.rng.unit() < 0.8 {
            for _ in 0..20 {
                if let Some(e) = self.draw_hint() {
                    return e;
                }
            }
        }
        if self.set.informed && self.best_cost.is_finite() {
            for _ in 0..200 {
                let e = self.draw_informed();
                if w.inside(e.q, 0.0) {
                    return e;
                }
            }
        }
        let r = &mut self.rng;
        let q = v3(r.range(w.lo.x, w.hi.x), r.range(w.lo.y, w.hi.y), if w.dim == 3 { r.range(w.lo.z, w.hi.z) } else { 0.0 });
        let (mut a, mut b) = (0.0, if w.moving { w.goal.t } else { 0.0 });
        if self.window && w.moving {
            // The first moment at which the vehicle can be there, and the last one from which it still arrives.
            let (x, y) = ((q - w.start.q).len() / w.vmax, w.goal.t - (w.goal.q - q).len() / w.vmax);
            // A place that is too far away for the whole time is of no use at any moment.
            if x < y {
                (a, b) = (x, y);
            }
        }
        ev(q, if w.moving { r.range(a, b) } else { 0.0 })
    }

    /// An event beside an edge at which a better path can bend.
    fn draw_hint(&mut self) -> Option<Event> {
        let w = self.w;
        let Hint { body, edge, s: s0, t: t0 } = self.hints[self.rng.below(self.hints.len())];
        let b = &w.bodies[body];
        let e = &b.edges[edge];
        let s = (s0 + self.rng.range(-1.0, 1.0) * e.len).clamp(0.0, e.len);
        let t = if w.moving { (t0 + self.rng.range(-0.25, 0.25) * w.goal.t).clamp(b.t0.max(0.0), b.t1.min(w.goal.t)) } else { 0.0 };
        let mut y = w.on(body, edge, s, t);
        if w.dim == 2 {
            // The edges of a flat map stand upright, and nothing leaves the plane.
            y.q.z = 0.0;
        }
        if w.moving && !(t > 0.0 && t < w.goal.t) {
            return None;
        }
        if w.cost(w.start, y) + w.cost(y, w.goal) >= self.best_cost {
            return None;
        }
        y.q += (e.n[0] + e.n[1]).unit() * (self.rng.range(0.001, 0.1) * self.val.step);
        w.inside(y.q, 0.0).then_some(y)
    }

    fn draw_informed(&mut self) -> Event {
        let w = self.w;
        let ball = self.rng.ball(w.dim);
        if w.moving {
            // At time t the path can be off the straight motion by no more than this radius.
            let t = loop {
                let t = self.rng.unit();
                let f = 4.0 * t * (1.0 - t);
                let weight = if w.dim == 3 { f * f.sqrt() } else { f };
                if self.rng.unit() < weight {
                    break t * w.goal.t;
                }
            };
            let r = (2.0 * t * (w.goal.t - t) / w.goal.t * (self.best_cost - w.floor()).max(0.0)).sqrt();
            return ev(w.start.q.lerp(w.goal.q, t / w.goal.t) + ball * r, t);
        }
        // Points whose distances from start and goal add up to no more than the length of the best path.
        let c = self.best_cost;
        let f = w.floor();
        let (a, b) = (0.5 * c, 0.5 * (c * c - f * f).max(0.0).sqrt());
        let x = &self.frame;
        ev(x.mid + x.axes[0] * (ball.x * a) + x.axes[1] * (ball.y * b) + x.axes[2] * (ball.z * b), 0.0)
    }

    /// Takes a path if it is better than the best one.
    pub fn offer(&mut self, p: Vec<Event>, cost: f64) -> bool {
        // Improvements below the rounding of the sum are none.
        if cost.is_nan() || cost >= self.best_cost * (1.0 - 1e-12) {
            return false;
        }
        self.best_cost = cost;
        self.gains.push(Gain { samples: self.samples, ms: self.clock_ms(), cost });
        self.mark();
        if let Some(t) = &mut self.trace {
            t.path(&p, cost, self.kind);
        }
        self.best = p;
        true
    }

    /// Whether a planner that has found a path should end.
    pub fn done(&self) -> bool {
        self.set.stop_at_goal && self.best_cost.is_finite()
    }
}

/// A tree of events with costs. The tree of the goal is `back`: it leads backward in time.
pub struct Tree {
    pub e: Vec<Event>,
    pub parent: Vec<u32>,
    pub cost: Vec<f64>,
    child: Vec<u32>,
    next: Vec<u32>,
    prev: Vec<u32>,
    link: Vec<u32>,
    pub kd: Kd,
    pub back: bool,
    pub id: u8,
    /// Every node whose cost has changed, in that order, for those that look for better parents among all others.
    pub news: Option<Vec<u32>>,
    /// How much of the news each node has read.
    pub read: Vec<usize>,
    /// Room for the neighbors of a new node, kept from one to the next.
    near: Vec<u32>,
}

impl Tree {
    pub fn new(c: &mut Ctx, root: Event, back: bool) -> Tree {
        let mut t = Tree {
            e: Vec::new(),
            parent: Vec::new(),
            cost: Vec::new(),
            child: Vec::new(),
            next: Vec::new(),
            prev: Vec::new(),
            link: Vec::new(),
            kd: Kd::new(),
            back,
            id: back as u8,
            news: (c.set.mutual && c.set.unlimited).then(Vec::new),
            read: Vec::new(),
            near: Vec::new(),
        };
        t.add(c, root, NONE, 0.0);
        t
    }

    pub fn add(&mut self, c: &mut Ctx, e: Event, parent: u32, cost: f64) -> u32 {
        let id = self.e.len() as u32;
        self.e.push(e);
        self.parent.push(NONE);
        self.cost.push(cost);
        self.child.push(NONE);
        self.next.push(NONE);
        self.prev.push(NONE);
        self.link.push(NONE);
        self.kd.push(c.point(e));
        // A new node has just chosen its parent among all others.
        self.read.push(self.news.as_ref().map_or(0, Vec::len));
        if let Some(n) = &mut self.news {
            n.push(id);
        }
        c.nodes += 1;
        if parent != NONE {
            self.attach(c, id, parent);
        }
        id
    }

    fn attach(&mut self, c: &mut Ctx, i: u32, p: u32) {
        let (k, q) = (i as usize, p as usize);
        self.parent[k] = p;
        self.prev[k] = NONE;
        self.next[k] = self.child[q];
        if self.child[q] != NONE {
            self.prev[self.child[q] as usize] = i;
        }
        self.child[q] = i;
        if let Some(t) = &mut c.trace {
            self.link[k] = t.link(self.e[q], self.e[k], self.id);
        }
    }

    /// Hangs a node with all that depends on it from another parent.
    pub fn rehang(&mut self, c: &mut Ctx, i: u32, p: u32, cost: f64) {
        let k = i as usize;
        let (a, b) = (self.prev[k], self.next[k]);
        if a != NONE {
            self.next[a as usize] = b;
        } else if self.parent[k] != NONE {
            self.child[self.parent[k] as usize] = b;
        }
        if b != NONE {
            self.prev[b as usize] = a;
        }
        if let Some(t) = &mut c.trace {
            t.cut(self.link[k]);
        }
        self.attach(c, i, p);
        let gain = cost - self.cost[k];
        let mut todo = vec![i];
        while let Some(j) = todo.pop() {
            self.cost[j as usize] += gain;
            if let Some(n) = &mut self.news {
                n.push(j);
            }
            let mut d = self.child[j as usize];
            while d != NONE {
                todo.push(d);
                d = self.next[d as usize];
            }
        }
        // The sum of many gains drifts; the node itself is exact.
        self.cost[k] = cost;
    }

    /// Cost from a node toward one that is farther from the root.
    #[inline]
    pub fn step_cost(&self, w: &World, from: Event, to: Event) -> f64 {
        if self.back { w.cost(to, from) } else { w.cost(from, to) }
    }

    #[inline]
    pub fn free(&self, c: &Ctx, from: Event, to: Event) -> bool {
        let r = if self.back { c.probe.free(to, from) } else { c.probe.free(from, to) };
        if let Some(t) = &c.trace {
            t.check(from, to, r);
        }
        r
    }

    /// Whether the corner at an event between two others can be flown. `a` is the one nearer to the root.
    fn corner(&self, c: &Ctx, turn: Turn, a: Event, b: Event, d: Event) -> bool {
        c.probe.checks.set(c.probe.checks.get() + 1);
        if self.back { turn.local(c.w, d, b, a, MARGIN) } else { turn.local(c.w, a, b, d, MARGIN) }
    }

    /// Whether a vehicle that comes to the node `i` from its parent can turn there toward `to`.
    #[inline]
    pub fn bends(&self, c: &Ctx, i: u32, to: Event) -> bool {
        let Some(turn) = c.turn else { return true };
        let p = self.parent[i as usize];
        p == NONE || self.corner(c, turn, self.e[p as usize], self.e[i as usize], to)
    }

    /// Whether everything that hangs from the node `i` can still be flown if it comes from `p`.
    #[inline]
    pub fn keeps(&self, c: &Ctx, i: u32, p: u32) -> bool {
        let Some(turn) = c.turn else { return true };
        let mut d = self.child[i as usize];
        while d != NONE {
            if !self.corner(c, turn, self.e[p as usize], self.e[i as usize], self.e[d as usize]) {
                return false;
            }
            d = self.next[d as usize];
        }
        true
    }

    /// Whether the vehicle can go from one event to the other at all.
    #[inline]
    pub fn causal(&self, w: &World, from: Event, to: Event) -> bool {
        !w.moving || if self.back { w.reachable(to, from) } else { w.reachable(from, to) }
    }

    pub fn nearest(&self, c: &Ctx, to: Event) -> Option<u32> {
        let p = c.point(to);
        let found =
            if c.w.moving { self.kd.nearest_in_cone(&p, if self.back { -1.0 } else { 1.0 }, c.w.vmax / c.val.pace) } else { self.kd.nearest(&p, |_| true) };
        found.map(|x| x.0)
    }

    /// Events from a node to the root.
    pub fn trail(&self, mut i: u32) -> Vec<Event> {
        let mut out = Vec::new();
        while i != NONE {
            out.push(self.e[i as usize]);
            i = self.parent[i as usize];
        }
        out
    }
}

/// Runs a planner on its own.
pub(crate) fn start(c: &mut Ctx, id: &str) {
    let w = c.w;
    match id {
        "visibility-graph" => graph::visibility(c),
        "a-star" => graph::grid(c, false),
        "theta-star" => graph::grid(c, true),
        "sipp" => {
            graph::sipp(c);
            // A slow vehicle may be late on a map with long detours. A speed that the user has chosen stays.
            while c.best.is_empty() && c.set.speed.is_none() && c.val.speed < w.vmax && !c.stopped() {
                c.val.speed = (c.val.speed * 1.5).min(w.vmax);
                graph::sipp(c);
            }
        }
        "st-rrt-star" => rrt::earliest(c),
        "si-rrt" => si::plan(c),
        "rrtx" => rrtx::plan(c),
        "bit-star" => batch::plan(c),
        "apex-rrt-star" => apex_rrt::plan(c),
        "rrt" | "rrt-connect" | "tri-rrt" | "tri-rrt-connect" | "rrt-star" | "rrt-star-connect" => rrt::plan(c, id),
        "quick-rrt-star" | "quick-rrt-star-connect" | "informed-rrt-star" => rrt::plan(c, id),
        // A planner that was put into the list and not here must not run as another one.
        _ => panic!("nothing runs {id}"),
    }
}

/// What a planner from outside says of its search. A count that it leaves out is 0, as none is.
#[derive(Clone, Debug, Default)]
pub struct Effort {
    pub ms: f64,
    pub samples: usize,
    pub nodes: usize,
    pub checks: u64,
    /// The better paths that it had on its way.
    pub gains: Vec<Gain>,
}

/// The note of a run that was not searched here.
pub const ELSEWHERE: &str = "from another program";

/// A path that another program has found, as a run: measured and checked like every other, and improved if `set` asks for
/// it. The planner in `set` is the name of the program.
pub fn adopt(s: &Scene, w: &World, mut path: Vec<Event>, set: Settings, by: Effort, clock: &Clock, go: &Go) -> Result<Run, String> {
    if path.iter().any(|e| !(e.q.finite() && e.t.is_finite())) {
        return Err("a point of the path is not a number".into());
    }
    if path.len() == 1 {
        return Err("a path has two points at least".into());
    }
    if by.ms.is_nan() || by.ms < 0.0 {
        return Err("the time that its planner took must be a number from 0 on".into());
    }
    if !by.gains.iter().all(|g| g.cost.is_finite() && g.ms >= 0.0) || !by.gains.is_sorted_by(|a, b| a.ms <= b.ms && a.samples <= b.samples) {
        return Err("the better paths must have a cost, and come in the order of their time and samples".into());
    }
    if set.post != "none" {
        set.check(w)?;
    }
    if !w.moving {
        path.iter_mut().for_each(|e| e.t = 0.0);
    }
    let mut c = Ctx::new(w, set.clone(), Values::of(w, &set)?, 0, false, clock, go);
    // Where arcs have no room there are only the corners to measure.
    if c.turn.is_some() {
        path = crate::check::once(&path, w.moving).into_iter().map(|k| path[k]).collect();
    }
    let whole = c.turn.is_none_or(|t| t.has_room(&path));
    let cost = (!path.is_empty()).then(|| if whole { c.cost(&path) } else { w.path_cost(&path) }).filter(|c| c.is_finite());
    (c.samples, c.nodes, c.note) = (by.samples, by.nodes, ELSEWHERE.into());
    // The clock goes on from where the planner left it.
    c.born -= by.ms;
    if let Some(cost) = cost {
        c.gains = by.gains;
        // The path itself is the last one, with the cost that was measured here.
        match c.gains.last_mut() {
            Some(g) if (g.cost - cost).abs() <= 1e-6 * cost => g.cost = cost,
            _ => c.gains.push(Gain { samples: by.samples, ms: by.ms, cost }),
        }
        (c.best, c.best_cost) = (path.clone(), cost);
    }
    let first = c.gains.first().copied();
    let turn = c.turn;
    let mut verdict = judge(s, &path, turn);
    let (mut raw, mut post_ms) = (Vec::new(), 0.0);
    // One that fails the check is left as it is: whoever wrote the planner has to see it.
    if verdict.ok && set.post != "none" {
        raw = improve(&mut c, s);
        post_ms = c.clock_ms() - by.ms;
        path = c.best.clone();
        if !w.moving {
            path.iter_mut().for_each(|e| e.t = 0.0);
        }
        verdict = judge(s, &path, turn);
    }
    Ok(Run {
        turn,
        curve: curve(w, &path, turn),
        values: c.val,
        settings: set,
        map: map_hash(s),
        hash: hash(words(&path, turn)),
        cost: cost.map(|_| c.best_cost),
        verdict,
        path,
        raw,
        bound: w.floor(),
        counts: Counts {
            samples: by.samples,
            nodes: by.nodes,
            // Those of the improvement alone would pass for all.
            checks: if by.checks > 0 { by.checks + c.probe.checks.get() } else { 0 },
            first_samples: first.map(|g| g.samples).filter(|_| by.samples > 0),
            first_ms: first.map(|g| g.ms),
            plan_ms: by.ms,
            post_ms,
        },
        gains: c.gains,
        note: c.note,
    })
}

/// The way that the vehicle flies, for whoever draws it. A path that has no room for its arcs has none.
fn curve(w: &World, p: &[Event], turn: Option<Turn>) -> Vec<Event> {
    turn.filter(|t| p.len() > 1 && t.has_room(p)).map_or_else(Vec::new, |t| t.curve(p, 2e-5 * (w.hi - w.lo).len()))
}

/// What makes a path the one that it is, for its hash: the points, and how sharp its arcs are.
fn words(p: &[Event], turn: Option<Turn>) -> impl Iterator<Item = u64> + '_ {
    let how = turn.map(|t| match t {
        Turn::Radius(x) | Turn::Accel(x) => x.to_bits(),
    });
    p.iter().flat_map(|e| [e.q.x, e.q.y, e.q.z, e.t].map(f64::to_bits)).chain(how)
}

/// Shortens the best path of a search as its settings ask, and gives the one from before; nothing if that is not asked.
fn improve(c: &mut Ctx, s: &Scene) -> Vec<Event> {
    if c.set.post == "none" || c.best.len() < 2 {
        return Vec::new();
    }
    let raw = c.best.clone();
    let q = post::improve(c, &raw);
    let cost = c.cost(&q);
    if c.turn.is_some() {
        if judge(s, &q, c.turn).ok || !judge(s, &raw, c.turn).ok {
            c.offer(q, cost);
        }
        return raw;
    }
    // Pulling tight knows no limit of the speed, and can lead through a gap that closes. A path that counts is not given
    // away for one that does not.
    let sound = |p: &[Event]| judge(s, p, None).ok;
    if cost < c.best_cost && (c.set.post != "contact" || sound(&q) || !sound(&raw)) {
        c.offer(q, cost);
    } else if cost < c.best_cost {
        c.note = "the path was not pulled tight: that way needs more speed or room than there is".into();
    }
    raw
}

/// Plans on a map. `clock` gives milliseconds; `go` is asked now and then and can end the run.
pub fn run(s: &Scene, w: &World, set: &Settings, trace: bool, clock: &Clock, go: &Go) -> Result<(Run, Option<Trace>), String> {
    let p = info(&set.planner).ok_or_else(|| format!("there is no planner \"{}\"", set.planner))?;
    if let Some(why) = refuses(p, w) {
        return Err(why);
    }
    set.check(w)?;
    // A planner that was asked for by its old name is recorded under the new one.
    let set = &Settings { planner: p.id.into(), ..set.clone() };
    let val = Values::of(w, set)?;
    let card = if p.id == apex_rrt::ID { apex_rrt::card(w, set, if set.threads == 0 { threads() } else { set.threads }, trace, go) } else { None };
    let mut c = Ctx::new(w, set.clone(), val, set.seed, trace, clock, go);
    c.card = card;
    if !w.moving && w.start.q == w.goal.q {
        c.offer(vec![w.start, w.goal], 0.0);
        c.note = "exact: the start is the goal".into();
    } else if !w.reachable(w.start, w.goal) {
        // No planner has to look for what cannot be there, and whoever shows the run says why.
    } else {
        start(&mut c, p.id);
    }
    c.mark();
    let plan_ms = c.clock_ms();
    let mut raw = improve(&mut c, s);
    c.mark();
    let post_ms = c.clock_ms() - plan_ms;
    let first = c.gains.first().copied();
    let mut path = c.best.clone();
    // What a user copies from here must not carry a time that means nothing.
    if !w.moving {
        path.iter_mut().chain(raw.iter_mut()).for_each(|e| e.t = 0.0);
    }
    let verdict = judge(s, &path, c.turn);
    let counts = Counts {
        samples: c.samples,
        nodes: c.nodes,
        checks: c.probe.checks.get(),
        first_samples: first.map(|g| g.samples),
        first_ms: first.map(|g| g.ms),
        plan_ms,
        post_ms,
    };
    let run = Run {
        // As they were asked for: some planners turn things on for themselves.
        settings: set.clone(),
        values: c.val,
        map: map_hash(s),
        hash: hash(words(&path, c.turn).chain([counts.samples as u64, counts.nodes as u64, counts.checks])),
        cost: (!path.is_empty()).then_some(c.best_cost),
        turn: c.turn,
        curve: curve(w, &path, c.turn),
        path,
        raw,
        bound: c.bound,
        gains: c.gains.clone(),
        counts,
        verdict,
        note: c.note.clone(),
    };
    Ok((run, c.trace.take()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of the samples whose time is that of a way at one speed over their place.
    fn fits(name: &str, planner: &str, even: f64, line: Vec<Event>) -> f64 {
        let w = World::new(&Scene::read(&crate::map::examples::text(name).unwrap()).unwrap()).unwrap();
        let set = Settings { planner: planner.into(), ..Default::default() };
        let val = Values::of(&w, &set).unwrap();
        let (clock, go) = (|| 0.0, |_: usize, _: f64| true);
        let mut c = Ctx::new(&w, set, val, 5, false, &clock, &go);
        (c.even, c.line) = (even, line);
        let n = 20_000;
        let good = (0..n).filter(|_| {
            let e = c.draw();
            assert!(w.inside(e.q, 0.0) && (0.0..=w.goal.t).contains(&e.t));
            let (a, b) = ((e.q - w.start.q).len(), (w.goal.q - e.q).len());
            (e.t / w.goal.t - a / (a + b)).abs() <= EARLY + 1e-12
        });
        good.count() as f64 / n as f64
    }

    /// The other planners draw as their authors describe it, and so do the trees of the proof.
    #[test]
    fn only_who_asks_for_it_draws_at_an_even_speed() {
        let (plain, even) = (fits("low-altitude-traffic", "bit-star", 0.0, vec![]), fits("low-altitude-traffic", "apex-rrt-star", EVEN, vec![]));
        assert!(plain < 0.08, "{plain}");
        // One of five is drawn from all times, and some of those fit too.
        assert!((EVEN..EVEN + 0.03).contains(&even), "{even}");
    }

    #[test]
    fn some_samples_lie_near_the_path_that_is_known() {
        let w = World::new(&Scene::read(&crate::map::examples::text("low-altitude-traffic").unwrap()).unwrap()).unwrap();
        // It stays at the start for half of the time, so that nothing near it fits an even speed there.
        let line = vec![w.start, ev(w.start.q, 0.5 * w.goal.t), w.goal];
        let some = fits("low-altitude-traffic", "apex-rrt-star", EVEN, line);
        assert!(some < EVEN - 0.05 && some > EVEN * (1.0 - NEAR) - 0.02, "{some}");
    }
}
