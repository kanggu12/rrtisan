//! Proof of the global optimum by a search over the order in which a path touches the edges.
//!
//! For a fixed order the least action is a convex problem. Two neighboring contacts must see each other's edge
//! as part of the outline of the obstacle, which adds linear conditions. An interior-point method solves the
//! problem, and its multipliers give a lower bound that holds at any accuracy. An order whose bound is not below
//! the best known path is closed, together with every longer order that contains it.
//!
//! The search starts without obstacles and adds those that the best path so far runs through. Every intermediate
//! optimum bounds the final one from below.
//!
//! Obstacles may touch and overlap. Then a path can come back to a face that it has left, and it can be pressed
//! against a wall where it crosses an edge. The first is allowed wherever another body reaches the face. For the
//! second, a contact that would lie inside another body is moved out through each of its faces in turn.

use crate::map::world::{Edge, NEAR, Part, TOUCH, World};
use crate::math::{Event, V3, ev, v3};
use std::collections::HashSet;

/// Orders that may be open at once: more than these would fill the memory without an end in sight.
const MOST: usize = 3_000_000;
/// Factor on the price of violating a wall.
const PRESS: f64 = 20.0;
/// How often a contact may be moved out of a body before the search gives up on its order.
const WALLS: usize = 8;
/// Price of violating a condition between neighbors; it keeps every problem solvable.
const M: f64 = 60.0;

/// An edge together with the face over which the path arrives and the one over which it leaves.
#[derive(Clone, Copy, Debug)]
struct Oriented {
    edge: u32,
    body: u32,
    /// Names of the faces, unique in the map.
    from: u32,
    to: u32,
    nf: V3,
    nt: V3,
    first: bool,
    last: bool,
}

#[derive(Clone, Copy)]
struct Line {
    w: V3,
    e: V3,
    u: V3,
    len: f64,
}

/// The convex problems of one set of obstacles, in units in which start and goal are 85 apart and 8 seconds.
struct Problem {
    lines: Vec<Line>,
    o: Vec<Oriented>,
    convex: Vec<bool>,
    /// Lines and faces that a path touches in one piece: two events on one of them see each other.
    lone_lines: Vec<bool>,
    lone_faces: Vec<bool>,
    a: V3,
    z: V3,
    t: f64,
    /// Whether neighbors have to see each other's edge as part of the outline. Without this rule the search is as sure and
    /// has far more to do, which is what a study of it shows.
    rule: bool,
}

/// Condition `c0 + c1 s + c2 t >= 0` on place and time of a contact.
type Cond = [f64; 3];

struct Order<'a> {
    l: Vec<Line>,
    c: Vec<Vec<Cond>>,
    p: &'a Problem,
}

#[derive(Default)]
struct Eval {
    action: f64,
    f: f64,
    /// Sum of multipliers times conditions, and total violation.
    lh: f64,
    vi: f64,
    v: Vec<V3>,
    dt: Vec<f64>,
    gs: Vec<f64>,
    gt: Vec<f64>,
    gsc: Vec<f64>,
    gtc: Vec<f64>,
    g: Vec<f64>,
    h: Vec<[f64; 3]>,
}

/// A contact and a plane, moving with its body, that it has to stay above: normal, distance and velocity.
type Wall = (usize, V3, f64, V3);

