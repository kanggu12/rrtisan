//! The planner on top of contact rewiring: restarts, a ranking of their paths, and exact rewiring of the best.
//!
//! A path from RRT-Connect is contracted once, which costs little and tells which edges it touches. The candidate
//! that promises the best result is then pulled tight. Later rounds sample only where a better path can pass.

use super::{Ctx, Settings, Values, post, rrt};
use crate::exact::{certify, each};
use crate::math::Event;
use crate::taut::{Chain, Rewirer, chain_of, events};
use crate::trace::Trace;
use crate::world::{TOUCH, World};

/// A path on the way from a restart to a tight one.
struct Candidate {
    x: Chain,
    cost: f64,
}

/// What one restart leaves behind.
struct Restart {
    path: Option<(Vec<Event>, Chain)>,
    samples: usize,
    nodes: usize,
    checks: u64,
    trace: Option<Trace>,
}

/// A single restart does not search longer than this; the next one may be luckier.
const PATIENCE: usize = 50_000;

/// Grows a pair of trees with random numbers of its own and contracts the path once. Nothing here depends on
/// other restarts of the round, so any number of threads gives the same result.
fn restart(w: &World, set: &Settings, val: Values, seed: u64, best: f64, limit: usize, trace: bool) -> Restart {
    let mut c = Ctx::new(w, Settings { samples: limit.min(PATIENCE), time_ms: None, ..set.clone() }, val, seed, trace, &|| 0.0, &|_| true);
    c.best_cost = best;
    let path = rrt::restart(&mut c).map(|p| {
        let mut x = timed(&c, &p);
        Rewirer::new(&c.probe).contract(&mut x, 1, 0.0, true);
        (p, x)
    });
    Restart { path, samples: c.samples, nodes: c.nodes, checks: c.probe.checks.get(), trace: c.trace.take() }
}

pub fn plan(c: &mut Ctx) {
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
    while c.samples < c.set.samples && c.pause() {
        let left = c.set.samples - c.samples;
        let seeds: Vec<u64> = (0..c.set.batch.max(1)).map(|_| c.rng.bits()).collect();
        let (set, val, best, trace) = (c.set.clone(), c.val, c.best_cost, c.trace.is_some());
        let began = c.clock_ms();
        let all = each(&seeds, threads, |&s| restart(w, &set, val, s, best, left, trace));
        threads = if threads > 1 || c.clock_ms() - began > 2.0 { c.threads } else { 1 };
        let mut set: Vec<Candidate> = Vec::new();
        for r in all {
            // Restarts beyond the limit of samples count as not done, whoever computed them.
            if c.samples >= c.set.samples {
                break;
            }
            c.samples += r.samples;
            c.nodes += r.nodes;
            c.probe.checks.set(c.probe.checks.get() + r.checks);
            if let (Some(t), Some(o)) = (&mut c.trace, r.trace) {
                t.clear();
                t.append(o);
            }
            let Some((p, x)) = r.path else { continue };
            let raw = w.path_cost(&p);
            if let Some(t) = &mut c.trace {
                t.path(&p, raw, crate::trace::CANDIDATE);
            }
            // The first path of a run is an answer already, however long it is.
            if c.best.is_empty() {
                c.offer(p, raw);
            }
            let cost = length(c, &x);
            // Paths that became the same one count once.
            if !set.iter().any(|s| (s.cost - cost).abs() <= 1e-9 * cost) {
                set.push(Candidate { x, cost });
            }
        }
        rounds += 1;
        if set.is_empty() {
            continue;
        }
        let pick = match c.set.ranking.as_str() {
            "random" => c.rng.below(set.len()),
            _ => (0..set.len()).min_by(|&a, &b| set[a].cost.total_cmp(&set[b].cost)).unwrap_or(0),
        };
        let mut x = set.swap_remove(pick).x;
        let mut r = Rewirer::new(&c.probe);
        r.watch = c.trace.is_some();
        let out = r.rewire(&mut x, true);
        let seen = std::mem::take(&mut r.seen);
        post::steps(c, seen);
        tight += out.taut as usize;
        let p = events(&x);
        if w.path_free(&p, -TOUCH) && p.windows(2).all(|s| w.reachable(s[0], s[1])) {
            let cost = length(c, &x);
            let mut p = p;
            if !w.moving {
                p.iter_mut().for_each(|e| e.t = 0.0);
            }
            c.offer(p, cost);
        }
        if c.set.stop_at_goal {
            break;
        }
    }
    c.note = format!("{rounds} rounds, {tight} paths pulled tight");
    if c.set.prove && !c.best.is_empty() {
        let best = c.best.clone();
        let me = &*c;
        let proof = certify(w, &best, me.threads, &|_| me.keep_going());
        c.bound = proof.bound.max(c.bound);
        if let Some(p) = proof.path {
            let cost = w.path_cost(&p);
            c.offer(p, cost);
        }
        c.note = format!("{}; {}", c.note, proof.note);
    }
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
