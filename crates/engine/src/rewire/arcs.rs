//! Rounded corners, for a vehicle that cannot turn on the spot.
//!
//! A path stays a list of corners. Where obstacles stand still the vehicle flies a circle with the least radius that it can turn at
//! instead of a corner, and where they move an arc of its greatest acceleration, with the middle at the moment of the corner. Both
//! begin and end on the sides next to the corner, so a path can be flown if every side has room for the arcs at its two ends and no
//! arc meets anything.
//!
//! An arc cuts its corner. For it to pass through a contact, the corner has to lie farther out by what is cut. That costs way, and the
//! arc saves some of it again. The two cancel to first order: if the contacts move a little, the cost changes as if the path bent at
//! the contacts themselves. So the law of the contacts stays as it is, only the corners move, see `Weaver::round`.

use crate::map::world::{Part, World};
use crate::math::{Event, V3};
use serde::{Deserialize, Serialize};

/// How sharp the vehicle can turn. As JSON it is `{"radius": 5}` or `{"accel": 9}`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Turn {
    /// The least radius of a turn, on maps without motion.
    Radius(f64),
    /// The greatest acceleration, on maps with moving obstacles.
    Accel(f64),
}

/// The arc at a corner.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bend {
    /// How much of the side before the corner, and of the one after it, the arc takes: a length, or a time where obstacles move.
    pub half: f64,
    /// From the middle of the arc to the corner.
    pub out: V3,
    /// What the arc costs less than the corner.
    pub saves: f64,
}

/// The direction of a coordinate.
pub fn axis(k: usize) -> V3 {
    V3 { x: (k == 0) as u8 as f64, y: (k == 1) as u8 as f64, z: (k == 2) as u8 as f64 }
}

/// A turn that is sharper than this has no arc: the vehicle would have to go back the way that it came.
const BACK: f64 = 1e-6;

impl Turn {
    /// Whether it is one for this kind of map, for one that comes from outside.
    pub fn check(self, moving: bool) -> Result<(), String> {
        let (x, name) = match self {
            Turn::Radius(_) if moving => return Err("where obstacles move, turn needs the greatest acceleration: {\"accel\": 9}".into()),
            Turn::Accel(_) if !moving => return Err("where obstacles stand still, turn needs the least radius: {\"radius\": 5}".into()),
            Turn::Radius(x) => (x, "radius"),
            Turn::Accel(x) => (x, "accel"),
        };
        // Squares and cubes of it are computed, and those of numbers beyond these are none any more.
        if x > 1e-12 && x < 1e12 { Ok(()) } else { Err(format!("the {name} of turn must be between 1e-12 and 1e12")) }
    }

    /// The arc between two velocities. Without motion only their directions count.
    pub fn bend(self, a: V3, b: V3) -> Bend {
        match self {
            Turn::Radius(r) => {
                let (a, b) = (a.unit(), b.unit());
                let (jump, sum) = (b - a, a + b);
                let (j, s) = (jump.len(), sum.len());
                if j < 1e-12 {
                    return Bend::default();
                }
                if s < BACK {
                    return Bend { half: f64::INFINITY, ..Bend::default() };
                }
                // Tangent and secant of half the angle.
                let (tan, sec) = (j / s, 2.0 / s);
                Bend { half: r * tan, out: jump * (-r * (sec - 1.0) / j), saves: 2.0 * r * (tan - libm::atan(tan)) }
            }
            Turn::Accel(a0) => {
                let jump = b - a;
                let j = jump.len();
                Bend { half: j / (2.0 * a0), out: jump * (-j / (8.0 * a0)), saves: j * j * j / (12.0 * a0) }
            }
        }
    }

    /// The arcs of a path, one for each corner between its ends.
    pub fn bends(self, p: &[Event]) -> Vec<Bend> {
        p.windows(3).map(|w| self.bend(way(self, w[0], w[1]), way(self, w[1], w[2]))).collect()
    }

    /// What the path costs with its arcs.
    pub fn cost(self, w: &World, p: &[Event]) -> f64 {
        w.path_cost(p) - self.bends(p).iter().map(|b| b.saves).sum::<f64>()
    }

