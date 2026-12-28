//! ApexRRT*, the planner on top of contact rewiring. Four things work on one pool of paths, each with its share of the time:
//!
//! - Weaving makes paths from contacts alone and makes them better stretch by stretch. It finds the best path of most maps within a
//!   millisecond, but follows only what it touches.
//! - Restarts of RRT-Connect find a way where a map is a maze. Their paths are mended by the steps of weaving.
//! - A graph, that of BIT*, forgets nothing. It is why the cost goes to the optimum for sure when the samples have no end.
//! - The full rewiring pulls what the others have found tight at every kind of corner.
//!
//! And now and then a path of the graph or of a restart is made the best one of its corridor. That is why the cost becomes that of the
//! optimum, and does not only come near it, after a finite number of samples: see `corridor`.
//!
//! A vehicle that needs room to turn gets an arc at every corner. A path with arcs never costs less than the best one without them that
//! passes the same edges, so the search stays what it is, only its limit is the cost of the best path with arcs: see `swing`.
//!
//! With a limit of time every core makes such a search of its own, and the best path of all is the result: see `together`. Where none of
//! them finds a way through a crowded map, all cores grow one graph: see `Common`.

use super::{
    Clock, Ctx, Gain, Go, Hint, Settings, Values,
    batch::{Batches, DENSER, share},
    bulk::Bulk,
    evenly, graph, post, rrt,
};
use crate::map::world::{MARGIN, Probe, TOUCH, World};
use crate::math::{Event, Rng, ev, v3};
use crate::record::trace::{BEST, CANDIDATE, GRAPH, Trace};
use crate::rewire::corridor::Corridor;
use crate::rewire::exact::{certify, each};
use crate::rewire::loom::{Loom, luby};
use crate::rewire::rails::Yarn;
use crate::rewire::sides::LOOK;
use crate::rewire::swing::{LONG, Swinger};
use crate::rewire::taut::{Chain, Contact, Rewirer, chain_of, events};
use crate::rewire::weave::{Draft, Style, Weaver, cost, groups};
use rrtisan_gpu::{Ask, Loan};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Its name.
pub const ID: &str = "apex-rrt-star";

/// Samples of the short restart that a run begins with. Where a way is easy to find, a few are enough, and there is a path at once.
/// More would only keep the weaving waiting, which finds a way through most mazes sooner. But among many obstacles weaving takes long,
/// and a sample hardly longer than elsewhere: there it is half as many samples as there are obstacles, up to the second number.
const OPEN: [usize; 2] = [100, 500];

/// So often the beginning is tried again, each time with twice the samples, where a vehicle needs room to turn. Trees that heed that
/// are quick, and to give arcs to a path that was made without them is not.
const AGAIN: u32 = 2;

/// Units of weaving right after that: on most maps that is enough for the best path.
const FIRST: f64 = 500.0;

/// So many units of weaving take as long as one check of the others.
const RATE: f64 = 1.5;

/// Tries in a row that find nothing to do, after which weaving leaves the rest of its turn to the others.
const IDLE: usize = 1000;

/// Drafts of a path that is mended.
const MEND: usize = 60;

/// Share of the work that goes into the full rewiring, and the checks below which it is not worth a start.
const FULL: f64 = 0.1;
const LEAST: f64 = 300.0;

/// The restarts of a round become one more after so many rounds, up to those that are set: a short run turns to all four things soon.
const GROW: usize = 4;

/// Share of the work that goes into corridors, and how many looks at a face take as long as one check.
const SURE: f64 = 0.05;
const FACES: f64 = 100.0;

/// Every so many restarts one is made for the proof, not for speed: it grows one tree only, its length follows the sequence of Luby
/// so that every length comes up again and again, it draws from the whole map, whatever is known already, and its path becomes the
/// best one of its corridor. With that each of them has the same chance of the exact optimum, which comes after a finite time.
const LONE: usize = 8;

/// As long as there is no path, the restarts of the first round search this long, and those of the second one so many times longer: a
/// maze needs long trees, but the graph has its turn in between.
const FRESH: usize = 3_000;
const LONGER: usize = 4;

/// Where restarts have found nothing after so many rounds, the graph has so many times their work. A map full of small obstacles has
/// so many dead ends that a tree which begins anew needs ten times the work of a graph that keeps what it has.
const DENSE: usize = 1;
const DEEPER: f64 = 8.0;

/// Among moving obstacles the first pair of trees goes on in every round without a path, by so many samples. On a map with fewer parts
/// than this the graph has only as much work as the pair until that has drawn so many samples in vain, and then more and more.
const SLICE: usize = 1_500;
const FEW: usize = 300;
const TIRED: f64 = 10_000.0;

/// Weaving that finds no way at all has only so much of its turn in the next round, with sharp corners and with arcs. Arcs need room, so
/// there a later way may still be one that can be flown.
const VAIN: [f64; 2] = [0.1, 0.5];

/// With a path it is the same: if no restart finds another one, the graph has up to so many times their work.
const LOST: f64 = 8.0;
/// Weaving goes from one body in the way to the next, of which such a map has hundreds. Down to this share of its turn is left then.
const LESS: f64 = 0.5;
/// Where more of the restarts than this find a path, every batch of the graph is searched to the end. Where fewer do, a batch adds far
/// more lines that are blocked than it shortens the path, so that is done only when the samples have doubled.
const FAIR: f64 = 0.5;

/// Weaving has up to so many times less of the work, and the graph so many times more, while all but weaving bring more for the same work.
const TURNS: [f64; 2] = [8.0, 5.0];
/// What was brought and done fades by this much per round, and gains below this, as a share of the cost, count as none.
const LATELY: f64 = 0.7;
const SMALL: f64 = 0.01;
/// On a map with many parts the others are believed to bring so much, for so much work, until it is known. Weaving is slow to begin there.
const PRIOR: [f64; 2] = [0.5, 5_000.0];

/// For a vehicle that needs room to turn the trees matter more: restarts per round, the share of the graph, and that of weaving are so
/// many times what they are else.
const ARCS: (usize, f64, f64) = (2, 4.5, 0.25);
/// What the restarts of one round count for in the share of those that find a path.
const FADE: f64 = 0.3;

/// Once a path is known, a single restart does not search longer than this; the next one may be luckier.
const PATIENCE: usize = 1000;

/// A path of a restart on its way into the pool.
struct Found {
    /// As the restart found it, for the record of the search.
    raw: Vec<Event>,
    x: Chain,
    /// Whether every contact is in its place.
    woven: bool,
    /// Whether it comes from a single tree.
    lone: bool,
    /// Whether the vehicle can fly it as the restart found it.
    flies: bool,
}

/// What one restart leaves behind.
struct Restart {
    path: Option<Found>,
    samples: usize,
    nodes: usize,
    checks: u64,
    trace: Option<Trace>,
}

/// Hears of the path of a restart as soon as there is one, with the samples that it took.
type Tell<'a> = &'a mut dyn FnMut(usize, &[Event]);

/// Grows a pair of trees with random numbers of its own and mends the path. Nothing here depends on other restarts of the round, so
/// any number of threads gives the same result.
#[allow(clippy::too_many_arguments)]
fn restart(
    w: &World,
    set: &Settings,
    val: Values,
    seed: u64,
    best: f64,
    hints: &Arc<Vec<Hint>>,
    limit: usize,
    lone: bool,
    trace: bool,
    clock: &Clock,
    go: &Go,
    tell: Tell,
    yarn: &Yarn,
) -> Restart {
    let mut c = Ctx::new(w, Settings { samples: limit, informed: !lone, ..set.clone() }, val, seed, trace, clock, go);
    c.best_cost = best;
    // What is made for the proof draws evenly from the whole map.
    c.even = if lone { 0.0 } else { evenly(w) };
    // Some restarts look everywhere, others beside the edges at which a better path can bend. Which is better depends
    // on the map.
    if !lone && !hints.is_empty() && c.rng.unit() < set.edges {
        c.hints = hints.clone();
    }
    let path = if lone { rrt::lone(&mut c) } else { rrt::restart(&mut c) }.map(|p| {
        tell(c.samples, &p);
        let x = timed(&c, &p);
        let (x, woven) = mend(&c, x, yarn, &mut Rng::new(seed));
        Found { raw: p, x, woven, lone, flies: true }
    });
    Restart { path, samples: c.samples, nodes: c.nodes, checks: c.probe.checks.get(), trace: c.trace.take() }
}

