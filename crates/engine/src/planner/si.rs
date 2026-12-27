//! SI-RRT (Kerimov, Onegin and Yakovlev 2024): RRT-Connect whose nodes are places with a period in which they stay free.
//!
//! The vehicle moves at one speed or waits. The tree of the start reaches every period as early as it can, and the tree of the goal
//! leaves it as late as it can, so one node stands for all the times between. As published, the search ends with the first path. Where a
//! run has time left it begins again with fresh trees, and the best path of all counts.

use super::graph::{departure, free_spans};
use super::{Ctx, NONE};
use crate::geometry::kd::Kd;
use crate::math::{Event, V3, ev};

/// A node looks for its parent within this many steps, as in the paper.
const AROUND: f64 = 3.0;

/// Samples of the first try, and how much more each one has that comes after a failure.
const PATIENCE: f64 = 500.0;
const MORE: f64 = 1.5;

/// A place, one of its free periods, and how the tree gets there.
#[derive(Clone, Copy)]
struct Node {
    q: V3,
    span: (f64, f64),
    /// Earliest arrival in the tree of the start; latest departure in that of the goal.
    t: f64,
    /// Departure from the parent in the tree of the start; arrival at it in that of the goal.
    at: f64,
    up: u32,
}

struct Tree {
    n: Vec<Node>,
    kd: Kd,
    back: bool,
    /// Room for the neighbors of a place.
    near: Vec<u32>,
}

impl Tree {
    fn new(c: &mut Ctx, q: V3, span: (f64, f64), back: bool) -> Tree {
        let mut t = Tree { n: Vec::new(), kd: Kd::new(), back, near: Vec::new() };
        // Whoever starts is there at once, and whoever arrives stays until the end.
        let at = if back { span.1 } else { span.0 };
        t.add(c, Node { q, span, t: at, at, up: NONE });
        t
    }

    fn add(&mut self, c: &mut Ctx, n: Node) -> u32 {
        let id = self.n.len() as u32;
        if let (Some(t), Some(p)) = (&mut c.trace, self.n.get(n.up as usize)) {
            // The step itself, without the waiting before or after it.
            t.link(ev(p.q, n.at), ev(n.q, n.t), self.back as u8);
        }
        self.n.push(n);
        self.kd.push([n.q.x, n.q.y, n.q.z, 0.0]);
        c.nodes += 1;
        id
    }

    /// Adds a place with every free period that the tree can reach from a node nearby. Returns the new nodes.
    fn put(&mut self, c: &mut Ctx, q: V3, v: f64) -> Vec<u32> {
        let mut near = std::mem::take(&mut self.near);
        near.clear();
        self.kd.around(&[q.x, q.y, q.z, 0.0], AROUND * c.val.step * (1.0 + 1e-9), &mut near);
        let mut new = Vec::new();
        for span in free_spans(c, q) {
            let mut best: Option<Node> = None;
            for &i in &near {
                let p = self.n[i as usize];
                let dur = (q - p.q).len() / v;
                // A place that is there already with this period gains nothing.
                if dur <= 0.0 {
                    continue;
                }
                let better = |t: f64| best.is_none_or(|b| if self.back { t > b.t } else { t < b.t });
                if self.back {
                    // Leave the new place as late as possible, and reach the parent before the way goes on from there.
                    let (a, b) = (f64::max(span.0, p.span.0 - dur), f64::min(span.1, p.t - dur));
                    if a <= b
                        && better(b)
                        && let Some(t) = departure(c, (q, p.q), dur, (a, b), true)
                        && better(t)
                    {
                        best = Some(Node { q, span, t, at: t + dur, up: i });
                    }
                } else {
                    // Wait at the parent for as short as possible.
                    let (a, b) = (f64::max(p.t, span.0 - dur), f64::min(p.span.1, span.1 - dur));
                    if a <= b
                        && better(a + dur)
                        && let Some(t) = departure(c, (p.q, q), dur, (a, b), false)
                        && better(t + dur)
                    {
                        best = Some(Node { q, span, t: t + dur, at: t, up: i });
                    }
                }
            }
            if let Some(n) = best {
                new.push(self.add(c, n));
            }
        }
        self.near = near;
        new
    }

    /// The place one step from the nearest node toward `q`, and whether that is `q`.
    fn toward(&self, q: V3, step: f64) -> Option<(V3, bool)> {
        let (i, d2) = self.kd.nearest(&[q.x, q.y, q.z, 0.0], |_| true)?;
        let (p, d) = (self.n[i as usize].q, d2.sqrt());
        Some(if d <= step { (q, true) } else { (p.lerp(q, step / d), false) })
    }

