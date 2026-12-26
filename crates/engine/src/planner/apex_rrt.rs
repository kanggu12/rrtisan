//! ApexRRT*, the planner on top of contact rewiring: restarts, a ranking of their paths, and exact rewiring of the best.
//!
//! A path from RRT-Connect is contracted once, which costs little and tells which edges it touches. The candidate
//! that promises the best result is then pulled tight. Later rounds sample only where a better path can pass.
//!
//! Restarts forget everything, so a way that is short but hard to find can escape them for long. Beside them grows a graph
//! that forgets nothing, that of BIT*, and what it finds is pulled tight as well. It is also why the cost goes to the
//! optimum for sure when the samples have no end.

use super::{Clock, Ctx, Go, Hint, Settings, Values, batch::Batches, graph, post, rrt};
use crate::map::world::{Probe, TOUCH, World};
use crate::math::{Event, Rng};
use crate::record::trace::{BEST, CANDIDATE, GRAPH, Trace};
use crate::rewire::exact::{certify, each};
use crate::rewire::net::{self, Sight};
use crate::rewire::taut::{Chain, Rewirer, chain_of, events};
use crate::rewire::weave::{Loom, Weaver, Yarn};

/// Its name.
pub const ID: &str = "apex-rrt-star";

/// A path on the way from a restart to a tight one.
struct Candidate {
    /// As the restart found it, for the record of the search.
    raw: Vec<Event>,
    x: Chain,
    cost: f64,
    woven: bool,
}

/// What one restart leaves behind.
struct Restart {
    /// As it was found, with every corner in its place, and whether they all are together.
    path: Option<(Vec<Event>, Chain, bool)>,
    samples: usize,
    nodes: usize,
    checks: u64,
    trace: Option<Trace>,
}

/// Hears of the path of a restart as soon as there is one, with the samples that it took.
type Tell<'a> = &'a mut dyn FnMut(usize, &[Event]);

/// Once a path is known, a single restart does not search longer than this; the next one may be luckier.
const PATIENCE: usize = 1000;

/// Grows a pair of trees with random numbers of its own and contracts the path once. Nothing here depends on
/// other restarts of the round, so any number of threads gives the same result.
#[allow(clippy::too_many_arguments)]
fn restart(
    w: &World,
    set: &Settings,
    val: Values,
    seed: u64,
    best: f64,
    hints: &[Hint],
    limit: usize,
    trace: bool,
    clock: &Clock,
    go: &Go,
    tell: Tell,
    yarn: &Yarn,
) -> Restart {
    let mut c = Ctx::new(w, Settings { samples: limit, ..set.clone() }, val, seed, trace, clock, go);
    c.best_cost = best;
    // Some restarts look everywhere, others beside the edges at which a better path can bend. Which is better depends
    // on the map.
    if !hints.is_empty() && c.rng.unit() < set.edges {
        c.hints = hints.to_vec();
    }
    let path = rrt::restart(&mut c).map(|p| {
        tell(c.samples, &p);
        let mut x = timed(&c, &p);
        let mut r = Rewirer::new(&c.probe);
        // Every corner is drawn tight by itself: that costs little, and the path stays free all the while.
        r.contract(&mut x, 1, 0.0, true);
        if env("WEAVE", 0.5) <= 0.0 {
            return (p, x, false);
        }
        // From here on all chains of the map take the same time.
        level(w, &mut x);
        let mut v = Weaver::new(&r, yarn);
        let y = v.follow(&x, env("MEND", 60.0) as usize, &mut Rng::new(seed));
        let woven = y.is_some();
        (p, y.unwrap_or(x), woven)
    });
    Restart { path, samples: c.samples, nodes: c.nodes, checks: c.probe.checks.get(), trace: c.trace.take() }
}

thread_local! { static TIMES: std::cell::RefCell<[f64; 6]> = const { std::cell::RefCell::new([0.0; 6]) }; }

/// From the environment while this is on trial.
fn env(k: &str, d: f64) -> f64 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// The time that all chains of a map take: on maps without motion that of the straight way at speed one.
fn span(w: &World) -> f64 {
    if w.moving { w.goal.t } else { w.floor_length() }
}

/// Stretches the times of a chain so that it ends when all others do.
fn level(w: &World, x: &mut Chain) {
    let k = span(w) / x[x.len() - 1].y.t;
    if !w.moving {
        x.iter_mut().for_each(|c| c.y.t *= k);
    }
}

