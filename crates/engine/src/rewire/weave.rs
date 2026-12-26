//! Weaving: a path from one event to another without samples, made of nothing but contacts.
//!
//! The straight way is the first draft. Where a draft runs into an obstacle it gets a contact on one edge of that obstacle, the
//! contacts around it slide to their best places in closed form, and those that bend the wrong way go. A draft leaves out
//! obstacles that it has not met yet, so its cost only rises, and as soon as it reaches that of the best path it is given up.

use super::taut::{Chain, Contact, Rewirer};
use crate::map::world::{Edge, World};
use crate::math::{Event, V3, action};
use std::collections::HashSet;

/// How deep a side may run in a body and still count as beside it.
const GRAZE: f64 = 2e-8;

/// What a try has cost and brought.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub tries: usize,
    pub steps: usize,
    pub whole: usize,
    pub better: usize,
}

/// The edges of a body side by side in memory, so that a processor can price several at once.
struct Rails {
    /// One end, the direction, and that between the two normals: x, y and z of all edges one after the other.
    w: [Vec<f64>; 3],
    e: [Vec<f64>; 3],
    m: [Vec<f64>; 3],
    len: Vec<f64>,
}

/// The rails of all bodies of a map.
pub struct Yarn {
    rails: Vec<Rails>,
}

/// One contact in the equations of a Newton step: derivatives for its place and time, and the tie to the next one.
struct Row {
    d: [f64; 3],
    o: [f64; 4],
    g: [f64; 2],
    y: [f64; 2],
}

impl Yarn {
    pub fn new(w: &World) -> Yarn {
        let rails = w
            .bodies
            .iter()
            .map(|b| {
                let of = |f: &dyn Fn(&Edge) -> V3| [0, 1, 2].map(|k| b.edges.iter().map(|e| f(e)[k]).collect());
                Rails { w: of(&|e| e.w), e: of(&|e| e.e), m: of(&|e| (e.n[0] + e.n[1]).unit()), len: b.edges.iter().map(|e| e.len).collect() }
            })
            .collect();
        Yarn { rails }
    }
}

pub struct Weaver<'a, 'b, 'c> {
    pub r: &'c Rewirer<'a, 'b>,
    w: &'a World,
    yarn: &'c Yarn,
    pub tally: Tally,
    /// So many contacts on each side of a new one move with it.
    pub wide: usize,
    /// So many ways around an obstacle are tried.
    pub look: usize,
    /// Two ways whose directions have a greater cosine than this count as one.
    pub near: f64,
    /// Chains that wait for their turn, with what they cost and the sides that are free, and the orders that had it.
    open: Vec<(f64, usize, Chain)>,
    past: HashSet<u64>,
    /// Memory of chains that are not needed any more.
    spare: Vec<Chain>,
    /// Price and place on each edge of the body that is in the way, and the share of the time before it.
    price: Vec<f64>,
    place: Vec<f64>,
    share: Vec<f64>,
    /// Where the edges of a body cross a plane, and over which of them a way around it goes.
    cross: Vec<(f64, f64, usize, f64)>,
    round: Vec<(usize, f64, f64)>,
    rows: Vec<Row>,
    old: Chain,
    /// What was done, in checks.
    pub work: f64,
}

impl<'a, 'b, 'c> Weaver<'a, 'b, 'c> {
    pub fn new(r: &'c Rewirer<'a, 'b>, yarn: &'c Yarn) -> Self {
        Weaver {
            r,
            w: r.probe.w,
            yarn,
            tally: Tally::default(),
            wide: 4,
            look: 5,
            near: 0.7,
            open: Vec::new(),
            past: HashSet::new(),
            spare: Vec::new(),
            price: Vec::new(),
            place: Vec::new(),
            share: Vec::new(),
            cross: Vec::new(),
            round: Vec::new(),
            rows: Vec::new(),
            old: Vec::new(),
            work: 0.0,
        }
    }