    /// The way that the vehicle flies, as points on it: the ends of every arc and as many between them as it takes for the lines from
    /// one to the next to stay as close to it as `near`.
    pub fn curve(self, p: &[Event], near: f64) -> Vec<Event> {
        let mut out = vec![p[0]];
        for (w, b) in p.windows(3).zip(self.bends(p)) {
            if b.half == 0.0 {
                out.push(w[1]);
                continue;
            }
            let n = ((b.out.len() / near).sqrt().ceil() as usize).clamp(4, 64);
            out.extend(Arc::new(self, w[0], w[1], w[2], b).points(n));
        }
        out.push(p[p.len() - 1]);
        // Two arcs may follow each other without anything between them.
        out.dedup_by(|b, a| a.gap2(*b) < 1e-20);
        out
    }

    /// The same way with many small corners in place of every large one of a circle, and from the middle of the arc at each of them to
    /// the corner. A vehicle that flies pieces of constant acceleration comes close to a circle only in small ones.
    pub fn facets(self, p: &[Event]) -> (Vec<Event>, Vec<V3>) {
        let (mut q, mut out) = (vec![p[0]], vec![V3::ZERO]);
        for (w, b) in p.windows(3).zip(self.bends(p)) {
            if b.half == 0.0 || matches!(self, Turn::Accel(_)) {
                q.push(w[1]);
                out.push(b.out);
                continue;
            }
            let arc = Arc::new(self, w[0], w[1], w[2], b);
            let n = (arc.end / 0.05).ceil().max(1.0);
            let far = 1.0 / libm::cos(arc.end / n) - 1.0;
            for k in 0..n as usize {
                let x = arc.at(arc.end * ((2 * k + 1) as f64 / n - 1.0));
                out.push((x - arc.o) * far);
                q.push(Event { q: x + (x - arc.o) * far, t: w[1].t });
            }
        }
        q.push(p[p.len() - 1]);
        out.push(V3::ZERO);
        (q, out)
    }

    /// The length or the time of a side.
    fn size(self, a: Event, b: Event) -> f64 {
        match self {
            Turn::Radius(_) => (b.q - a.q).len(),
            Turn::Accel(_) => b.t - a.t,
        }
    }

    /// Whether the arcs at the two ends of every side fit onto it.
    pub fn fits(self, p: &[Event], bends: &[Bend]) -> bool {
        let half = |k: usize| if k == 0 || k + 1 == p.len() { 0.0 } else { bends[k - 1].half };
        p.windows(2).enumerate().all(|(k, w)| half(k) + half(k + 1) <= self.size(w[0], w[1]) * (1.0 + 1e-9))
    }

    /// Whether the vehicle can fly the path with its arcs without entering a body that is taken larger by `grow`.
    pub fn free(self, w: &World, p: &[Event], grow: f64) -> bool {
        let bends = self.bends(p);
        self.fits(p, &bends) && self.clear(w, p, &bends, grow)
    }

    /// Whether every corner has an arc, and every side room for those at its ends.
    pub fn has_room(self, p: &[Event]) -> bool {
        self.fits(p, &self.bends(p))
    }

    /// The same as `free` for arcs that are known to fit.
    fn clear(self, w: &World, p: &[Event], bends: &[Bend], grow: f64) -> bool {
        let last = p.len() - 1;
        let mut from = p[0];
        for k in 1..=last {
            let (a, c) = (p[k - 1], p[k]);
            if k == last {
                return from.gap2(c) < 1e-24 || !w.hits(from, c, grow);
            }
            let b = bends[k - 1];
            let (x, y) = if b.half > 0.0 { (c.lerp(a, b.half / self.size(a, c)), c.lerp(p[k + 1], b.half / self.size(c, p[k + 1]))) } else { (c, c) };
            // Two arcs may follow each other without a straight piece between them.
            if from.gap2(x) > 1e-20 && w.hits(from, x, grow) {
                return false;
            }
            if b.half > 0.0 && Arc::new(self, a, c, p[k + 1], b).hits(w, [x, c, y], grow) {
                return false;
            }
            from = y;
        }
        true
    }