/// Makes a path of loose corners one of contacts, and tells whether they all came to their places. At the end of the time it is left as
/// it is then.
fn mend(c: &Ctx, mut x: Chain, yarn: &Yarn, rng: &mut Rng) -> (Chain, bool) {
    let left = || c.keep_going();
    let mut r = Rewirer::new(&c.probe);
    r.time = Some(&left);
    // Every corner is drawn tight by itself: that costs little, and the path stays free all the while.
    r.contract(&mut x, 1, 0.0, true);
    level(c.w, &mut x);
    match Weaver::new(&r, yarn).follow(&x, MEND, rng) {
        Some(y) => (y, true),
        None => (x, false),
    }
}

/// The same with the random numbers of the run.
fn mended(c: &mut Ctx, x: Chain, yarn: &Yarn) -> (Chain, bool) {
    let mut rng = c.rng.clone();
    let y = mend(c, x, yarn, &mut rng);
    c.rng = rng;
    y
}

/// The time that all chains of a map take: on maps without motion that of the straight way at speed one.
fn span(w: &World) -> f64 {
    if w.moving { w.goal.t } else { w.floor_length() }
}

/// Stretches the times of a chain so that it ends when all others do. Then the shortest chain has the least action too, and all of
/// them can be compared.
pub(crate) fn level(w: &World, x: &mut Chain) {
    let k = span(w) / x[x.len() - 1].y.t;
    if !w.moving {
        x.iter_mut().for_each(|c| c.y.t *= k);
    }
}

/// The other way around: the time of every contact is the length of the way until there.
fn paced(w: &World, x: &Chain) -> Chain {
    let mut x = x.clone();
    if !w.moving {
        let k = w.path_cost(&events(&x)) / span(w);
        x.iter_mut().for_each(|c| c.y.t *= k);
    }
    x
}

/// The events of a chain, if the vehicle can fly it.
fn flyable(w: &World, x: &Chain) -> Option<Vec<Event>> {
    let p = events(x);
    (w.path_free(&p, -TOUCH) && p.windows(2).all(|s| w.reachable(s[0], s[1]))).then_some(p)
}

/// Hands a path to the run.
fn hand(c: &mut Ctx, mut p: Vec<Event>) {
    let cost = c.w.path_cost(&p);
    if !c.w.moving {
        p.iter_mut().for_each(|e| e.t = 0.0);
    }
    c.offer(p, cost);
}

/// Paths that are kept where a vehicle needs room to turn: the best one of them without arcs may not be the best one with them.
const WIDE: usize = 48;

/// The cost of the best path of the run as that of a chain.
fn ceiling(c: &Ctx) -> f64 {
    if c.w.moving { c.best_cost } else { c.best_cost * c.best_cost / (2.0 * span(c.w)) }
}

/// Gives arcs to the paths of the pool that were not tried with them, the best one first, and hands them to the run.
fn swing(c: &mut Ctx, loom: &mut Loom) {
    let Some(turn) = c.turn else { return };
    let mut k = 0;
    // Whatever costs more without arcs than the best path does with them can only cost more yet.
    while k < loom.pool.len() && loom.pool[k].cost < ceiling(c) {
        let p = &mut loom.pool[k];
        k += 1;
        if std::mem::replace(&mut p.swung, true) {
            continue;
        }
        let x = p.x.clone();
        if let Some((q, cost)) = Swinger::new(&c.probe, turn, &|| c.keep_going()).chain(&x) {
            c.offer(q, cost);
        }
        if !c.keep_going() {
            break;
        }
    }
    loom.most = ceiling(c);
}

/// Makes a path better that was found with room for its arcs. The ways that only such a path knows are lost when it is pulled tight.
///
/// With many corners that takes seconds, and pulling the same way tight a few hundredths, after which there is mostly nothing left to
/// find. So such a path waits in `later` until it is known what came of that.
fn refine(c: &mut Ctx, p: &[Event], later: &mut Vec<Vec<Event>>) {
    if c.turn.is_some() && p.len() > LONG {
        later.push(p.to_vec());
    } else {
        refine_now(c, p);
    }
}

fn refine_now(c: &mut Ctx, p: &[Event]) {
    let Some(turn) = c.turn else { return };
    let (q, cost) = Swinger::new(&c.probe, turn, &|| c.keep_going()).refine(p);
    c.offer(q, cost);
}

/// Takes a chain and what became of it when it was mended. If that costs more, or cannot be flown, the chain itself is taken too.
fn put(c: &mut Ctx, loom: &mut Loom, x: Chain, (y, woven): (Chain, bool)) -> bool {
    let more = cost(&y) > cost(&x);
    let good = take(c, loom, y, woven, false);
    (!good || more) && take(c, loom, x, false, false) || good
}

/// Hands a chain to the run and to the pool if it is free. Tells whether it is.
fn take(c: &mut Ctx, loom: &mut Loom, x: Chain, woven: bool, tight: bool) -> bool {
    let Some(p) = flyable(c.w, &x) else { return false };
    if c.turn.is_none() {
        hand(c, p);
    }
    loom.offer(x, woven, tight);
    swing(c, loom);
    true
}

/// Weaves until `due` units are done, and hands every new best path to the run.
///
/// All of this happens on one thread: most maps are done before others would have started.
fn weave(c: &mut Ctx, loom: &mut Loom, yarn: &Yarn, due: f64) {
    if due <= 0.0 {
        return;
    }
    c.mark();
    let w = c.w;
    let probe = Probe::new(w);
    // The run changes while this goes on, so what it is asked by knows only the best cost of it.
    let (clock, end, go, samples, best) = (c.clock, c.set.time_ms.map(|m| c.born + m), c.go, c.samples, Cell::new(c.best_cost));
    let left = || end.is_none_or(|e| clock() < e) && go(samples, best.get());
    let mut r = Rewirer::new(&probe);
    r.time = Some(&left);
    let mut full = Rewirer::new(&probe);
    let mut v = Weaver::new(&r, yarn);
    v.watch = c.trace.is_some();
    let (mut tries, mut idle, mut before) = (0, 0, 0.0);
    while v.work < due {
        tries += 1;
        // Where nothing is in the way of any draft there is no work to count, and it would never end.
        idle = if v.work > before { 0 } else { idle + 1 };
        before = v.work;
        if idle > IDLE {
            break;
        }
        // Asking takes longer than a small try.
        if tries % 8 == 0 && !c.keep_going() {
            break;
        }
        if loom.turn(&mut v, c.set.guess) {
            // The drafts that led to it, for the record of the search.
            let seen = v.descent().iter().map(|d| events(&d.0.x)).collect();
            post::steps(c, seen);
            // The last digits: the limits of the next tries come from it.
            let mut x = loom.pool[0].x.clone();
            full.newton(&mut x, 12);
            take(c, loom, x, true, false);
        } else {
            // Another one than the best may be the best one with arcs.
            swing(c, loom);
        }
        best.set(c.best_cost);
    }
}

/// The full rewiring, a little at a time: on a path that would not come together at once it can take long.
struct Finish {
    /// Checks that it took so far.
    spent: u64,
    /// Checks that have to be free before it goes on. They double as long as a path does not come to its end.
    need: f64,
    /// Paths that became taut.
    taut: usize,
}

impl Finish {
    fn new() -> Finish {
        Finish { spent: 0, need: LEAST, taut: 0 }
    }