impl<'a> Order<'a> {
    /// The same with contacts that have to stay above some planes.
    fn within(mut self, walls: &[Wall]) -> Order<'a> {
        for &(m, n, d, u) in walls {
            let l = &self.l[m];
            // The walls press harder than neighbors do, so a violation costs more here.
            self.c[m].push([n.dot(l.w) - d, n.dot(l.e), n.dot(l.u - u)].map(|x| x * PRESS));
        }
        self
    }

    fn new(p: &'a Problem, s: &[u32]) -> Order<'a> {
        let o: Vec<&Oriented> = s.iter().map(|&i| &p.o[i as usize]).collect();
        let l: Vec<Line> = o.iter().map(|o| p.lines[o.edge as usize]).collect();
        let mut c = vec![Vec::with_capacity(4); s.len()];
        // Height of a contact on line m over a face at line k.
        let height = |n: V3, k: usize, m: usize| -> Cond { [n.dot(l[m].w - l[k].w), n.dot(l[m].e), n.dot(l[m].u - l[k].u)] };
        for m in 0..s.len().saturating_sub(1) {
            // Within one face both contacts lie on it and the conditions hold as equalities.
            if !p.rule || o[m].to == o[m + 1].from {
                continue;
            }
            c[m + 1].push(height(o[m].nt, m, m + 1));
            c[m + 1].push(height(o[m].nf, m, m + 1).map(|x| -x));
            c[m].push(height(o[m + 1].nf, m + 1, m));
            c[m].push(height(o[m + 1].nt, m + 1, m).map(|x| -x));
        }
        Order { l, c, p }
    }

    /// Value of the barrier function, with derivatives if `out` is given.
    fn eval(&self, x: &[f64], mu: f64, out: Option<&mut Eval>) -> f64 {
        let k = self.l.len();
        let full = out.is_some();
        let mut spare = Eval::default();
        let e = out.unwrap_or(&mut spare);
        let (mut q, mut tp, mut action, mut f) = (self.p.a, 0.0, 0.0, 0.0);
        if full {
            for v in [&mut e.gs, &mut e.gt, &mut e.gsc, &mut e.gtc] {
                v.clear();
                v.resize(k, 0.0);
            }
            e.g.clear();
            e.g.resize(2 * k, 0.0);
            e.h.clear();
            e.h.resize(k, [0.0; 3]);
            e.v.clear();
            e.dt.clear();
        }
        for n in 0..=k {
            let (r, t) = if n < k {
                let l = &self.l[n];
                (l.w + l.e * x[2 * n] + l.u * x[2 * n + 1], x[2 * n + 1])
            } else {
                (self.p.z, self.p.t)
            };
            let s = t - tp;
            if s.is_nan() || s <= 0.0 {
                return f64::INFINITY;
            }
            let d = r - q;
            action += d.len2() / (2.0 * s);
            f -= mu * libm::log(s);
            if full {
                e.v.push(d / s);
                e.dt.push(s);
            }
            (q, tp) = (r, t);
        }
        let (mut lh, mut vi) = (0.0, 0.0);
        for m in 0..k {
            let (z, len, t) = (x[2 * m], self.l[m].len, x[2 * m + 1]);
            if z.is_nan() || z <= 0.0 || z >= len {
                return f64::INFINITY;
            }
            f -= mu * (libm::log(z) + libm::log(len - z));
            for c in &self.c[m] {
                let h = c[0] + c[1] * z + c[2] * t;
                let root = (M * M * h * h + 4.0 * mu * mu).sqrt();
                // Slack and violation that are best for this height; written so that no digits cancel.
                let (viol, slack) = if h > 0.0 {
                    ((2.0 * mu + 4.0 * mu * mu / (root + M * h)) / (2.0 * M), (2.0 * mu + M * h + root) / (2.0 * M))
                } else {
                    ((2.0 * mu - M * h + root) / (2.0 * M), (2.0 * mu + 4.0 * mu * mu / (root - M * h)) / (2.0 * M))
                };
                f += M * viol - mu * libm::log(slack) - mu * libm::log(viol);
                if full {
                    let la = mu / slack;
                    let ph = mu / (slack * slack + viol * viol);
                    lh += la * h;
                    vi += (-h).max(0.0);
                    e.gsc[m] += la * c[1];
                    e.gtc[m] += la * c[2];
                    e.h[m][0] += ph * c[1] * c[1];
                    e.h[m][1] += ph * c[1] * c[2];
                    e.h[m][2] += ph * c[2] * c[2];
                }
            }
        }
        f += action;
        if !full {
            return f;
        }
        (e.action, e.f, e.lh, e.vi) = (action, f, lh, vi);
        for m in 0..k {
            let l = &self.l[m];
            e.gs[m] = (e.v[m] - e.v[m + 1]).dot(l.e);
            e.gt[m] = 0.5 * ((e.v[m + 1] - l.u).len2() - (e.v[m] - l.u).len2());
            e.gsc[m] = e.gs[m] - e.gsc[m];
            e.gtc[m] = e.gt[m] - e.gtc[m];
            e.g[2 * m] = e.gsc[m] - mu / x[2 * m] + mu / (l.len - x[2 * m]);
            e.g[2 * m + 1] = e.gtc[m] - mu / e.dt[m] + mu / e.dt[m + 1];
        }
        f
    }

    /// Lower bound of the convex problem from its tangent plane, whatever the accuracy of the solution.
    fn bound(&self, e: &Eval, x: &[f64]) -> f64 {
        let mut b = e.action - e.lh;
        for m in 0..self.l.len() {
            b += (e.gsc[m] * self.l[m].len).min(0.0) - e.gsc[m] * x[2 * m] - e.gtc[m] * x[2 * m + 1];
        }
        // The times increase from zero to the end: the worst choice moves a tail of them to the end.
        let (mut c, mut least) = (0.0, 0.0f64);
        for g in e.gtc.iter().rev() {
            c += g * self.p.t;
            least = least.min(c);
        }
        b + least
    }

    fn direction(&self, e: &Eval, x: &[f64], mu: f64) -> Vec<f64> {
        let k = self.l.len();
        let (mut d, mut o) = (vec![[0.0; 4]; k], vec![[0.0; 4]; k]);
        let mut y: Vec<f64> = e.g.iter().map(|g| -g).collect();
        for m in 0..k {
            let l = &self.l[m];
            let (w0, w1) = (l.u - e.v[m], l.u - e.v[m + 1]);
            let (i0, i1) = (1.0 / e.dt[m], 1.0 / e.dt[m + 1]);
            let ee = l.e.len2();
            let (z, r) = (x[2 * m], l.len - x[2 * m]);
            d[m][0] = ee * (i0 + i1) + mu / (z * z) + mu / (r * r) + e.h[m][0] + 1e-12;
            d[m][1] = l.e.dot(w0) * i0 + l.e.dot(w1) * i1 + e.h[m][1];
            d[m][2] = d[m][1];
            d[m][3] = w0.len2() * i0 + w1.len2() * i1 + mu * (i0 * i0 + i1 * i1) + e.h[m][2] + 1e-12;
            if m + 1 < k {
                let n = &self.l[m + 1];
                let x = n.u - e.v[m + 1];
                o[m] = [-l.e.dot(n.e) * i1, -l.e.dot(x) * i1, -w1.dot(n.e) * i1, -w1.dot(x) * i1 - mu * i1 * i1];
            }
        }
        for m in 1..k {
            let (p, q) = (d[m - 1], o[m - 1]);
            let t = p[0] * p[3] - p[1] * p[2];
            let i = [p[3] / t, -p[1] / t, -p[2] / t, p[0] / t];
            let w = [q[0] * i[0] + q[2] * i[2], q[0] * i[1] + q[2] * i[3], q[1] * i[0] + q[3] * i[2], q[1] * i[1] + q[3] * i[3]];
            d[m][0] -= w[0] * q[0] + w[1] * q[2];
            d[m][1] -= w[0] * q[1] + w[1] * q[3];
            d[m][2] -= w[2] * q[0] + w[3] * q[2];
            d[m][3] -= w[2] * q[1] + w[3] * q[3];
            y[2 * m] -= w[0] * y[2 * m - 2] + w[1] * y[2 * m - 1];
            y[2 * m + 1] -= w[2] * y[2 * m - 2] + w[3] * y[2 * m - 1];
        }
        for m in (0..k).rev() {
            let (mut r0, mut r1) = (y[2 * m], y[2 * m + 1]);
            if m + 1 < k {
                r0 -= o[m][0] * y[2 * m + 2] + o[m][1] * y[2 * m + 3];
                r1 -= o[m][2] * y[2 * m + 2] + o[m][3] * y[2 * m + 3];
            }
            let p = d[m];
            let t = p[0] * p[3] - p[1] * p[2];
            y[2 * m] = (p[3] * r0 - p[1] * r1) / t;
            y[2 * m + 1] = (p[0] * r1 - p[2] * r0) / t;
        }
        y
    }

    /// Newton steps at a fixed weight of the barrier.
    fn settle(&self, x: &mut Vec<f64>, mu: f64, steps: usize, tol: f64, e: &mut Eval) {
        let k = self.l.len();
        for _ in 0..steps {
            self.eval(x, mu, Some(e));
            let d = self.direction(e, x, mu);
            let gain: f64 = -e.g.iter().zip(&d).map(|(g, d)| g * d).sum::<f64>();
            let mut far = 9e9f64;
            for m in 0..k {
                let s = d[2 * m];
                if s < 0.0 {
                    far = far.min(-x[2 * m] / s);
                } else if s > 0.0 {
                    far = far.min((self.l[m].len - x[2 * m]) / s);
                }
            }
            for n in 0..=k {
                let s = if n < k { d[2 * n + 1] } else { 0.0 } - if n > 0 { d[2 * n - 1] } else { 0.0 };
                if s < 0.0 {
                    far = far.min(-e.dt[n] / s);
                }
            }
            let mut r = (0.97 * far).min(1.0);
            let mut next = None;
            for _ in 0..30 {
                let y: Vec<f64> = x.iter().zip(&d).map(|(x, d)| x + r * d).collect();
                if self.eval(&y, mu, None) <= e.f - 1e-4 * r * gain + 1e-10 {
                    next = Some(y);
                    break;
                }
                r *= 0.5;
            }
            let Some(y) = next else { break };
            *x = y;
            if gain < tol * mu.max(1e-6) {
                break;
            }
        }
        self.eval(x, mu, Some(e));
    }

    fn middle(&self) -> Vec<f64> {
        let k = self.l.len();
        (0..k).flat_map(|m| [self.l[m].len / 2.0, self.p.t * (m + 1) as f64 / (k + 1) as f64]).collect()
    }

    /// Whether every path with this order costs at least `u`.
    fn closed(&self, u: f64) -> bool {
        let mut x = self.middle();
        let mut e = Eval::default();
        let mut mu = 30.0;
        for _ in 0..13 {
            self.settle(&mut x, mu, if mu > 1e-5 { 4 } else { 12 }, 1e-7, &mut e);
            if self.bound(&e, &x) >= u {
                return true;
            }
            // A point below the limit that violates nothing: no bound can reach the limit.
            if e.action + M * e.vi < u {
                return false;
            }
            mu *= 0.18;
        }
        false
    }

    /// Minimizer and its action.
    fn solve(&self) -> (Vec<f64>, f64) {
        let mut x = self.middle();
        let mut e = Eval::default();
        let mut mu = 30.0;
        for _ in 0..17 {
            self.settle(&mut x, mu, 30, 1e-9, &mut e);
            mu *= 0.2;
        }
        (x, e.action)
    }
}