/// Weaves until `due` is done, and offers what is better than all before.
fn weave_on(c: &mut Ctx, loom: &mut Loom, yarn: &Yarn, due: f64) -> f64 {
    let w = c.w;
    let probe = Probe::new(w);
    let r = Rewirer::new(&probe);
    let mut full = Rewirer::new(&probe);
    let mut v = Weaver::new(&r, yarn);
    v.trust = env("TRUST", 0.5);
    let mut n = 0;
    while v.work < due {
        n += 1;
        if n % 8 == 0 && !c.keep_going() {
            break;
        }
        if loom.turn(&mut v) {
            let mut x = loom.pool[0].x.clone();
            full.newton(&mut x, 12);
            take(c, loom, x, true, false);
        }
    }
    v.work
}

/// Offers a chain to the run and to the pool if it is free.
fn take(c: &mut Ctx, loom: &mut Loom, x: Chain, woven: bool, tight: bool) -> bool {
    let w = c.w;
    let mut p = events(&x);
    if !w.path_free(&p, -TOUCH) || !p.windows(2).all(|s| w.reachable(s[0], s[1])) {
        return false;
    }
    let cost = w.path_cost(&p);
    if !w.moving {
        p.iter_mut().for_each(|e| e.t = 0.0);
    }
    c.offer(p, cost);
    loom.offer(x, woven, tight);
    true
}

/// Sends the best path that has not been there yet through the full rewiring.
fn finish(c: &mut Ctx, loom: &mut Loom, yarn: &Yarn) -> bool {
    // A path that would not come together at once takes long to pull tight, so it gets there little by little, within a share of
    // the work.
    let before = c.probe.checks.get();
    let left = env("FULL", 0.1) * before as f64 - loom.spent as f64;
    let Some(p) = loom.pool.iter_mut().find(|p| !p.tight && left > 300.0) else { return false };
    let woven = p.woven;
    let mut x = p.x.clone();
    let w = c.w;
    if !w.moving {
        let k = w.path_cost(&events(&x)) / span(w);
        x.iter_mut().for_each(|c| c.y.t *= k);
    }
    let probe = &c.probe;
    let go = || ((probe.checks.get() - before) as f64) < left;
    let mut r = Rewirer::new(probe);
    r.go = Some(&go);
    let out = r.rewire(&mut x, true);
    let done = go();
    level(w, &mut x);
    let mut v = Weaver::new(&r, yarn);
    let mut good = woven || out.taut;
    if done {
        p.tight = true;
        v.place_on(&mut x);
    } else {
        // Now that it is tighter it may come together.
        let id = p.cost;
        if let Some(y) = v.follow(&x, env("MEND", 60.0) as usize, &mut loom.rng) {
            (x, good) = (y, true);
        }
        loom.pool.retain(|p| p.cost != id);
    }
    loom.spent += probe.checks.get() - before;
    take(c, loom, x, good, done);
    out.taut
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
        (mine.born, mine.kind) = (c.born, CANDIDATE);
        let b = Batches::new(&mut mine, GRAPH);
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
        while (self.work() as f64) < due && self.b.next(&mut self.c) {}
        if self.c.gains.len() > had {
            self.own = self.c.best_cost;
        }
    }
}

pub fn plan(c: &mut Ctx) {
    search(c, &mut Vec::new());
}