    /// Goes on with the best path of the pool that has not been here, within a share of the work of the run.
    fn go_on(&mut self, c: &mut Ctx, loom: &mut Loom, yarn: &Yarn) {
        let left = FULL * c.probe.checks.get() as f64 - self.spent as f64;
        if left < self.need {
            return;
        }
        let Some(at) = loom.pool.iter().position(|p| !p.tight) else { return };
        let woven = loom.pool[at].woven;
        let mut x = paced(c.w, &loom.pool[at].x);
        let probe = &c.probe;
        let before = probe.checks.get();
        let (go, time) = (|| ((probe.checks.get() - before) as f64) < left, || c.keep_going());
        let mut r = Rewirer::new(probe);
        r.go = Some(&go);
        r.time = Some(&time);
        r.watch = c.trace.is_some();
        let out = r.rewire(&mut x, true);
        let done = go() && time();
        self.need = if done { LEAST } else { 2.0 * self.need };
        self.spent += probe.checks.get() - before;
        self.taut += out.taut as usize;
        let seen = std::mem::take(&mut r.seen);
        level(c.w, &mut x);
        if done {
            let r = Rewirer::new(&c.probe);
            Weaver::new(&r, yarn).place_on(&mut x);
            // It keeps its place, for the path that came out can have another cost.
            loom.pool[at].tight = true;
            post::steps(c, seen);
            take(c, loom, x, woven || out.taut, true);
        } else {
            // Now that it is tighter it may come together, and what is left of it takes the place of the old one.
            let time = || c.keep_going();
            let mut r = Rewirer::new(&c.probe);
            r.time = Some(&time);
            let y = Weaver::new(&r, yarn).follow(&x, MEND, &mut loom.rng);
            let old = loom.pool.remove(at);
            post::steps(c, seen);
            let y = y.map_or_else(|| (x.clone(), woven), |y| (y, true));
            if !put(c, loom, x, y) {
                loom.offer(old.x, old.woven, true);
            }
        }
    }
}

/// What makes the optimum come after a finite time: paths of the graph and of single trees, each made the best one of its corridor.
#[derive(Default)]
struct Sure {
    /// Work that it took so far, in checks.
    spent: f64,
    /// A path of the graph and that of a single tree, if they are still to be done, and whether the tree has the next turn. One that
    /// waits is not replaced, so its turn comes however large it is. The last path of the graph since then is the next one.
    graph: Option<Vec<Event>>,
    next: Option<Vec<Event>>,
    tree: Option<Vec<Event>>,
    turn: bool,
    /// What the next corridor takes, if it had to wait.
    left: f64,
    /// Single trees so far. The next one waits until the path of the last is through, so that each of them counts.
    lone: u64,
}

impl Sure {
    /// Does one path from the first step to the last, if there is one and its share of the work of the run is enough for that.
    fn go_on(&mut self, c: &mut Ctx, loom: &mut Loom, yarn: &Yarn) {
        let left = (SURE * c.probe.checks.get() as f64 - self.spent) * FACES;
        // The least that a corridor takes.
        if left < 1000.0 || self.left > left {
            return;
        }
        let tree = self.tree.is_some() && (self.turn || self.graph.is_none());
        let Some(p) = (if tree { &self.tree } else { &self.graph }) else { return };
        let mut work = 0.0;
        let way = Corridor::of(c.w, &events(&timed(c, p)), left, &mut work);
        self.spent += work / FACES;
        // Among thousands of obstacles even that can take longer than there is time. Then it has another try when there is twice as much.
        // Otherwise another look at the size of the same one would tell nothing new.
        self.left = if work > left { 2.0 * left } else { way.as_ref().map_or(0.0, Corridor::work) };
        if self.left > left {
            return;
        }
        (self.left, self.turn) = (0.0, !tree);
        *(if tree { &mut self.tree } else { &mut self.graph }) = if tree { None } else { self.next.take() };
        work = 0.0;
        let best = way.and_then(|w| w.best(&mut work));
        self.spent += work / FACES;
        if let Some(q) = best {
            let mut x = timed(c, &q);
            let y = mended(c, x.clone(), yarn);
            level(c.w, &mut x);
            put(c, loom, x, y);
        }
    }
}

/// The graph beside the restarts, with random numbers of its own.
struct Beside<'a> {
    c: Ctx<'a>,
    b: Batches,
    /// Cost of the best path that it has found itself.
    own: f64,
}

/// The paths of the graph have loose corners, so one of them may still get tighter than the best path although it is
/// longer by this much.
const LOOSE: f64 = 1.1;

/// Looking at so many neighbors takes as long as one check.
const LOOKS: u64 = 16;

impl<'a> Beside<'a> {
    fn new(c: &Ctx<'a>, seed: u64) -> Beside<'a> {
        let set = Settings { planner: "bit-star".into(), stop_at_goal: false, informed: true, gamma: None, per_batch: 100, ..c.set.clone() };
        // The radius is that of BIT*. The settings have been checked with the others.
        let val = Values::of(c.w, &set).unwrap_or(c.val);
        let mut mine = Ctx::new(c.w, set, val, seed, false, c.clock, c.go);
        (mine.born, mine.kind, mine.even) = (c.born, CANDIDATE, evenly(c.w));
        let b = Batches::new(&mut mine, GRAPH, true);
        Beside { c: mine, b, own: f64::INFINITY }
    }

    /// What it has done so far, in checks.
    fn work(&self) -> u64 {
        self.c.probe.checks.get() + self.b.seen / LOOKS
    }

    /// Goes on until it has done `due`. `best` is the cost of the best path of the whole run.
    fn turn(&mut self, best: f64, due: f64) {
        self.c.best_cost = self.own.min(best * LOOSE);
        let had = self.c.gains.len();
        // As long as the run has no path, the turn is over with the first one: the others can do more with it.
        while (self.work() as f64) < due && self.b.next(&mut self.c) && (best.is_finite() || self.c.gains.len() == had) {}
        if self.c.gains.len() > had {
            self.own = self.c.best_cost;
        }
    }
}

pub fn plan(c: &mut Ctx) {
    search(c, &mut Vec::new());
}

/// Begins with the paths of `pool`, those of an earlier cycle, and leaves there what it has at the end, the best first.
pub fn search(c: &mut Ctx, pool: &mut Vec<Chain>) {
    let w = c.w;
    // The proof is one about corners that are points.
    c.set.prove &= c.turn.is_none();
    if !c.probe.hits(w.start, w.goal, -1e-9) && w.reachable(w.start, w.goal) {
        c.offer(vec![w.start, w.goal], w.floor());
        c.note = "exact: the straight way is free".into();
        return;
    }
    let many = many(&c.set, c.threads, c.trace.is_some());
    if many > 1 {
        together(c, pool, many);
    } else {
        alone(c, pool, None, &Yarn::new(w));
    }
    if c.set.prove && !c.best.is_empty() {
        proof(c);
    }
}

/// Searches side by side, at most.
const MOST: usize = 16;

/// What one search of several has found, and what it took.
struct Side {
    /// Its place among them, which decides between equal paths.
    at: usize,
    best: Vec<Event>,
    cost: f64,
    gains: Vec<Gain>,
    samples: usize,
    nodes: usize,
    checks: u64,
    note: String,
    pool: Vec<Chain>,
}

/// What the graph of all is doing.
const NO_GRAPH: usize = 0;
const BLIND: usize = 1;
const SEES: usize = 2;
const DONE: usize = 3;

/// One of so many searches goes on beside the graph of all once there is a path, to make it better by weaving.
const AWAKE: usize = 4;

/// The graph of all takes this many searches at least, and a map of so many convex parts. With fewer cores the plain graph is as quick,
/// and on a map with fewer parts a long restart comes through sooner.
const CROWD: usize = 4;
const PARTS: usize = 1000;

/// Rounds in a row without a better path, after which the graph of all gives the cores back.
const ENOUGH: usize = 2;

/// What the searches of one run have in common: the best path that any of them has found, and their cores where one graph needs them.
struct Common {
    many: usize,
    /// Whether the graphics card makes the graphs.
    card: bool,
    /// How many searches lend their core right now, and what the graph does with them.
    lent: AtomicUsize,
    state: AtomicUsize,
    /// The cost of the path, in the bits of the number: whoever has nothing better to tell or to take need not wait for the lock.
    least: AtomicU64,
    path: Mutex<(f64, Vec<Event>)>,
    /// Why the graphics card gave up, if it did.
    broke: Mutex<Option<String>>,
}

impl Common {
    /// Tells the others of a better path, or takes theirs.
    ///
    /// Only the graph of all makes this worth it. Elsewhere the searches do better when none knows of the others: with the path of the
    /// first one they would all look around that, and miss the better way that one of them finds on its own.
    fn trade(&self, c: &mut Ctx, loom: &mut Loom, yarn: &Yarn) {
        let least = f64::from_bits(self.least.load(Relaxed));
        // A difference in the last digits is not worth a word.
        if c.best_cost < least * (1.0 - 1e-9) {
            let mut p = self.path.lock().unwrap();
            if c.best_cost < p.0 {
                *p = (c.best_cost, c.best.clone());
                self.least.store(c.best_cost.to_bits(), Relaxed);
            }
        } else if least < c.best_cost * (1.0 - 1e-9) {
            let (cost, p) = self.path.lock().unwrap().clone();
            c.offer(p.clone(), cost);
            // One with arcs is no chain of contacts, and only its cost is of use.
            if c.turn.is_none() {
                let x = timed(c, &p);
                let (x, good) = mended(c, x, yarn);
                take(c, loom, x, good, false);
            }
        }
    }