/// Outcome of the search.
#[derive(Clone, Debug, Default)]
pub struct Proof {
    /// Best path that was found, if it is better than the given one.
    pub path: Option<Vec<Event>>,
    /// Cost below which no path exists.
    pub bound: f64,
    pub exact: bool,
    /// Convex problems that were solved.
    pub problems: u64,
    /// Obstacles that had to be considered.
    pub bodies: usize,
    pub note: String,
}

/// Runs `f` on all items, on several threads where there are any, and keeps the order.
pub fn each<T: Sync, R: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads < 2 {
        return items.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let block = (items.len() / (threads * 16)).clamp(1, 512);
    let mut parts: Vec<(usize, Vec<R>)> = std::thread::scope(|s| {
        let work = || {
            let mut out = Vec::new();
            loop {
                let a = next.fetch_add(block, std::sync::atomic::Ordering::Relaxed);
                if a >= items.len() {
                    return out;
                }
                out.push((a, items[a..(a + block).min(items.len())].iter().map(&f).collect()));
            }
        };
        let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        // Results of a thread that has failed must not go missing without a word.
        all.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    parts.sort_by_key(|p| p.0);
    parts.into_iter().flat_map(|p| p.1).collect()
}

/// Factors on lengths and times that make start and goal 85 apart and 8 seconds, and the time that the map takes.
fn units(w: &World) -> (f64, f64, f64) {
    let far = (w.goal.q - w.start.q).len();
    let time = if w.moving { w.goal.t } else { far };
    (85.0 / far, 8.0 / time, time)
}

/// How the solution of an order looks in the map.
struct View<'a> {
    w: &'a World,
    p: &'a Problem,
    /// Bodies that are part of the problem. The others come into play when the path runs through them.
    chosen: &'a [usize],
    ks: f64,
    kt: f64,
    time: f64,
}

impl View<'_> {
    fn path(&self, order: &[u32], x: &[f64]) -> Vec<Event> {
        let mut q = vec![ev(self.w.start.q, 0.0)];
        for (m, &i) in order.iter().enumerate() {
            let l = &self.p.lines[self.p.o[i as usize].edge as usize];
            let t = x[2 * m + 1];
            q.push(ev((l.w + l.e * x[2 * m] + l.u * t) / self.ks, t / self.kt));
        }
        q.push(ev(self.w.goal.q, self.time));
        q
    }

    fn parts(&self) -> impl Iterator<Item = &Part> {
        self.chosen.iter().flat_map(|&b| &self.w.parts[self.w.bodies[b].parts.clone()])
    }

    /// Whether it is free of the chosen obstacles.
    fn free(&self, order: &[u32], x: &[f64]) -> bool {
        let q = self.path(order, x);
        q.windows(2).all(|s| s[1].t > s[0].t && !self.parts().any(|k| k.cut(s[0], s[1], -TOUCH).is_some()))
    }

    /// The planes of the piece in which contact `m` lies, with their velocity, if there is one.
    fn inside(&self, order: &[u32], x: &[f64], m: usize) -> Option<Vec<(V3, f64, V3)>> {
        let e = self.path(order, x)[m + 1];
        self.parts().find(|k| k.holds(e, -TOUCH)).map(|k| {
            let u = k.u * (self.ks / self.kt);
            k.planes.iter().map(|h| (h.n, h.d * self.ks, u)).collect()
        })
    }
}