/// Fills `pool` with the paths that were pulled tight.
pub fn search(c: &mut Ctx, pool: &mut Vec<Chain>) {
    let w = c.w;
    if !c.probe.hits(w.start, w.goal, -1e-9) && w.reachable(w.start, w.goal) {
        c.offer(vec![w.start, w.goal], w.floor());
        c.note = "exact: the straight way is free".into();
        return;
    }
    // Restarts look for ways that can still be better; nothing else is worth a sample.
    c.set.informed = true;
    let (mut rounds, mut tight) = (0usize, 0usize);
    // Threads cost about as much as a small restart, so the first round tells whether they pay.
    let mut threads = 1;
    // Per work of the restarts and of the rewiring, that of the graph.
    let share = c.set.graph / (1.0 - c.set.graph);
    let mut beside: Option<Beside> = None;
    let yarn = Yarn::new(w);
    let mut loom = Loom::new(chain_of(&[w.start, Event { q: w.goal.q, t: span(w) }]), c.rng.bits());
    let part = env("WEAVE", 0.5);
    let k = env("RATE", 1.5);
    let mut other = 0.0;
    let add = |k: usize, d: f64| TIMES.with(|t| t.borrow_mut()[k] += d);
    TIMES.with(|t| *t.borrow_mut() = [0.0; 6]);
    if part > 0.0 {
        c.mark();
        let t = c.clock_ms();
        weave_on(c, &mut loom, &yarn, env("FIRST", 500.0));
        add(0, c.clock_ms() - t);
        let t = c.clock_ms();
        finish(c, &mut loom, &yarn);
        add(1, c.clock_ms() - t);
    }
    // A proof needs its part of the time, once there is a path to prove something about.
    let limit = |c: &Ctx| c.set.time_ms.map(|m| if c.set.prove && !c.best.is_empty() { m / 2.0 } else { m });
    while c.samples < c.set.samples && limit(c).is_none_or(|m| c.clock_ms() < m) && c.pause() {
        let grow = env("GROW", 4.0) as usize;
        let many = if grow > 0 { c.set.batch.max(1).min(1 + rounds / grow) } else { c.set.batch.max(1) };
        let seeds: Vec<u64> = (0..many).map(|_| c.rng.bits()).collect();
        let (set, val, best, trace) = (c.set.clone(), c.val, c.best_cost, c.trace.is_some());
        if part > 0.0 && other > 0.0 {
            c.mark();
            let t = c.clock_ms();
            let did = weave_on(c, &mut loom, &yarn, part / (1.0 - part) * other * k);
            add(5, did);
            add(2, c.clock_ms() - t);
            let t = c.clock_ms();
            finish(c, &mut loom, &yarn);
            add(1, c.clock_ms() - t);
        }
        let weaved = 0;
        let start_round = c.probe.checks.get();
        let began = c.clock_ms();
        c.mark();
        // The graph waits for the first path: until then it is not known how far it has to look.
        if share > 0.0 && best.is_finite() && beside.is_none() {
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
        let due = share * (c.probe.checks.get() - done - weaved) as f64;
        // One after the other, the restarts have what the graph has left of the samples.
        if threads < 2
            && let Some(b) = &mut beside
        {
            let t = c.clock_ms();
            b.turn(best, due);
            add(3, c.clock_ms() - t);
        }
        let left = c.set.samples - if threads < 2 { beside.as_ref().map_or(c.samples, |b| b.c.samples) } else { c.samples };
        let patience = if best.is_finite() { PATIENCE } else { left };
        let hints = if best.is_finite() { Rewirer::new(&c.probe).promising(best) } else { Vec::new() };
        // What is left of the time, and what the outside says, count for the restarts too: on a map without a way
        // one of them would use up all samples.
        let (clock, go, before) = (c.clock, c.go, c.samples);
        let end = limit(c).map(|m| m - c.clock_ms() + clock());
        let go = |n: usize, _: f64| go(before + n, best);
        // One after the other, each restart has what the ones before it have left.
        let one = |s: u64, most: usize, tell: Tell| {
            let set = Settings { time_ms: end.map(|e| e - clock()), ..set.clone() };
            restart(w, &set, val, s, best, &hints, most.min(patience), trace, clock, &go, tell, &yarn)
        };
        let all = if threads > 1 {
            std::thread::scope(|s| {
                let turn = beside.as_mut().map(|b| s.spawn(move || b.turn(best, due)));
                let all = each(&seeds, threads, |&s| one(s, left, &mut |_, _| {}));
                if let Some(Err(e)) = turn.map(|t| t.join()) {
                    std::panic::resume_unwind(e);
                }
                all
            })
        } else {
            let t0 = c.clock_ms();
            // One after the other, the restarts beyond the limit need not even begin.
            let mut used = 0;
            let mut all = Vec::new();
            for &s in &seeds {
                if used >= left {
                    break;
                }
                // Before the first round is over there is an answer already: whoever waits for one has it at once.
                let first = !best.is_finite();
                let r = one(s, left - used, &mut |n, p| {
                    if first && c.best.is_empty() {
                        early(c, used + n, p.to_vec(), w.path_cost(p));
                    }
                });
                used += r.samples;
                if let (true, Some((_, x, _))) = (first, &r.path) {
                    let (p, cost) = (events(x), length(c, x));
                    if cost < c.best_cost && w.path_free(&p, -TOUCH) && p.windows(2).all(|s| w.reachable(s[0], s[1])) {
                        early(c, used, p, cost);
                    }
                }
                all.push(r);
            }
            add(4, c.clock_ms() - t0);
            all
        };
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
        }
        let mut set: Vec<Candidate> = Vec::new();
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
            c.nodes += r.nodes;
            c.probe.checks.set(c.probe.checks.get() + r.checks);
            if let (Some(t), Some(o)) = (&mut c.trace, r.trace) {
                t.clear();
                t.append(o);
            }
            let Some((p, x, woven)) = r.path else { continue };
            let raw = w.path_cost(&p);
            if let Some(t) = &mut c.trace {
                t.path(&p, raw, CANDIDATE);
            }
            // The first path of a run is an answer already, however long it is. In the record it comes after its trees.
            if c.best.is_empty() {
                c.offer(p.clone(), raw);
            } else if !best.is_finite() && set.is_empty() {
                c.mark();
                if let Some(t) = &mut c.trace {
                    t.path(&p, raw, BEST);
                }
            }
            let cost = length(c, &x);
            // Paths that became the same one count once.
            if !set.iter().any(|s| (s.cost - cost).abs() <= 1e-9 * cost) {
                set.push(Candidate { raw: p, x, cost, woven });
            }
        }
        rounds += 1;
        if let Some(p) = found {
            let mut x = timed(c, &p);
            // It counts as it is, whatever comes of pulling it tight: with ever more samples it goes to the best path there is.
            let raw = w.path_cost(&p);
            c.offer(p.clone(), raw);
            show(c, &p);
            if part > 0.0 {
                let mut r = Rewirer::new(&c.probe);
                r.contract(&mut x, 1, 0.0, true);
                level(w, &mut x);
                let y = Weaver::new(&r, &yarn).follow(&x, env("MEND", 60.0) as usize, &mut c.rng);
                let woven = y.is_some();
                take(c, &mut loom, y.unwrap_or(x), woven, false);
            } else {
                Rewirer::new(&c.probe).contract(&mut x, 1, 0.0, true);
                tight += tighten(c, x, pool) as usize;
            }
        }
        other = (c.probe.checks.get() - start_round) as f64;
        if part > 0.0 {
            for s in set.drain(..) {
                take(c, &mut loom, s.x, s.woven, false);
            }
            if c.set.stop_at_goal {
                break;
            }
            let t = c.clock_ms();
            tight += finish(c, &mut loom, &yarn) as usize;
            add(1, c.clock_ms() - t);
            continue;
        }
        if set.is_empty() {
            continue;
        }
        let least = (0..set.len()).min_by(|&a, &b| set[a].cost.total_cmp(&set[b].cost)).unwrap_or(0);
        let pick = match c.set.ranking.as_str() {
            "random" => c.rng.below(set.len()),
            // Now and then a random one: then every path has its chance, however wrong the network may be.
            "network" if set.len() > 1 && c.rng.unit() < c.set.mix => c.rng.below(set.len()),
            "network" if set.len() > 1 => {
                let mut r = Rewirer::new(&c.probe);
                let seen: Vec<Sight> = set.iter().map(|s| net::look(&r, &s.x)).collect();
                net::choose(&seen).unwrap_or(least)
            }
            _ => least,
        };
        let Candidate { raw, x, .. } = set.swap_remove(pick);
        show(c, &raw);
        tight += tighten(c, x, pool) as usize;
        if c.set.stop_at_goal {
            break;
        }
    }
    for s in &loom.pool {
        let mut x = s.x.clone();
        if !w.moving {
            let k = w.path_cost(&events(&x)) / span(w);
            x.iter_mut().for_each(|c| c.y.t *= k);
        }
        pool.push(x);
    }
    if std::env::var("TIMES").is_ok() {
        TIMES.with(|t| { let t = t.borrow(); eprintln!("first {:.2} finish {:.2} weave {:.2} graph {:.2} restarts {:.2}, {:.0} units per ms, {rounds} rounds, threads {threads}", t[0], t[1], t[2], t[3], t[4], t[5] / t[2]) });
    }
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    c.note = format!("{}, {} pulled tight", count(rounds, "round"), count(tight, "path"));
    if c.set.prove && !c.best.is_empty() {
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

/// Pulls a candidate tight, offers it, and keeps it if it is a new one. Tells whether it became taut.
fn tighten(c: &mut Ctx, mut x: Chain, pool: &mut Vec<Chain>) -> bool {
    let w = c.w;
    let mut r = Rewirer::new(&c.probe);
    r.watch = c.trace.is_some();
    let out = r.rewire(&mut x, true);
    let seen = std::mem::take(&mut r.seen);
    post::steps(c, seen);
    let mut p = events(&x);
    if w.path_free(&p, -TOUCH) && p.windows(2).all(|s| w.reachable(s[0], s[1])) {
        let cost = length(c, &x);
        if !w.moving {
            p.iter_mut().for_each(|e| e.t = 0.0);
        }
        c.offer(p, cost);
        let at = pool.partition_point(|y| length(c, y) < cost * (1.0 - 1e-9));
        if pool.get(at).is_none_or(|y| length(c, y) > cost * (1.0 + 1e-9)) {
            pool.insert(at, x);
            pool.truncate(POOL);
        }
    }
    out.taut
}

/// Tight paths that are kept.
const POOL: usize = 16;

/// One path of a round, followed to its end.
pub struct Tried {
    pub first: Vec<Event>,
    /// What the network sees of it after it was contracted once.
    pub seen: Sight,
    pub tight: Chain,
    /// Whether rewiring could keep it free, and slow enough. If not it is worth nothing.
    pub free: bool,
}

/// Makes one restart and pulls its path tight, whether it is worth it or not.
fn follow(w: &World, set: &Settings, val: Values, seed: u64, best: f64, hints: &[Hint]) -> Option<Tried> {
    let set = Settings { informed: true, ..set.clone() };
    let (first, mut tight, _) = restart(w, &set, val, seed, best, hints, set.samples, false, &|| 0.0, &|_, _| true, &mut |_, _| {}, &Yarn::new(w)).path?;
    let probe = Probe::new(w);
    let mut r = Rewirer::new(&probe);
    let seen = net::look(&r, &tight);
    r.rewire(&mut tight, true);
    let p = events(&tight);
    let free = w.path_free(&p, -TOUCH) && p.windows(2).all(|s| w.reachable(s[0], s[1]));
    Some(Tried { first, seen, tight, free })
}

/// The paths of one round, each another one.
pub fn candidates(w: &World, set: &Settings, count: usize) -> Result<Vec<Tried>, String> {
    let val = Values::of(w, set)?;
    let mut g = Rng::new(set.seed);
    let seeds: Vec<u64> = (0..count).map(|_| g.bits()).collect();
    let mut out: Vec<Tried> = Vec::new();
    for t in each(&seeds, super::threads(), |&s| follow(w, set, val, s, f64::INFINITY, &[])).into_iter().flatten() {
        if !out.iter().any(|o| (o.seen.excess - t.seen.excess).abs() <= 1e-9 * t.seen.excess) {
            out.push(t);
        }
    }
    Ok(out)
}

/// One round as the network learns from it: what it sees of each candidate, and what rewiring made of its excess cost.
pub struct Lesson {
    pub seen: Vec<Sight>,
    pub left: Vec<f64>,
}

/// Rounds on one map in which every candidate is rewired. Later rounds look only for ways that can be better than
/// the best of the earlier ones, as the planner does.
pub fn lessons(w: &World, set: &Settings, rounds: usize) -> Result<Vec<Lesson>, String> {
    let val = Values::of(w, set)?;
    let mut rng = Rng::new(set.seed);
    let (mut best, mut out) = (f64::INFINITY, Vec::new());
    for _ in 0..rounds {
        let mut l = Lesson { seen: Vec::new(), left: Vec::new() };
        let mut costs: Vec<f64> = Vec::new();
        let hints = if best.is_finite() { Rewirer::new(&Probe::new(w)).promising(best) } else { Vec::new() };
        for _ in 0..set.batch {
            let Some(t) = follow(w, set, val, rng.bits(), best, &hints) else { continue };
            let cost = w.floor() + t.seen.excess;
            if costs.iter().any(|s| (s - cost).abs() <= 1e-9 * cost) {
                continue;
            }
            costs.push(cost);
            let end = if t.free { w.path_cost(&events(&t.tight)) } else { f64::INFINITY };
            best = best.min(end);
            l.left.push((end - w.floor()) / t.seen.excess.max(1e-12));
            l.seen.push(t.seen);
        }
        if l.seen.len() > 1 {
            out.push(l);
        }
    }
    Ok(out)
}

/// The path as a chain with times: those of its events, or the arc length on maps without motion.
fn timed(c: &Ctx, p: &[Event]) -> Chain {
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

fn length(c: &Ctx, x: &Chain) -> f64 {
    c.w.path_cost(&events(x))
}