    /// Whether the corner at `b` between two sides can be flown if its arc takes no more than half of each of them. Then every path
    /// made of such corners can be flown, so a tree can be grown one side after the other.
    pub fn local(self, w: &World, a: Event, b: Event, c: Event, grow: f64) -> bool {
        let bend = self.bend(way(self, a, b), way(self, b, c));
        if bend.half == 0.0 {
            return true;
        }
        let (p, q) = (self.size(a, b), self.size(b, c));
        if bend.half > 0.5 * p.min(q) {
            return false;
        }
        !Arc::new(self, a, b, c, bend).hits(w, [b.lerp(a, bend.half / p), b, b.lerp(c, bend.half / q)], grow)
    }
}

/// The direction of a side, or its velocity.
fn way(turn: Turn, a: Event, b: Event) -> V3 {
    match turn {
        Turn::Radius(_) => b.q - a.q,
        Turn::Accel(_) => (b.q - a.q) / (b.t - a.t),
    }
}

/// An arc: `o + b cos s + m sin s` for a circle, and `o + m s + b s^2` for one of constant acceleration, with `s` from `-end` to `end`.
#[derive(Clone, Copy, Debug)]
pub struct Arc {
    round: bool,
    o: V3,
    b: V3,
    m: V3,
    /// Half of an angle, or of a time.
    pub end: f64,
    /// The moment in its middle.
    t: f64,
}

impl Arc {
    /// The arc at the corner `c` between two others.
    pub fn new(turn: Turn, a: Event, c: Event, d: Event, bend: Bend) -> Arc {
        let (v, w) = (way(turn, a, c), way(turn, c, d));
        match turn {
            Turn::Radius(r) => {
                let (v, w) = (v.unit(), w.unit());
                let (jump, sum) = (w - v, v + w);
                let (j, s) = (jump.len(), sum.len());
                let inward = jump / j;
                // The middle of the circle is as far from the corner as the radius over the cosine of half the angle.
                Arc { round: true, o: c.q + inward * (2.0 * r / s), b: inward * -r, m: sum * (r / s), end: libm::atan2(j, s), t: c.t }
            }
            Turn::Accel(a0) => {
                let jump = w - v;
                let j = jump.len().max(1e-300);
                Arc { round: false, o: c.q - bend.out, b: jump * (0.5 * a0 / j), m: (v + w) * 0.5, end: bend.half, t: c.t }
            }
        }
    }

    /// The place on it at `s`.
    pub fn at(&self, s: f64) -> V3 {
        if self.round { self.o + self.b * libm::cos(s) + self.m * libm::sin(s) } else { self.o + self.m * s + self.b * (s * s) }
    }

    /// The way that it goes at `s`: its velocity on one of constant acceleration.
    pub fn way(&self, s: f64) -> V3 {
        if self.round { self.m * libm::cos(s) - self.b * libm::sin(s) } else { self.m + self.b * (2.0 * s) }
    }

    /// How its way changes at `s`.
    pub fn bow(&self, s: f64) -> V3 {
        if self.round { self.b * -libm::cos(s) - self.m * libm::sin(s) } else { self.b * 2.0 }
    }

    /// Where it is farthest in the direction `n` or against it, seen from something that moves with `u`: at its ends, and where it goes
    /// square to `n` for a moment.
    pub fn turns(&self, n: V3, u: V3) -> impl Iterator<Item = f64> + use<> {
        let turn = if self.round { libm::atan2(n.dot(self.m), n.dot(self.b)) } else { n.dot(u - self.m) / (2.0 * n.dot(self.b)) };
        let some = if self.round { [turn, turn - std::f64::consts::PI, turn + std::f64::consts::PI] } else { [turn, f64::NAN, f64::NAN] };
        let end = self.end;
        some.into_iter().filter(move |s| s.abs() < end).chain([-end, end])
    }