    /// Fills `price` with what a contact on each edge of a body would add to the straight way from `a` to `c`.
    ///
    /// Seen from the body, and with the side after the edge turned into the plane of the side before it, the best way over an edge
    /// is straight. With `p` the point where it crosses, and `x` and `z` the ways from `p` to both ends, it costs
    /// `(|x| |z| + x.z) / T` more than the straight way in space. The motion of the body does not come into it.
    fn appraise(&mut self, a: Event, c: Event, b: usize) {
        let g = &self.yarn.rails[b];
        let n = g.len.len();
        let u = self.w.bodies[b].u;
        let (a, c, t) = (a.q - u * a.t, c.q - u * c.t, c.t - a.t);
        for v in [&mut self.price, &mut self.place, &mut self.share] {
            v.clear();
            v.resize(n, 0.0);
        }
        // Slices of one length: then nothing is checked inside the loop.
        let ([wx, wy, wz], [ex, ey, ez], [mx, my, mz]) = (&g.w, &g.e, &g.m);
        let ([wx, wy, wz], [ex, ey, ez], [mx, my, mz]) = ([&wx[..n], &wy[..n], &wz[..n]], [&ex[..n], &ey[..n], &ez[..n]], [&mx[..n], &my[..n], &mz[..n]]);
        let (len, price, place, share) = (&g.len[..n], &mut self.price[..n], &mut self.place[..n], &mut self.share[..n]);
        for k in 0..n {
            let (xx, xy, xz) = (a.x - wx[k], a.y - wy[k], a.z - wz[k]);
            let (zx, zy, zz) = (c.x - wx[k], c.y - wy[k], c.z - wz[k]);
            let (sa, sc) = (xx * ex[k] + xy * ey[k] + xz * ez[k], zx * ex[k] + zy * ey[k] + zz * ez[k]);
            let (aa, cc, ac) = (xx * xx + xy * xy + xz * xz, zx * zx + zy * zy + zz * zz, xx * zx + xy * zy + xz * zz);
            // Distances from the line of the edge.
            let (da, dc) = ((aa - sa * sa).max(0.0).sqrt(), (cc - sc * sc).max(0.0).sqrt());
            let s = (sa + (sc - sa) * (da / (da + dc + 1e-300))).max(0.0).min(len[k]);
            // Distances from the point itself.
            let (ra, rc) = ((aa - 2.0 * s * sa + s * s).max(0.0).sqrt(), (cc - 2.0 * s * sc + s * s).max(0.0).sqrt());
            let more = (ra * rc + ac - s * (sa + sc) + s * s) / t;
            // Whether the way bends around the body there, and not away from it.
            let turn = (xx * mx[k] + xy * my[k] + xz * mz[k]) * rc + (zx * mx[k] + zy * my[k] + zz * mz[k]) * ra;
            let good = (turn < 0.0) & (ra > 1e-9) & (rc > 1e-9);
            price[k] = if good { more.max(1e-12) } else { f64::INFINITY };
            place[k] = s;
            share[k] = ra / (ra + rc + 1e-300);
        }
    }

    /// The part that a side runs into first.
    fn first(&self, a: Event, b: Event) -> Option<usize> {
        let mut best = (f64::INFINITY, usize::MAX);
        self.r.probe.checks.set(self.r.probe.checks.get() + 1);
        self.w.near(a, b, |i| {
            if let Some((lo, _)) = self.w.parts[i].cut(a, b, -GRAZE)
                && (lo, i) < best
            {
                best = (lo, i);
            }
            false
        });
        (best.1 != usize::MAX).then_some(best.1)
    }

    /// The best place for a contact on an edge between two events: what it adds to the straight way, the place, the time, and
    /// whether the way bends around the body there. The same as in `appraise`, for one edge.
    fn over(&self, a: Event, c: Event, b: usize, k: usize) -> (f64, f64, f64, bool) {
        let body = &self.w.bodies[b];
        let e = &body.edges[k];
        let (x, z, t) = (a.q - body.u * a.t - e.w, c.q - body.u * c.t - e.w, c.t - a.t);
        let (sa, sc) = (x.dot(e.e), z.dot(e.e));
        let (da, dc) = ((x.len2() - sa * sa).max(0.0).sqrt(), (z.len2() - sc * sc).max(0.0).sqrt());
        let s = (sa + (sc - sa) * (da / (da + dc + 1e-300))).max(0.0).min(e.len);
        let (x, z) = (x - e.e * s, z - e.e * s);
        let (ra, rc) = (x.len(), z.len());
        let m = e.n[0] + e.n[1];
        ((ra * rc + x.dot(z)) / t, s, a.t + t * ra / (ra + rc + 1e-300), x.dot(m) * rc + z.dot(m) * ra < 0.0 && ra > 1e-12 && rc > 1e-12)
    }