    /// Where no search finds a way through, one graph of all cores gets further than one for each. The first search that sees it grows
    /// that graph, and the others lend their cores until it has a path or, most of them, until it brings nothing any more.
    fn join(&self, at: usize, c: &mut Ctx, loom: &mut Loom, yarn: &Yarn, sure: &mut Sure) {
        if self.many < CROWD || c.w.parts.len() < PARTS {
            return;
        }
        let blind = !c.best_cost.is_finite();
        if blind && self.state.compare_exchange(NO_GRAPH, BLIND, Relaxed, Relaxed).is_ok() {
            self.grow(c, loom, yarn, sure);
            self.state.store(DONE, Relaxed);
        } else {
            let needed = || match self.state.load(Relaxed) {
                BLIND => true,
                SEES => at > 1 + (self.many - 2) / AWAKE,
                _ => false,
            };
            if !needed() {
                return;
            }
            self.lent.fetch_add(1, Relaxed);
            while needed() && c.keep_going() {
                std::thread::sleep(std::time::Duration::from_micros(100));
            }
            self.lent.fetch_sub(1, Relaxed);
            self.trade(c, loom, yarn);
        }
    }

    fn grow(&self, c: &mut Ctx, loom: &mut Loom, yarn: &Yarn, sure: &mut Sure) {
        let seed = c.rng.bits();
        let mut b = Bulk::new(c, seed);
        let mut idle = 0;
        while !b.full() && idle < ENOUGH && c.samples < c.set.samples && c.keep_going() {
            let had = c.best_cost;
            // Its paths have loose corners, so a longer one may still be the better one when it is pulled tight.
            let most = if had.is_finite() { had * LOOSE } else { had };
            b.c.samples = c.samples;
            let found = b.round(most, 1 + self.lent.load(Relaxed));
            c.samples = b.c.samples;
            c.probe.checks.set(c.probe.checks.get() + b.c.probe.checks.replace(0));
            if let Some(p) = found {
                c.offer(p.clone(), c.cost(&p));
                let mut x = timed(c, &p);
                let y = mended(c, x.clone(), yarn);
                level(c.w, &mut x);
                put(c, loom, x, y);
                sure.graph = Some(p);
                sure.go_on(c, loom, yarn);
            }
            self.trade(c, loom, yarn);
            if c.best_cost.is_finite() {
                self.state.store(SEES, Relaxed);
                idle = if c.best_cost < had * (1.0 - 1e-6) { 0 } else { idle + 1 };
            }
        }
    }
}

/// A map of so many convex parts is worth the graphics card. On a smaller one the cores are done before the card has begun.
const CARD: usize = 300;

/// States of the first graph on the graphics card. Each one has twice as many as the one before it.
const DEALT: u32 = 8_000;

/// A graph is started only if it is likely to be done in time: this much longer than one of its size took last.
const TIGHT: f64 = 1.2;

/// The graphics card for a run with these settings, with the map on it. To bring it there is a part of making the map ready, so this
/// comes before the clock of the run starts.
pub(super) fn card(w: &World, set: &Settings, threads: usize, trace: bool, go: &Go) -> Option<Loan> {
    // Its graphs know nothing of arcs.
    if !set.gpu || set.turn || many(set, threads, trace) < 2 || w.parts.len() < CARD {
        return None;
    }
    // Nothing has to be searched where the straight way is the answer, or where there is none.
    if !w.reachable(w.start, w.goal) || !w.hits(w.start, w.goal, -1e-9) {
        return None;
    }
    let go = || go(0, f64::INFINITY);
    let mut card = rrtisan_gpu::borrow(&go)?;
    card.hold(w.id, || w.flat(), &go).is_ok().then_some(card)
}

/// Makes ever larger graphs on the graphics card, beside the searches of the cores, and pulls their paths tight.
///
/// Every graph is a new one: the card draws and checks a million states sooner than it could tell which old ones are still of use.
fn deal(c: &mut Ctx, common: &Common, card: &mut Loan) {
    let w = c.w;
    // The radius is that of BIT*. The settings have been checked with the others.
    let val = Values::of(w, &Settings { planner: "bit-star".into(), gamma: None, ..c.set.clone() }).unwrap_or(c.val);
    let yarn = Yarn::new(w);
    let mut loom = Loom::new(chain_of(&[w.start, Event { q: w.goal.q, t: span(w) }]), c.rng.bits());
    // How many states the next graph has, and how long the last one took for each.
    let (mut n, mut each, mut graphs, mut most) = (DEALT, 0.0, 0, rrtisan_gpu::MOST);
    let origin = w.origin();
    // The limit of samples is one for the searches of the cores: the card would be through with it in seconds.
    while c.keep_going() {
        common.trade(c, &mut loom, &yarn);
        let left = c.set.time_ms.map_or(f64::INFINITY, |m| m - c.clock_ms());
        while each * n as f64 * TIGHT > left && n > DEALT {
            n /= 2;
        }
        // Its paths have loose corners, so a longer one may still be the better one when it is pulled tight.
        let had = c.best_cost;
        if had.is_finite() {
            c.best_cost = had * LOOSE;
        }
        let dim = (w.dim + w.moving as usize) as f64;
        // Most of its states have an even speed too.
        let reach = val.gamma * libm::pow(share(c), 1.0 / dim) * if w.moving { DENSER } else { 1.0 };
        let ask = Ask { samples: n, seed: c.rng.bits(), best: c.best_cost, reach, pace: val.pace, left };
        c.best_cost = had;
        let got = match card.round(&ask, &|| c.keep_going()) {
            Ok(g) => g,
            Err(e) => {
                // The cores can grow a graph of their own now.
                let _ = common.state.compare_exchange(DONE, NO_GRAPH, Relaxed, Relaxed);
                *common.broke.lock().unwrap() = Some(e.to_string());
                break;
            }
        };
        c.samples += n as usize;
        c.nodes += got.states as usize;
        c.probe.checks.set(c.probe.checks.get() + n as u64 + got.lines);
        if got.full {
            // There is no room for so many on the card.
            (n, most) = (n / 2, n / 2);
            if n < DEALT {
                let _ = common.state.compare_exchange(DONE, NO_GRAPH, Relaxed, Relaxed);
                break;
            }
            continue;
        }
        if !got.done {
            break;
        }
        graphs += 1;
        each = got.ms / n as f64;
        n = n.saturating_mul(2).min(most);
        let mut p: Vec<Event> = got.path.iter().map(|&[x, y, z, t]| ev(v3(x as f64, y as f64, z as f64) + origin, t as f64)).collect();
        let Some(end) = p.len().checked_sub(1) else { continue };
        // Its ends were rounded there, and nothing is taken on trust.
        (p[0], p[end]) = (w.start, w.goal);
        if !p.windows(2).all(|q| w.reachable(q[0], q[1])) || !w.path_free(&p, MARGIN) {
            continue;
        }
        c.offer(p.clone(), c.cost(&p));
        let mut x = timed(c, &p);
        let y = mended(c, x.clone(), &yarn);
        level(w, &mut x);
        put(c, &mut loom, x, y);
        common.trade(c, &mut loom, &yarn);
    }
    c.note = format!("{graphs} graph{} on the graphics card", if graphs == 1 { "" } else { "s" });
}

/// How many searches a run makes side by side.
///
/// Only a limit of time leaves it to the machine how much is searched. A run that ends with its samples or with its first path gives the
/// same path on any number of threads, and a record is that of one search.
fn many(set: &Settings, threads: usize, trace: bool) -> usize {
    if set.time_ms.is_some() && !set.stop_at_goal && !trace { threads.min(MOST) } else { 1 }
}

/// Searches on every thread at once and takes the best that any of them has found. How long a search takes to the best path is a matter
/// of luck, and some take ten times as long as others: that all of them are among the slow ones is rare.
fn together(c: &mut Ctx, pool: &mut Vec<Chain>, many: usize) {
    let set = Settings { threads: 1, prove: false, time_ms: c.set.time_ms.map(|m| if c.set.prove { m / 2.0 } else { m }), ..c.set.clone() };
    let (w, val, clock, go, born) = (c.w, c.val, c.clock, c.go, c.born);
    let (had, known, old) = (&c.best, c.best_cost, std::mem::take(pool));
    // Whoever watches the run hears of all of them as one. It is over for all when the first one has used up its samples.
    let (least, over) = (AtomicU64::new(known.to_bits()), AtomicBool::new(false));
    let told = |n: usize, cost: f64| {
        // Costs are not negative, so the order of their bits is theirs.
        let least = least.fetch_min(cost.to_bits(), Relaxed).min(cost.to_bits());
        !over.load(Relaxed) && go(n, f64::from_bits(least))
    };
    let all = Mutex::new(Vec::with_capacity(many));
    let mut card = c.card.take();
    let common = Common {
        many,
        card: card.is_some(),
        lent: AtomicUsize::new(0),
        // With a card there is no need for a graph of all cores.
        state: AtomicUsize::new(if card.is_some() { DONE } else { NO_GRAPH }),
        least: AtomicU64::new(known.to_bits()),
        path: Mutex::new((known, had.clone())),
        broke: Mutex::new(None),
    };
    // Which parts of the edges of a body are open is the same for all, so only the first one that comes to it has to find out.
    let yarn = Yarn::new(w);
    let one = |at: usize| {
        // The first one is the search that there would be alone.
        let mut c = Ctx::new(w, set.clone(), val, set.seed.wrapping_add((at as u64) << 32), false, clock, &told);
        (c.born, c.best, c.best_cost) = (born, had.clone(), known);
        let mut pool = old.clone();
        alone(&mut c, &mut pool, (at > 0).then_some((at, &common)), &yarn);
        if at == 0 && c.samples >= set.samples {
            over.store(true, Relaxed);
        }
        let checks = c.probe.checks.get();
        all.lock().unwrap().push(Side { at, best: c.best, cost: c.best_cost, gains: c.gains, samples: c.samples, nodes: c.nodes, checks, note: c.note, pool });
    };
    std::thread::scope(|s| {
        // The second one starts the others, for that takes time and the first may be done soon.
        let one = &one;
        s.spawn(move || {
            (2..many).for_each(|k| drop(s.spawn(move || one(k))));
            one(1);
        });
        if let Some(card) = &mut card {
            let (all, common, told, set, old) = (&all, &common, &told, set.clone(), &old);
            s.spawn(move || {
                let mut c = Ctx::new(w, set.clone(), val, set.seed.wrapping_add((many as u64) << 32), false, clock, told);
                (c.born, c.best, c.best_cost) = (born, had.clone(), known);
                deal(&mut c, common, card);
                let checks = c.probe.checks.get();
                all.lock().unwrap().push(Side {
                    at: many,
                    best: c.best,
                    cost: c.best_cost,
                    gains: c.gains,
                    samples: c.samples,
                    nodes: c.nodes,
                    checks,
                    note: c.note,
                    pool: old.clone(),
                });
            });
        }
        one(0);
    });
    let mut all = all.into_inner().unwrap();
    // Where the samples have ended the first one and not the time, the run is the one that a single thread makes.
    if over.into_inner() {
        all.retain(|a| a.at == 0);
    }
    // That it failed is worth a word, whoever has the best path.
    let beside = match common.broke.into_inner().unwrap() {
        _ if all.len() <= many => String::new(),
        Some(e) => format!(" and the graphics card, which failed ({e})"),
        None => " and the graphics card".into(),
    };
    let note = if all.len() > 1 { format!(", the best of {many} searches{beside}") } else { String::new() };
    all.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(a.at.cmp(&b.at)));
    // What any of them had first, in the order of the clock.
    let mut gains: Vec<Gain> = all.iter().flat_map(|a| &a.gains).copied().collect();
    gains.sort_by(|a, b| a.ms.total_cmp(&b.ms));
    for g in gains {
        let (n, least) = c.gains.last().map_or((0, known), |l| (l.samples, l.cost));
        if g.cost < least {
            c.gains.push(Gain { samples: g.samples.max(n), ..g });
        }
    }
    for a in &all {
        c.samples += a.samples;
        c.nodes += a.nodes;
        c.probe.checks.set(c.probe.checks.get() + a.checks);
    }
    let first = &mut all[0];
    (c.best, c.best_cost) = (std::mem::take(&mut first.best), first.cost);
    c.note = format!("{}{note}", first.note);
    pool.extend(all.into_iter().flat_map(|a| a.pool));
}