    /// From one end to the other at even steps.
    pub fn points(&self, n: usize) -> impl Iterator<Item = Event> + '_ {
        (0..=n).map(move |k| {
            let s = self.end * (2.0 * k as f64 / n as f64 - 1.0);
            Event { q: self.at(s), t: if self.round { self.t } else { self.t + s } }
        })
    }

    /// Whether it leaves the area, or enters a body that is taken larger by `grow`. `hull` are its two ends and its corner.
    fn hits(&self, w: &World, hull: [Event; 3], grow: f64) -> bool {
        // The corner may lie outside of the area as long as the arc does not.
        if !w.inside(hull[1].q, 1e-9) && self.leaves(w) {
            return true;
        }
        let mut hit = false;
        self.within(w, hull, grow, |_, _| hit = true);
        hit
    }

    /// Tells of every convex part that it enters, and from where to where it is inside of it for the longest.
    pub fn within(&self, w: &World, hull: [Event; 3], grow: f64, mut tell: impl FnMut(usize, (f64, f64))) {
        // A ball around the triangle, in which the arc is.
        let mid = (hull[0].q + hull[1].q + hull[2].q) / 3.0;
        let far = hull.iter().map(|e| (e.q - mid).len2()).fold(0.0, f64::max).sqrt();
        w.near_three(hull, |i| {
            if let Some(r) = self.inside(&w.parts[i], mid, far, grow) {
                tell(i, r);
            }
        });
    }

    /// Whether it goes beyond the border of the area somewhere.
    fn leaves(&self, w: &World) -> bool {
        let n = if w.dim == 2 { 2 } else { 3 };
        (0..n).any(|k| {
            self.turns(axis(k), V3::ZERO).any(|s| {
                let x = self.at(s)[k];
                x < w.lo[k] - 1e-9 || x > w.hi[k] + 1e-9
            })
        })
    }

    /// From where to where it is inside of a convex part, the longest piece of all. `mid` and `far` are a ball around its triangle.
    fn inside(&self, p: &Part, mid: V3, far: f64, grow: f64) -> Option<(f64, f64)> {
        // Seen from the part, at rest where it would be at time zero.
        let (o, m) = if self.round { (self.o, self.m) } else { (self.o - p.u * self.t, self.m - p.u) };
        if self.round || p.u == V3::ZERO {
            let r = p.r + far + grow.max(0.0) + 1e-3;
            if (p.c - mid).len2() > r * r {
                return None;
            }
        }
        let mut open = Open::new(-self.end, self.end);
        if !self.round {
            // The part is there only for a while.
            open.lose(f64::NEG_INFINITY, p.t0 - self.t);
            open.lose(p.t1 - self.t, f64::INFINITY);
        }
        for (h, hard) in p.planes.iter().zip(&p.hard) {
            // It is outside of this face where `x cos s + y sin s >= z`, or `x s^2 + y s >= z`.
            let (x, y, z) = (h.n.dot(self.b), h.n.dot(m), h.d + grow * hard - h.n.dot(o));
            if self.round {
                let r = (x * x + y * y).sqrt();
                if z <= -r {
                    return None;
                }
                if z < r {
                    let (at, wide) = (libm::atan2(y, x), libm::acos(z / r));
                    for turn in [-std::f64::consts::TAU, 0.0, std::f64::consts::TAU] {
                        open.lose(at + turn - wide, at + turn + wide);
                    }
                }
            } else if x.abs() * self.end * self.end < 1e-15 * (1.0 + z.abs()) {
                // It does not bend toward this face.
                if y == 0.0 {
                    if z <= 0.0 {
                        return None;
                    }
                } else if y > 0.0 {
                    open.lose(z / y, f64::INFINITY);
                } else {
                    open.lose(f64::NEG_INFINITY, z / y);
                }
            } else {
                let d = y * y + 4.0 * x * z;
                if d <= 0.0 {
                    // Never on the face: on one side of it all the time.
                    if x > 0.0 {
                        return None;
                    }
                } else {
                    // The two roots without loss of digits.
                    let q = -0.5 * (y + d.sqrt().copysign(y));
                    let (r0, r1) = (q / x, if q == 0.0 { 0.0 } else { -z / q });
                    let (lo, hi) = (r0.min(r1), r0.max(r1));
                    if x > 0.0 {
                        open.lose(f64::NEG_INFINITY, lo);
                        open.lose(hi, f64::INFINITY);
                    } else {
                        open.lose(lo, hi);
                    }
                }
            }
            if open.empty() {
                return None;
            }
        }
        open.list.into_iter().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
    }
}

/// Pieces of an arc that are not yet outside of any face.
struct Open {
    list: Vec<(f64, f64)>,
}

impl Open {
    fn new(lo: f64, hi: f64) -> Open {
        Open { list: vec![(lo, hi)] }
    }

