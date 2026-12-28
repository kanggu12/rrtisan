//! Weaving: a path from one event to another without samples, made of nothing but contacts.
//!
//! The straight way is the first draft. Where a draft runs into an obstacle it gets contacts on a few edges of that obstacle, one
//! new draft for every way around it. The contacts nearby slide to their best places in closed form, and those that bend the wrong
//! way go. A draft leaves out obstacles that it has not met yet, so its cost rises with every one that it meets, and as soon as it
//! reaches that of the best path it is given up. (Now and then a contact goes and it falls a little. So this is no proof, only a
//! good guide.) What is left when nothing is in the way any more is a path that bends only where it touches.
//!
//! The same steps mend a loose path from elsewhere: whatever gets in the way while its corners move is passed on the side on which
//! the loose path passes it.

use super::arcs::Turn;
use super::rails::Yarn;
use super::sides::{self, LOOK};
use super::taut::{Chain, Contact, Rewirer};
use crate::map::world::World;
use crate::math::{Event, Rng, V3, action, v3};
use std::collections::HashSet;

/// How deep a side may run in a body and still count as beside it.
const GRAZE: f64 = 2e-8;

/// Ways around an obstacle at most, and convex steps until a draft is whole. More than these are never needed on a map that makes
/// sense; they only keep rounding from going on forever.
const WAYS: usize = 8;
const ROUNDS: usize = 8;

/// A measure of the work: looking at an obstacle with few edges is one, and this is what the network takes.
const THINK: f64 = 3.0;

/// How a try looks for ways around.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// So many contacts on each side of a new one move with it when its draft has its turn.
    pub wide: usize,
    /// And so many before that, when it is only about what the draft may cost.
    pub close: usize,
    /// So many ways around an obstacle are tried.
    pub look: usize,
    /// Two ways whose directions have a greater cosine than this count as one.
    pub near: f64,
    /// How far chance may turn the order in which the ways around an obstacle are tried.
    pub noise: f64,
    /// Whether the way around a body may lead over those that cover a part of it.
    pub joint: bool,
    /// Whether the network says which way comes first, or what it costs.
    pub wise: bool,
    /// How far below its beginning a search may fall, as a share of the way from there up to the limit. A draft that falls deeper has
    /// lost contacts that nobody wanted to change, and most of the path would have to be found again.
    pub drop: f64,
}

impl Default for Style {
    fn default() -> Style {
        Style { wide: 4, close: 2, look: 5, near: 0.7, noise: 0.0, joint: true, wise: false, drop: f64::INFINITY }
    }
}

impl Style {
    /// Draws how the next try looks for ways: no one style is best on every map. The network has its say in the share `guess` of
    /// the tries.
    pub fn draw(rng: &mut Rng, guess: f64) -> Style {
        Style {
            wide: [3, 4, 6][rng.below(3)],
            look: [3, 5, 8][rng.below(3)],
            near: [0.4, 0.7, 0.85][rng.below(3)],
            noise: [0.0, 0.5, 1.5][rng.below(3)],
            close: 1 + rng.below(2),
            joint: rng.unit() < 0.4,
            wise: rng.unit() < guess,
            drop: f64::INFINITY,
        }
    }
}

/// A chain that waits for its turn.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub x: Chain,
    pub cost: f64,
    /// The contacts from the first up to the second are new.
    new: (usize, usize),
    /// Its place among the drafts that are kept.
    id: usize,
    /// Those with the least key come first.
    key: f64,
    /// Its side of the obstacle, square to the way that was hit, and what the network sees of it.
    pub side: V3,
    pub sees: [f32; LOOK],
}

impl Draft {
    /// Whether it goes around on the side that was hit, and not beside a contact that slid into the body.
    pub fn plain(&self) -> bool {
        self.sees[8] == 0.0 && self.sees[9] == 0.0
    }
}

/// A draft of a search that is kept.
#[derive(Clone, Debug)]
pub struct Node {
    /// The draft that it comes from; the first one comes from itself.
    up: usize,
    pub x: Chain,
    pub cost: f64,
    pub sees: [f32; LOOK],
    /// What was in its way, once it had its turn.
    pub body: Option<usize>,
}