    /// The tightest way from `a` to `c` around a convex part of a body in the half of a plane that runs through both and looks to
    /// `y`. Leaves the edges over which it goes in `round`, with the place on each and the time.
    fn wrap(&mut self, a: Event, c: Event, part: usize, y: V3) -> bool {
        let o = &self.w.parts[part];
        let b = o.body;
        let body = &self.w.bodies[b];
        let whole = body.parts.len() == 1;
        let (za, zc, t) = (a.q - body.u * a.t, c.q - body.u * c.t, c.t - a.t);
        let (d, far) = ((zc - za).unit(), (zc - za).len());
        let up = y - d * y.dot(d);
        if up.len2() < 1e-18 {
            return false;
        }
        let up = up.unit();
        let n = d.cross(up);
        // Where the edges of the body cross the plane, on the side of the edge that was chosen.
        self.cross.clear();
        for (k, e) in body.edges.iter().enumerate() {
            let z = e.w - za;
            let (h0, slope) = (z.dot(n), e.e.dot(n));
            let h1 = h0 + slope * e.len;
            if (h0 <= 0.0) == (h1 <= 0.0) {
                continue;
            }
            let s = -h0 / slope;
            let p = z + e.e * s;
            let v = p.dot(up);
            if v > 1e-9 && (whole || o.planes.iter().all(|h| h.n.dot(p + za) - h.d < 1e-6)) {
                self.cross.push((p.dot(d), v, k, s));
            }
        }
        // The hull of these points and both ends, walked from one end to the other over the top.
        self.round.clear();
        let (mut p, mut way) = ((0.0, 0.0), 0.0);
        let side = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
        for _ in 0..self.cross.len() {
            let mut next = ((far, 0.0), usize::MAX, 0.0);
            for &(u, v, k, s) in &self.cross {
                let q = (u, v);
                if self.round.iter().any(|r| r.0 == k) {
                    continue;
                }
                // Everything else has to lie on the right of the next side.
                if side(p, next.0, q) > 0.0 {
                    next = (q, k, s);
                }
            }
            if next.1 == usize::MAX {
                break;
            }
            let q = next.0;
            way += ((q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1)).sqrt();
            // The way so far stands in the place of the time until the whole is known.
            self.round.push((next.1, next.2, way));
            p = q;
        }
        way += ((far - p.0) * (far - p.0) + p.1 * p.1).sqrt();
        // Seen from the body the speed does not change where the way touches it.
        self.round.iter_mut().for_each(|r| r.2 = a.t + t * r.2 / way);
        !self.round.is_empty()
    }

    /// Slides contact `n` to its best place between its neighbors. Tells whether it bends the wrong way there.
    fn slide(&self, x: &mut Chain, n: usize) -> bool {
        // A corner that touches nothing is not needed.
        if !x[n].touches() {
            return true;
        }
        let (a, c) = (x[n - 1].y, x[n + 1].y);
        let (b, k) = (x[n].body, x[n].edge);
        let body = &self.w.bodies[b];
        let mut best = (self.over(a, c, b, k), k);
        if !best.0.3 {
            return true;
        }
        // Where its edge ends the way may be shorter over another edge that ends there too.
        let len = body.edges[k].len;
        if self.w.dim == 3 && (best.0.1 <= 0.0 || best.0.1 >= len) {
            let v = body.edges[k].ends[(best.0.1 > 0.0) as usize];
            if v != usize::MAX {
                for &j in body.rings[v].iter().filter(|&&j| j != k) {
                    let o = self.over(a, c, b, j);
                    if o.3 && o.0 < best.0.0 * (1.0 - 1e-9) {
                        best = (o, j);
                    }
                }
            }
        }
        let ((_, s, t, _), k) = best;
        if t < body.t0 || t > body.t1 || !(t > a.t && t < c.t) {
            return true;
        }
        x[n] = self.r.at(b, k, s, t);
        false
    }