    fn lose(&mut self, lo: f64, hi: f64) {
        let mut k = 0;
        while k < self.list.len() {
            let (a, b) = self.list[k];
            if hi <= a || lo >= b {
                k += 1;
            } else if lo > a && hi < b {
                // It falls into two.
                self.list[k].1 = lo;
                self.list.insert(k + 1, (hi, b));
                k += 2;
            } else if lo > a {
                self.list[k].1 = lo;
                k += 1;
            } else if hi < b {
                self.list[k].0 = hi;
                k += 1;
            } else {
                self.list.remove(k);
            }
        }
    }

    fn empty(&self) -> bool {
        self.list.iter().all(|x| x.1 <= x.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::examples;
    use crate::map::scene::Scene;
    use crate::math::{Rng, ev, v3};

    /// Length or action of an arc, from many short lines.
    fn measured(w: &World, a: &Arc) -> f64 {
        let p: Vec<Event> = a.points(4000).collect();
        w.path_cost(&p)
    }

    #[test]
    fn an_arc_begins_and_ends_on_its_sides_and_costs_what_it_should() {
        for (name, turn) in [("forest", Turn::Radius(7.0)), ("city", Turn::Accel(9.0))] {
            let w = World::new(&Scene::read(&examples::text(name).unwrap()).unwrap()).unwrap();
            let mut g = Rng::new(3);
            for _ in 0..200 {
                let mut some = |t: f64| ev(v3(g.range(0.0, 90.0), g.range(0.0, 90.0), g.range(0.0, 30.0)), t);
                let (a, b, c) = (some(0.0), some(4.0), some(9.0));
                let bend = turn.bend(way(turn, a, b), way(turn, b, c));
                if bend.half > turn.size(a, b).min(turn.size(b, c)) {
                    continue;
                }
                let arc = Arc::new(turn, a, b, c, bend);
                let (x, y) = (b.lerp(a, bend.half / turn.size(a, b)), b.lerp(c, bend.half / turn.size(b, c)));
                let p: Vec<Event> = arc.points(2).collect();
                assert!((p[0].q - x.q).len() < 1e-9 && (p[2].q - y.q).len() < 1e-9, "{p:?} {x:?} {y:?}");
                assert!((p[1].q + bend.out - b.q).len() < 1e-9);
                let corner = w.cost(x, b) + w.cost(b, y);
                assert!((corner - bend.saves - measured(&w, &arc)).abs() < 1e-5 * corner, "{corner} {} {}", bend.saves, measured(&w, &arc));
            }
        }
    }

    #[test]
    fn an_arc_hits_what_its_points_are_in() {
        for (name, turn) in [("forest", Turn::Radius(9.0)), ("city", Turn::Accel(12.0)), ("lanes", Turn::Accel(30.0)), ("clutter", Turn::Radius(60.0))] {
            let s = Scene::read(&examples::text(name).unwrap()).unwrap();
            let w = World::new(&s).unwrap();
            let mut g = Rng::new(5);
            let (mut hits, mut all) = (0, 0);
            while all < 1500 {
                let end = if w.moving { w.goal.t } else { 1.0 };
                let mut some = |t: f64| {
                    let r = |g: &mut Rng, a: f64, b: f64| g.range(a, b);
                    ev(v3(r(&mut g, w.lo.x, w.hi.x), r(&mut g, w.lo.y, w.hi.y), if w.dim == 3 { r(&mut g, w.lo.z, w.hi.z) } else { 0.0 }), t)
                };
                let (a, b, c) = (some(0.1 * end), some(0.4 * end), some(0.8 * end));
                let bend = turn.bend(way(turn, a, b), way(turn, b, c));
                if bend.half > turn.size(a, b).min(turn.size(b, c)) {
                    continue;
                }
                all += 1;
                let arc = Arc::new(turn, a, b, c, bend);
                let ends = [b.lerp(a, bend.half / turn.size(a, b)), b, b.lerp(c, bend.half / turn.size(b, c))];
                let hit = arc.hits(&w, ends, 0.0);
                // Points tell of every hit that is not a mere touch.
                let seen = |grow: f64| arc.points(600).any(|e| !w.free_at(e, grow));
                assert!(!seen(-1e-9) || hit, "{name}: a point is inside, and the arc is not");
                assert!(!hit || seen(0.02 * (w.hi - w.lo).len()), "{name}: nothing near the arc, and yet it hits");
                hits += hit as usize;
            }
            assert!(hits > 50 && hits < all - 50, "{name}: {hits} of {all}");
        }
    }
}