/// One contact in the equations of a Newton step: derivatives for its place and time, and the tie to the next one.
struct Row {
    d: [f64; 3],
    o: [f64; 4],
    g: [f64; 2],
    y: [f64; 2],
}

/// Where a draft was hit.
#[derive(Clone, Copy)]
struct Hit {
    body: usize,
    /// Seen from the body: the place, and the direction of the side.
    at: V3,
    d: V3,
    /// The side lies between these moments of the way that is followed.
    from: f64,
    to: f64,
}

pub struct Weaver<'a, 'b, 'c> {
    r: &'c Rewirer<'a, 'b>,
    w: &'a World,
    yarn: &'c Yarn,
    pub style: Style,
    /// What was done, in units that take about the same time each.
    pub work: f64,
    /// Drafts that had their turn.
    pub steps: usize,
    /// Set to keep the drafts of the last search, and which of them became the path.
    pub watch: bool,
    nodes: Vec<Node>,
    won: usize,
    /// Drafts that wait, the next one last, and the orders of edges that were there already.
    open: Vec<Draft>,
    past: HashSet<u64>,
    /// Those that a draft had at its turn, with what it cost, for contacts may have gone since it was made. And the cost of the first.
    met: HashSet<(u64, u64)>,
    base: f64,
    /// A free way to follow: what is in the way of a chain is passed on the side on which this one passes it.
    guide: Vec<Event>,
    /// Whether this way only tells which side was the right one. And where the last draft was hit.
    judge: bool,
    hit: Option<Hit>,
    /// Memory of chains that are not needed any more.
    spare: Vec<Chain>,
    /// What a contact on each edge of the body in the way adds, its place on the edge, and the share of the time before it. From where
    /// on they belong to which body.
    price: Vec<f64>,
    place: Vec<f64>,
    share: Vec<f64>,
    owners: Vec<(usize, usize)>,
    /// Where the edges of a body cross a plane, and over which of them a way around it goes: the piece, the place and the time.
    cross: Vec<(f64, f64, usize, f64)>,
    round: Vec<(usize, f64, f64)>,
    /// Memory of the Newton steps.
    rows: Vec<Row>,
    old: Chain,
    /// How far the corner of each contact lies from it, for a path whose corners are rounded; empty for any other.
    out: Vec<V3>,
    /// Square of the way from the start to the goal, as a measure of what is small.
    size: f64,
}