/// How long the restarts of a round search without a path. From the second round on the graph does most of the work, and they only
/// double. With arcs they go on as they began: there it is a long tree that finds the way with room enough.
fn patience(rounds: usize, arcs: bool) -> usize {
    let quick = if arcs { rounds } else { rounds.min(DENSE) };
    FRESH.saturating_mul(LONGER.saturating_pow(quick as u32)).saturating_mul(1 << (rounds - quick).min(30))
}

/// One search on its own.
fn alone(c: &mut Ctx, pool: &mut Vec<Chain>, common: Option<(usize, &Common)>, yarn: &Yarn) {
    let w = c.w;
    let arcs = c.turn.is_some();
    // Samples of restarts while there was no path. The other half of all samples is that of the graph then.
    let mut vain = 0;
    // Restarts look for ways that can still be better; nothing else is worth a sample.
    c.set.informed = true;
    let (mut rounds, mut started) = (0usize, 0usize);
    let (mut finish, mut sure) = (Finish::new(), Sure::default());
    // Threads cost about as much as a small restart, so the first round tells whether they pay.
    let mut threads = 1;
    // Per work of the restarts that of the graph, and per work of both that of weaving.
    let by = if arcs { ARCS } else { (1, 1.0, 1.0) };
    let share = c.set.graph / (1.0 - c.set.graph) * by.1;
    let woven = c.set.weave / (1.0 - c.set.weave) * RATE * by.2;
    let mut beside: Option<Beside> = None;
    let mut loom = Loom::new(chain_of(&[w.start, Event { q: w.goal.q, t: span(w) }]), c.rng.bits());
    if c.turn.is_some() {
        loom.room = WIDE;
    }
    // The work that is due to the graph, that of the others which has been counted for it, and the share of the restarts that find a path.
    let (mut owed, mut paid, mut luck) = (0.0, 0, 1.0f64);
    // What the last round of restarts and graph took, in checks.
    let mut other = FIRST / woven.max(1e-9);
    // What weaving and all the others have brought lately and for what work, the best cost after weaving, and what weaving brings for
    // the same work as the others, if it is less.
    let (mut earns, mut pays) = ([0.0; 2], if w.parts.len() >= FEW { PRIOR } else { [0.0; 2] });
    let (mut after, mut worth) = (f64::INFINITY, 1.0f64);
    let old = std::mem::take(pool);
    for mut x in old {
        level(w, &mut x);
        // They touch where they should already, but only where something has changed they were pulled tight again. What of their edges is
        // open is another matter: the obstacles beside them may have moved.
        let r = Rewirer::new(&c.probe);
        Weaver::new(&r, yarn).place_on(&mut x);
        let woven = x[1..x.len() - 1].iter().all(Contact::touches);
        take(c, &mut loom, x, woven, false);
    }
    // Long paths that may be worth the time to make them better.
    let mut later: Vec<Vec<Event>> = Vec::new();
    // Edges at which a better path can bend, once there is one.
    let mut known: Option<Vec<(f64, Hint)>> = None;
    // Those that are left below the cost of the path that there was when they were last counted. Every restart gets them, and on a large
    // map there are many.
    let (mut hints, mut hinted): (Arc<Vec<Hint>>, f64) = (Arc::default(), f64::INFINITY);
    // Whoever has a path needs none to begin with.
    let mut first = None;
    let mut opening: Option<Opening> = None;
    if loom.pool.is_empty() {
        let tries = if c.turn.is_some() { AGAIN } else { 1 };
        // Among moving obstacles weaving is slower to find a way at all, and there this restart may go on until it has one.
        if w.moving && !arcs {
            let mut o = Opening::new(c);
            first = o.turn(c, FRESH);
            opening = Some(o);
        } else {
            let most = OPEN[0].max(OPEN[1].min(w.parts.len() / 2));
            first = (0..tries).find_map(|k| open(c, most << k));
        }
    }
    // A proof needs its part of the time, once there is a path to prove something about.
    let limit = |c: &Ctx| c.set.time_ms.map(|m| if c.set.prove && !c.best.is_empty() { m / 2.0 } else { m });
    while c.samples < c.set.samples && limit(c).is_none_or(|m| c.clock_ms() < m) && c.pause() {
        // The first pair of trees goes on as long as there is no path, beside the graph. A narrow way that is long needs large trees, and
        // new ones would have to grow all of it again.
        if !c.best.is_empty() {
            opening = None;
        } else if rounds > 0
            && let Some(o) = &mut opening
        {
            let most = SLICE.min((c.set.samples / 2).saturating_sub(vain));
            let had = c.samples;
            first = o.turn(c, most);
            vain += c.samples - had;
        }
        // In a large maze weaving finds no way at all: as long as there is no path its turn gets shorter from round to round.
        let vainly = if c.best.is_empty() { VAIN[arcs as usize].powi(rounds.min(60) as i32) } else { 1.0 };
        let gain = |from: f64, to: f64| if from.is_finite() { libm::log(from / to).max(0.0) } else { 0.0 };
        if after.is_finite() {
            pays = [LATELY * pays[0] + gain(after, loom.best()), LATELY * pays[1] + RATE * other];
        }
        if pays[1] > 0.0 && woven > 0.0 && !arcs {
            let none = SMALL / (pays[1] + earns[1]);
            worth = ((earns[0] / earns[1].max(1.0) + none) / (pays[0] / pays[1] + none)).min(1.0);
        }
        let was = loom.best();
        let due = woven * other * vainly * (LESS + (1.0 - LESS) * luck) * worth.max(1.0 / TURNS[0]);
        weave(c, &mut loom, yarn, due);
        after = loom.best();
        if was.is_finite() {
            earns = [LATELY * earns[0] + gain(was, after), LATELY * earns[1] + due];
        }
        // The path of the beginning has its turn now, once.
        if let Some(p) = first.take() {
            let x = timed(c, &p);
            let (x, good) = mended(c, x, yarn);
            take(c, &mut loom, x, good, false);
            refine(c, &p, &mut later);
        }
        finish.go_on(c, &mut loom, yarn);
        sure.go_on(c, &mut loom, yarn);
        if let Some((at, o)) = common {
            // The card finds more than one way with time, and half of the searches go on looking for others on their own.
            if o.state.load(Relaxed) != NO_GRAPH && !(o.card && at % 2 == 1) {
                o.trade(c, &mut loom, yarn);
            }
            if rounds >= DENSE && !w.moving && !arcs && share > 0.0 {
                o.join(at, c, &mut loom, yarn, &mut sure);
            }
            if !c.keep_going() {
                break;
            }
        }
        // Whoever only wants a path has one.
        if c.set.stop_at_goal && !c.best.is_empty() {
            break;
        }
        let many = if opening.is_some() && c.best.is_empty() { 0 } else { (c.set.batch * by.0).max(1).min(1 + rounds / GROW) };
        // The seed of every restart, and the length of one that is made for the proof: one of a round at most.
        let turn = sure.tree.is_none().then(|| (started..started + many).find(|n| n % LONE == LONE - 1)).flatten();
        let mut seeds: Vec<(u64, Option<usize>)> = (0..many).map(|_| (c.rng.bits(), None)).collect();
        if let Some(n) = turn {
            sure.lone += 1;
            seeds[n - started].1 = Some(PATIENCE.saturating_mul(luby(sure.lone) as usize));
        }
        started += many;
        let (set, val, best, trace) = (c.set.clone(), c.val, c.best_cost, c.trace.is_some());
        let (began, start) = (c.clock_ms(), c.probe.checks.get());
        c.mark();
        // The graph waits for the first path, for until then it is not known how far it has to look, but not longer than one round.
        if share > 0.0 && (best.is_finite() || rounds > 0) && beside.is_none() {
            let seed = c.rng.bits();
            beside = Some(Beside::new(c, seed));
        }
        let mut done = 0;
        if let Some(b) = &mut beside {
            // It counts on where the run stands, and writes into the same record.
            (b.c.samples, b.c.trace) = (c.samples, c.trace.take());
            done = b.c.probe.checks.get();
        }
        // The work of the last rounds decides, not that of this one: so both can go on at the same time.
        let mut ratio = share;
        // A vehicle that needs room to turn is one for the graph: as long as there is no path that has most of the work. So is a map on
        // which no path is found for long.
        if !best.is_finite() {
            if c.turn.is_some() {
                ratio *= 8.0;
            } else if rounds >= DENSE && share > 0.0 {
                // The pair that goes on has a fair chance at first, and less of it the longer it has found nothing.
                let fair = opening.is_some() && w.parts.len() < FEW;
                ratio = ratio.max(if fair { (vain as f64 / TIRED).clamp(1.0, DEEPER) } else { DEEPER });
            }
        } else if share > 0.0 {
            ratio = ratio * (1.0 / worth).min(TURNS[1]) + LOST * (1.0 - luck).powi(2);
        }
        owed += ratio * (start - done - paid) as f64;
        paid = start - done;
        let due = if vain >= c.set.samples / 2 { f64::INFINITY } else { owed };
        if let Some(b) = &mut beside {
            b.b.always = luck > FAIR;
            if w.moving {
                b.c.line.clone_from(&c.best);
            }
        }
        // One after the other, the restarts have what the graph has left of the samples.
        if threads < 2
            && let Some(b) = &mut beside
        {
            b.turn(best, due);
        }
        // Once the graph has the first path, a long search for one is of no use any more. On several threads the restarts have begun by
        // then: they stop, and count as not done, so the run is the same.
        let moot = AtomicBool::new(false);
        let has = |b: &Beside| !best.is_finite() && !b.c.best.is_empty();
        moot.store(threads < 2 && beside.as_ref().is_some_and(has), Relaxed);
        let left = c.set.samples - if threads < 2 { beside.as_ref().map_or(c.samples, |b| b.c.samples) } else { c.samples };
        // Without a path one restart has no more than half of the samples of the run, for the graph may be the one that finds a way.
        let half = c.set.samples.div_ceil(2);
        let patience = if best.is_finite() { PATIENCE } else { patience(rounds, arcs).min(half) };
        // Going through all edges of a large map takes time, and a better path only leaves fewer of them.
        if best.is_finite() {
            let known = known.get_or_insert_with(|| {
                let left = || c.keep_going();
                let mut r = Rewirer::new(&c.probe);
                r.time = Some(&left);
                r.promising(best)
            });
            if best < hinted {
                hinted = best;
                known.retain(|h| h.0 < best);
                hints = Arc::new(known.iter().map(|h| h.1).collect());
            }
        }
        // What is left of the time, and what the outside says, count for the restarts too: on a map without a way
        // one of them would use up all samples.
        let (clock, go, before) = (c.clock, c.go, c.samples);
        let end = limit(c).map(|m| m - c.clock_ms() + clock());
        let go = |n: usize, _: f64| !moot.load(Relaxed) && go(before + n, best);
        // One after the other, each restart has what the ones before it have left.
        let one = |(s, lone): (u64, Option<usize>), most: usize, tell: Tell| {
            // Where the vehicle needs room to turn, one half of the restarts heeds that in its trees and has a path that can be flown. The
            // other half finds ways that need arcs which only the whole path can tell.
            let flies = !set.turn || lone.is_some() || s & 1 == 0;
            let set = Settings { time_ms: end.map(|e| e - clock()), turn: set.turn && flies, ..set.clone() };
            let mut deaf = |_: usize, _: &[Event]| {};
            let tell: Tell = if flies { tell } else { &mut deaf };
            // Those can find what no tree finds that has to turn, so they are the ones that may take long.
            let patience = if flies && set.turn && !best.is_finite() { patience / 4 } else { patience };
            let mut r = restart(w, &set, val, s, best, &hints, most.min(lone.unwrap_or(patience)), lone.is_some(), trace, clock, &go, tell, yarn);
            r.path.iter_mut().for_each(|f| f.flies = flies);
            r
        };
        let all = if threads > 1 {
            std::thread::scope(|s| {
                let moot = &moot;
                let turn = beside.as_mut().map(|b| {
                    s.spawn(move || {
                        b.turn(best, due);
                        moot.store(has(b), Relaxed);
                    })
                });
                let all = each(&seeds, threads, |&s| one(s, left, &mut |_, _| {}));
                if let Some(Err(e)) = turn.map(|t| t.join()) {
                    std::panic::resume_unwind(e);
                }
                all
            })
        } else {
            // One after the other, the restarts beyond the limit need not even begin.
            let mut used = 0;
            let mut all = Vec::new();
            for &s in &seeds {
                if used >= left || moot.load(Relaxed) {
                    break;
                }
                // Before the first round is over there is an answer already: whoever waits for one has it at once.
                let first = !best.is_finite();
                let r = one(s, left - used, &mut |n, p| {
                    if first && c.best.is_empty() {
                        early(c, used + n, p.to_vec(), c.cost(p));
                    }
                });
                used += r.samples;
                if first
                    && c.turn.is_none()
                    && let Some(p) = r.path.as_ref().and_then(|f| flyable(w, &f.x))
                {
                    let cost = w.path_cost(&p);
                    if cost < c.best_cost {
                        early(c, used, p, cost);
                    }
                }
                all.push(r);
            }
            all
        };
        // Threads of their own only for rounds that take long enough.
        threads = if threads > 1 || c.clock_ms() - began > 2.0 { c.threads } else { 1 };
        // What the graph has done comes first in the record, whoever was quicker.
        let mut found = None;
        if let Some(b) = &mut beside {
            c.samples = b.c.samples;
            c.trace = b.c.trace.take();
            c.nodes += std::mem::take(&mut b.c.nodes);
            c.probe.checks.set(c.probe.checks.get() + b.c.probe.checks.get() - done);
            // Its last path is its best one.
            found = (!b.c.best.is_empty()).then(|| std::mem::take(&mut b.c.best));
            if found.is_some() && !best.is_finite() {
                // It has stopped with the first path. What was still due then was for finding one.
                owed = b.work() as f64;
            }
        }
        let mut all_found: Vec<Found> = Vec::new();
        let all = if moot.load(Relaxed) { Vec::new() } else { all };
        for (mut r, &s) in all.into_iter().zip(&seeds) {
            // Restarts beyond the limit of samples count as not done, whoever computed them, and one that went past it
            // is done again up to there.
            let rest = c.set.samples - c.samples;
            if rest == 0 {
                break;
            }
            if r.samples > rest {
                r = one(s, rest, &mut |_, _| {});
            }
            c.samples += r.samples;
            vain += if best.is_finite() { 0 } else { r.samples };
            c.nodes += r.nodes;
            c.probe.checks.set(c.probe.checks.get() + r.checks);
            if let (Some(t), Some(o)) = (&mut c.trace, r.trace) {
                t.clear();
                t.append(o);
            }
            let Some(f) = r.path else { continue };
            // One without room for its arcs has only the length of its corners.
            let raw = if f.flies { c.cost(&f.raw) } else { w.path_cost(&f.raw) };
            if let Some(t) = &mut c.trace {
                t.path(&f.raw, raw, CANDIDATE);
            }
            // The first path of a run is an answer already, however long it is. In the record it comes after its trees.
            if !f.flies {
                // Nobody can fly it: it is a way to pull tight, and no answer.
            } else if c.best.is_empty() {
                c.offer(f.raw.clone(), raw);
            } else if !best.is_finite() && !all_found.iter().any(|f| f.flies) {
                c.mark();
                if let Some(t) = &mut c.trace {
                    t.path(&f.raw, raw, BEST);
                }
            }
            all_found.push(f);
        }
        if best.is_finite() {
            luck += (all_found.len() as f64 / many as f64 - luck) * FADE;
        }
        rounds += 1;
        if let Some(p) = found {
            // It counts as it is, whatever comes of pulling it tight: with ever more samples it goes to the best path there is.
            c.offer(p.clone(), c.cost(&p));
            refine(c, &p, &mut later);
            show(c, &p);
            let mut x = timed(c, &p);
            let y = mended(c, x.clone(), yarn);
            level(w, &mut x);
            put(c, &mut loom, x, y);
            *(if sure.graph.is_none() { &mut sure.graph } else { &mut sure.next }) = Some(p);
        }
        other = (c.probe.checks.get() - start) as f64;
        // After a long search the first path is worth no longer turn than that of any other run.
        if rounds > DENSE && !best.is_finite() && !c.best.is_empty() {
            other = other.min(FIRST / woven.max(1e-9));
        }
        // How the best of them came out is worth showing.
        let least = |f: &Found| w.path_cost(&events(&f.x));
        if let Some(f) = all_found.iter().min_by(|a, b| least(a).total_cmp(&least(b)))
            && least(f) < c.best_cost
        {
            show(c, &f.raw.clone());
        }
        for f in all_found {
            if f.lone {
                sure.tree = Some(f.raw.clone());
            }
            if f.flies {
                refine(c, &f.raw, &mut later);
            }
            take(c, &mut loom, f.x, f.woven, false);
        }
        // Those that had to wait, if nothing better has come of the round.
        for p in std::mem::take(&mut later) {
            if c.keep_going() && c.best_cost > c.cost(&p) * (1.0 - 1e-3) {
                refine_now(c, &p);
            }
        }
        finish.go_on(c, &mut loom, yarn);
        sure.go_on(c, &mut loom, yarn);
    }
    pool.extend(loom.pool.iter().map(|s| paced(w, &s.x)));
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    c.note = format!("{}, {} pulled tight", count(rounds, "round"), count(finish.taut, "path"));
}