/// What a search among all obstacles of a map had to do.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Edges at which a path can bend.
    pub edges: usize,
    /// For the lengths 1, 2, 3, ...: how many orders were left open.
    pub open: Vec<usize>,
    /// How many there are if neighbors only have to lie on different bodies or on one face.
    pub fitting: Vec<f64>,
    pub problems: u64,
    /// Whether it came to its end. Then no path is better than the given one by more than a few millionths.
    pub done: bool,
    /// A better path, if there was one.
    pub path: Option<Vec<Event>>,
}

/// The same search as that of the proof, but with all obstacles from the beginning, counted by the length of the orders. `rule`
/// says whether neighbors have to see each other's edge as part of the outline, and `most` how many problems are enough.
pub fn tally(w: &World, best: &[Event], rule: bool, most: u64, threads: usize, go: &dyn Fn(u64) -> bool) -> Result<Tally, String> {
    if w.bodies.iter().any(|b| b.t0.is_finite() || b.t1.is_finite()) {
        return Err("the search needs obstacles that move uniformly".into());
    }
    let (ks, kt, time) = units(w);
    let chosen: Vec<usize> = (0..w.bodies.len()).collect();
    let p = Problem::new(w, &chosen, ks, kt, rule);
    let view = View { w, p: &p, chosen: &chosen, ks, kt, time };
    // The action of the path at even speed, in the units of the problem.
    let cost = w.path_cost(best);
    let mut u = (if w.moving { cost } else { cost * cost / (2.0 * time) }) * ks * ks / kt;
    let mut out = Tally { edges: p.lines.len(), ..Default::default() };
    let more = |n: u64| n < most && go(n);
    let eta = 2e-6 * u;
    match p.search(&mut u, eta, threads, &mut out.problems, &mut out.open, &view, &more) {
        Some(found) => {
            out.done = true;
            out.path = found.map(|(order, x)| view.path(&order, &x));
        }
        None => out.done = false,
    }
    out.fitting = p.fitting(out.open.len());
    Ok(out)
}

