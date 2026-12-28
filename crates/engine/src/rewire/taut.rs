//! Contact rewiring: pulls a path tight until it bends only where it touches an obstacle, and there exactly.
//!
//! The cost is the kinetic action of the motion. Three operations take turns. A corner is replaced by the
//! tightest chain around the obstacles inside its triangle in space and time. A contact slides along its edge to
//! the place and time that unfolding the two adjacent planes gives in closed form. A Newton step then moves all
//! contacts together. If something blocks a move, the blocking edge becomes a new contact.
//!
//! In maps without motion the same code runs with the arc length as the time: the path of least action is then the
//! shortest one, at constant speed.

use crate::map::world::{Probe, TOUCH, World};
use crate::math::{Event, Rng, V3, action, ev};
use crate::planner::Hint;

const NONE: usize = usize::MAX;
/// How deep a side may run in a body while contacts slide. Contraction allows for more, or it would see every such
/// side as a wall.
const GRAZE: f64 = 1e-8;
/// Closer than this to the end of its edge a contact is at the end.
const END: f64 = 1e-6;
/// Where a path does not come to rest, doing all of it again is worth the time only if the path gets cheaper by this share.
const CREEP: f64 = 2e-5;

/// A corner of the path; `body` and `edge` say where it touches, if it does.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub y: Event,
    pub body: usize,
    pub edge: usize,
    /// Part and plane of another body that covers the rest of the edge from here on.
    pub(crate) wall: Option<(u32, u32)>,
    /// Stays where it is while the others move together.
    pub(crate) held: bool,
    /// Walls that it has got in the present Newton steps.
    pub(crate) walls: u8,
    /// The moment on the way that a weaver follows from which this contact comes.
    pub from: f64,
    /// Which free piece of its edge it is on, for a weaver.
    pub(crate) piece: u32,
}

impl Contact {
    fn loose(y: Event) -> Contact {
        Contact { y, body: NONE, edge: NONE, wall: None, held: false, walls: 0, from: 0.0, piece: 0 }
    }

    pub fn touches(&self) -> bool {
        self.body != NONE
    }
}

pub type Chain = Vec<Contact>;

#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    /// Every corner obeys the contact law: no path that touches the same edges in the same order is better.
    pub taut: bool,
    pub rounds: usize,
    /// Greatest violation of the contact law, as a jump of velocity.
    pub gradient: f64,
}

pub fn chain_of(p: &[Event]) -> Chain {
    p.iter().map(|&y| Contact::loose(y)).collect()
}

pub fn events(x: &Chain) -> Vec<Event> {
    x.iter().map(|c| c.y).collect()
}

fn cost(x: &[Contact]) -> f64 {
    x.windows(2).map(|w| action(w[0].y, w[1].y)).sum()
}

/// Section of a part with the plane through three events, in the coordinates of their triangle.
struct Section {
    body: usize,
    p: Vec<[f64; 2]>,
}

pub struct Rewirer<'a, 'b> {
    pub probe: &'b Probe<'a>,
    /// Set to keep every state that the path passes through.
    pub watch: bool,
    pub seen: Vec<Vec<Event>>,
    /// Asked at every corner whether to go on. Without it the work goes on to its end, which can take minutes on a path
    /// with many thousands of corners.
    pub go: Option<&'b dyn Fn() -> bool>,
    /// Whether there is time left. This is asked within long steps too, where an end that depends on the work would change what comes out.
    pub time: Option<&'b dyn Fn() -> bool>,
    lifts: Vec<V3>,
}

impl<'a, 'b> Rewirer<'a, 'b> {
    pub fn new(probe: &'b Probe<'a>) -> Rewirer<'a, 'b> {
        // Fixed directions in which a stuck contact is lifted.
        let mut g = Rng::new(7);
        let n = if probe.w.dim == 2 { 16 } else { 40 };
        let lifts = (0..n).map(|_| g.ball(probe.w.dim).unit()).collect();
        Rewirer { probe, watch: false, seen: Vec::new(), go: None, time: None, lifts }
    }