    /// Nodes from one of them to the root.
    fn trail(&self, mut i: u32) -> Vec<Node> {
        let mut out = Vec::new();
        while i != NONE {
            out.push(self.n[i as usize]);
            i = self.n[i as usize].up;
        }
        out
    }
}

/// One pair of trees, grown until they meet or have had so many samples. The vehicle moves with speed `v`.
fn once(c: &mut Ctx, v: f64, samples: usize) -> Option<Vec<Event>> {
    let (s, g) = (c.w.start.q, c.w.goal);
    let first = free_spans(c, s).first().copied()?;
    let last = free_spans(c, g.q).last().copied().filter(|x| x.1 >= g.t - 1e-9)?;
    if let Some(t) = &mut c.trace {
        t.clear();
    }
    let (mut a, mut b) = (Tree::new(c, s, first, false), Tree::new(c, g.q, last, true));
    let mut forward = true;
    for _ in 0..samples {
        if !c.another() {
            return None;
        }
        let to = c.sample().q;
        let (t, o) = if forward { (&mut a, &mut b) } else { (&mut b, &mut a) };
        forward = !forward;
        let Some((q, _)) = t.toward(to, c.val.step) else { continue };
        let new = t.put(c, q, v);
        if new.is_empty() {
            continue;
        }
        // The other tree runs toward the new place, one step after the other.
        let mut from = None;
        for n in 1.. {
            if n % 256 == 0 && !c.pause() {
                return None;
            }
            let Some((p, there)) = o.toward(q, c.val.step) else { break };
            // A step that ends where the last one did has not got anywhere.
            if from == Some(p) && !there {
                break;
            }
            from = Some(p);
            let met = o.put(c, p, v);
            if met.is_empty() {
                break;
            }
            if !there {
                continue;
            }
            // Both trees have the place now. They meet if one arrives in a period before the other leaves in the same one.
            for &i in &new {
                for &j in &met {
                    let (x, y) = (t.n[i as usize], o.n[j as usize]);
                    let (early, late) = if t.back { (y, x) } else { (x, y) };
                    if early.span == late.span && early.t <= late.t {
                        let (i, j) = if t.back { (j, i) } else { (i, j) };
                        return Some(path(c, &a.trail(i), &b.trail(j), v));
                    }
                }
            }
            break;
        }
    }
    None
}

/// The way through both trees. The second half leaves every place as early as it can, so that no wait is longer than it has to be.
fn path(c: &Ctx, a: &[Node], b: &[Node], v: f64) -> Vec<Event> {
    let mut p: Vec<Event> = vec![ev(a[a.len() - 1].q, 0.0)];
    let step = |p: &mut Vec<Event>, left: f64, q: V3, there: f64| {
        let last = p[p.len() - 1];
        if left - last.t > 1e-9 {
            p.push(ev(last.q, left));
        }
        p.push(ev(q, there));
    };
    for n in a.iter().rev().skip(1) {
        step(&mut p, n.at, n.q, n.t);
    }
    for w in b.windows(2) {
        let (from, to) = (w[0], w[1]);
        let (dur, now) = ((to.q - from.q).len() / v, p[p.len() - 1].t);
        // What the tree has found is still there if nothing earlier is.
        let left = departure(c, (from.q, to.q), dur, (now.max(to.span.0 - dur), from.t.max(now)), false).unwrap_or(from.t);
        step(&mut p, left, to.q, left + dur);
    }
    let end = c.w.goal;
    if end.t - p[p.len() - 1].t > 1e-9 {
        p.push(end);
    } else if let Some(e) = p.last_mut() {
        *e = end;
    }
    p.dedup_by(|b, a| b.t <= a.t);
    p
}

pub fn plan(c: &mut Ctx) {
    let w = c.w;
    // Slower than this nobody arrives in time, and faster than the vehicle nobody flies.
    let least = (1.0 + 1e-6) * w.floor_length() / w.goal.t;
    let mut patience = PATIENCE;
    for k in 0.. {
        if c.stopped() || c.samples >= c.set.samples {
            break;
        }
        // A user's speed stays. Otherwise the first try has the usual one, and later ones have any that is possible: the slower the
        // vehicle, the lower its action, but a slow one may be late.
        let v = if k == 0 || c.set.speed.is_some() { c.val.speed } else { least * libm::exp(c.rng.unit() * libm::log(w.vmax / least)) };
        let had = c.samples;
        match once(c, v.min(w.vmax), patience as usize) {
            Some(p) => {
                let cost = c.cost(&p);
                c.offer(p, cost);
            }
            None => patience *= MORE,
        }
        if c.done() || c.samples == had {
            break;
        }
    }
}