/// Proves that `best` is the cheapest path, or finds a cheaper one. `go` can end the search.
pub fn certify(w: &World, best: &[Event], threads: usize, go: &dyn Fn(u64) -> bool) -> Proof {
    let mut out = Proof { bound: w.floor(), ..Default::default() };
    if w.bodies.iter().any(|b| b.t0.is_finite() || b.t1.is_finite()) {
        out.note = "the proof needs obstacles that move uniformly".into();
        return out;
    }
    let (ks, kt, time) = units(w);
    // Actions in the units of the problem, and back to the cost of the map.
    let inner = |c: f64| {
        if w.moving { c * ks * ks / kt } else { c * c / (2.0 * time) * ks * ks / kt }
    };
    let outer = |a: f64| {
        if w.moving { a * kt / (ks * ks) } else { (a * kt / (ks * ks) * 2.0 * time).sqrt() }
    };
    let mut u = inner(w.path_cost(best));
    let eta = 2e-6 * u;
    let mut chosen: Vec<usize> = Vec::new();
    // The path that is optimal for the chosen obstacles; at first the straight one.
    let mut now = vec![ev(w.start.q, 0.0), ev(w.goal.q, time)];
    loop {
        // Obstacles that the path runs through.
        let mut new: Vec<usize> = Vec::new();
        for s in now.windows(2) {
            w.near(s[0], s[1], |i| {
                let b = w.parts[i].body;
                if w.parts[i].cut(s[0], s[1], -TOUCH).is_some() && !chosen.contains(&b) && !new.contains(&b) {
                    new.push(b);
                }
                false
            });
        }
        let cost = |p: &[Event]| -> f64 { p.windows(2).map(|s| (s[1].q - s[0].q).len2() / (2.0 * (s[1].t - s[0].t))).sum::<f64>() * ks * ks / kt };
        let a = cost(&now);
        out.bound = out.bound.max(outer(a.min(u)));
        if new.is_empty() {
            let mut p = now;
            if !w.moving {
                p.iter_mut().for_each(|e| e.t = 0.0);
            }
            if p.windows(2).any(|s| !w.reachable(s[0], s[1]) || w.hits(s[0], s[1], -TOUCH)) {
                out.note = "the best way needs more speed or room than there is".into();
                return out;
            }
            out.exact = true;
            out.bodies = chosen.len();
            if w.path_cost(&p) < w.path_cost(best) * (1.0 - 1e-12) {
                out.path = Some(p);
            }
            out.note = format!("{} {} problems over {} obstacles", w.exact(), out.problems, w.obstacles(&chosen));
            return out;
        }
        // The sheet in a seam stands for the two bodies that touch there.
        let pairs: Vec<usize> = new.iter().filter_map(|&b| w.bodies[b].seam).flatten().collect();
        for b in pairs {
            if !chosen.contains(&b) && !new.contains(&b) {
                new.push(b);
            }
        }
        new.sort_unstable();
        chosen.extend(new);
        let p = Problem::new(w, &chosen, ks, kt, true);
        let limit = u;
        let view = View { w, p: &p, chosen: &chosen, ks, kt, time };
        match p.search(&mut u, eta, threads, &mut out.problems, &mut Vec::new(), &view, go) {
            Some(Some((order, x))) => {
                now = view.path(&order, &x);
                // Limits for later rounds must hold for all obstacles, so the value found here is not one.
                u = limit;
            }
            Some(None) => {
                // Nothing below the given path even with these obstacles alone: it is optimal.
                out.bound = outer(limit - eta);
                out.exact = true;
                out.bodies = chosen.len();
                out.note = format!("{} {} problems over {} obstacles", w.exact(), out.problems, w.obstacles(&chosen));
                return out;
            }
            None => {
                out.bodies = chosen.len();
                // Either it was told to end, or it cannot come to an end.
                out.note = if go(out.problems) {
                    format!("the proof gave up after {} problems: one was too close to call, or too many were open", out.problems)
                } else {
                    format!("the proof was not finished after {} problems", out.problems)
                };
                return out;
            }
        }
    }
}

impl Problem {
    fn new(w: &World, bodies: &[usize], ks: f64, kt: f64, rule: bool) -> Problem {
        let mut p = Problem {
            lines: Vec::new(),
            o: Vec::new(),
            convex: w.bodies.iter().map(|b| b.parts.len() == 1).collect(),
            lone_lines: Vec::new(),
            lone_faces: Vec::new(),
            a: w.start.q * ks,
            z: w.goal.q * ks,
            t: 8.0,
            rule,
        };
        let mut face = 0u32;
        for &b in bodies {
            let o = &w.bodies[b];
            // Whether two events on these corners of the body always see each other.
            let lone = |pts: &[V3]| {
                bodies.iter().all(|&c| {
                    let q = &w.bodies[c];
                    // From the edges the parts that such bodies cover have been taken away.
                    let along = pts.len() == 2 && (q.u - o.u).len2() == 0.0;
                    along || c == b || q.seam.is_some() || w.parts[q.parts.clone()].iter().all(|k| apart(pts, o.u, k, w))
                })
            };
            for (k, r) in o.faces.iter().enumerate() {
                // The ends of an upright body are as its outline is; all other faces are convex.
                let whole = o.parts.len() == 1 || k > 1;
                p.lone_faces.push(whole && lone(r));
            }
            for e in &o.edges {
                let ends = [e.w, e.w + e.e * e.len];
                // Nothing touches an edge that lies inside another body all the time.
                let hidden = bodies.iter().filter(|&&c| c != b).flat_map(|&c| &w.parts[w.bodies[c].parts.clone()]).any(|k| {
                    let d = o.u - k.u;
                    k.t0 <= 0.0
                        && k.t1 >= w.goal.t
                        && ends.iter().all(|&q| [q, q + d * w.goal.t].iter().all(|&q| k.planes.iter().all(|h| h.n.dot(q) < h.d - 2.0 * TOUCH)))
                });
                if hidden {
                    continue;
                }
                for (s0, s1) in open_parts(w, bodies, b, e) {
                    let l = Line { w: (e.w + e.e * s0) * ks, e: e.e, u: o.u * (ks / kt), len: (s1 - s0) * ks };
                    // Heights of start and goal over both faces, as seen from the moving obstacle.
                    let high = |n: V3, q: V3, t: f64| n.dot(q - l.u * t - l.w);
                    for (i, j) in [(0, 1), (1, 0)] {
                        // Without the rule it does not matter over which face a path arrives.
                        if !rule && i == 1 {
                            continue;
                        }
                        let (nf, nt) = (e.n[i], e.n[j]);
                        p.o.push(Oriented {
                            edge: p.lines.len() as u32,
                            body: b as u32,
                            from: face + e.f[i] as u32,
                            to: face + e.f[j] as u32,
                            nf,
                            nt,
                            first: !rule || high(nf, p.a, 0.0) >= -1e-9 && high(nt, p.a, 0.0) <= 1e-9,
                            last: !rule || high(nt, p.z, p.t) >= -1e-9 && high(nf, p.z, p.t) <= 1e-9,
                        });
                    }
                    p.lines.push(l);
                    p.lone_lines.push(lone(&ends));
                }
            }
            face += o.faces.len() as u32;
        }
        p
    }