    /// Moves the contacts in `[from, to)` together to the best places for their order: Newton's method on a convex problem, whose
    /// second derivatives couple neighbors only. Gives what more steps can still bring, as far as the last one can tell.
    fn newton(&mut self, x: &mut Chain, from: usize, to: usize, steps: usize) -> f64 {
        let k = to - from;
        if k == 0 {
            return 0.0;
        }
        let w = self.w;
        let mut left = 0.0;
        for _ in 0..steps {
            self.rows.clear();
            // What the side before a contact brings to it, and how it ties the two contacts together.
            let mut before: Option<(V3, V3)> = None;
            let mut cost = 0.0;
            for n in from..=to {
                let (p, q) = (x[n - 1].y, x[n].y);
                let i = 1.0 / (q.t - p.t);
                let v = (q.q - p.q) * i;
                cost += 0.5 * v.len2() * (q.t - p.t);
                if let Some((e, u)) = before {
                    // The side after the contact before.
                    let next = (n < to).then(|| self.line(&x[n]));
                    let r = self.rows.last_mut().unwrap();
                    let z = u - v;
                    r.d[0] += i;
                    r.d[1] += e.dot(z) * i;
                    r.d[2] += z.len2() * i;
                    r.g[0] -= v.dot(e);
                    r.g[1] += 0.5 * z.len2();
                    if let Some((f, o)) = next {
                        let y = o - v;
                        r.o = [-e.dot(f) * i, -e.dot(y) * i, -z.dot(f) * i, -z.dot(y) * i];
                    }
                }
                if n < to {
                    let (e, u) = self.line(&x[n]);
                    let z = u - v;
                    self.rows.push(Row { d: [i, e.dot(z) * i, z.len2() * i], o: [0.0; 4], g: [v.dot(e), -0.5 * z.len2()], y: [0.0; 2] });
                    before = Some((e, u));
                }
            }
            // A contact at the end of its edge that wants to go beyond it stays.
            for (r, c) in self.rows.iter_mut().zip(&x[from..to]) {
                let s = self.r.along(c);
                let len = w.bodies[c.body].edges[c.edge].len;
                if (s <= 0.0 && r.g[0] > 0.0) || (s >= len && r.g[0] < 0.0) || w.dim == 2 {
                    (r.d[0], r.d[1], r.g[0], r.o[0], r.o[1]) = (1.0, 0.0, 0.0, 0.0, 0.0);
                    r.y[0] = 1.0;
                }
                r.d[0] += 1e-13 * (r.d[0] + r.d[2]);
                r.d[2] += 1e-13 * (r.d[0] + r.d[2]);
            }
            // The one after a contact that stays is not tied to it either.
            for m in 1..k {
                if self.rows[m].y[0] == 1.0 {
                    (self.rows[m - 1].o[0], self.rows[m - 1].o[2]) = (0.0, 0.0);
                }
            }
            for r in &mut self.rows {
                r.y = [-r.g[0], -r.g[1]];
            }
            for m in 1..k {
                let (a, b) = self.rows.split_at_mut(m);
                let (p, r) = (&a[m - 1], &mut b[0]);
                let t = 1.0 / (p.d[0] * p.d[2] - p.d[1] * p.d[1]);
                let i = [p.d[2] * t, -p.d[1] * t, p.d[0] * t];
                let q = p.o;
                // The transposed tie times the inverse.
                let w = [q[0] * i[0] + q[2] * i[1], q[0] * i[1] + q[2] * i[2], q[1] * i[0] + q[3] * i[1], q[1] * i[1] + q[3] * i[2]];
                r.d[0] -= w[0] * q[0] + w[1] * q[2];
                r.d[1] -= w[0] * q[1] + w[1] * q[3];
                r.d[2] -= w[2] * q[1] + w[3] * q[3];
                r.y[0] -= w[0] * p.y[0] + w[1] * p.y[1];
                r.y[1] -= w[2] * p.y[0] + w[3] * p.y[1];
            }
            let mut z = [0.0; 2];
            // Half of the gradient along the step: what a function that is quadratic would lose.
            let mut gain = 0.0;
            for m in (0..k).rev() {
                let r = &mut self.rows[m];
                let (a, b) = (r.y[0] - r.o[0] * z[0] - r.o[1] * z[1], r.y[1] - r.o[2] * z[0] - r.o[3] * z[1]);
                let t = 1.0 / (r.d[0] * r.d[2] - r.d[1] * r.d[1]);
                z = [(r.d[2] * a - r.d[1] * b) * t, (r.d[0] * b - r.d[1] * a) * t];
                r.y = z;
                gain -= 0.5 * (r.g[0] * z[0] + r.g[1] * z[1]);
            }
            // As far as the order of the times allows.
            let mut far = 1.0f64;
            for n in from..=to {
                let (a, b) = (if n > from { self.rows[n - 1 - from].y[1] } else { 0.0 }, if n < to { self.rows[n - from].y[1] } else { 0.0 });
                if b < a {
                    far = far.min(0.9 * (x[n].y.t - x[n - 1].y.t) / (a - b));
                }
            }
            self.old.clear();
            self.old.extend_from_slice(&x[from..to]);
            let mut good = false;
            for _ in 0..6 {
                for m in 0..k {
                    let c = self.old[m];
                    let body = &w.bodies[c.body];
                    let y = self.rows[m].y;
                    let s = (self.r.along(&c) + far * y[0]).clamp(0.0, body.edges[c.edge].len);
                    x[from + m] = self.r.at(c.body, c.edge, s, (c.y.t + far * y[1]).clamp(body.t0, body.t1));
                }
                let now: f64 = (from..=to).map(|n| action(x[n - 1].y, x[n].y)).sum();
                if now <= cost * (1.0 + 1e-14) {
                    good = true;
                    break;
                }
                far *= 0.3;
            }
            if !good {
                x[from..to].copy_from_slice(&self.old);
                return 0.0;
            }
            // A whole step leaves next to nothing of what it promised; a shorter one leaves the rest.
            left = if far == 1.0 { 0.1 * gain } else { gain };
            if gain <= 1e-10 * cost {
                return 0.0;
            }
        }
        left
    }

