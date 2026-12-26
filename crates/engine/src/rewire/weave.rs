//! Weaving: a path from one event to another without samples, made of nothing but contacts.
//!
//! The straight way is the first draft. Where a draft runs into an obstacle it gets a contact on one edge of that obstacle, the
//! contacts around it slide to their best places in closed form, and those that bend the wrong way go. A draft leaves out
//! obstacles that it has not met yet, so its cost only rises, and as soon as it reaches that of the best path it is given up.

use super::sides;
use super::taut::{Chain, Contact, Rewirer};
use crate::map::world::{Part, World};
use crate::math::{Event, Rng, V3, action};
use std::collections::HashSet;
use std::sync::OnceLock;

/// How deep a side may run in a body and still count as beside it.
const GRAZE: f64 = 2e-8;

/// Two faces that are this near to each other are one.
const FLUSH: f64 = 1e-7;

/// What a way around an obstacle looks like before it is taken. Nothing here changes if the map is turned, mirrored or scaled, or
/// seen from a moving frame.
pub const LOOK: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub side: V3,
    pub kind: usize,
    pub sees: [f32; LOOK],
}

/// What a try has cost and brought.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub tries: usize,
    pub steps: usize,
    pub whole: usize,
    pub better: usize,
}

/// What of the edges of a body lies in the open, side by side in memory, so that a processor can price several pieces at once.
/// Where another body that moves with this one covers an edge no path can touch it.
#[derive(Default)]
struct Rails {
    /// One end, the direction, and that between the two normals: x, y and z of all pieces one after the other.
    w: [Vec<f64>; 3],
    e: [Vec<f64>; 3],
    m: [Vec<f64>; 3],
    len: Vec<f64>,
    /// When it is open: the first and the last moment.
    t0: Vec<f64>,
    t1: Vec<f64>,
    /// The edge of each piece, and where on it the piece begins.
    edge: Vec<u32>,
    lo: Vec<f64>,
    /// What closes a piece at its beginning and at its end: the normal of the face there, and its velocity seen from the body. Zero
    /// if nothing does.
    wall: [Vec<(V3, V3)>; 2],
    /// Bodies that cover a part of an edge. Together with this one they are one obstacle, and the way around it can lead over
    /// theirs.
    by: Vec<u32>,
    /// The pieces of edge `k` are those from `of[k]` to `of[k + 1]`.
    of: Vec<u32>,
}

/// The rails of the bodies of a map. They are laid when a path first comes near the body: most bodies are never touched.
pub struct Yarn {
    rails: Vec<OnceLock<Rails>>,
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
        Yarn { rails: w.bodies.iter().map(|_| OnceLock::new()).collect() }
    }

    fn of(&self, w: &World, b: usize) -> &Rails {
        self.rails[b].get_or_init(|| Rails::new(w, b))
    }
}

/// The share of a line that a part covers: what lies in it, and what lies on one of its faces. There both bodies together are flat,
/// and no path bends. On an edge of the part a path still can.
fn cover(o: &Part, a: Event, b: Event) -> Option<(f64, f64)> {
    let (za, zb) = (a.q - o.u * a.t, b.q - o.u * b.t);
    let (mut lo, mut hi, mut faces) = (0.0f64, 1.0f64, 0);
    for (p, _) in o.planes.iter().zip(&o.hard) {
        let (f0, f1) = (p.n.dot(za) - p.d, p.n.dot(zb) - p.d);
        if f0.abs() <= FLUSH && f1.abs() <= FLUSH {
            faces += 1;
        } else if f0 >= -FLUSH && f1 >= -FLUSH {
            return None;
        } else if f0 > 0.0 {
            lo = lo.max(f0 / (f0 - f1));
        } else if f1 > 0.0 {
            hi = hi.min(f0 / (f0 - f1));
        }
    }
    let dt = b.t - a.t;
    if dt > 0.0 {
        (lo, hi) = (lo.max((o.t0 - a.t) / dt), hi.min((o.t1 - a.t) / dt));
    } else if a.t < o.t0 || a.t > o.t1 {
        return None;
    }
    (faces < 2 && (lo < hi || dt <= 0.0 && lo <= hi)).then_some((lo, hi))
}