    /// Whether a straight way can lead from one edge to the other at all: on a convex body it stays in one face.
    fn fits(&self, a: &Oriented, b: &Oriented) -> bool {
        a.edge != b.edge && (a.body != b.body || !self.convex[a.body as usize] || a.from == b.from || a.from == b.to || a.to == b.from || a.to == b.to)
    }

    /// How many orders of the lengths up to `n` fit in this sense.
    fn fitting(&self, n: usize) -> Vec<f64> {
        // One of the two directions of every edge is enough.
        let mut seen = HashSet::new();
        let o: Vec<&Oriented> = self.o.iter().filter(|o| seen.insert(o.edge)).collect();
        let mut ends = vec![1.0; o.len()];
        (0..n)
            .map(|_| {
                let all = ends.iter().sum();
                ends = o.iter().map(|b| o.iter().zip(&ends).filter(|(a, _)| self.fits(a, b)).map(|(_, n)| n).sum()).collect();
                all
            })
            .collect()
    }

    /// Whether contact `k` may follow the order `s`.
    fn allowed(&self, s: &[u32], k: u32) -> bool {
        let n = &self.o[k as usize];
        let l = &self.o[s[s.len() - 1] as usize];
        if l.edge == n.edge {
            return false;
        }
        if !self.rule {
            // Never back to an edge that nothing stands in front of, and that is all.
            return self.fits(l, n) && !(self.lone_lines[n.edge as usize] && s.iter().any(|&i| self.o[i as usize].edge == n.edge));
        }
        // On a convex body the way between two contacts stays in one face.
        if l.body == n.body && self.convex[n.body as usize] && l.to != n.from {
            return false;
        }
        // A convex face that nothing else reaches is not touched again once it was left: the straight way over it is
        // free and shorter. The same holds for an edge.
        let again = |a: u32, b: u32| a == b && self.lone_faces[a as usize];
        s[..s.len() - 1].iter().all(|&i| {
            let q = &self.o[i as usize];
            !(again(q.from, n.from)
                || again(q.from, n.to)
                || again(q.to, n.from)
                || again(q.to, n.to)
                || (q.edge == n.edge && self.lone_lines[n.edge as usize]))
        })
    }

    /// The best free path that touches the edges of the order `s` and no others, if it costs less than `u`. The flag
    /// is false if it might exist and was not found.
    fn finish(&self, s: &[u32], u: f64, eta: f64, view: &View) -> (Option<(f64, Vec<f64>)>, bool) {
        let mut best: Option<(f64, Vec<f64>)> = None;
        let mut sure = true;
        let mut todo: Vec<Vec<Wall>> = vec![Vec::new()];
        while let Some(walls) = todo.pop() {
            let limit = best.as_ref().map_or(u, |b| b.0);
            let order = || Order::new(self, s).within(&walls);
            // The highest place of a contact over its last wall. Below the wall there is no path.
            if let Some(&(m, ..)) = walls.last() {
                let o = order();
                let c = o.c[m][o.c[m].len() - 1];
                if c[0] + (c[1] * o.l[m].len).max(0.0) + (c[2] * self.t).max(0.0) < 0.0 || o.closed(limit - eta) {
                    continue;
                }
            }
            let (x, a) = order().solve();
            if a >= limit - 1e-9 {
                continue;
            }
            if view.free(s, &x) {
                best = Some((a, x));
                continue;
            }
            // Contacts outside of all bodies, and yet the path is not free: it touches more edges than these.
            let Some((m, planes)) = (0..s.len()).find_map(|m| view.inside(s, &x, m).map(|h| (m, h))) else { continue };
            // Moved out through one face it must not come back, unless there is no solution that obeys all walls.
            let o = order();
            let broken = walls.iter().any(|&(m, n, d, v)| {
                let l = &o.l[m];
                n.dot(l.w + l.e * x[2 * m] + (l.u - v) * x[2 * m + 1]) - d < -1e-5
            });
            if walls.len() == WALLS || broken {
                sure = false;
                continue;
            }
            for (n, d, v) in planes {
                let mut w = walls.clone();
                w.push((m, n, d, v));
                todo.push(w);
            }
        }
        (best, sure)
    }