    /// Direction of the edge of a contact, and its velocity.
    #[inline]
    fn line(&self, c: &Contact) -> (V3, V3) {
        let b = &self.w.bodies[c.body];
        (b.edges[c.edge].e, b.u)
    }

    /// Brings the contacts in `[from, to)` to their best places, and drops those that are not needed. False as soon as it is plain
    /// that the chain will not cost less than `limit`.
    fn settle(&mut self, x: &mut Chain, from: usize, mut to: usize, sweeps: usize, limit: f64) -> bool {
        let from = from.max(1);
        for r in 0..sweeps {
            let mut n = from;
            let mut other = false;
            while n < to {
                let was = x[n].edge;
                if self.slide(x, n) {
                    x.remove(n);
                    to -= 1;
                    // The one before has a new neighbor.
                    n = n.saturating_sub(1).max(from);
                    other = true;
                    continue;
                }
                other |= x[n].edge != was;
                n += 1;
            }
            let left = if to > from { self.newton(x, from, to, 2) } else { 0.0 };
            // A contact that goes can still save much, so this counts only once none does.
            if r > 0 && !other && cost(x) - 3.0 * left >= limit {
                return false;
            }
            if left == 0.0 && !other {
                break;
            }
        }
        true
    }

    /// All ways to get the first obstacle out of the way of a chain, each a chain of its own that costs less than `limit`. The sides
    /// of `x` before `n` are known to be free. Gives false if nothing was in the way.
    fn branch(&mut self, x: &mut Chain, mut n: usize, limit: f64) -> bool {
        let mut full = false;
        let part = loop {
            let mut hit = None;
            while n + 1 < x.len() {
                hit = self.first(x[n].y, x[n + 1].y);
                if hit.is_some() {
                    break;
                }
                n += 1;
            }
            if let Some(p) = hit {
                break p;
            }
            // All sides are free. Now everything moves to its place, and if that changed anything all are looked at again.
            let (had, was) = (x.len(), cost(x));
            let end = x.len() - 1;
            self.settle(x, 1, end, 30, limit);
            if full && x.len() == had && was - cost(x) <= 1e-9 * was {
                return false;
            }
            (n, full) = (0, true);
        };
        let b = self.w.parts[part].body;
        let body = &self.w.bodies[b];
        self.tally.steps += 1;
        // The contact at the end of this side may itself have slid into the body. Then the way around can also come after it, or in
        // its place.
        let deep = n + 2 < x.len() && self.w.parts[part].holds(x[n + 1].y, -GRAZE);
        for (p, q) in [(n, n + 1), (n + 1, n + 2), (n, n + 2)].into_iter().take(if deep { 3 } else { 1 }) {
            let (a, c) = (x[p].y, x[q].y);
            self.work += 1.0 + self.w.bodies[b].edges.len() as f64 / 16.0;
            self.appraise(a, c, b);
            // The edges at which the side begins or ends do not lead around the body.
            for q in [&x[p], &x[q]] {
                if q.body == b {
                    self.price[q.edge] = f64::INFINITY;
                }
            }
            let (za, d) = (a.q - body.u * a.t, (c.q - body.u * c.t - a.q + body.u * a.t).unit());
            let mut sides: [V3; 8] = [V3::ZERO; 8];
            // The cheapest edge on each side.
            let mut m = 0;
            while m < self.look.min(8) {
                let (k, least) = self.price.iter().enumerate().fold((0, f64::INFINITY), |m, (k, &p)| if p < m.1 { (k, p) } else { m });
                if least == f64::INFINITY {
                    break;
                }
                self.price[k] = f64::INFINITY;
                let e = &body.edges[k];
                let y = e.w + e.e * self.place[k] - za;
                let side = (y - d * y.dot(d)).unit();
                if self.w.dim == 3 && sides[..m].iter().any(|s| s.dot(side) > self.near) {
                    continue;
                }
                sides[m] = side;
                m += 1;
                if self.w.dim == 2 || !self.wrap(a, c, part, y) {
                    self.round.clear();
                    self.round.push((k, self.place[k], a.t + (c.t - a.t) * self.share[k]));
                }
                if self.round.iter().any(|&(k, s, t)| t < body.t0 || t > body.t1 || !self.w.inside(self.r.at(b, k, s, t).y.q, 1e-9)) {
                    continue;
                }
                let mut z = self.spare.pop().unwrap_or_default();
                z.clear();
                z.extend_from_slice(&x[..=p]);
                z.extend(self.round.iter().map(|&(k, s, t)| self.r.at(b, k, s, t)));
                z.extend_from_slice(&x[q..]);
                let (from, to) = ((p + 1).saturating_sub(self.wide).max(1), (p + 1 + self.round.len() + self.wide).min(z.len() - 1));
                let alive = self.settle(&mut z, from, to, 3, limit);
                self.work += 2.0;
                let now = cost(&z);
                if alive && now < limit && self.past.insert(name(&z)) {
                    self.open.push((now, from - 1, z));
                } else {
                    self.spare.push(z);
                }
            }
        }
        true
    }