impl Rails {
    fn new(w: &World, i: usize) -> Rails {
        let b = &w.bodies[i];
        let mut r = Rails::default();
        // A moment at which the body is there. What moves with it is where it is now for as long as it is there.
        let t = b.t0.max(0.0);
        let mut cuts: Vec<(f64, f64, usize)> = Vec::new();
        for (k, e) in b.edges.iter().enumerate() {
            r.of.push(r.len.len() as u32);
            // On a flat map the edges stand upright and only their middle counts, so that a piece is one of time. In space it is one
            // of length, for what moves with the body; anything else that crosses an edge is met on the way.
            let flat = w.dim == 2;
            let (p, q) = if flat {
                let m = e.w + e.e * (e.len / 2.0);
                let last = if b.t1.is_finite() { b.t1 } else { w.goal.t.max(t) };
                (Event { q: m + b.u * t, t }, Event { q: m + b.u * last, t: last })
            } else {
                (Event { q: e.w + b.u * t, t }, Event { q: e.w + e.e * e.len + b.u * t, t })
            };
            cuts.clear();
            w.near(p, q, |j| {
                let o = &w.parts[j];
                if o.body == i || !(flat || o.u == b.u && o.t0 <= b.t0 && o.t1 >= b.t1) {
                    return false;
                }
                cuts.extend(cover(o, p, q).map(|c| (c.0, c.1, j)));
                false
            });
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            r.by.extend(cuts.iter().map(|c| w.parts[c.2].body as u32));
            let long = if flat { q.t - p.t } else { e.len };
            // The face of a part through which the edge goes at one of its cuts.
            let face = |j: usize, x: f64| {
                let o = &w.parts[j];
                let z = p.q + (q.q - p.q) * x - o.u * (p.t + (q.t - p.t) * x);
                let n = o.planes.iter().max_by(|a, b| (a.n.dot(z) - a.d).total_cmp(&(b.n.dot(z) - b.d))).map_or(V3::ZERO, |h| h.n);
                (n, o.u - b.u)
            };
            let (mut lo, mut open) = (0.0, (V3::ZERO, V3::ZERO));
            for &(x, y, j) in cuts.iter().chain([&(1.0, 1.0, usize::MAX)]) {
                if (x - lo) * long > 1e-9 || (cuts.is_empty() && long <= 1e-9) {
                    r.edge.push(k as u32);
                    let (from, len) = if flat { (0.0, e.len) } else { (lo * e.len, (x - lo) * e.len) };
                    r.lo.push(from);
                    r.len.push(len);
                    // The ends of a time that nothing cuts are those of the body itself.
                    r.t0.push(if flat && lo > 0.0 { p.t + lo * long } else { b.t0 });
                    r.t1.push(if flat && x < 1.0 { p.t + x * long } else { b.t1 });
                    r.wall[0].push(open);
                    r.wall[1].push(if j == usize::MAX { (V3::ZERO, V3::ZERO) } else { face(j, x) });
                    let (w, m) = (e.w + e.e * from, (e.n[0] + e.n[1]).unit());
                    for c in 0..3 {
                        r.w[c].push(w[c]);
                        r.e[c].push(e.e[c]);
                        r.m[c].push(m[c]);
                    }
                }
                if y > lo && j != usize::MAX {
                    (lo, open) = (y, face(j, y));
                }
            }
        }
        r.of.push(r.len.len() as u32);
        r.by.sort();
        r.by.dedup();
        r
    }