    /// The best order and its solution with an action below `u`: `Some(None)` if there is none, `None` if the
    /// search was ended.
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn search(
        &self,
        u: &mut f64,
        eta: f64,
        threads: usize,
        count: &mut u64,
        levels: &mut Vec<usize>,
        view: &View,
        go: &dyn Fn(u64) -> bool,
    ) -> Option<Option<(Vec<u32>, Vec<f64>)>> {
        let mut best: Option<(Vec<u32>, Vec<f64>)> = None;
        // Keeps the orders that are not closed. In blocks, so that a stop is noticed.
        let mut keep = |list: &mut dyn Iterator<Item = Vec<u32>>, u: f64| -> Option<Vec<Vec<u32>>> {
            let mut out = Vec::new();
            loop {
                let block: Vec<Vec<u32>> = list.take(4096 * threads.max(1)).collect();
                if block.is_empty() {
                    return Some(out);
                }
                // A problem takes some microseconds; a few of them are not worth a thread.
                let open = each(&block, threads.min(block.len() / 32 + 1), |s| !Order::new(self, s).closed(u - eta));
                *count += block.len() as u64;
                out.extend(block.into_iter().zip(open).filter(|x| x.1).map(|x| x.0));
                if !go(*count) || out.len() > MOST {
                    return None;
                }
            }
        };
        let ones = keep(&mut (0..self.o.len() as u32).map(|i| vec![i]), *u)?;
        // Which contacts can follow the last one, the last two and the last three: tables of what is not closed.
        let mut pairs = ones.iter().flat_map(|a| ones.iter().filter(|b| self.allowed(a, b[0])).map(|b| vec![a[0], b[0]]));
        let pairs = keep(&mut pairs, *u)?;
        let mut after: Vec<Vec<u32>> = vec![Vec::new(); self.o.len()];
        pairs.iter().for_each(|p| after[p[0] as usize].push(p[1]));
        let longer = |s: &Vec<u32>| -> Vec<Vec<u32>> {
            let next = after[s[s.len() - 1] as usize].iter().filter(|&&k| self.allowed(s, k));
            next.map(|&k| s.iter().copied().chain([k]).collect()).collect()
        };
        let triples = keep(&mut pairs.iter().flat_map(longer), *u)?;
        let known: HashSet<[u32; 3]> = triples.iter().map(|t| [t[0], t[1], t[2]]).collect();
        let mut list: Vec<Vec<u32>> = ones.iter().filter(|s| self.o[s[0] as usize].first).cloned().collect();
        let mut solved = 0;
        while !list.is_empty() {
            levels.push(list.len());
            let ends: Vec<&Vec<u32>> = list.iter().filter(|s| self.o[s[s.len() - 1] as usize].last).collect();
            for block in ends.chunks(64 * threads.max(1)) {
                let limit = *u;
                for (s, (found, sure)) in block.iter().zip(each(block, threads, |s| self.finish(s, limit, eta, view))) {
                    if !sure {
                        return None;
                    }
                    if let Some((a, x)) = found.filter(|f| f.0 < *u - 1e-9) {
                        *u = a;
                        best = Some((s.to_vec(), x));
                    }
                }
                solved += block.len() as u64;
                if !go(solved) {
                    return None;
                }
            }
            let mut next = list.iter().flat_map(longer).filter(|s| {
                let n = s.len();
                n < 3 || known.contains(&[s[n - 3], s[n - 2], s[n - 1]])
            });
            list = keep(&mut next, *u)?;
        }
        Some(best)
    }
}

/// The parts of an edge at which a path can bend. Where it runs inside a body that moves along with it, or on a face
/// of one, there is nothing to go around.
fn open_parts(w: &World, bodies: &[usize], b: usize, e: &Edge) -> Vec<(f64, f64)> {
    let u = w.bodies[b].u;
    let mut out: Vec<(f64, f64)> = vec![(0.0, e.len)];
    for k in bodies.iter().filter(|&&c| c != b && w.bodies[c].seam.is_none()).flat_map(|&c| &w.parts[w.bodies[c].parts.clone()]) {
        if (k.u - u).len2() > 0.0 || k.t0 > 0.0 || k.t1 < w.goal.t {
            continue;
        }
        // The share of the edge that the piece reaches when it is a hair larger.
        let (mut s0, mut s1) = (0.0f64, e.len);
        for h in &k.planes {
            let (f, g) = (h.n.dot(e.w) - h.d - NEAR, h.n.dot(e.e));
            if g.abs() < 1e-12 {
                if f >= 0.0 {
                    s1 = -1.0;
                }
            } else if g > 0.0 {
                s1 = s1.min(-f / g);
            } else {
                s0 = s0.max(-f / g);
            }
        }
        let mid = e.w + e.e * (0.5 * (s0 + s1));
        // At an edge of the other body both can stand out together, and then a path bends there.
        let faces = k.planes.iter().filter(|h| h.n.dot(mid) - h.d > -3.0 * NEAR).count();
        if s1 - s0 > 1e-4 && faces < 2 {
            out = out.into_iter().flat_map(|(a, z)| [(a, z.min(s0)), (a.max(s1), z)]).filter(|(a, z)| z - a > 1e-9).collect();
        }
    }
    out
}