    fn w(&self) -> &'a World {
        self.probe.w
    }

    /// Whether somebody has said that it is enough.
    fn over(&self) -> bool {
        self.go.is_some_and(|go| !go()) || self.late()
    }

    /// Whether the time is over.
    pub(super) fn late(&self) -> bool {
        self.time.is_some_and(|left| !left())
    }

    fn note(&mut self, x: &Chain) {
        if self.watch && self.seen.len() < 4000 {
            let p = events(x);
            if self.seen.last() != Some(&p) {
                self.seen.push(p);
            }
        }
    }

    fn free(&self, x: &[Contact], grow: f64) -> bool {
        x.windows(2).all(|w| w[1].y.t > w[0].y.t && !self.probe.hits(w[0].y, w[1].y, grow))
    }

    pub(crate) fn at(&self, body: usize, edge: usize, s: f64, t: f64) -> Contact {
        // The edges of a flat map stand upright, and the plane cuts them in the middle.
        let s = if self.w().dim == 2 { self.w().bodies[body].edges[edge].len / 2.0 } else { s };
        Contact { y: self.w().on(body, edge, s, t), body, edge, wall: None, held: false, walls: 0, from: 0.0, piece: 0 }
    }

    /// Coordinate of a contact along its edge.
    pub(crate) fn along(&self, c: &Contact) -> f64 {
        let b = &self.w().bodies[c.body];
        let e = &b.edges[c.edge];
        (c.y.q - b.u * c.y.t - e.w).dot(e.e)
    }

    /// Sections of all parts with the triangle of three events; `shrink` makes the bodies that much smaller.
    fn sections(&self, a: Event, b: Event, c: Event, shrink: f64, out: &mut Vec<Section>) {
        out.clear();
        let w = self.w();
        self.probe.checks.set(self.probe.checks.get() + 1);
        let mut done: Vec<usize> = Vec::new();
        w.near_triangle([a, b, c], |i| {
            let o = &w.parts[i];
            // Coordinates p and q lead from b to a and from b to c.
            let zb = b.q - o.u * b.t;
            let (za, zc) = (a.q - o.u * a.t - zb, c.q - o.u * c.t - zb);
            let m = zb + (za + zc) * (1.0 / 3.0);
            let r = (zb - m).len2().max((zb + za - m).len2()).max((zb + zc - m).len2()).sqrt() + o.r + 1e-3;
            if (o.c - m).len2() > r * r || done.contains(&i) {
                return;
            }
            // A part comes once per slice of its motion.
            done.push(i);
            let mut p = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
            let mut clip = |fa: f64, fc: f64, f: f64| -> bool {
                if f >= 0.0 && fa + f >= 0.0 && fc + f >= 0.0 {
                    p.clear();
                    return false;
                }
                let n = p.len();
                let mut q = Vec::with_capacity(n + 1);
                let mut p0: [f64; 2] = p[n - 1];
                let mut f0 = fa * p0[0] + fc * p0[1] + f;
                for &p1 in &p {
                    let f1 = fa * p1[0] + fc * p1[1] + f;
                    if (f0 < 0.0) != (f1 < 0.0) {
                        let r = f0 / (f0 - f1);
                        q.push([p0[0] + r * (p1[0] - p0[0]), p0[1] + r * (p1[1] - p0[1])]);
                    }
                    if f1 < 0.0 {
                        q.push(p1);
                    }
                    (p0, f0) = (p1, f1);
                }
                p = q;
                p.len() >= 3
            };
            for (h, hard) in o.planes.iter().zip(&o.hard) {
                if !clip(h.n.dot(za), h.n.dot(zc), h.n.dot(zb) - h.d + shrink * hard) {
                    return;
                }
            }
            // The body exists only during its piece of the motion.
            if o.t0.is_finite() && !clip(b.t - a.t, b.t - c.t, o.t0 - b.t) {
                return;
            }
            if o.t1.is_finite() && !clip(a.t - b.t, c.t - b.t, b.t - o.t1) {
                return;
            }
            let n = p.len();
            let area: f64 = (0..n).map(|j| p[j][0] * p[(j + 1) % n][1] - p[(j + 1) % n][0] * p[j][1]).sum();
            if area.abs() > 1e-14 {
                out.push(Section { body: o.body, p });
            }
        });
    }

    /// The nearest edge of a body as a contact at the time of `y`, if it is within `tol`.
    fn label(&self, body: usize, y: Event, tol: f64) -> Option<Contact> {
        let b = &self.w().bodies[body];
        let z = y.q - b.u * y.t;
        let mut best = (tol * tol, NONE, 0.0);
        for (j, e) in b.edges.iter().enumerate() {
            let s = (z - e.w).dot(e.e).clamp(0.0, e.len);
            let d = (e.w + e.e * s - z).len2();
            if d < best.0 {
                best = (d, j, s);
            }
        }
        (best.1 != NONE).then(|| self.at(body, best.1, best.2, y.t))
    }

    /// The tightest chain from `a` to `c` on the side of `b`: the hull of the sections inside the triangle.
    pub(crate) fn tight(&self, a: Event, b: Event, c: Event, shrink: f64) -> Chain {
        let mut x = self.hull(a, b, c, shrink);
        let raw: Vec<Event> = x.iter().map(|k| k.y).collect();
        for k in &mut x {
            // A corner in the middle of a face comes from a side that already ran a little inside the body.
            // It stays as it is: without it the way would lead right through.
            *k = self.label(k.body, k.y, 1e-5).unwrap_or(Contact::loose(k.y));
        }
        // A corner that was moved onto its edge can press a side into another body. Then the corners stay where they were.
        if self.sound(a, &x, c) { x } else { raw.into_iter().map(Contact::loose).collect() }
    }

    /// Whether the way over these corners is as free as that of a finished path has to be.
    fn sound(&self, a: Event, x: &[Contact], c: Event) -> bool {
        let mut p = a;
        x.iter().map(|k| k.y).chain([c]).all(|q| !self.probe.hits(std::mem::replace(&mut p, q), q, -TOUCH))
    }

    /// The corners of that chain, each with the body that it comes from.
    fn hull(&self, a: Event, b: Event, c: Event, shrink: f64) -> Chain {
        let mut sec = Vec::new();
        self.sections(a, b, c, shrink, &mut sec);
        if sec.is_empty() {
            return Vec::new();
        }
        let mut pts: Vec<(f64, f64, usize)> = sec.iter().flat_map(|s| s.p.iter().map(|p| (p[0], p[1], s.body))).collect();
        pts.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.total_cmp(&y.1)).then(x.2.cmp(&y.2)));
        pts.insert(0, (1.0, 0.0, NONE));
        pts.push((0.0, 1.0, NONE));
        let mut hull: Vec<(f64, f64, usize)> = Vec::new();
        for s in pts {
            while let [.., h2, h1] = hull[..]
                && (h1.0 - h2.0) * (s.1 - h2.1) - (h1.1 - h2.1) * (s.0 - h2.0) >= -1e-15
            {
                hull.pop();
            }
            hull.push(s);
        }
        let n = hull.len();
        hull[1..n - 1]
            .iter()
            .map(|&(p, q, i)| {
                let y = ev(b.q + (a.q - b.q) * p + (c.q - b.q) * q, b.t + (a.t - b.t) * p + (c.t - b.t) * q);
                Contact { body: i, ..Contact::loose(y) }
            })
            .collect()
    }

    fn blocked(&self, a: Event, b: Event, c: Event) -> bool {
        let mut sec = Vec::new();
        self.sections(a, b, c, GRAZE, &mut sec);
        !sec.is_empty()
    }

    /// The best place and time on an edge between two events, by unfolding both sides into one plane.
    pub(crate) fn unfold(&self, a: Event, c: Event, body: usize, edge: usize) -> Option<(f64, f64)> {
        let b = &self.w().bodies[body];
        let e = &b.edges[edge];
        let (za, zc) = (a.q - b.u * a.t - e.w, c.q - b.u * c.t - e.w);
        let (sa, sc) = (za.dot(e.e), zc.dot(e.e));
        let (da, dc) = ((za - e.e * sa).len(), (zc - e.e * sc).len());
        if da + dc < 1e-13 {
            return None;
        }
        // Place and time divide their ways in the ratio of the distances from the edge.
        let r = da / (da + dc);
        let (mut s, mut t) = (sa + (sc - sa) * r, a.t + (c.t - a.t) * r);
        if s < 0.0 || s > e.len {
            s = s.clamp(0.0, e.len);
            let (ra, rc) = ((za - e.e * s).len(), (zc - e.e * s).len());
            t = a.t + (c.t - a.t) * ra / (ra + rc);
        }
        Some((s, t.clamp(b.t0.max(a.t), b.t1.min(c.t))))
    }

    /// Where contact `n` is on its edge, where it would go, the length and direction of the edge, and its velocity.
    pub fn on_edge(&self, x: &Chain, n: usize) -> Option<(f64, f64, f64, V3, V3)> {
        let c = x[n];
        if !c.touches() {
            return None;
        }
        let b = &self.w().bodies[c.body];
        let e = &b.edges[c.edge];
        let s = self.along(&c);
        let goal = self.unfold(x[n - 1].y, x[n + 1].y, c.body, c.edge).map_or(s, |g| g.0);
        Some((s, goal, e.len, e.e, b.u))
    }

    /// Edges at which a path from start to goal can bend and still cost less than `limit`, with the least cost of such a path, and the
    /// best place and time on each. For a smaller limit they are those of this list that cost less.
    pub fn promising(&self, limit: f64) -> Vec<(f64, Hint)> {
        let w = self.w();
        let (a, mut c) = (w.start, w.goal);
        if !w.moving {
            c.t = (c.q - a.q).len();
        }
        let mut out = Vec::new();
        for (i, b) in w.bodies.iter().enumerate() {
            // Among thousands of obstacles the time can be over before the last one.
            if i % 64 == 63 && self.late() {
                break;
            }
            for j in 0..b.edges.len() {
                if let Some((s, t)) = self.unfold(a, c, i, j) {
                    let y = w.on(i, j, s, t);
                    let cost = w.cost(a, y) + w.cost(y, w.goal);
                    if cost < limit {
                        out.push((cost, Hint { body: i, edge: j, s, t }));
                    }
                }
            }
        }
        out
    }

    /// Moves contact `n` to its best place on an edge, or as far as it gets and adds the edge that blocks it.
    /// Returns the new number of the contact and the gain.
    fn slide(&self, x: &mut Chain, n: usize, body: usize, edge: usize) -> (usize, f64) {
        let (a, y, c) = (x[n - 1].y, x[n].y, x[n + 1].y);
        let Some((s1, t1)) = self.unfold(a, c, body, edge) else {
            return (n, 0.0);
        };
        let b = &self.w().bodies[body];
        let e = &b.edges[edge];
        let s0 = (y.q - b.u * y.t - e.w).dot(e.e);
        let goal = self.at(body, edge, s1, t1);
        let gain = action(a, y) + action(y, c) - action(a, goal.y) - action(goal.y, c);
        if gain.is_nan() || gain < 1e-12 {
            return (n, 0.0);
        }
        let step = |g: f64| self.at(body, edge, s0 + g * (s1 - s0), y.t + g * (t1 - y.t));
        let stuck = |g: f64| {
            let z = step(g).y;
            self.blocked(a, y, z) || self.blocked(y, z, c)
        };
        if !stuck(1.0) {
            x[n] = goal;
            return (n, gain);
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..40 {
            let g = (lo + hi) / 2.0;
            if stuck(g) { hi = g } else { lo = g }
        }
        // The sections leave out slivers, and one in a large triangle is deeper than a finished path may be. Then the
        // contact goes back until both sides are free.
        let deep = |g: f64| !self.sound(a, &[step(g)], c);
        if deep(lo) {
            let (mut p, mut q) = (0.0, lo);
            for _ in 0..40 {
                let g = (p + q) / 2.0;
                if deep(g) { q = g } else { p = g }
            }
            lo = p;
        }
        let y2 = step(lo);
        x[n] = y2;
        // Just beyond the last free place something enters one of the two triangles.
        let yh = step((hi + 1e-7).min(1.0)).y;
        let mut sec = Vec::new();
        for (side, (p0, p1, p2)) in [(a, y, yh), (y, yh, c)].into_iter().enumerate() {
            self.sections(p0, p1, p2, GRAZE, &mut sec);
            let (l0, l1) = if side == 0 { (a.t, y2.y.t) } else { (y2.y.t, c.t) };
            for s in &sec {
                for p in &s.p {
                    let z = ev(p1.q + (p0.q - p1.q) * p[0] + (p2.q - p1.q) * p[1], p1.t + (p0.t - p1.t) * p[0] + (p2.t - p1.t) * p[1]);
                    if let Some(new) = self.label(s.body, z, 1e-3)
                        && (new.body, new.edge) != (body, edge)
                        && l0 + 1e-7 < z.t
                        && z.t < l1 - 1e-7
                        // The nearest edge can be the wrong one, and lead the path through the body.
                        && if side == 0 { self.sound(a, &[new], y2.y) } else { self.sound(y2.y, &[new], c) }
                    {
                        x.insert(n + side, new);
                        return (n + 1 - side, gain);
                    }
                }
            }
        }
        (n, if lo > 1e-9 { gain } else { 0.0 })
    }

    /// One walk along the path that replaces every corner by the tightest chain on its side.
    pub fn corners(&mut self, x: &mut Chain) {
        let (mut n, mut k) = (1, 0);
        while n + 1 < x.len() && k < 4000 {
            k += 1;
            // The path is whole after every corner, so it can be left here.
            if self.over() {
                return;
            }
            let (a, b, c) = (x[n - 1].y, x[n].y, x[n + 1].y);
            let ch = self.tight(a, b, c, 2.0 * GRAZE);
            if ch.len() == 1 && ch[0].y.gap2(b) < 9e-16 {
                // Already tight; now the corner knows its edge.
                if !x[n].touches() {
                    x[n] = ch[0];
                }
                n += 1;
                continue;
            }
            if let (Some(f), Some(l)) = (ch.first(), ch.last())
                && action(a, f.y) + action(l.y, c) + cost(&ch) > action(a, b) + action(b, c) - 1e-13
            {
                n += 1;
                continue;
            }
            let m = ch.len();
            x.splice(n..n + 1, ch);
            self.note(x);
            n = if m == 0 { (n - 1).max(1) } else { n + m };
        }
    }

    /// Only that, again and again until nothing is gained: what rules can do that draw straight lines from one point of the path
    /// to another.
    pub fn chords(&mut self, x: &mut Chain) {
        for _ in 0..60 {
            let before = cost(x);
            self.corners(x);
            if before - cost(x) < 1e-10 {
                break;
            }
        }
    }

    /// Alternates contraction of all corners and slides of all contacts.
    pub fn contract(&mut self, x: &mut Chain, rounds: usize, tol: f64, label: bool) {
        for r in 0..rounds {
            let before = cost(x);
            self.corners(x);
            let mut n = 1;
            while n + 1 < x.len() {
                if x[n].touches() {
                    (n, _) = self.slide(x, n, x[n].body, x[n].edge);
                    // At a corner of the body another edge there may be the better one.
                    let (i, j) = (x[n].body, x[n].edge);
                    let b = &self.w().bodies[i];
                    let (s, e) = (self.along(&x[n]), &b.edges[j]);
                    let v = if s < 1e-9 {
                        e.ends[0]
                    } else if s > e.len - 1e-9 {
                        e.ends[1]
                    } else {
                        NONE
                    };
                    if v != NONE {
                        for &j2 in &b.rings[v] {
                            if j2 != x[n].edge {
                                let (m, g) = self.slide(x, n, i, j2);
                                n = m;
                                if g > 1e-12 {
                                    break;
                                }
                            }
                        }
                    }
                }
                n += 1;
            }
            self.note(x);
            if before - cost(x) < tol && (r > 2 || label) {
                break;
            }
        }
    }

    /// Whether a contact is at an end of its edge and the cost falls with `slope` only beyond it.
    fn pinned(&self, c: &Contact, slope: f64) -> bool {
        let (s, len) = (self.along(c), self.w().bodies[c.body].edges[c.edge].len);
        (s < END && slope > 0.0) || (s > len - END && slope < 0.0)
    }

    /// The way into the open at a wall, in the coordinates of a contact: along its edge and in time.
    fn open(&self, c: &Contact) -> Option<[f64; 2]> {
        let (p, k) = c.wall?;
        let (o, b) = (&self.w().parts[p as usize], &self.w().bodies[c.body]);
        let n = o.planes[k as usize].n;
        let d = [n.dot(b.edges[c.edge].e), n.dot(b.u - o.u)];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        (l > 1e-9).then(|| d.map(|v| v / l))
    }

    /// Whether a contact still touches its wall.
    fn at_wall(&self, c: &Contact) -> bool {
        c.wall.is_some_and(|(p, k)| {
            let o = &self.w().parts[p as usize];
            let z = c.y.q - o.u * c.y.t;
            (o.planes[k as usize].n.dot(z) - o.planes[k as usize].d).abs() < 1e-5
                && o.planes.iter().all(|h| h.n.dot(z) - h.d < 1e-5)
                && (o.t0..=o.t1).contains(&c.y.t)
        })
    }

    /// `z` is the chain a little further on. A contact that has gone under another body there gets a wall. In space
    /// the path may do better around that body, which the lifts find out afterwards.
    fn insert_wall(&self, x: &mut Chain, z: &Chain) -> bool {
        let w = self.w();
        for n in 1..z.len() - 1 {
            let y = z[n].y;
            let mut found = None;
            w.near(y, ev(y.q, y.t + 1e-9), |i| {
                let o = &w.parts[i];
                let q = y.q - o.u * y.t;
                if o.body != z[n].body && (o.t0..=o.t1).contains(&y.t) && o.planes.iter().all(|h| h.n.dot(q) < h.d) {
                    // The face through which it went in is the one that was in front of it before.
                    let q = x[n].y.q - o.u * x[n].y.t;
                    let k = (0..o.planes.len()).max_by(|&a, &b| (o.planes[a].n.dot(q) - o.planes[a].d).total_cmp(&(o.planes[b].n.dot(q) - o.planes[b].d)));
                    found = k.map(|k| (i as u32, k as u32));
                }
                found.is_some()
            });
            // One that gets walls again and again has two of them, and waits like others that cannot go on.
            if found.is_some() && found != x[n].wall && x[n].walls < 2 && !x[n].held && x[n].touches() {
                (x[n].wall, x[n].walls) = (found, x[n].walls + 1);
                return true;
            }
        }
        false
    }

    /// Violation of the contact law at every contact: the jump of the velocity along the edge and of half the
    /// squared relative speed. These are the derivatives of the action.
    pub(crate) fn gradient(&self, x: &Chain, g: &mut Vec<f64>) -> f64 {
        g.clear();
        for w in x.windows(3) {
            if w[1].held || !w[1].touches() {
                g.extend([0.0; 2]);
                continue;
            }
            let b = &self.w().bodies[w[1].body];
            let (v0, v1) = (speed(w[0].y, w[1].y), speed(w[1].y, w[2].y));
            let along = (v0 - v1).dot(b.edges[w[1].edge].e);
            // At the end of its edge a contact stays if it would only get better beyond. This is no accident: the
            // best way past an inner corner of a building leads through that corner.
            g.push(if self.pinned(&w[1], along) { 0.0 } else { along });
            g.push(0.5 * ((v1 - b.u).len2() - (v0 - b.u).len2()));
            // A wall takes what presses against it, and leaves what pulls along it.
            if let Some(d) = self.open(&w[1]) {
                let k = g.len() - 2;
                let push = (g[k] * d[0] + g[k + 1] * d[1]).max(0.0);
                g[k] -= push * d[0];
                g[k + 1] -= push * d[1];
            }
        }
        g.iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    /// Newton direction. The second derivatives couple only neighbors, so the system is solved in one pass.
    pub(crate) fn direction(&self, x: &Chain, g: &[f64]) -> Vec<f64> {
        type M = [f64; 4];
        let k = x.len() - 2;
        let (mut d, mut o): (Vec<M>, Vec<M>) = (vec![[0.0; 4]; k], vec![[0.0; 4]; k]);
        for n in 0..=k {
            let i = 1.0 / (x[n + 1].y.t - x[n].y.t);
            let v = (x[n + 1].y.q - x[n].y.q) * i;
            let edge = |c: &Contact| {
                if c.held || !c.touches() {
                    // Whatever the others do, it does not move, and nothing is coupled through it.
                    return (V3::default(), V3::default());
                }
                let b = &self.w().bodies[c.body];
                (b.edges[c.edge].e, b.u - v)
            };
            let mut add = |m: usize, (e, w): (V3, V3)| {
                d[m][0] += e.len2() * i;
                d[m][1] += e.dot(w) * i;
                d[m][3] += w.len2() * i;
            };
            if n >= 1 {
                add(n - 1, edge(&x[n]));
            }
            if n < k {
                add(n, edge(&x[n + 1]));
            }
            if n >= 1 && n < k {
                let ((e0, w0), (e1, w1)) = (edge(&x[n]), edge(&x[n + 1]));
                o[n - 1] = [-e0.dot(e1) * i, -e0.dot(w1) * i, -w0.dot(e1) * i, -w0.dot(w1) * i];
            }
        }
        let trace: f64 = d.iter().map(|q| q[0] + q[3]).sum();
        for (q, w) in d.iter_mut().zip(x.windows(3)) {
            if w[1].held || !w[1].touches() {
                *q = [1.0, 0.0, 0.0, 1.0];
                continue;
            }
            q[2] = q[1];
            q[0] += 1e-13 * trace;
            let slope = (speed(w[0].y, w[1].y) - speed(w[1].y, w[2].y)).dot(self.w().bodies[w[1].body].edges[w[1].edge].e);
            // As good as infinitely stiff: the others move as if this one could not.
            if self.pinned(&w[1], slope) {
                q[0] += 1e9 * trace;
            }
            if let Some(d) = self.open(&w[1]) {
                q[0] += 1e9 * trace * d[0] * d[0];
                q[1] += 1e9 * trace * d[0] * d[1];
                q[2] = q[1];
                q[3] += 1e9 * trace * d[1] * d[1];
            }
            q[3] += 1e-13 * trace;
        }
        let mut y: Vec<f64> = g.iter().map(|v| -v).collect();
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

    /// Moves all contacts together until the contact law holds everywhere. False if something is in the way: then those
    /// contacts have stayed, and the others are where they are best for them.
    pub fn newton(&mut self, x: &mut Chain, rounds: usize) -> bool {
        let done = self.steps(x, rounds);
        // Nobody else has to know who stayed.
        x.iter_mut().for_each(|c| (c.held, c.walls) = (false, 0));
        done
    }

    fn steps(&mut self, x: &mut Chain, rounds: usize) -> bool {
        let mut g = Vec::new();
        // The law holds everywhere only if nothing was left out.
        let whole = |x: &Chain| x[1..x.len() - 1].iter().all(|c| c.touches() && !c.held);
        for _ in 0..rounds {
            let k = x.len() - 2;
            if k < 1 || x[1..=k].iter().all(|c| c.held || !c.touches()) || x.windows(2).any(|w| w[1].y.t <= w[0].y.t) {
                return false;
            }
            if self.late() {
                return false;
            }
            self.release(x);
            let worst = self.gradient(x, &mut g);
            if worst < 1e-10 {
                return whole(x);
            }
            let d = self.direction(x, &g);
            let s: Vec<f64> = x[1..=k].iter().map(|c| if c.touches() { self.along(c) } else { 0.0 }).collect();
            let start = cost(x);
            let step = |r: f64| {
                let mut c = x.clone();
                for m in (0..k).filter(|&m| !x[m + 1].held && x[m + 1].touches()) {
                    let (i, j) = (x[m + 1].body, x[m + 1].edge);
                    let b = &self.w().bodies[i];
                    let to = (s[m] + r * d[2 * m]).clamp(0.0, b.edges[j].len);
                    c[m + 1] = Contact {
                        wall: x[m + 1].wall,
                        walls: x[m + 1].walls,
                        from: x[m + 1].from,
                        ..self.at(i, j, to, (x[m + 1].y.t + r * d[2 * m + 1]).clamp(b.t0, b.t1))
                    };
                }
                c
            };
            let forward = |c: &Chain| c.windows(2).all(|w| w[1].y.t > w[0].y.t + 1e-9);
            let mut r = 1.0;
            while r > 1e-9 {
                let c = step(r);
                if forward(&c) && cost(&c) <= start + 1e-13 * (1.0 + start) {
                    break;
                }
                r /= 2.0;
            }
            if r <= 1e-9 {
                if worst < 1e-8 {
                    return whole(x);
                }
                // Two contacts at the same place would pass each other. They wait until the others have found theirs.
                let c = step(1e-9);
                let last = x.len() - 1;
                let mut more = false;
                for n in (0..last).filter(|&n| c[n + 1].y.t <= c[n].y.t + 1e-9) {
                    for m in [n, n + 1].into_iter().filter(|&m| m > 0 && m < last) {
                        more |= !x[m].held && x[m].touches();
                        x[m].held = true;
                    }
                }
                if !more {
                    return false;
                }
                continue;
            }
            // A side that already runs a little deeper would hold up all others. It may go on, but not deeper than it is.
            let deep: Vec<f64> = x.windows(2).map(|w| self.depth(w[0].y, w[1].y)).collect();
            let good = |r: f64| {
                let c = step(r);
                forward(&c) && c.windows(2).zip(&deep).all(|(w, &d)| !self.probe.hits(w[0].y, w[1].y, d))
            };
            if good(r) {
                *x = step(r);
                self.note(x);
                continue;
            }
            let (mut lo, mut hi) = (0.0, r);
            for _ in 0..36 {
                let m = (lo + hi) / 2.0;
                if good(m) { lo = m } else { hi = m }
            }
            let (y, z) = (step(lo), step((hi + 1e-6).min(r)));
            *x = y;
            if !self.insert_blocker(x, &z, &deep) && !self.insert_wall(x, &z) {
                // What cannot go on waits until the others have found their places.
                let Some(n) = z.windows(2).zip(&deep).position(|(w, &d)| w[1].y.t <= w[0].y.t + 1e-9 || self.probe.hits(w[0].y, w[1].y, d)) else {
                    return false;
                };
                let last = x.len() - 1;
                for c in &mut x[n.max(1)..(n + 2).min(last)] {
                    c.held = true;
                }
            }
            self.note(x);
        }
        false
    }

    /// Drops the walls that a contact has left or that it is pulled away from.
    fn release(&self, x: &mut Chain) {
        for n in 1..x.len() - 1 {
            let Some(d) = self.open(&x[n]) else {
                x[n].wall = None;
                continue;
            };
            let b = &self.w().bodies[x[n].body];
            let (v0, v1) = (speed(x[n - 1].y, x[n].y), speed(x[n].y, x[n + 1].y));
            let push = (v0 - v1).dot(b.edges[x[n].edge].e) * d[0] + 0.5 * ((v1 - b.u).len2() - (v0 - b.u).len2()) * d[1];
            if push < 0.0 || !self.at_wall(&x[n]) {
                x[n].wall = None;
            }
        }
    }

    /// `z` is the chain a little further on, where it enters a body. Adds the edge that it crosses.
    fn insert_blocker(&self, x: &mut Chain, z: &Chain, deep: &[f64]) -> bool {
        let w = self.w();
        for n in 0..z.len() - 1 {
            let (a, b) = (z[n].y, z[n + 1].y);
            let mut hit = NONE;
            w.near(a, b, |i| {
                if w.parts[i].cut(a, b, deep[n]).is_some() {
                    hit = w.parts[i].body;
                }
                hit != NONE
            });
            if hit == NONE {
                continue;
            }
            let o = &w.bodies[hit];
            let za = a.q - o.u * a.t;
            let d = b.q - o.u * b.t - za;
            // The edge that is nearest to the segment, not counting its ends.
            let mut best = (1e-3, NONE, 0.0, 0.0);
            for (j, e) in o.edges.iter().enumerate() {
                let (dd, de) = (d.len2(), d.dot(e.e));
                let (c0, c1) = ((e.w - za).dot(d), (e.w - za).dot(e.e));
                let det = dd - de * de + 1e-15;
                let s = ((de * c0 - dd * c1) / det).clamp(0.0, e.len);
                let r = ((e.w + e.e * s - za).dot(d) / dd).clamp(0.0, 1.0);
                let gap = (za + d * r - e.w - e.e * s).len();
                if r > 1e-7 && r < 1.0 - 1e-7 && gap < best.0 {
                    best = (gap, j, r, s);
                }
            }
            if best.1 != NONE {
                let t = x[n].y.t + best.2 * (x[n + 1].y.t - x[n].y.t);
                x.insert(n + 1, self.at(hit, best.1, best.3, t));
                return true;
            }
        }
        false
    }

    /// Whether every corner bends around its obstacle and not away from it: the jump of the velocity must point
    /// between the two faces.
    fn wraps(&self, x: &Chain) -> bool {
        x.windows(3).all(|w| self.wraps_at(w))
    }

    fn wraps_but_at_corners(&self, x: &Chain) -> bool {
        x.windows(3).all(|w| {
            let at_end = || {
                let s = self.along(&w[1]);
                s < END || s > self.w().bodies[w[1].body].edges[w[1].edge].len - END
            };
            self.wraps_at(w) || (w[1].touches() && (at_end() || w[1].wall.is_some()))
        })
    }

    /// How far to shrink the bodies for this side to be free: hardly, or as much as it runs inside of one now.
    fn depth(&self, a: Event, b: Event) -> f64 {
        let (mut free, mut hit) = (-TOUCH, -2.0 * GRAZE);
        if !self.probe.hits(a, b, hit) {
            return hit;
        }
        // Six halvings tell it to a sixtieth, which is less than what the numbers are good for.
        for _ in 0..6 {
            let d = (free + hit) / 2.0;
            if self.probe.hits(a, b, d) { hit = d } else { free = d }
        }
        free
    }

    /// Whether a contact lies between the ends of its edge.
    fn inner(&self, c: &Contact) -> bool {
        let s = self.along(c);
        s > END && s < self.w().bodies[c.body].edges[c.edge].len - END
    }

    fn wraps_at(&self, w: &[Contact]) -> bool {
        if !w[1].touches() {
            return false;
        }
        let e = &self.w().bodies[w[1].body].edges[w[1].edge];
        let j = speed(w[0].y, w[1].y) - speed(w[1].y, w[2].y);
        let m = j.len();
        if m < 1e-12 {
            return true;
        }
        let j = j / m;
        let c = e.n[0].dot(e.n[1]);
        let (a, b, d) = (j.dot(e.n[0]), j.dot(e.n[1]), 1.0 - c * c);
        (a - c * b) / d >= -1e-7 / m - 1e-6 && (b - c * a) / d >= -1e-7 / m - 1e-6
    }

    /// Replaces contacts that are stuck at a corner of a body by the best way over the edges around it.
    fn fan(&mut self, x: &mut Chain) -> bool {
        let mut done = false;
        let mut n = 1;
        while n + 1 < x.len() {
            if !x[n].touches() {
                n += 1;
                continue;
            }
            let i = x[n].body;
            let w = self.w();
            let o = &w.bodies[i];
            let z = x[n].y.q - o.u * x[n].y.t;
            let Some(v) = (0..o.verts.len()).min_by(|&a, &b| (o.verts[a] - z).len2().total_cmp(&(o.verts[b] - z).len2())) else {
                n += 1;
                continue;
            };
            if (o.verts[v] - z).len() > 1e-5 || o.rings[v].len() < 2 {
                n += 1;
                continue;
            }
            // All neighbors at the same corner are replaced together.
            let here = |c: &Contact| c.body == i && (c.y.q - o.u * c.y.t - o.verts[v]).len() < 1e-4;
            let (mut m0, mut m1) = (n, n);
            while m0 > 1 && here(&x[m0 - 1]) {
                m0 -= 1;
            }
            while m1 + 2 < x.len() && here(&x[m1 + 1]) {
                m1 += 1;
            }
            let ring = &o.rings[v];
            let q = ring.len() as isize;
            let mut best = (cost(&x[m0 - 1..m1 + 2]) - 1e-10, None);
            let h = 2e-3f64;
            for st in 0..q {
                for len in 1..q {
                    for sign in [1, -1] {
                        if len == 1 && sign < 0 {
                            continue;
                        }
                        if self.late() {
                            return done;
                        }
                        let mut y = vec![x[m0 - 1]];
                        for k in 0..len {
                            let j = ring[(st + sign * k).rem_euclid(q) as usize];
                            let e = &o.edges[j];
                            let s = if e.ends[0] == v { h.min(e.len) } else { (e.len - h).max(0.0) };
                            y.push(self.at(i, j, s, x[n].y.t + (k as f64 - (len - 1) as f64 / 2.0) * h));
                        }
                        y.push(x[m1 + 1]);
                        if !self.free(&y, -TOUCH) {
                            continue;
                        }
                        let keep = std::mem::replace(&mut self.watch, false);
                        self.newton(&mut y, 12);
                        self.watch = keep;
                        let c = cost(&y);
                        if c < best.0 && self.free(&y, -TOUCH) {
                            best = (c, Some(y));
                        }
                    }
                }
            }
            match best.1 {
                Some(y) => {
                    let m = y.len() - 2;
                    x.splice(m0..=m1, y[1..=m].iter().copied());
                    self.note(x);
                    done = true;
                    n = m0 + m;
                }
                None => n = m1 + 1,
            }
        }
        done
    }

    /// Lifts a corner a little off its place and contracts in the plane that this gives.
    fn lift(&mut self, x: &mut Chain) -> bool {
        let mut done = false;
        let mut n = 1;
        while n + 1 < x.len() {
            // Where the law holds no lift can help.
            if x[n].wall.is_none() && self.holds(&x[n - 1..=n + 1], 1e-7) && self.inner(&x[n]) {
                n += 1;
                continue;
            }
            let (a, y, c) = (x[n - 1].y, x[n].y, x[n + 1].y);
            let mut best = (action(a, y) + action(y, c) - 1e-9, None);
            for h in [0.2, 0.05, 0.01, 1e-3, 1e-4, 1e-5] {
                for d in &self.lifts {
                    // Among many obstacles one of these takes milliseconds.
                    if self.late() {
                        return done;
                    }
                    let z = ev(y.q + *d * h, y.t);
                    if self.probe.hits(a, z, -TOUCH / 2.0) || self.probe.hits(z, c, -TOUCH / 2.0) {
                        continue;
                    }
                    let mut p = vec![Contact::loose(a)];
                    p.extend(self.tight(a, z, c, TOUCH / 2.0));
                    p.push(Contact::loose(c));
                    let v = cost(&p);
                    if v < best.0 && self.free(&p, -TOUCH) {
                        best = (v, Some(p));
                    }
                }
                if best.1.is_some() {
                    break;
                }
            }
            match best.1 {
                Some(p) => {
                    let m = p.len() - 2;
                    x.splice(n..=n, p[1..=m].iter().copied());
                    self.note(x);
                    done = true;
                    n += m;
                }
                None => n += 1,
            }
        }
        done
    }

    /// Takes out loose corners that the path does not need.
    fn drop_loose(&self, x: &mut Chain, grow: f64) {
        let mut n = 1;
        while n + 1 < x.len() {
            if !x[n].touches() && !self.probe.hits(x[n - 1].y, x[n + 1].y, grow) {
                x.remove(n);
            } else {
                n += 1;
            }
        }
    }

    /// The whole algorithm. `warm` skips the first contraction for a path that was tight before a small change.
    pub fn rewire(&mut self, x: &mut Chain, warm: bool) -> Outcome {
        let mut out = Outcome::default();
        self.note(x);
        if !warm {
            self.contract(x, 40, 1e-7, false);
        }
        // The last state that was free: whatever rounding does to the path after it, the work until there is not lost.
        let mut whole: Option<Chain> = None;
        for r in 0..40 {
            if self.over() {
                break;
            }
            out.rounds = r + 1;
            if self.free(x, -TOUCH) {
                whole = Some(x.clone());
            }
            let last = x.len() - 1;
            let mut k = 0;
            // Two contacts that have met are one.
            let mut prev = x[0].y;
            x.retain(|c| {
                k += 1;
                let keep = k == 1 || k == last + 1 || c.y.gap2(prev) > 1e-18;
                if keep {
                    prev = c.y;
                }
                keep
            });
            // They gather where two bodies meet, and hold up all that can move.
            self.drop_loose(x, -2.0 * GRAZE);
            if x.len() == 2 {
                out.taut = !self.probe.hits(x[0].y, x[1].y, -2.0 * GRAZE);
                return out;
            }
            let settled = self.newton(x, 30);
            let before = cost(x);
            if settled && self.wraps(x) {
                out.taut = true;
                break;
            }
            let moved = (!settled && self.fan(x)) || self.lift(x);
            // The faces around a corner say little about ways through it; there it counts that no lift helps.
            if settled && !moved && self.wraps_but_at_corners(x) {
                out.taut = true;
                break;
            }
            self.contract(x, 4, 1e-9, true);
            let gain = before - cost(x);
            // A corner between two bodies can creep on for long. What is left there is not worth the time.
            if (gain < 1e-12 && !moved) || (r > 5 && gain < 2e-6 * before) {
                break;
            }
        }
        if !self.free(x, -TOUCH)
            && let Some(y) = whole
        {
            *x = y;
            out.taut = false;
        }
        self.drop_loose(x, -TOUCH / 2.0);
        let mut g = Vec::new();
        out.gradient = if x[1..x.len() - 1].iter().all(Contact::touches) { self.gradient(x, &mut g) } else { f64::INFINITY };
        out.taut = out.taut || (out.gradient < 1e-7 && self.wraps(x));
        out
    }

    /// The contact of an obstacle nearest to an event, if it is within `tol`.
    pub fn touch(&self, obstacle: usize, y: Event, tol: f64) -> Contact {
        let w = self.w();
        (0..w.bodies.len())
            .filter(|&b| w.bodies[b].obstacle == obstacle && w.bodies[b].t0 <= y.t && y.t <= w.bodies[b].t1)
            .find_map(|b| self.label(b, y, tol))
            .unwrap_or(Contact::loose(y))
    }

    /// The cheapest way around whatever blocks the side from `a` to `c`, over one edge of it or over two.
    fn detour(&self, a: Event, c: Event) -> Option<Chain> {
        let w = self.w();
        let mut hit = Vec::new();
        w.near(a, c, |i| {
            let b = w.parts[i].body;
            if !hit.contains(&b) && w.parts[i].cut(a, c, -2.0 * GRAZE).is_some() {
                hit.push(b);
            }
            false
        });
        hit.sort_unstable();
        let mut best: Option<(f64, Chain)> = None;
        let mut take = |x: Chain| {
            let k = cost(&x);
            if best.as_ref().is_none_or(|b| k < b.0) && self.free(&x, -TOUCH) {
                best = Some((k, x));
            }
        };
        for &b in &hit {
            let over = |a: Event, c: Event, j: usize| self.unfold(a, c, b, j).map(|(s, t)| self.at(b, j, s, t));
            let n = w.bodies[b].edges.len();
            for j in 0..n {
                let Some(y) = over(a, c, j) else { continue };
                take(vec![Contact::loose(a), y, Contact::loose(c)]);
                // The second edge shares a face with the first.
                let f = w.bodies[b].edges[j].f;
                for k in (0..n).filter(|&k| k != j && w.bodies[b].edges[k].f.iter().any(|g| f.contains(g))) {
                    if let Some(z) = over(y.y, c, k) {
                        take(vec![Contact::loose(a), y, z, Contact::loose(c)]);
                    }
                }
            }
        }
        best.map(|b| b.1[1..b.1.len() - 1].to_vec())
    }

    /// Repairs a tight path after some obstacles have changed their motion, by rewiring only the interval that the
    /// change has reached. `stale` marks the contacts that have moved. Returns how many corners were rewired, or
    /// nothing if the path is blocked and no way around was found nearby.
    pub fn interval(&mut self, x: &mut Chain, stale: &dyn Fn(&Contact) -> bool) -> Option<usize> {
        let mut span: Option<(usize, usize)> = None;
        let mut reach = |a: usize, b: usize| span = Some(span.map_or((a, b), |s| (s.0.min(a), s.1.max(b))));
        for (n, c) in x.iter().enumerate().take(x.len() - 1).skip(1) {
            if !c.touches() || stale(c) {
                reach(n, n);
            }
        }
        // Blocked sides from the end to the beginning, so that the numbers of the earlier corners stay.
        for n in (0..x.len() - 1).rev() {
            if self.probe.hits(x[n].y, x[n + 1].y, -2.0 * GRAZE) {
                let way = self.detour(x[n].y, x[n + 1].y)?;
                let m = way.len();
                x.splice(n + 1..n + 1, way);
                span = Some(span.map_or((n + 1, n + m), |s| (s.0.min(n + 1), (s.1 + m).max(n + m))));
            }
        }
        let Some((a, b)) = span else { return Some(0) };
        // One corner more on each side stays where it is.
        let (mut lo, mut hi) = (a - 1, b + 1);
        let limit = 1e-6 * (1.0 + (x[x.len() - 1].y.q - x[0].y.q).len() / (x[x.len() - 1].y.t - x[0].y.t));
        let mut most = 0;
        for _ in 0..64 {
            let mut part = x[lo..=hi].to_vec();
            self.rewire(&mut part, true);
            most = most.max(part.len() - 2);
            let m = part.len();
            x.splice(lo..=hi, part);
            hi = lo + m - 1;
            // The rest of the path is as good as before if the contact law holds where the interval ends.
            let (mut left, mut right) = (false, false);
            if lo > 0 {
                left = !self.holds(&x[lo - 1..=lo + 1], limit);
            }
            if hi + 1 < x.len() {
                right = !self.holds(&x[hi - 1..=hi + 1], limit);
            }
            if !left && !right {
                break;
            }
            lo -= left as usize;
            hi += right as usize;
        }
        Some(most)
    }

    fn holds(&self, w: &[Contact], limit: f64) -> bool {
        w[1].touches() && self.gradient(&w.to_vec(), &mut Vec::new()) < limit && self.wraps_at(w)
    }

    /// Rewires a path of the world, in maps with and without motion, and returns it with its outcome. A path that
    /// got worse, lost its freedom by rounding or needs more speed than there is, is not taken.
    pub fn path(&mut self, p: &[Event]) -> (Vec<Event>, Outcome) {
        let w = self.w();
        let mut q = p.to_vec();
        if !w.moving {
            // The arc length as the time; events that coincide would have no speed.
            q.dedup_by(|b, a| (b.q - a.q).len2() < 1e-24);
            if q.len() < 2 {
                return (p.to_vec(), Outcome { taut: true, ..Default::default() });
            }
            let mut t = 0.0;
            for k in 0..q.len() {
                if k > 0 {
                    t += (q[k].q - q[k - 1].q).len();
                }
                q[k].t = t;
            }
        }
        let mut x = chain_of(&q);
        let out = self.rewire(&mut x, false);
        let mut r = events(&x);
        // The contact law knows no limit of the speed: around the last obstacle in its way a path may have to hurry.
        let free = w.path_free(&r, -TOUCH) && r.windows(2).all(|s| w.reachable(s[0], s[1]));
        if !w.moving {
            r.iter_mut().for_each(|e| e.t = 0.0);
        }
        if free && w.path_cost(&r) <= w.path_cost(p) + 1e-9 { (r, out) } else { (p.to_vec(), Outcome { taut: false, ..out }) }
    }

    /// The same again and again, as long as `more` allows it: a tight path can still have a corner that a longer straight line leaves out.
    pub fn paths(&mut self, p: &[Event], more: &dyn Fn() -> bool) -> (Vec<Event>, Outcome) {
        let w = self.w();
        let (mut q, mut out) = self.path(p);
        while more() {
            let (x, y) = self.path(&q);
            let gain = 1.0 - w.path_cost(&x) / w.path_cost(&q).max(1e-300);
            if gain.is_nan() || gain <= 1e-9 {
                break;
            }
            // A corner that creeps along between two bodies would go on for minutes.
            let creeps = !y.taut && gain < CREEP;
            (q, out) = (x, y);
            if creeps {
                break;
            }
        }
        (q, out)
    }
}

fn speed(a: Event, b: Event) -> V3 {
    (b.q - a.q) * (1.0 / (b.t - a.t))
}