    fn pieces(&self, k: usize) -> std::ops::Range<usize> {
        self.of[k] as usize..self.of[k + 1] as usize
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
    /// How far chance may turn the order in which the ways around an obstacle are tried.
    pub noise: f64,
    /// Chains that wait for their turn, with what they cost and the sides that are free, and the orders that had it.
    open: Vec<(f64, (usize, usize), Chain, f64)>,
    pub near_by: usize,
    pub quick: usize,
    /// Whether the way around a body may lead over those that cover a part of it.
    pub joint: bool,
    /// Whether the network says which way comes first.
    pub wise: bool,
    /// Share of the tries in which it does.
    pub trust: f64,
    /// Whether the way in `guide` only tells which side was the right one.
    pub teach: bool,
    asked: Option<(V3, V3, V3, f64, f64)>,
    /// For each new draft of the last step: its side seen from the side that was hit, and what is known about it.
    pub looks: Vec<Look>,
    /// A free way to follow: what is in the way of a chain is passed on the side on which this one passes it.
    pub guide: Vec<Event>,
    past: HashSet<u64>,
    /// Memory of chains that are not needed any more.
    spare: Vec<Chain>,
    /// Price and place on each edge of the body that is in the way, and the share of the time before it.
    price: Vec<f64>,
    place: Vec<f64>,
    share: Vec<f64>,
    /// From where on they belong to which body.
    owners: Vec<(usize, usize)>,
    /// Where the edges of a body cross a plane, and over which of them a way around it goes.
    cross: Vec<(f64, f64, usize, f64)>,
    round: Vec<(usize, f64, f64)>,
    rows: Vec<Row>,
    old: Chain,
    /// Square of the way from the start to the goal, as a measure of what is small.
    size: f64,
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
            noise: 0.0,
            open: Vec::new(),
            near_by: 2,
            quick: 1,
            guide: Vec::new(),
            joint: true,
            wise: false,
            trust: 0.0,
            teach: false,
            asked: None,
            looks: Vec::new(),
            past: HashSet::new(),
            spare: Vec::new(),
            price: Vec::new(),
            place: Vec::new(),
            share: Vec::new(),
            owners: Vec::new(),
            cross: Vec::new(),
            round: Vec::new(),
            rows: Vec::new(),
            old: Vec::new(),
            size: (r.probe.w.goal.q - r.probe.w.start.q).len2(),
            work: 0.0,
        }
    }

    /// Adds to `price` what a contact on each edge of a body would add to the straight way from `a` to `c`.
    ///
    /// Seen from the body, and with the side after the edge turned into the plane of the side before it, the best way over an edge
    /// is straight. With `p` the point where it crosses, and `x` and `z` the ways from `p` to both ends, it costs
    /// `(|x| |z| + x.z) / T` more than the straight way in space. The motion of the body does not come into it.
    fn appraise(&mut self, a: Event, c: Event, b: usize) {
        let g = self.yarn.of(self.w, b);
        let n = g.len.len();
        let u = self.w.bodies[b].u;
        let a0 = a;
        let (a, c, t) = (a.q - u * a.t, c.q - u * c.t, c.t - a.t);
        let had = self.price.len();
        for v in [&mut self.price, &mut self.place, &mut self.share] {
            v.resize(had + n, 0.0);
        }
        // Slices of one length: then nothing is checked inside the loop.
        let ([wx, wy, wz], [ex, ey, ez], [mx, my, mz]) = (&g.w, &g.e, &g.m);
        let ([wx, wy, wz], [ex, ey, ez], [mx, my, mz]) = ([&wx[..n], &wy[..n], &wz[..n]], [&ex[..n], &ey[..n], &ez[..n]], [&mx[..n], &my[..n], &mz[..n]]);
        let (t0, t1) = (&g.t0[..n], &g.t1[..n]);
        // The times as shares of the whole, a little inside.
        let (from, one, dd) = (a0.t, 1.0 / t, (c - a).len2());
        let (len, price, place, share) = (&g.len[..n], &mut self.price[had..], &mut self.place[had..], &mut self.share[had..]);
        for k in 0..n {
            let (xx, xy, xz) = (a.x - wx[k], a.y - wy[k], a.z - wz[k]);
            let (zx, zy, zz) = (c.x - wx[k], c.y - wy[k], c.z - wz[k]);
            let (sa, sc) = (xx * ex[k] + xy * ey[k] + xz * ez[k], zx * ex[k] + zy * ey[k] + zz * ez[k]);
            let (aa, cc) = (xx * xx + xy * xy + xz * xz, zx * zx + zy * zy + zz * zz);
            // Distances from the line of the edge.
            let (da, dc) = ((aa - sa * sa).max(0.0).sqrt(), (cc - sc * sc).max(0.0).sqrt());
            let s = (sa + (sc - sa) * (da / (da + dc + 1e-300))).max(0.0).min(len[k]);
            // Distances from the point itself.
            let (ra, rc) = ((aa - 2.0 * s * sa + s * s).max(0.0).sqrt(), (cc - 2.0 * s * sc + s * s).max(0.0).sqrt());
            // The best moment is that of a constant speed, if the edge is open then.
            let h = (ra / (ra + rc + 1e-300)).max((t0[k] - from) * one).min((t1[k] - from) * one);
            let more = 0.5 * (ra * ra / h + rc * rc / (1.0 - h) - dd) * one;
            // Whether the way bends around the body there, and not away from it.
            let turn = (xx * mx[k] + xy * my[k] + xz * mz[k]) * (1.0 - h) + (zx * mx[k] + zy * my[k] + zz * mz[k]) * h;
            let good = (turn < 0.0) & (ra > 1e-9) & (rc > 1e-9) & (h > 0.0) & (h < 1.0);
            price[k] = if good { more.max(1e-12) } else { f64::INFINITY };
            place[k] = s;
            share[k] = h;
        }
    }

    /// A contact on a piece of an edge.
    #[inline]
    fn on(&self, b: usize, j: usize, s: f64, t: f64) -> Contact {
        let g = self.yarn.of(self.w, b);
        Contact { piece: j as u32, ..self.r.at(b, g.edge[j] as usize, g.lo[j] + s, t) }
    }

    /// The part that a side runs into first.
    fn first(&self, a: Event, b: Event) -> Option<(usize, f64)> {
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
        (best.1 != usize::MAX).then_some((best.1, best.0))
    }

    /// The best place for a contact on a piece of an edge between two events: what it adds to the straight way, the place, the
    /// time, and whether the way bends around the body there. The same as in `appraise`, for one piece.
    fn over(&self, a: Event, c: Event, b: usize, j: usize) -> (f64, f64, f64, bool) {
        let g = self.yarn.of(self.w, b);
        let u = self.w.bodies[b].u;
        let (w, e, m) = (crate::math::v3(g.w[0][j], g.w[1][j], g.w[2][j]), crate::math::v3(g.e[0][j], g.e[1][j], g.e[2][j]), crate::math::v3(g.m[0][j], g.m[1][j], g.m[2][j]));
        let (x, z, t) = (a.q - u * a.t - w, c.q - u * c.t - w, c.t - a.t);
        let (sa, sc) = (x.dot(e), z.dot(e));
        let (da, dc) = ((x.len2() - sa * sa).max(0.0).sqrt(), (z.len2() - sc * sc).max(0.0).sqrt());
        let s = (sa + (sc - sa) * (da / (da + dc + 1e-300))).max(0.0).min(g.len[j]);
        let (x, z) = (x - e * s, z - e * s);
        let (ra, rc) = (x.len(), z.len());
        let h = (ra / (ra + rc + 1e-300)).max((g.t0[j] - a.t) / t).min((g.t1[j] - a.t) / t);
        let more = 0.5 * (ra * ra / h + rc * rc / (1.0 - h) - (z - x).len2()) / t;
        // How the cost would grow if the contact moved: a body only pushes, so it has to grow away from it.
        let mut push = -(x * (1.0 - h) + z * h);
        // What closes the piece where the contact is pushes as well, as hard as it takes to hold it there.
        let flat = self.w.dim == 2;
        let (first, last) = if flat { (a.t + t * h <= g.t0[j], a.t + t * h >= g.t1[j]) } else { (s <= 0.0, s >= g.len[j]) };
        for (side, _) in [first, last].iter().enumerate().filter(|x| *x.1) {
            let (n, v) = g.wall[side][j];
            // Along the edge, or in time.
            let (force, lever) = if flat { (0.5 * (rc * rc / (1.0 - h) * h - ra * ra / h * (1.0 - h)) / t, -n.dot(v)) } else { (push.dot(e), n.dot(e)) };
            if n != V3::ZERO && force * lever > 0.0 {
                push = push - n * (force / lever);
            }
        }
        (more, s, a.t + t * h, push.dot(m) > 0.0 && ra > 1e-12 && rc > 1e-12 && h > 0.0 && h < 1.0)
    }

    /// The tightest way from `a` to `c` around a convex part of a body in the half of a plane that runs through both and looks to
    /// `y`. Leaves the edges over which it goes in `round`, with the place on each and the time.
    fn wrap(&mut self, a: Event, c: Event, part: usize, y: V3) -> bool {
        let o = &self.w.parts[part];
        let b = o.body;
        let body = &self.w.bodies[b];
        let whole = body.parts.len() == 1;
        let g = self.yarn.of(self.w, b);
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
                // Where something covers the edge the way goes to the nearest place that is open.
                let off = |j: usize| (g.lo[j] - s).max(s - g.lo[j] - g.len[j]).max(0.0);
                if let Some(j) = g.pieces(k).min_by(|&i, &j| off(i).total_cmp(&off(j))) {
                    self.cross.push((p.dot(d), v, j, (s - g.lo[j]).clamp(0.0, g.len[j])));
                }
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
        // Two edges of one body met in a point where they come together: one of them is enough, and the pair would only hold up all
        // the others.
        let e = &x[n + 1];
        if e.body == x[n].body && (e.y.q - x[n].y.q).len2() < 1e-12 * self.size {
            return true;
        }
        let (a, c) = (x[n - 1].y, x[n + 1].y);
        let (b, k, i) = (x[n].body, x[n].edge, x[n].piece as usize);
        let body = &self.w.bodies[b];
        let g = self.yarn.of(self.w, b);
        let mut best = (self.over(a, c, b, i), i);
        if !best.0.3 {
            return true;
        }
        // Where its edge ends the way may be shorter over another edge that ends there too.
        if self.w.dim == 3 && (best.0.1 <= 0.0 || best.0.1 >= g.len[i]) {
            let far = best.0.1 > 0.0;
            let open = if far { g.lo[i] + g.len[i] >= body.edges[k].len } else { g.lo[i] <= 0.0 };
            let v = body.edges[k].ends[far as usize];
            if open && v != usize::MAX {
                for &k in body.rings[v].iter().filter(|&&j| j != k) {
                    for j in g.pieces(k) {
                        let o = self.over(a, c, b, j);
                        if o.3 && o.0 < best.0.0 * (1.0 - 1e-9) {
                            best = (o, j);
                        }
                    }
                }
            }
        }
        let ((_, s, t, _), j) = best;
        if !(t > a.t && t < c.t) {
            return true;
        }
        x[n] = Contact { from: x[n].from, ..self.on(b, j, s, t) };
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
                let g = self.yarn.of(w, c.body);
                let (s, len) = (self.r.along(c) - g.lo[c.piece as usize], g.len[c.piece as usize]);
                if (s <= 0.0 && r.g[0] > 0.0) || (s >= len && r.g[0] < 0.0) || w.dim == 2 {
                    (r.d[0], r.d[1], r.g[0], r.o[0], r.o[1]) = (1.0, 0.0, 0.0, 0.0, 0.0);
                    r.y[0] = 1.0;
                }
                // The same for the end of the time in which it is open.
                let (t0, t1) = (g.t0[c.piece as usize], g.t1[c.piece as usize]);
                if (c.y.t <= t0 && r.g[1] > 0.0) || (c.y.t >= t1 && r.g[1] < 0.0) {
                    (r.d[2], r.d[1], r.g[1], r.o[2], r.o[3]) = (1.0, 0.0, 0.0, 0.0, 0.0);
                    r.y[1] = 1.0;
                }
                r.d[0] += 1e-13 * (r.d[0] + r.d[2]);
                r.d[2] += 1e-13 * (r.d[0] + r.d[2]);
            }
            // The one after a contact that stays is not tied to it either.
            for m in 1..k {
                if self.rows[m].y[0] == 1.0 {
                    (self.rows[m - 1].o[0], self.rows[m - 1].o[2]) = (0.0, 0.0);
                }
                if self.rows[m].y[1] == 1.0 {
                    (self.rows[m - 1].o[1], self.rows[m - 1].o[3]) = (0.0, 0.0);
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
                    let y = self.rows[m].y;
                    let g = self.yarn.of(w, c.body);
                    let (lo, len, t0, t1) = (g.lo[c.piece as usize], g.len[c.piece as usize], g.t0[c.piece as usize], g.t1[c.piece as usize]);
                    let s = (self.r.along(&c) - lo + far * y[0]).clamp(0.0, len);
                    x[from + m] = Contact { from: c.from, ..self.on(c.body, c.piece as usize, s, (c.y.t + far * y[1]).clamp(t0, t1)) };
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
    fn branch(&mut self, x: &mut Chain, mut n: usize, limit: f64, rng: &mut Rng) -> bool {
        let mut full = false;
        let mut rounds = 0;
        let (part, share) = loop {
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
            rounds += 1;
            if rounds > 8 {
                return false;
            }
            (n, full) = (0, true);
        };
        let b = self.w.parts[part].body;
        let body = &self.w.bodies[b];
        self.tally.steps += 1;
        self.looks.clear();
        let was = cost(x);
        // The contact at the end of this side may itself have slid into the body. Then the way around can also come after it, or in
        // its place.
        let deep = n + 2 < x.len() && self.w.parts[part].holds(x[n + 1].y, -GRAZE);
        for (p, q) in [(n, n + 1), (n + 1, n + 2), (n, n + 2)].into_iter().take(if deep { 3 } else { 1 }) {
            let (a, c) = (x[p].y, x[q].y);
            self.work += 1.0 + self.w.bodies[b].edges.len() as f64 / 16.0;
            [&mut self.price, &mut self.place, &mut self.share].into_iter().for_each(|v| v.clear());
            self.owners.clear();
            // The body itself, and those that it is one with.
            let by = &self.yarn.of(self.w, b).by;
            let by = if self.joint { &by[..] } else { &[] };
            for o in [b].into_iter().chain(by.iter().map(|&o| o as usize)) {
                let g = self.yarn.of(self.w, o);
                let from = self.price.len();
                self.appraise(a, c, o);
                self.owners.push((from, o));
                // The edges at which the side begins or ends do not lead around the body.
                for q in [&x[p], &x[q]] {
                    if q.body == o {
                        g.pieces(q.edge).for_each(|j| self.price[from + j] = f64::INFINITY);
                    }
                }
            }
            let (za, d) = (a.q - body.u * a.t, (c.q - body.u * c.t - a.q + body.u * a.t).unit());
            if !self.guide.is_empty() && !self.teach {
                // Where the way that is followed goes past the place of the hit, seen from the body.
                let (from, to) = (x[p].from, x[q].from);
                let at = if (p, q) == (n, n + 1) { za + d * ((c.q - body.u * c.t - za).dot(d) * share) } else { x[n + 1].y.q - body.u * x[n + 1].y.t };
                if let Some((y, when)) = self.beside(at, d, body.u, from, to)
                    && self.wrap(a, c, part, y - za)
                    && self.child(x, (p, q), b, when, was, None)
                {
                    continue;
                }
            }
            if self.teach && (p, q) == (n, n + 1) {
                self.asked = Some((za + d * ((c.q - body.u * c.t - za).dot(d) * share), d, body.u, x[p].from, x[q].from));
            }
            let mut sides: [V3; 8] = [V3::ZERO; 8];
            // The cheapest edge on each side.
            let mut m = 0;
            while m < self.look.min(8) {
                let (k, least) = self.price.iter().enumerate().fold((0, f64::INFINITY), |m, (k, &p)| if p < m.1 { (k, p) } else { m });
                if least == f64::INFINITY {
                    break;
                }
                self.price[k] = f64::INFINITY;
                let &(from, o) = self.owners.iter().rev().find(|o| o.0 <= k).unwrap();
                let (g, j) = (self.yarn.of(self.w, o), k - from);
                let y = crate::math::v3(g.w[0][j], g.w[1][j], g.w[2][j]) + crate::math::v3(g.e[0][j], g.e[1][j], g.e[2][j]) * self.place[k] - za;
                let side = (y - d * y.dot(d)).unit();
                if self.w.dim == 3 && sides[..m].iter().any(|s| s.dot(side) > self.near) {
                    continue;
                }
                sides[m] = side;
                m += 1;
                // The convex piece on which the edge lies.
                let over = if o == b {
                    part
                } else {
                    let far = |p: usize| self.w.parts[p].planes.iter().map(|h| h.n.dot(y + za) - h.d).fold(f64::NEG_INFINITY, f64::max);
                    self.w.bodies[o].parts.clone().min_by(|&p, &q| far(p).total_cmp(&far(q))).unwrap_or(part)
                };
                if self.w.dim == 2 || !self.wrap(a, c, over, y) {
                    self.round.clear();
                    self.round.push((j, self.place[k], a.t + (c.t - a.t) * self.share[k]));
                }
                let when = 0.5 * (x[p].from + x[q].from);
                if self.child(x, (p, q), o, when, was, Some(&mut *rng)) && (self.wise || self.teach) {
                    let (now, (first, last), z, _) = self.open.last().unwrap();
                    let more = (now - was).max(1e-12);
                    let slack = if limit.is_finite() { limit - was } else { cost(&[x[0], x[x.len() - 1]]) }.max(1e-12);
                    let ln = |v: f64| (libm::log(v.max(1e-9)) / 4.0) as f32;
                    let last = (*last).min(z.len() - 1);
                    let ways = first - 1..last;
                    let shut = ways.clone().filter(|&k| self.first(z[k].y, z[k + 1].y).is_some()).count();
                    let len = (x[q].y.q - x[p].y.q).len();
                    let whole = (x[x.len() - 1].y.q - x[0].y.q).len();
                    let y = z[*first.min(&(z.len() - 2))].y;
                    let bend = ((y.q - x[p].y.q).unit()).dot((x[q].y.q - y.q).unit());
                    self.looks.push(Look {
                        side,
                        kind: (p != n) as usize + 2 * (q != n + 1) as usize,
                        sees: [
                            ln(more / slack),
                            ln(slack / was.max(1e-12)),
                            (last - first) as f32 / 4.0,
                            shut as f32 / ways.len().max(1) as f32,
                            (x[p].body == b) as u8 as f32,
                            (x[q].body == b) as u8 as f32,
                            share as f32,
                            ln(len / whole.max(1e-9)),
                            (p != n) as u8 as f32,
                            (q != n + 1) as u8 as f32,
                            bend as f32,
                            (x.len() + (last - first)).saturating_sub(z.len()) as f32 / 2.0,
                        ],
                    });
                }
            }
        }
        true
    }

    /// Where the way that is followed crosses the plane through `at` with the normal `d` between two of its moments, seen from a
    /// body with the velocity `u`, and when.
    fn beside(&self, at: V3, d: V3, u: V3, from: f64, to: f64) -> Option<(V3, f64)> {
        let g = &self.guide;
        let on = |t: f64| {
            let k = g.partition_point(|e| e.t <= t).clamp(1, g.len() - 1);
            let (a, b) = (g[k - 1], g[k]);
            a.q + (b.q - a.q) * ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0) - u * t
        };
        let (mut p, mut t) = (on(from), from);
        for e in g.iter().filter(|e| e.t > from && e.t < to).copied().chain([Event { q: V3::ZERO, t: to }]) {
            let q = on(e.t);
            let (a, b) = ((p - at).dot(d), (q - at).dot(d));
            if a <= 0.0 && b > 0.0 {
                let k = a / (a - b);
                return Some((p + (q - p) * k, t + (e.t - t) * k));
            }
            (p, t) = (q, e.t);
        }
        None
    }

    /// Puts the contacts in `round` between two others of a chain, lets what is next to them move, and hands in the result.
    fn child(&mut self, x: &Chain, (p, q): (usize, usize), b: usize, when: f64, was: f64, rng: Option<&mut Rng>) -> bool {
        let g = self.yarn.of(self.w, b);
        // A way around at a time at which an edge is covered waits until it is open, or hurries.
        for r in &mut self.round {
            r.2 = r.2.clamp(g.t0[r.0], g.t1[r.0]);
        }
        // On its way around a body a tight path passes no edge twice.
        let before = x[..=p].iter().rev().take_while(|c| c.body == b);
        if before.chain(x[q..].iter().take_while(|c| c.body == b)).any(|c| self.round.iter().any(|r| r.0 == c.piece as usize)) {
            return false;
        }
        let mut last = x[p].y.t;
        if self.round.iter().any(|r| !(r.2 > std::mem::replace(&mut last, r.2))) || !(x[q].y.t > last) {
            return false;
        }
        if self.round.iter().any(|&(k, s, t)| !self.w.inside(self.on(b, k, s, t).y.q, 1e-9)) {
            return false;
        }
        let mut z = self.spare.pop().unwrap_or_default();
        z.clear();
        z.extend_from_slice(&x[..=p]);
        z.extend(self.round.iter().map(|&(k, s, t)| Contact { from: when, ..self.on(b, k, s, t) }));
        z.extend_from_slice(&x[q..]);
        let (first, last) = (p + 1, p + 1 + self.round.len());
        // Only what is next to it moves for now: that is enough to tell which way comes first.
        let near = self.near_by;
        let (from, to) = (first.saturating_sub(near).max(1), (last + near).min(z.len() - 1));
        let had = z.len();
        self.settle(&mut z, from, to, self.quick, f64::INFINITY);
        self.work += 2.0;
        let now = cost(&z);
        if !self.past.insert(name(&z)) {
            self.spare.push(z);
            return false;
        }
        let key = match rng {
            Some(rng) if self.noise > 0.0 => was + (now - was).max(1e-12) * libm::exp(self.noise * (rng.unit() + rng.unit() + rng.unit() - 1.5) * 2.0),
            _ => now,
        };
        self.open.push((now, (first, (last + z.len()).saturating_sub(had)), z, key));
        true
    }

    /// Follows the way `best` from the draft `x` on, and hands to `tell` at every step what was to be chosen from and which of it
    /// passes the obstacle on the side on which `best` does.
    pub fn teach(&mut self, best: &Chain, x: &Chain, limit: f64, rng: &mut Rng, mut tell: impl FnMut(&[Look], &[f64], usize)) -> bool {
        self.guide.clear();
        self.guide.extend(best.iter().map(|c| c.y));
        self.teach = true;
        self.past.clear();
        let mut x = x.clone();
        let (mut first, mut last) = (1usize, 1usize);
        let mut good = false;
        for _ in 0..60 {
            let (from, to) = (first.saturating_sub(self.wide).max(1), (last + self.wide).min(x.len() - 1));
            self.settle(&mut x, from, to, 3, f64::INFINITY);
            self.spare.extend(self.open.drain(..).map(|o| o.2));
            self.looks.clear();
            // Where the side that will be hit goes past the obstacle on the way to follow.
            let n = from - 1;
            if !self.branch(&mut x, n, limit, rng) {
                good = cost(&x) <= cost(best) * (1.0 + 1e-6);
                break;
            }
            let Some((at, d, u, a, b)) = self.asked else { break };
            let Some((y, when)) = self.beside(at, d, u, a, b) else { break };
            let y = y - at;
            let y = (y - d * y.dot(d)).unit();
            let Some(pick) = (0..self.looks.len()).max_by(|&i, &j| self.looks[i].side.dot(y).total_cmp(&self.looks[j].side.dot(y))) else { break };
            if self.looks[pick].side.dot(y) < 0.3 {
                break;
            }
            let costs: Vec<f64> = self.open.iter().map(|o| o.0).collect();
            if self.looks.iter().all(|l| l.kind == 0) && self.looks.len() > 1 {
                tell(&self.looks, &costs, pick);
            }
            let (_, at, z, _) = self.open.swap_remove(pick);
            ((first, last), x) = (at, z);
            let end = last.min(x.len() - 1);
            for c in &mut x[first.min(end)..end] {
                c.from = when;
            }
        }
        self.guide.clear();
        self.teach = false;
        good
    }

    /// Tells every contact of a chain from outside on which piece of its edge it is.
    pub fn place_on(&self, x: &mut Chain) {
        for c in x.iter_mut().filter(|c| c.touches()) {
            let g = self.yarn.of(self.w, c.body);
            let s = self.r.along(c);
            let off = |j: usize| (g.lo[j] - s).max(s - g.lo[j] - g.len[j]).max(0.0) + (g.t0[j] - c.y.t).max(c.y.t - g.t1[j]).max(0.0);
            match g.pieces(c.edge).min_by(|&i, &j| off(i).total_cmp(&off(j))) {
                Some(j) => c.piece = j as u32,
                None => c.body = usize::MAX,
            }
        }
    }

    /// Mends a free chain that is not tight: everything moves to its place, and what gets in the way is passed on the side on which
    /// the chain passes it now.
    pub fn follow(&mut self, x: &Chain, most: usize, rng: &mut Rng) -> Option<Chain> {
        self.guide.clear();
        self.guide.extend(x.iter().map(|c| c.y));
        let mut y: Chain = x.iter().map(|c| Contact { from: c.y.t, ..*c }).collect();
        self.place_on(&mut y);
        let (z, _) = self.explore(&y, f64::INFINITY, most, rng);
        self.guide.clear();
        z
    }

    /// Draws how the next try looks for ways around: no one way is best on every map.
    pub fn dress(&mut self, rng: &mut Rng) {
        self.wide = [2, 3, 4, 6][rng.below(4)];
        self.look = [2, 3, 5, 8][rng.below(4)];
        self.near = [0.4, 0.7, 0.85][rng.below(3)];
        self.noise = [0.0, 0.5, 1.5][rng.below(3)];
        self.near_by = 1 + rng.below(2);
        self.joint = rng.unit() < 0.4;
        self.wise = rng.unit() < self.trust;
    }

    /// The best free chain that costs less than `limit` among those that come from `x` by going around what is in the way, one
    /// obstacle after the other. Looks at no more than `most` chains, and says whether these were all.
    pub fn explore(&mut self, x: &Chain, limit: f64, most: usize, rng: &mut Rng) -> (Option<Chain>, bool) {
        self.tally.tries += 1;
        self.past.clear();
        self.spare.extend(self.open.drain(..).map(|o| o.2));
        let mut best: Option<Chain> = None;
        let mut limit = limit;
        let mut z = self.spare.pop().unwrap_or_default();
        z.clear();
        z.extend_from_slice(x);
        let mut next = Some((0.0, (1usize, 1usize), z, 0.0));
        for _ in 0..most {
            let Some((_, (first, last), mut x, _)) = next else { return (best, true) };
            let (from, to) = (first.saturating_sub(self.wide).max(1), (last + self.wide).min(x.len() - 1));
            let n = from - 1;
            let alive = self.settle(&mut x, from, to, 3, limit) && cost(&x) < limit;
            if alive {
                let had = self.open.len();
                if self.branch(&mut x, n, limit, rng) {
                    // The most likely of them comes next.
                    if self.wise && self.looks.len() == self.open.len() - had && self.looks.len() > 1 {
                        let m = self.looks.len();
                        let mut sees = [[0.0; LOOK]; sides::MOST];
                        let mut say = [0.0; sides::MOST];
                        if m <= sides::MOST {
                            sees.iter_mut().zip(&self.looks).for_each(|(s, l)| *s = l.sees);
                            if sides::weigh(&sees[..m], &mut say[..m]) {
                                for (o, s) in self.open[had..].iter_mut().zip(&say) {
                                    // With noise of this law a way comes first as often as the network believes in it.
                                    o.3 = -(*s as f64) + self.noise * libm::log(-libm::log(rng.unit().max(1e-300)));
                                }
                            }
                        }
                    }
                    self.open[had..].sort_by(|a, b| b.3.total_cmp(&a.3));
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

/// A path of the pool.
#[derive(Clone, Debug)]
pub struct Strand {
    pub cost: f64,
    pub x: Chain,
    /// Whether everything on it is in its place: only then is a stretch of it worth a try.
    pub woven: bool,
    /// Whether it went through the full rewiring.
    pub tight: bool,
}

/// How a loom divides its tries, for trials.
#[derive(Clone, Debug)]
pub struct Mix {
    /// Steps of a try of length one.
    pub unit: usize,
    /// Share of tries from nothing.
    pub whole: f64,
    /// Chance that a stretch takes in one more obstacle.
    pub span: f64,
    /// Paths that are kept.
    pub pool: usize,
}

/// Several paths that get better side by side: a stretch of one is taken out and woven anew, and now and then one is woven from
/// nothing.
pub struct Loom {
    pub rng: Rng,
    pub mix: Mix,
    /// The best path first.
    pub pool: Vec<Strand>,
    /// Tries of each kind so far, for their lengths.
    count: [u64; 2],
    pub line: Chain,
    /// Checks that went into the full rewiring of paths that were not woven.
    pub spent: u64,
    /// What each kind of try has brought.
    pub won: [usize; 2],
}

impl Loom {
    pub fn new(line: Chain, seed: u64) -> Loom {
        let mix = Mix { unit: 10, whole: 0.1, span: 0.5, pool: 8 };
        Loom { rng: Rng::new(seed), mix, pool: Vec::new(), count: [0; 2], line, spent: 0, won: [0; 2] }
    }

    pub fn best(&self) -> f64 {
        self.pool.first().map_or(f64::INFINITY, |p| p.cost)
    }

    /// Takes a free path into the pool. True if it is the best one.
    pub fn offer(&mut self, x: Chain, woven: bool, tight: bool) -> bool {
        let c = cost(&x);
        if let Some(p) = self.pool.iter_mut().find(|p| (p.cost - c).abs() <= 1e-9 * c) {
            p.tight |= tight;
            p.woven |= woven;
            return false;
        }
        let at = self.pool.partition_point(|p| p.cost < c);
        self.pool.insert(at, Strand { cost: c, x, woven, tight });
        self.pool.truncate(self.mix.pool);
        at == 0
    }

    /// One try. True if there is a new best path.
    pub fn turn(&mut self, v: &mut Weaver) -> bool {
        let rng = &mut self.rng;
        v.dress(rng);
        let best = self.pool.first().map_or(f64::INFINITY, |p| p.cost);
        let n = self.pool.len();
        let (kind, from, x, limit);
        // The better a path the more often it is taken up.
        let ripe = self.pool.iter().filter(|p| p.woven).count();
        let a = ((rng.unit() * rng.unit()) * ripe as f64) as usize;
        let a = self.pool.iter().enumerate().filter(|p| p.1.woven).nth(a).map(|p| p.0);
        if a.is_none() || rng.unit() < self.mix.whole {
            // From nothing: the limit is drawn over all scales, for a tight one keeps the search near the straight way.
            let floor = cost(&self.line);
            (kind, from) = (0, None);
            x = self.line.clone();
            limit = (floor * (1.0 + libm::exp(rng.unit() * 8.0 - 5.0))).min(self.pool.last().map_or(f64::INFINITY, |p| if n < self.mix.pool { best * 1.5 } else { p.cost }));
        } else {
            let a = a.unwrap_or(0);
            let g = groups(&self.pool[a].x);
            let mut span = 1;
            while span + 1 < g.len() && rng.unit() < self.mix.span {
                span += 1;
            }
            let mut y = self.pool[a].x.clone();
            if g.len() > 1 {
                let k = rng.below(g.len() - span);
                y.drain(g[k]..g[k + span]);
            }
            (kind, from, x) = (1, Some(a), y);
            limit = self.pool[a].cost;
        }
        self.count[kind] += 1;
        let steps = self.mix.unit * luby(self.count[kind]) as usize;
        let (Some(x), _) = v.explore(&x, limit * (1.0 - 1e-9), steps, &mut self.rng) else { return false };
        // The new path takes the place of the one it came from.
        if let Some(a) = from {
            self.pool.remove(a);
        }
        self.offer(x, true, false);
        let better = self.best() < best * (1.0 - 1e-9);
        self.won[kind] += better as usize;
        better
    }
}

/// The Luby sequence 1 1 2 1 1 2 4 ...: tries of these lengths are within a logarithm of the best plan of tries, whatever the
/// law of the length that a try needs.
pub fn luby(mut n: u64) -> u64 {
    // `n` counts from one.
    loop {
        let k = 64 - n.leading_zeros();
        if n == (1 << k) - 1 {
            return 1 << (k - 1);
        }
        n -= (1 << (k - 1)) - 1;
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