/// Whether a line or a face that moves with the velocity `u` stays away from a convex piece as long as the map lasts.
/// False says no more than that no plane was found between them.
fn apart(pts: &[V3], u: V3, k: &Part, w: &World) -> bool {
    let (t0, t1) = (k.t0.max(0.0), k.t1.min(w.goal.t.max(0.0)));
    // Two balls first.
    let mid = pts.iter().fold(V3::ZERO, |s, &p| s + p) / pts.len() as f64;
    let r = pts.iter().map(|&p| (p - mid).len()).fold(0.0, f64::max) + k.r + 1e-5;
    let (g, v) = (k.c - mid, k.u - u);
    let t = if v.len2() > 0.0 { (-g.dot(v) / v.len2()).clamp(t0, t1) } else { t0 };
    if (g + v * t).len2() > r * r {
        return true;
    }
    // As the line or face sees it, the piece covers what lies between its first and its last place.
    let d = k.u - u;
    let other: Vec<V3> = k.pts.iter().flat_map(|&p| [p + d * t0, p + d * t1]).collect();
    let between = |n: V3| {
        let l = n.len();
        if l < 1e-9 {
            return false;
        }
        let far = |v: &[V3], s: f64| v.iter().map(|&p| s * n.dot(p)).fold(f64::NEG_INFINITY, f64::max);
        let gap = 1e-5 * l;
        -far(&other, -1.0) - far(pts, 1.0) > gap || -far(pts, -1.0) - far(&other, 1.0) > gap
    };
    let sides = |v: &[V3]| -> Vec<V3> { (0..v.len()).map(|i| v[(i + 1) % v.len()] - v[i]).filter(|e| e.len2() > 1e-18).collect() };
    let mine = sides(pts);
    if k.planes.iter().any(|h| between(h.n)) || k.planes.iter().any(|h| between(h.n.cross(d))) {
        return true;
    }
    if mine.iter().enumerate().any(|(i, &a)| mine[..i].iter().any(|&b| between(a.cross(b)))) {
        return true;
    }
    // The edges of the piece run along two of its planes.
    let edges = k.planes.iter().enumerate().flat_map(|(i, p)| k.planes[..i].iter().map(|q| p.n.cross(q.n)));
    let mut list: Vec<V3> = edges.filter(|e| e.len2() > 1e-12).collect();
    list.push(d);
    mine.iter().any(|&a| list.iter().any(|&b| between(a.cross(b)))) || (w.dim == 2 && mine.iter().any(|a| between(v3(-a.y, a.x, 0.0))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::scene::Scene;

    fn town(names: &[&str]) -> World {
        let mut s = Scene::read(include_str!("../../../../examples/low-altitude-traffic.rrtmap")).unwrap();
        s.obstacles.retain(|o| names.contains(&o.name.as_str()));
        // The paper has a point that may touch.
        s.vehicle.margin = 0.0;
        // Without a moving body the map would be planned as a still one.
        s.obstacles[0].motion = Some(crate::map::scene::Motion::Velocity(crate::map::scene::Pt(V3::ZERO)));
        World::new(&s).unwrap()
    }

    #[test]
    fn known_optima_of_the_paper() {
        for (names, value) in [(&["hill", "tower"][..], 435.740), (&["hill", "tower", "hall"], 451.062)] {
            let w = town(names);
            // A poor first path: over everything, in two straight pieces.
            let mut m = ev((w.start.q + w.goal.q) * 0.5, 4.0);
            m.q.z = 26.0;
            let p = certify(&w, &[w.start, m, w.goal], 8, &|_| true);
            assert!(p.exact, "{p:?}");
            let c = w.path_cost(p.path.as_ref().unwrap());
            assert!((c - value).abs() < 1.5e-3 && (p.bound - c).abs() < 2e-3, "{names:?}: {c} {p:?}");
            println!("{names:?} {c} {} problems", p.problems);
        }
    }

    #[test]
    fn a_flat_map_agrees_with_the_visibility_graph() {
        use crate::map::scene::Obstacle;
        use crate::planner::{Settings, run};
        let mut g = crate::math::Rng::new(21);
        for _ in 0..6 {
            let mut s = Scene::empty(2, crate::math::v3(100.0, 100.0, 0.0));
            for _ in 0..7 {
                let (x, y, a, b) = (g.range(12.0, 70.0), g.range(12.0, 70.0), g.range(4.0, 22.0), g.range(4.0, 22.0));
                s.obstacles.push(Obstacle { outline: vec![[x, y], [x + a, y], [x + a, y + b], [x + a * 0.4, y + b * 0.5], [x, y + b]], ..Default::default() });
            }
            let w = World::new(&s).unwrap();
            let go = |p: &str| run(&s, &w, &Settings { planner: p.into(), samples: 3000, ..Default::default() }, false, &|| 0.0, &|_, _| true).unwrap().0;
            let (exact, first) = (go("visibility-graph"), go("rrt-connect"));
            let p = certify(&w, &first.path, 8, &|_| true);
            let c = p.path.as_ref().map_or(first.cost.unwrap(), |q| w.path_cost(q));
            assert!(p.exact && (c - exact.cost.unwrap()).abs() < 1e-5, "{c} {:?} {p:?}", exact.cost);
        }
    }
}