    /// The best free chain that costs less than `limit` among those that come from `x` by going around what is in the way, one
    /// obstacle after the other. Looks at no more than `most` chains, and says whether these were all.
    pub fn explore(&mut self, x: &Chain, limit: f64, most: usize) -> (Option<Chain>, bool) {
        self.tally.tries += 1;
        self.past.clear();
        self.spare.extend(self.open.drain(..).map(|o| o.2));
        let mut best: Option<Chain> = None;
        let mut limit = limit;
        let mut z = self.spare.pop().unwrap_or_default();
        z.clear();
        z.extend_from_slice(x);
        let mut next = Some((0.0, 0, z));
        for _ in 0..most {
            let Some((was, n, mut x)) = next else { return (best, true) };
            if was < limit {
                let had = self.open.len();
                if self.branch(&mut x, n, limit) {
                    // The cheapest of them comes next.
                    self.open[had..].sort_by(|a, b| b.0.total_cmp(&a.0));
                } else {
                    let c = cost(&x);
                    if c < limit {
                        self.tally.whole += 1;
                        limit = c * (1.0 - 1e-9);
                        if let Some(b) = best.replace(std::mem::take(&mut x)) {
                            self.spare.push(b);
                        }
                    }
                }
            }
            self.spare.push(x);
            next = self.open.pop();
        }
        let done = next.is_none();
        (best, done)
    }
}

/// A number for the order of edges of a chain.
pub fn name(x: &[Contact]) -> u64 {
    x.iter().fold(14695981039346656037, |h, c| (h ^ (c.body.wrapping_mul(4096).wrapping_add(c.edge) as u64)).wrapping_mul(1099511628211))
}

/// Where the contacts on each obstacle in a row begin, and the last contact.
pub fn groups(x: &[Contact]) -> Vec<usize> {
    let last = x.len() - 1;
    (1..last).filter(|&k| k == 1 || x[k].body != x[k - 1].body).chain([last]).collect()
}

pub fn cost(x: &[Contact]) -> f64 {
    x.windows(2).map(|w| action(w[0].y, w[1].y)).sum()
}