impl<'a, 'b, 'c> Weaver<'a, 'b, 'c> {
    pub fn new(r: &'c Rewirer<'a, 'b>, yarn: &'c Yarn) -> Self {
        let w = r.probe.w;
        Weaver {
            r,
            w,
            yarn,
            style: Style::default(),
            work: 0.0,
            steps: 0,
            watch: false,
            nodes: Vec::new(),
            won: 0,
            open: Vec::new(),
            past: HashSet::new(),
            met: HashSet::new(),
            base: f64::INFINITY,
            guide: Vec::new(),
            judge: false,
            hit: None,
            spare: Vec::new(),
            price: Vec::new(),
            place: Vec::new(),
            share: Vec::new(),
            owners: Vec::new(),
            cross: Vec::new(),
            round: Vec::new(),
            rows: Vec::new(),
            old: Vec::new(),
            out: Vec::new(),
            size: (w.goal.q - w.start.q).len2(),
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
        self.r.probe.checks.set(self.r.probe.checks.get() + 1);
        self.w.first(a, b, -GRAZE)
    }

    /// Whether a side runs into anything.
    fn shut(&self, a: Event, b: Event) -> bool {
        self.r.probe.checks.set(self.r.probe.checks.get() + 1);
        self.w.near(a, b, |i| self.w.parts[i].cut(a, b, -GRAZE).is_some())
    }

    /// The best place for a contact on a piece of an edge between two events: what it adds to the straight way, the place, the
    /// time, and whether the way bends around the body there. The same as in `appraise`, for one piece.
    fn over(&self, a: Event, c: Event, b: usize, j: usize) -> (f64, f64, f64, bool) {
        let g = self.yarn.of(self.w, b);
        let u = self.w.bodies[b].u;
        let at = |v: &[Vec<f64>; 3]| v3(v[0][j], v[1][j], v[2][j]);
        let (w, e, m) = (at(&g.w), at(&g.e), at(&g.m));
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
                push -= n * (force / lever);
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
        // The way bends away from the body: nothing holds it here.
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
        // Between its neighbors in time as well, or it has no place there.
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
            for (m, (r, c)) in self.rows.iter_mut().zip(&x[from..to]).enumerate() {
                let g = self.yarn.of(w, c.body);
                // Where its corner is moved out by a way that is square to the edge or not, the contact itself counts.
                let off = self.out.get(m).map_or(0.0, |&o| o.dot(w.bodies[c.body].edges[c.edge].e));
                let (s, len) = (self.r.along(c) - off - g.lo[c.piece as usize], g.len[c.piece as usize]);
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
            // The step has to undo the gradient.
            for r in &mut self.rows {
                r.y = [-r.g[0], -r.g[1]];
            }
            // Down the rows, each freed of the one before it, and back up again.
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
            // On bodies that move the cost is not quadratic, so a step that made it worse is taken shorter.
            let mut good = false;
            for _ in 0..6 {
                for m in 0..k {
                    let c = self.old[m];
                    let y = self.rows[m].y;
                    let g = self.yarn.of(w, c.body);
                    let (lo, len, t0, t1) = (g.lo[c.piece as usize], g.len[c.piece as usize], g.t0[c.piece as usize], g.t1[c.piece as usize]);
                    let out = self.out.get(m).copied();
                    let off = out.map_or(0.0, |o| o.dot(w.bodies[c.body].edges[c.edge].e));
                    let s = (self.r.along(&c) - off - lo + far * y[0]).clamp(0.0, len);
                    x[from + m] = Contact { from: c.from, ..self.on(c.body, c.piece as usize, s, (c.y.t + far * y[1]).clamp(t0, t1)) };
                    if let Some(o) = out {
                        x[from + m].y.q += o;
                    }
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

    /// The first side of a chain from side `n` on that something is in the way of: the side, the part, and the share of the side
    /// before it. Without any the whole chain moves to its place, and if that changed anything all sides are looked at again.
    fn blocked(&mut self, x: &mut Chain, mut n: usize, limit: f64) -> Option<(usize, usize, f64)> {
        let mut whole = false;
        for _ in 0..ROUNDS {
            while n + 1 < x.len() {
                if let Some((part, share)) = self.first(x[n].y, x[n + 1].y) {
                    return Some((n, part, share));
                }
                n += 1;
            }
            let (had, was) = (x.len(), cost(x));
            let end = x.len() - 1;
            self.settle(x, 1, end, 30, limit);
            if whole && x.len() == had && was - cost(x) <= 1e-9 * was {
                return None;
            }
            (n, whole) = (0, true);
        }
        None
    }

    /// All ways to get the first obstacle out of the way of a chain, each a draft of its own. The sides of `x` before `n` are known
    /// to be free. Gives false if nothing was in the way.
    fn branch(&mut self, x: &mut Chain, n: usize, limit: f64, rng: &mut Rng) -> bool {
        let Some((n, part, share)) = self.blocked(x, n, limit) else { return false };
        let b = self.w.parts[part].body;
        let body = &self.w.bodies[b];
        self.steps += 1;
        let was = cost(x);
        // Pulled tight as a whole it may cost more than its new contacts alone had told.
        if was >= limit {
            return true;
        }
        // With a way to follow there is only one draft at a time.
        if self.guide.is_empty() {
            // The same path once more, up to the last digits, has nothing new to say.
            if !self.met.insert((name(x), was.to_bits() >> 24)) {
                return true;
            }
            // The first draft tells where the search begins.
            if self.base == f64::INFINITY {
                self.base = was;
            }
            if was < self.base - self.style.drop * (limit - self.base) {
                return true;
            }
        }
        // The contact at the end of this side may itself have slid into the body. Then the way around can also come after it, or in
        // its place.
        let deep = n + 2 < x.len() && self.w.parts[part].holds(x[n + 1].y, -GRAZE);
        for (p, q) in [(n, n + 1), (n + 1, n + 2), (n, n + 2)].into_iter().take(if deep { 3 } else { 1 }) {
            let (a, c) = (x[p].y, x[q].y);
            self.work += 1.0 + body.edges.len() as f64 / 16.0;
            self.survey(x, (p, q), b);
            // The side as the body sees it.
            let za = a.q - body.u * a.t;
            let way = c.q - body.u * c.t - za;
            let d = way.unit();
            // Where it is hit, for the way that is followed.
            let at = if (p, q) == (n, n + 1) { za + d * (way.dot(d) * share) } else { x[n + 1].y.q - body.u * x[n + 1].y.t };
            let hit = Hit { body: b, at, d, from: x[p].from, to: x[q].from };
            if (p, q) == (n, n + 1) {
                self.hit = Some(hit);
            }
            if !self.judge
                && !self.guide.is_empty()
                && let Some((y, when)) = self.beside(hit)
                && self.wrap(a, c, part, y - za)
                && self.child(x, (p, q), b, when, was, None)
            {
                // One way is enough, the one that the guide takes.
                continue;
            }
            // The cheapest edge on each side.
            let mut sides = [V3::ZERO; WAYS];
            let mut m = 0;
            while m < self.style.look.min(WAYS) {
                let (k, least) = self.price.iter().enumerate().fold((0, f64::INFINITY), |m, (k, &p)| if p < m.1 { (k, p) } else { m });
                if least == f64::INFINITY {
                    break;
                }
                // It is not asked for again.
                self.price[k] = f64::INFINITY;
                let &(from, o) = self.owners.iter().rfind(|o| o.0 <= k).unwrap_or(&(0, b));
                let (g, j) = (self.yarn.of(self.w, o), k - from);
                let y = v3(g.w[0][j], g.w[1][j], g.w[2][j]) + v3(g.e[0][j], g.e[1][j], g.e[2][j]) * self.place[k] - za;
                let side = (y - d * y.dot(d)).unit();
                // In space many edges lead past the same side; in the plane there are only two sides, but corners behind each other.
                if self.w.dim == 3 && sides[..m].iter().any(|s| s.dot(side) > self.style.near) {
                    continue;
                }
                sides[m] = side;
                m += 1;
                // The way in the plane through this place over the convex part on which it lies, or just over the edge.
                let over = if o == b { part } else { self.part_at(o, y + za).unwrap_or(part) };
                if self.w.dim == 2 || !self.wrap(a, c, over, y) {
                    self.round.clear();
                    self.round.push((j, self.place[k], a.t + (c.t - a.t) * self.share[k]));
                }
                let when = 0.5 * (x[p].from + x[q].from);
                if self.child(x, (p, q), o, when, was, Some(&mut *rng)) && (self.style.wise || self.judge || self.watch) {
                    self.look(x, n, (p, q), b, share, was, limit, side);
                }
            }
        }
        true
    }

    /// Prices all edges over which the way from contact `p` to contact `q` of a chain can go around a body, and around those that are
    /// one with it.
    fn survey(&mut self, x: &Chain, (p, q): (usize, usize), b: usize) {
        [&mut self.price, &mut self.place, &mut self.share].into_iter().for_each(|v| v.clear());
        self.owners.clear();
        let by = &self.yarn.of(self.w, b).by;
        let by = if self.style.joint { &by[..] } else { &[] };
        for o in [b].into_iter().chain(by.iter().map(|&o| o as usize)) {
            let from = self.price.len();
            self.appraise(x[p].y, x[q].y, o);
            self.owners.push((from, o));
            // The edges at which the side begins or ends do not lead around the body.
            let g = self.yarn.of(self.w, o);
            for c in [&x[p], &x[q]].into_iter().filter(|c| c.body == o) {
                g.pieces(c.edge).for_each(|j| self.price[from + j] = f64::INFINITY);
            }
        }
    }

    /// The convex part of a body that is nearest to a place, seen from the body.
    fn part_at(&self, b: usize, z: V3) -> Option<usize> {
        let far = |p: usize| self.w.parts[p].planes.iter().map(|h| h.n.dot(z) - h.d).fold(f64::NEG_INFINITY, f64::max);
        self.w.bodies[b].parts.clone().min_by(|&p, &q| far(p).total_cmp(&far(q)))
    }

    /// Notes what the network sees of the last draft, which goes around body `b` between the contacts `p` and `q` of `x`. Side `n`
    /// of `x` was hit there, after the share `share` of it.
    #[allow(clippy::too_many_arguments)]
    fn look(&mut self, x: &Chain, n: usize, (p, q): (usize, usize), b: usize, share: f64, was: f64, limit: f64, side: V3) {
        let Some(z) = self.open.last() else { return };
        // Costs as logarithms of shares, and lengths as shares of the whole: so nothing depends on how large the map is.
        let ln = |v: f64| (libm::log(v.max(1e-9)) / 4.0) as f32;
        let flat = |v: bool| v as u8 as f32;
        // What may still be added until the draft is given up.
        let slack = if limit.is_finite() { limit - was } else { cost(&[x[0], x[x.len() - 1]]) }.max(1e-12);
        // Where the new contacts are now. Around them old ones may have gone, and they themselves.
        let end = z.x.len() - 1;
        let first = z.new.0.min(end);
        let last = z.new.1.clamp(first, end);
        // Sides at the new contacts that are not free either.
        let ways = first - 1..last;
        let shut = ways.clone().filter(|&k| self.shut(z.x[k].y, z.x[k + 1].y)).count();
        let (a, c, y) = (x[p].y.q, x[q].y.q, z.x[first.min(end - 1)].y.q);
        let whole = (x[x.len() - 1].y.q - x[0].y.q).len();
        let sees = [
            // What this way adds, and how much the draft has left.
            ln((z.cost - was).max(1e-12) / slack),
            ln(slack / was.max(1e-12)),
            // How many contacts it takes, and how many of its sides are blocked again.
            (last - first) as f32 / 4.0,
            shut as f32 / ways.len().max(1) as f32,
            // Whether the draft touched this body before or after.
            flat(x[p].body == b),
            flat(x[q].body == b),
            // Where on the side it was hit, and how long the side is.
            share as f32,
            ln((c - a).len() / whole.max(1e-9)),
            // Whether the way comes after a contact that slid into the body, or in its place.
            flat(p != n),
            flat(q != n + 1),
            // How sharply it bends, and how many old contacts it made needless.
            (y - a).unit().dot((c - y).unit()) as f32,
            (x.len() + (last - first)).saturating_sub(z.x.len()) as f32 / 2.0,
        ];
        if let Some(z) = self.open.last_mut() {
            (z.side, z.sees) = (side, sees);
        }
    }

    /// Where the way that is followed crosses the plane through the place of a hit that is square to the side, seen from the body, and
    /// when.
    fn beside(&self, Hit { body, at, d, from, to }: Hit) -> Option<(V3, f64)> {
        let u = self.w.bodies[body].u;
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
        // Everything in the order of time.
        let mut last = x[p].y.t;
        if self.round.iter().any(|r| r.2 <= std::mem::replace(&mut last, r.2)) || x[q].y.t <= last {
            return false;
        }
        // And nothing beyond the borders of the map.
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
        let (from, to) = (first.saturating_sub(self.style.close).max(1), (last + self.style.close).min(z.len() - 1));
        let had = z.len();
        self.settle(&mut z, from, to, 1, f64::INFINITY);
        self.work += 2.0;
        let now = cost(&z);
        // Another way has led to the same order of edges.
        if !self.past.insert(name(&z)) {
            self.spare.push(z);
            return false;
        }
        // What it adds counts, more or less.
        let key = match rng {
            Some(rng) if self.style.noise > 0.0 => {
                was + (now - was).max(1e-12) * libm::exp(self.style.noise * (rng.unit() + rng.unit() + rng.unit() - 1.5) * 2.0)
            }
            _ => now,
        };
        let new = (first, (last + z.len()).saturating_sub(had).max(first));
        self.open.push(Draft { x: z, cost: now, new, key, ..Draft::default() });
        true
    }

    /// Puts away all drafts of the search before.
    fn clear(&mut self) {
        self.spare.extend(self.open.drain(..).map(|o| o.x));
    }

    /// Lets a draft move to its best places around its new contacts. False if it will not cost less than `limit`. Gives the first
    /// side that may not be free.
    fn ripen(&mut self, d: &mut Draft, limit: f64) -> Option<usize> {
        let wide = self.style.wide;
        let (from, to) = (d.new.0.saturating_sub(wide).max(1), (d.new.1 + wide).min(d.x.len() - 1));
        (self.settle(&mut d.x, from, to, 3, limit) && cost(&d.x) < limit).then_some(from - 1)
    }

    /// Asks the network in which order the drafts from `had` on have their turn.
    fn rank(&mut self, had: usize, rng: &mut Rng) {
        let new = &mut self.open[had..];
        if new.len() < 2 || new.len() > sides::MOST {
            return;
        }
        let (mut sees, mut say) = ([[0.0; LOOK]; sides::MOST], [0.0; sides::MOST]);
        sees.iter_mut().zip(new.iter()).for_each(|(s, d)| *s = d.sees);
        sides::weigh(&sees[..new.len()], &mut say[..new.len()]);
        self.work += THINK;
        for (d, s) in new.iter_mut().zip(&say) {
            // With noise of this law a way comes first as often as the network believes in it.
            d.key = -(*s as f64) + self.style.noise * libm::log(-libm::log(rng.unit().max(1e-300)));
        }
    }

    /// Keeps a draft as it was at its turn, and those from `had` on that came from it.
    fn keep(&mut self, d: &Draft, had: usize) {
        self.nodes[d.id] = Node { x: d.x.clone(), cost: cost(&d.x), ..self.nodes[d.id].clone() };
        for z in &mut self.open[had..] {
            z.id = self.nodes.len();
            self.nodes.push(Node { up: d.id, x: z.x.clone(), cost: z.cost, sees: z.sees, body: None });
        }
        self.nodes[d.id].body = self.hit.filter(|_| self.open.len() > had).map(|h| h.body);
    }

    /// The drafts that became the path of the last search, from the first one on, each with the ways that it had to choose from and
    /// the one that was taken.
    pub fn descent(&self) -> Vec<(&Node, Vec<&Node>, usize)> {
        let mut out = Vec::new();
        let mut k = self.won;
        while !self.nodes.is_empty() && k != 0 {
            let up = self.nodes[k].up;
            let ways: Vec<usize> = (up + 1..self.nodes.len()).filter(|&j| self.nodes[j].up == up).collect();
            let pick = ways.iter().position(|&j| j == k).unwrap_or(0);
            out.push((&self.nodes[up], ways.iter().map(|&j| &self.nodes[j]).collect(), pick));
            k = up;
        }
        out.reverse();
        out
    }

    /// The best free chain that costs less than `limit` among those that come from `x` by going around what is in the way, one
    /// obstacle after the other. Depth first, for a whole chain soon gives a lower limit. Looks at no more than `most` drafts, and
    /// says whether these were all.
    pub fn explore(&mut self, x: &Chain, mut limit: f64, most: usize, rng: &mut Rng) -> (Option<Chain>, bool) {
        self.past.clear();
        self.met.clear();
        self.base = f64::INFINITY;
        self.clear();
        self.nodes.clear();
        let mut best: Option<Chain> = None;
        let mut z = self.spare.pop().unwrap_or_default();
        z.clear();
        z.extend_from_slice(x);
        let mut next = Some(Draft { x: z, new: (1, 1), ..Draft::default() });
        if self.watch {
            self.nodes.push(Node { up: 0, x: x.clone(), cost: cost(x), sees: [0.0; LOOK], body: None });
        }
        for k in 0..most {
            // Where thousands of obstacles are near, a draft takes a tenth of a millisecond.
            if k % 8 == 7 && self.r.late() {
                break;
            }
            let Some(mut d) = next else { return (best, true) };
            if let Some(n) = self.ripen(&mut d, limit) {
                let had = self.open.len();
                let more = self.branch(&mut d.x, n, limit, rng);
                if self.watch {
                    self.keep(&d, had);
                }
                if more {
                    // With a way to follow there is nothing to choose.
                    if self.style.wise && self.guide.is_empty() {
                        self.rank(had, rng);
                    }
                    self.open[had..].sort_by(|a, b| b.key.total_cmp(&a.key));
                } else {
                    // Nothing is in the way any more.
                    let c = cost(&d.x);
                    if c < limit {
                        limit = c * (1.0 - 1e-9);
                        self.won = d.id;
                        if let Some(b) = best.replace(std::mem::take(&mut d.x)) {
                            self.spare.push(b);
                        }
                    }
                }
            }
            self.spare.push(d.x);
            next = self.open.pop();
        }
        (best, next.is_none())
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

    /// The best path with rounded corners that touches the same edges in the same order as `x`: the contacts obey the law that they
    /// always do, and every corner lies as far out as its arc needs to pass through its contact. Gives the corners, or nothing if they
    /// do not come to rest.
    pub fn round(&mut self, x: &Chain, turn: Turn) -> Option<Vec<Event>> {
        let last = x.len() - 1;
        if last < 2 {
            return Some(x.iter().map(|c| c.y).collect());
        }
        if !x[1..last].iter().all(Contact::touches) {
            return None;
        }
        let mut y = x.clone();
        self.out.clear();
        self.out.resize(last - 1, V3::ZERO);
        let small = 1e-9 * self.size.sqrt();
        let mut good = false;
        for _ in 0..60 {
            // The corners as they would have to lie for the sides that there are now.
            let p: Vec<Event> = y.iter().map(|c| c.y).collect();
            let mut most = 0.0f64;
            for (k, b) in turn.bends(&p).iter().enumerate() {
                if !b.half.is_finite() {
                    break;
                }
                let step = b.out - self.out[k];
                most = most.max(step.len());
                self.out[k] += step;
                y[k + 1].y.q += step;
            }
            if most < small {
                good = true;
                break;
            }
            self.newton(&mut y, 1, last, 2);
        }
        self.out.clear();
        good.then(|| y.iter().map(|c| c.y).collect())
    }

    /// Goes from the draft `x` to the path `best`, and hands to `tell` at every step the ways around what is in its way, and
    /// which of them passes it on the side on which `best` does. False if that did not lead to `best`.
    pub fn trail(&mut self, best: &Chain, x: &Chain, limit: f64, rng: &mut Rng, mut tell: impl FnMut(&[Draft], usize)) -> bool {
        self.guide.clear();
        self.guide.extend(best.iter().map(|c| c.y));
        self.judge = true;
        self.past.clear();
        let mut d = Draft { x: x.clone(), new: (1, 1), ..Draft::default() };
        let mut good = false;
        // Some drafts go in circles; none that is worth something takes so many steps.
        for _ in 0..60 {
            self.clear();
            self.hit = None;
            let Some(n) = self.ripen(&mut d, f64::INFINITY) else { break };
            if !self.branch(&mut d.x, n, limit, rng) {
                good = cost(&d.x) <= cost(best) * (1.0 + 1e-6);
                break;
            }
            let Some(hit) = self.hit else { break };
            let Some((y, when)) = self.beside(hit) else { break };
            // The way whose side is nearest to that of the path to follow. In the plane several corners lie on one side: there it is
            // the one that the path touches, or else the cheapest.
            let y = y - hit.at;
            let y = (y - hit.d * y.dot(hit.d)).unit();
            let near = |d: &Draft| d.side.dot(y);
            let most = self.open.iter().map(near).fold(f64::NEG_INFINITY, f64::max);
            let on = |d: &Draft| d.x.get(d.new.0).is_some_and(|c| best.iter().any(|b| b.body == c.body && b.edge == c.edge));
            let rank = |d: &Draft| (near(d) < most - 1e-9, !on(d), d.cost);
            let order = |i: &usize, j: &usize| rank(&self.open[*i]).partial_cmp(&rank(&self.open[*j])).unwrap_or(std::cmp::Ordering::Equal);
            let Some(pick) = (0..self.open.len()).min_by(order) else { break };
            // If none is near, the right one is missing.
            if most < 0.3 {
                break;
            }
            tell(&self.open, pick);
            d = self.open.swap_remove(pick);
            let end = d.new.1.min(d.x.len() - 1);
            d.x[d.new.0.min(end)..end].iter_mut().for_each(|c| c.from = when);
        }
        self.guide.clear();
        self.judge = false;
        good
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

/// What a chain costs: the action of its sides.
pub fn cost(x: &[Contact]) -> f64 {
    x.windows(2).map(|w| action(w[0].y, w[1].y)).sum()
}