/// Looks for a proof that the path which the run has is the best one, with all threads and what is left of the time.
fn proof(c: &mut Ctx) {
    let w = c.w;
    let note = std::mem::take(&mut c.note);
    if w.dim == 2 && !w.moving {
        // In the plane the corners that see each other hold the shortest path, and searching them is quicker.
        graph::visibility(c);
        if c.note.is_empty() {
            c.note = "the proof was not finished".into();
        }
    } else {
        let best = c.best.clone();
        let me = &*c;
        let proof = certify(w, &best, me.threads, &|_| me.keep_going());
        c.bound = proof.bound.max(c.bound);
        if let Some(p) = proof.path {
            let cost = w.path_cost(&p);
            c.offer(p, cost);
        }
        c.note = proof.note;
    }
    c.note = format!("{note}; {}", c.note);
}

/// The pair of trees that a search among moving obstacles begins with. It can stop on the way and go on later.
struct Opening<'a> {
    c: Ctx<'a>,
    t: rrt::Pair,
}

impl<'a> Opening<'a> {
    fn new(c: &mut Ctx<'a>) -> Opening<'a> {
        let seed = c.rng.bits();
        let mut mine = Ctx::new(c.w, c.set.clone(), c.val, seed, false, c.clock, c.go);
        // An even speed is good for a cheap path, but the first one is there sooner with any speed that is possible.
        (mine.born, mine.window) = (c.born, true);
        let t = rrt::pair(&mut mine);
        // The two roots.
        c.nodes += mine.nodes;
        Opening { c: mine, t }
    }

    /// Goes on for `most` samples. The path goes to whoever waits for one as it is, and comes back to be mended later: the weaving that
    /// comes first often finds a much better one in less time than that takes.
    fn turn(&mut self, c: &mut Ctx<'a>, most: usize) -> Option<Vec<Event>> {
        // Nothing to spend, or the run is over before it begins. Half of a small number of samples is for what comes after it.
        let left = (c.set.samples - c.samples).div_ceil(2);
        if most.min(left) == 0 || !c.pause() {
            return None;
        }
        c.mark();
        // It counts on where the run stands, and writes into the same record.
        (self.c.samples, self.c.trace) = (c.samples, c.trace.take());
        self.c.set.samples = c.samples + most.min(left);
        let (nodes, checks) = (self.c.nodes, self.c.probe.checks.get());
        let path = rrt::meet(&mut self.c, &mut self.t);
        (c.samples, c.trace) = (self.c.samples, self.c.trace.take());
        c.nodes += self.c.nodes - nodes;
        c.probe.checks.set(c.probe.checks.get() + self.c.probe.checks.get() - checks);
        let raw = path?;
        let cost = c.cost(&raw);
        if let Some(t) = &mut c.trace {
            t.path(&raw, cost, CANDIDATE);
        }
        c.offer(raw.clone(), cost);
        show(c, &raw);
        Some(raw)
    }
}

/// One short restart, for a path to begin with. It goes to whoever waits for one as it is, and comes back to be mended later: the
/// weaving that comes first often finds a much better one in less time than that takes.
fn open(c: &mut Ctx, most: usize) -> Option<Vec<Event>> {
    let (w, set, val, seed, trace) = (c.w, c.set.clone(), c.val, c.rng.bits(), c.trace.is_some());
    // Nothing to spend, or the run is over before it begins.
    let left = set.samples - c.samples;
    if left == 0 || !c.pause() {
        return None;
    }
    c.mark();
    // It counts on where the run stands, and has what is left of the time. Half of a small number of samples is for what comes after it.
    let (clock, go, before) = (c.clock, c.go, c.samples);
    let go = |n: usize, _: f64| go(before + n, f64::INFINITY);
    let set = Settings { samples: most.min(left.div_ceil(2)), time_ms: set.time_ms.map(|m| m - c.clock_ms()), ..set };
    let mut r = Ctx::new(w, set, val, seed, trace, clock, &go);
    // An even speed is good for a cheap path, but the first one is there sooner with any speed that is possible.
    r.window = true;
    let path = rrt::restart(&mut r);
    let (samples, nodes, checks, record) = (r.samples, r.nodes, r.probe.checks.get(), r.trace.take());
    // Whoever waits for a path has it before anything else is done.
    if let Some(p) = &path {
        early(c, samples, p.clone(), c.cost(p));
    }
    // Its work is work of the run.
    c.samples += samples;
    c.nodes += nodes;
    c.probe.checks.set(c.probe.checks.get() + checks);
    // So are its trees, in the record of the search.
    if let (Some(t), Some(o)) = (&mut c.trace, record) {
        t.clear();
        t.append(o);
    }
    let raw = path?;
    let cost = c.cost(&raw);
    // First the path as it was found, then the same as the best one so far, and then how its corners go.
    if let Some(t) = &mut c.trace {
        t.path(&raw, cost, CANDIDATE);
    }
    c.mark();
    if let Some(t) = &mut c.trace {
        t.path(&raw, cost, BEST);
    }
    show(c, &raw);
    Some(raw)
}

/// Offers a path in the middle of the first round, `used` samples into it. The record of the search has its turn when the round
/// is over.
fn early(c: &mut Ctx, used: usize, mut p: Vec<Event>, cost: f64) {
    let (record, samples) = (c.trace.take(), c.samples);
    c.samples += used;
    if !c.w.moving {
        p.iter_mut().for_each(|e| e.t = 0.0);
    }
    c.offer(p, cost);
    (c.trace, c.samples) = (record, samples);
}

/// So many states of a path are kept while its corners go.
const FRAMES: usize = 24;

/// Puts into the record how the corners of a path went one after the other when it was contracted. That was done long before, so
/// it is done once more, with tests and a time that do not count.
fn show(c: &mut Ctx, raw: &[Event]) {
    if c.trace.is_none() {
        return;
    }
    let began = c.clock_ms();
    let probe = Probe::new(c.w);
    let mut r = Rewirer::new(&probe);
    r.watch = true;
    let mut x = timed(c, raw);
    r.seen.push(events(&x));
    r.contract(&mut x, 1, 0.0, true);
    let (n, last) = (r.seen.len().min(FRAMES), r.seen.len() - 1);
    let some = (0..n).map(|k| std::mem::take(&mut r.seen[k * last / (n - 1).max(1)])).collect();
    post::steps(c, some);
    c.born += c.clock_ms() - began;
}

/// One choice that the network learns from: what it sees of every way, and which of them the best path takes.
pub type Lesson = (Vec<[f32; LOOK]>, usize);

/// Choices on the way to the best path that `set` finds on a map. They begin at drafts that this path is made from: the straight way,
/// and the path itself without some of its obstacles.
pub fn lessons(w: &World, set: &Settings, tries: usize) -> Result<Vec<Lesson>, String> {
    let val = Values::of(w, set)?;
    let (clock, go) = (|| 0.0, |_: usize, _: f64| true);
    let mut c = Ctx::new(w, set.clone(), val, set.seed, false, &clock, &go);
    let mut pool = Vec::new();
    search(&mut c, &mut pool);
    let mut out = Vec::new();
    // The straight way is free, or there is none.
    let Some(mut best) = pool.into_iter().next() else { return Ok(out) };
    level(w, &mut best);
    let yarn = Yarn::new(w);
    let r = Rewirer::new(&c.probe);
    let mut v = Weaver::new(&r, &yarn);
    v.place_on(&mut best);
    best.iter_mut().for_each(|c| c.from = c.y.t);
    let ends = vec![best[0], best[best.len() - 1]];
    let mut rng = Rng::new(set.seed);
    for k in 0..tries {
        // Every way is of use here, however unlikely.
        v.style = Style { look: usize::MAX, ..Style::draw(&mut rng, 0.0) };
        let x = if k % 4 == 0 {
            ends.clone()
        } else {
            let g = groups(&best);
            let span = (1 + rng.below(6)).min(g.len() - 1);
            let from = rng.below(g.len() - span);
            let mut x = best.clone();
            x.drain(g[from]..g[from + span]);
            x
        };
        // Mostly the limit is not far above the best cost.
        let limit = cost(&best) * (1.0 + 0.3 * rng.unit() * rng.unit());
        let mut mine: Vec<Lesson> = Vec::new();
        let good = v.trail(&best, &x, limit, &mut rng, |ways, pick| {
            if ways.len() > 1 && ways.iter().all(Draft::plain) {
                mine.push((ways.iter().map(|d| d.sees).collect(), pick));
            }
        });
        // Choices that led elsewhere teach nothing.
        if good {
            out.append(&mut mine);
        }
    }
    Ok(out)
}

/// The path as a chain with times: those of its events, or the arc length on maps without motion.
pub(crate) fn timed(c: &Ctx, p: &[Event]) -> Chain {
    let mut p = p.to_vec();
    if !c.w.moving {
        p.dedup_by(|b, a| (b.q - a.q).len2() < 1e-24);
        let mut t = 0.0;
        for k in 0..p.len() {
            if k > 0 {
                t += (p[k].q - p[k - 1].q).len();
            }
            p[k].t = t;
        }
    }
    chain_of(&p)
}
