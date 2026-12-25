//! The planner on top of contact rewiring: restarts, a ranking of their paths, and exact rewiring of the best.
//!
//! A path from RRT-Connect is contracted once, which costs little and tells which edges it touches. The candidate
//! that promises the best result is then pulled tight. Later rounds sample only where a better path can pass.

use super::{Ctx, post, rrt};
use crate::math::Event;
use crate::taut::{Chain, Rewirer, chain_of, events};
use crate::world::TOUCH;

/// A path on the way from a restart to a tight one.
struct Candidate {
    x: Chain,
    cost: f64,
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
    while !c.stopped() && c.samples < c.set.samples {
        let mut set: Vec<Candidate> = Vec::new();
        for _ in 0..c.set.batch.max(1) {
            let Some(p) = rrt::restart(c) else { break };
            let raw = w.path_cost(&p);
            if let Some(t) = &mut c.trace {
                t.path(&p, raw, crate::trace::CANDIDATE);
            }
            // The first path of a run is an answer already, however long it is.
            if c.best.is_empty() {
                c.offer(p.clone(), raw);
            }
            let mut x = timed(c, &p);
            Rewirer::new(&c.probe).contract(&mut x, 1, 0.0, true);
            let cost = length(c, &x);
            // Paths that became the same one count once.
            if !set.iter().any(|s| (s.cost - cost).abs() <= 1e-9 * cost) {
                set.push(Candidate { x, cost });
            }
        }
        if set.is_empty() {
            break;
        }
        rounds += 1;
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
