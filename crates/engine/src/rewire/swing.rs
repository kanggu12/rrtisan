//! The best path with arcs near a given one: contact rewiring for a vehicle that needs room to turn.
//!
//! A path without arcs bends at contacts, and each contact has a law of its own. With arcs that holds as long as they are short beside
//! the sides. Where they are not, one arc may lead around two contacts at once, or touch an obstacle somewhere else than in its middle,
//! or two arcs may follow each other without anything between them. So here the corners themselves are what is looked for, and the
//! obstacles only say what they must not do:
//!
//! - An edge that the path passes is a tie: the curve has to pass it on its outer side. How far it is from the edge line is measured
//!   along the direction that is square to the edge and to the curve, seen from the obstacle.
//! - So is a face that an arc must not dip into, as where the way leads out between two obstacles that are about to meet.
//! - The arcs at the two ends of a side must fit onto it, and no side may ask for more speed than there is.
//!
//! The cost is smooth, and so are these conditions. A sequence of quadratic problems finds the best corners, a few dozen numbers at
//! most, within microseconds. If the result runs into something, the edge or the face at which it gets out soonest becomes one more tie.
//!
//! Large arcs can end up on the wrong side of something at the first step already. If they do, the turn begins small, where the path is
//! next to the one without arcs, and grows from one result to the next.

use super::arcs::{Arc, Bend, Turn, axis};
use super::taut::Chain;
use crate::geometry::hull::Plane;
use crate::map::world::{Probe, TOUCH, World};
use crate::math::{Event, V3};

/// Something that the curve must pass on the outer side.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tie {
    Edge {
        body: usize,
        edge: usize,
    },
    /// A plane of a convex part of a body.
    Wall {
        part: usize,
        plane: usize,
    },
    /// The border of the area: axis, and whether it is the upper end.
    Border {
        axis: usize,
        high: bool,
    },
}

/// A piece of the curve: the side after corner `k`, or the arc at corner `k`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    Side(usize),
    Arc(usize),
}

/// A place on the curve: the piece, and the share of the side or the parameter of the arc.
#[derive(Clone, Copy, Debug)]
struct Spot {
    piece: Piece,
    s: f64,
}

/// One condition of the quadratic problem, `row . step + room >= 0`.
struct Rule {
    row: Vec<f64>,
    room: f64,
}

/// Rounds of adding what the curve runs into, and quadratic problems per round.
const ROUNDS: usize = 16;
const STEPS: usize = 40;

/// Where all conditions can be kept, a few steps lead close to that. After so many without much of it there is no such place near.
const HOPE: usize = 8;

/// Steps of the way that never leaves what can be flown.
const REFINE: usize = 150;

/// Corners and ties beyond which it is given up. A path with more corners is done in pieces.
const MOST: usize = 60;

/// Corners of such a piece, at least and at most. The work grows with the cube of them.
const PIECE: std::ops::RangeInclusive<usize> = 8..=16;

/// Corners from which on a path is made better in pieces.
pub const LONG: usize = 40;

/// How often a long path is gone through in pieces. What the pieces of one time leave over at their ends is in the middle of those of
/// the next, and after two or three there is nothing left.
const TIMES: usize = 6;

pub struct Swinger<'a, 'b> {
    probe: &'b Probe<'a>,
    w: &'a World,
    pub turn: Turn,
    /// Numbers per corner: its place, and its time where obstacles move.
    d: usize,
    /// The length of the straight way, as a measure of what is small.
    size: f64,
    /// The time that counts as much as that length.
    span: f64,
    /// Quadratic problems so far.
    pub steps: usize,
    /// Whether there is time for more.
    go: &'b dyn Fn() -> bool,
}

impl<'a, 'b> Swinger<'a, 'b> {
    /// `go` says whether there is time for one more step. What is not finished then comes to nothing.
    pub fn new(probe: &'b Probe<'a>, turn: Turn, go: &'b dyn Fn() -> bool) -> Swinger<'a, 'b> {
        let w = probe.w;
        let size = w.floor_length().max(0.05 * (w.hi - w.lo).len());
        Swinger { probe, w, turn, d: w.dim + w.moving as usize, size, span: if w.moving { w.goal.t } else { 1.0 }, steps: 0, go }
    }

    /// The best path with arcs that passes the obstacles as a chain of contacts does, with its cost. Nothing if there is none, or if
    /// none was found.
    pub fn chain(&mut self, x: &Chain) -> Option<(Vec<Event>, f64)> {
        let ties = |x: &Chain| {
            let mut ties: Vec<Tie> = Vec::new();
            for c in x.iter().filter(|c| c.touches()) {
                ties.push(Tie::Edge { body: c.body, edge: c.edge });
                ties.extend(c.wall.map(|(part, plane)| Tie::Wall { part: part as usize, plane: plane as usize }));
            }
            ties
        };
        let mut p: Vec<Event> = x.iter().map(|c| c.y).collect();
        if p.len() <= MOST {
            return self.path(&p, ties(x));
        }
        if !self.w.moving {
            p.iter_mut().for_each(|e| e.t = 0.0);
        }
        // Each piece for itself first.
        let (mut out, mut all) = (vec![p[0]], Vec::new());
        for [a, b] in self.pieces(&p, false) {
            let inner = x.iter().skip(a + 1).take(b - a).cloned().collect();
            let (q, tied, _) = self.grown(&self.piece(&p, a, b), ties(&inner))?;
            out.extend_from_slice(&q[1..]);
            all.extend(tied);
        }
        if !self.flies(&out, -TOUCH) {
            return None;
        }
        // And then others that lie across the places where those were cut. What they touch is known.
        let mut cost = self.turn.cost(self.w, &out);
        for time in 1..TIMES {
            let before = cost;
            for [a, b] in self.pieces(&out, time % 2 == 1).into_iter().rev() {
                let one = self.piece(&out, a, b);
                let bends = self.turn.bends(&one);
                let near = |t: &Tie| self.outside(&one, &bends, *t).is_some_and(|o| o.0.abs() < 1e-3 * self.size);
                let tied: Vec<Tie> = all.iter().copied().filter(near).collect();
                let Some((q, tied, _)) = self.solve(one, tied) else { continue };
                let q = Self::with(&out, a, b, &q);
                let now = self.turn.cost(self.w, &q);
                if now < cost && self.flies(&q, -TOUCH) {
                    (out, cost) = (q, now);
                    all.extend(tied);
                    all.dedup();
                }
            }
            if before - cost < 1e-7 * cost {
                break;
            }
        }
        self.shorten(&mut out);
        cost = self.turn.cost(self.w, &out);
        Some((out, cost))
    }

    /// The path with another piece in place of the one from `a` to `b`.
    fn with(p: &[Event], a: usize, b: usize, new: &[Event]) -> Vec<Event> {
        // The places where it was cut are corners as long as the way there bends a little.
        let mut q = p[..=a].to_vec();
        q.extend_from_slice(&new[(a == 0) as usize..]);
        if b + 1 < p.len() {
            q.extend_from_slice(&p[b + 1..]);
        }
        q
    }

    /// Where a long path is cut into pieces: each has the corners after the first number, up to the second one. They are cut on sides
    /// that have much room beside their arcs. With `shifted` the first piece is a short one, so that the others lie across those of a
    /// time without it.
    fn pieces(&self, p: &[Event], shifted: bool) -> Vec<[usize; 2]> {
        let bends = self.turn.bends(p);
        let last = p.len() - 1;
        let room = |k: usize| self.long(p[k], p[k + 1]) - if k == 0 { 0.0 } else { bends[k - 1].half } - if k + 1 == last { 0.0 } else { bends[k].half };
        let mut out = Vec::new();
        let mut a = 0;
        while last - 1 - a > *PIECE.end() {
            let (from, to) = if shifted && a == 0 { (PIECE.start() / 2, *PIECE.start()) } else { (*PIECE.start(), *PIECE.end()) };
            let b = (a + from..=a + to).max_by(|&i, &j| room(i).total_cmp(&room(j)).then(j.cmp(&i))).unwrap_or(a + to);
            out.push([a, b]);
            a = b;
        }
        out.push([a, last]);
        out
    }

    /// The corners after `a` up to `b`, between places on the sides beside them where no arc is.
    fn piece(&self, p: &[Event], a: usize, b: usize) -> Vec<Event> {
        let last = p.len() - 1;
        let half = |k: usize| if k == 0 || k == last { 0.0 } else { self.turn.bend(self.way(p[k - 1], p[k]), self.way(p[k], p[k + 1])).half };
        // In the middle of what the two arcs leave of the side.
        let cut = |k: usize| p[k].lerp(p[k + 1], (0.5 + 0.5 * (half(k) - half(k + 1)) / self.long(p[k], p[k + 1])).clamp(0.0, 1.0));
        let first = if a == 0 { p[0] } else { cut(a) };
        let end = if b == last { p[last] } else { cut(b) };
        std::iter::once(first).chain(p[a + 1..=b.min(last - 1)].iter().copied()).chain([end]).collect()
    }

    /// The direction of a side, or its velocity.
    fn way(&self, a: Event, b: Event) -> V3 {
        if self.w.moving { (b.q - a.q) / (b.t - a.t) } else { b.q - a.q }
    }

    /// Makes a path with many corners better, one piece after the other. There is always a whole path that can be flown.
    fn refine_long(&mut self, mut p: Vec<Event>) -> (Vec<Event>, f64) {
        let mut cost = self.turn.cost(self.w, &p);
        for time in 0..TIMES {
            let before = cost;
            // From the end on, so that the numbers of the pieces that are still to come stay.
            for [a, b] in self.pieces(&p, time % 2 == 1).into_iter().rev() {
                if !(self.go)() {
                    return (p, cost);
                }
                let one = self.piece(&p, a, b);
                let q = Self::with(&p, a, b, &self.refine(&one).0);
                let now = self.turn.cost(self.w, &q);
                if now < cost && self.flies(&q, -TOUCH) {
                    (p, cost) = (q, now);
                }
            }
            self.shorten(&mut p);
            cost = self.turn.cost(self.w, &p);
            if p.len() <= LONG {
                return self.refine(&p);
            }
            if before - cost < 1e-7 * cost {
                break;
            }
        }
        (p, cost)
    }

    /// Whether the vehicle can fly a path.
    fn flies(&self, p: &[Event], grow: f64) -> bool {
        self.probe.checks.set(self.probe.checks.get() + p.len() as u64);
        p.windows(2).all(|s| self.w.reachable(s[0], s[1])) && self.turn.free(self.w, p, grow)
    }

    /// Makes a path better that can be flown as it is, and gives it back with its cost. Every step leads to another path that can be
    /// flown. One that would run into something ends there, and that is heeded from then on.
    pub fn refine(&mut self, p: &[Event]) -> (Vec<Event>, f64) {
        let mut p = p.to_vec();
        if !self.w.moving {
            p.iter_mut().for_each(|e| e.t = 0.0);
        }
        self.shorten(&mut p);
        if p.len() > LONG {
            return self.refine_long(p);
        }
        let mut ties: Vec<Tie> = Vec::new();
        // What a broken condition costs per unit: more than any of them can be worth.
        let heavy = self.heavy();
        let mut h: Vec<f64> = Vec::new();
        let mut hold: Vec<f64> = Vec::new();
        let mut cost = self.turn.cost(self.w, &p);
        for _ in 0..REFINE {
            // What there is until then can be flown.
            if p.len() < 3 || p.len() > MOST || ties.len() > MOST || !(self.go)() {
                break;
            }
            let n = (p.len() - 2) * self.d;
            if h.len() != n * n {
                h = self.curvature(&p);
            }
            self.steps += 1;
            let (rules, g) = (self.rules(&p, &ties), self.gradient(&p));
            if hold.len() != rules.len() {
                hold = vec![0.0; rules.len()];
            }
            let Some(step) = quadratic(&h, &g, &rules, &mut hold, heavy) else { break };
            let far = step.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            if !far.is_finite() {
                break;
            }
            let mut share = (0.1 * self.size / far).min(1.0) * self.room(&p, &step);
            let mut gain = 0.0;
            for _ in 0..14 {
                let mut q = self.moved(&p, &step, share);
                // Back onto what it is tied to, if that is near.
                if !self.sane(&q) || !self.keep(&mut q, &ties, &h, heavy) {
                    share *= 0.4;
                    continue;
                }
                if !self.flies(&q, -TOUCH) {
                    // The last place before it runs into something, and the first one where it does.
                    let way = |s: f64| -> Vec<Event> { p.iter().zip(&q).map(|(a, b)| a.lerp(*b, s)).collect() };
                    let (mut lo, mut hi) = (0.0, 1.0);
                    while hi - lo > 1e-4 {
                        let mid = 0.5 * (lo + hi);
                        if self.flies(&way(mid), -TOUCH) { lo = mid } else { hi = mid }
                    }
                    let mut x = way(hi);
                    let new: Vec<Tie> = self.trouble(&x).into_iter().filter(|t| !ties.contains(t)).collect();
                    if new.is_empty() {
                        share *= 0.4;
                        continue;
                    }
                    let mut at = way(lo);
                    // Where a side touches something the best path has a corner.
                    for &t in &new {
                        let bends = self.turn.bends(&x);
                        if let Some((_, Spot { piece: Piece::Side(k), s }, ..)) = self.outside(&x, &bends, t)
                            && s > 1e-6
                            && s < 1.0 - 1e-6
                            && x.len() < MOST
                        {
                            x.insert(k + 1, x[k].lerp(x[k + 1], s));
                            at.insert(k + 1, at[k].lerp(at[k + 1], s));
                        }
                    }
                    let now = self.turn.cost(self.w, &at);
                    if now <= cost {
                        (p, cost) = (at, now);
                    }
                    ties.extend(new);
                    // To go on, whether that was a gain or not: next time it knows better.
                    gain = f64::INFINITY;
                    break;
                }
                let now = self.turn.cost(self.w, &q);
                if now < cost {
                    let next = self.rules(&q, &ties);
                    if next.len() == rules.len() {
                        let s: Vec<f64> = self.flat_of(&p, &q);
                        let (a, b) = (whole(&g, &rules, &hold), whole(&self.gradient(&q), &next, &hold));
                        let y: Vec<f64> = b.iter().zip(&a).map(|(b, a)| b - a).collect();
                        learn(&mut h, &s, &y, n);
                    }
                    gain = cost - now;
                    (p, cost) = (q, now);
                    break;
                }
                share *= 0.4;
            }
            if gain > 1e-7 * cost {
                continue;
            }
            // It has come to rest. One arc may do in place of two, and straight ways may be open now.
            let had = p.len();
            let mut x = p.clone();
            if self.merge(&mut x) && self.flies(&x, -TOUCH) && self.turn.cost(self.w, &x) < cost {
                p = x;
            }
            self.shorten(&mut p);
            cost = self.turn.cost(self.w, &p);
            if p.len() == had {
                break;
            }
        }
        (p, cost)
    }

    /// What a broken condition costs per unit: more than any of them can be worth.
    fn heavy(&self) -> f64 {
        if self.w.moving { 60.0 * self.size / self.span } else { 60.0 }
    }

    /// The share of a step at which the times stay in their order, with some room.
    fn room(&self, p: &[Event], step: &[f64]) -> f64 {
        let mut share = 1.0f64;
        if self.w.moving {
            let t = |k: usize| if k == 0 || k > p.len() - 2 { 0.0 } else { step[k * self.d - 1] * self.span / self.size };
            for k in 0..p.len() - 1 {
                let (gap, less) = (p[k + 1].t - p[k].t, t(k) - t(k + 1));
                if less > 0.0 {
                    share = share.min(0.7 * gap / less);
                }
            }
        }
        share
    }

    /// The step from one path to another with as many corners.
    fn flat_of(&self, p: &[Event], q: &[Event]) -> Vec<f64> {
        let mut out = Vec::with_capacity(p.len() * self.d);
        for (a, b) in p[1..p.len() - 1].iter().zip(&q[1..]) {
            let d = b.q - a.q;
            out.extend((0..self.w.dim).map(|k| d[k]));
            if self.w.moving {
                out.push((b.t - a.t) * self.size / self.span);
            }
        }
        out
    }

    /// Leaves out corners as long as the vehicle can still fly the rest.
    fn shorten(&self, p: &mut Vec<Event>) {
        let mut i = 0;
        while i + 2 < p.len() {
            for j in (i + 2..p.len()).rev() {
                if !self.probe.free(p[i], p[j]) {
                    continue;
                }
                // Only the corners at the two ends of the new side turn in another way, and they share sides with those beside them.
                let near: Vec<Event> = p[i.saturating_sub(2)..=i].iter().chain(&p[j..(j + 3).min(p.len())]).copied().collect();
                if self.flies(&near, -TOUCH) {
                    p.drain(i + 1..j);
                    break;
                }
            }
            i += 1;
        }
    }

    fn path(&mut self, p: &[Event], ties: Vec<Tie>) -> Option<(Vec<Event>, f64)> {
        self.grown(p, ties).map(|(p, _, cost)| (p, cost))
    }

    /// The same with everything that it is tied to. Where this does not work at once, the arcs begin small and grow.
    fn grown(&mut self, p: &[Event], mut ties: Vec<Tie>) -> Option<(Vec<Event>, Vec<Tie>, f64)> {
        let mut p = p.to_vec();
        if !self.w.moving {
            p.iter_mut().for_each(|e| e.t = 0.0);
        }
        ties.dedup();
        if p.len() > MOST || p.len() < 2 {
            return None;
        }
        if let Some(found) = self.solve(p.clone(), ties.clone()) {
            return Some(found);
        }
        let full = self.turn;
        let of = |k: f64| match full {
            Turn::Radius(r) => Turn::Radius(r * k),
            Turn::Accel(a) => Turn::Accel(a / k),
        };
        // How much of the turn has been reached, and by what it grows.
        let (mut had, mut grow) = (0.0f64, 2.0f64);
        let mut from = (p, ties);
        let mut found = None;
        for _ in 0..24 {
            let next = if had == 0.0 { 1.0 / 32.0 } else { (had * grow).min(1.0) };
            self.turn = of(next);
            match self.solve(from.0.clone(), from.1.clone()) {
                Some((p, ties, cost)) => {
                    had = next;
                    if next == 1.0 {
                        found = Some((p, ties, cost));
                        break;
                    }
                    from = (p, ties);
                }
                None if had > 0.0 && grow > 1.1 => grow = f64::sqrt(grow),
                None => break,
            }
        }
        self.turn = full;
        found
    }

    /// The best path near a given one, with everything that it is tied to.
    fn solve(&mut self, mut p: Vec<Event>, mut ties: Vec<Tie>) -> Option<(Vec<Event>, Vec<Tie>, f64)> {
        for _ in 0..ROUNDS {
            self.merge(&mut p);
            if !self.settle(&mut p, &ties) {
                // Arcs that find no room side by side may still become one.
                if !self.merge(&mut p) {
                    return None;
                }
                continue;
            }
            self.probe.checks.set(self.probe.checks.get() + p.len() as u64);
            if self.merge(&mut p) {
                continue;
            }
            let found = self.trouble(&p);
            if found.is_empty() {
                let bends = self.turn.bends(&p);
                let good = self.turn.fits(&p, &bends) && p.windows(2).all(|s| self.w.reachable(s[0], s[1])) && self.turn.free(self.w, &p, -TOUCH);
                return good.then(|| (p.clone(), ties, self.turn.cost(self.w, &p)));
            }
            let had = ties.len();
            for t in found {
                if !ties.contains(&t) {
                    ties.push(t);
                }
            }
            // The edges that it runs into are heeded already, and it still does.
            if ties.len() == had || ties.len() > MOST {
                return None;
            }
        }
        None
    }

    /// The length or the time of a side.
    fn long(&self, a: Event, b: Event) -> f64 {
        if self.w.moving { b.t - a.t } else { (b.q - a.q).len() }
    }

    /// Makes one corner of two whose arcs overlap, where the sides beside them meet. Tells whether it did.
    fn merge(&self, p: &mut Vec<Event>) -> bool {
        let mut any = false;
        let mut k = 1;
        while k + 2 < p.len() {
            let bends = self.turn.bends(&p[k - 1..k + 3]);
            let side = self.long(p[k], p[k + 1]);
            // Two bends the same way: one arc can do both. Two that lead there and back cannot be one.
            let same = bends[0].out.dot(bends[1].out) > 0.0;
            if !(bends[0].half + bends[1].half > side * (1.0 - 1e-9) && same) {
                k += 1;
                continue;
            }
            match self.meet(p[k - 1], p[k], p[k + 1], p[k + 2]) {
                Some(e) => {
                    p[k] = e;
                    p.remove(k + 1);
                    any = true;
                    k = (k - 1).max(1);
                }
                None => k += 1,
            }
        }
        any
    }

    /// The event nearest to both the side from `a` to `b` and the one from `c` to `d`, beyond `b` and before `c`.
    fn meet(&self, a: Event, b: Event, c: Event, d: Event) -> Option<Event> {
        if self.w.moving {
            let (u, v) = ((b.q - a.q) / (b.t - a.t), (d.q - c.q) / (d.t - c.t));
            // Where both would be at a time, and when that is nearest.
            let (x, y) = (b.q - u * b.t, c.q - v * c.t);
            let z = u - v;
            let t = if z.len2() > 1e-18 { -(x - y).dot(z) / z.len2() } else { 0.5 * (b.t + c.t) };
            // The sides turn away from each other a little; in the middle of both the arc is as good as anywhere.
            let t = t.clamp(b.t.min(c.t), c.t.max(b.t));
            if !(t > a.t && t < d.t) {
                return None;
            }
            return Some(Event { q: (x + u * t + y + v * t) * 0.5, t });
        }
        let (u, v) = ((b.q - a.q).unit(), (c.q - d.q).unit());
        let z = c.q - b.q;
        let k = u.dot(v);
        let det = 1.0 - k * k;
        // Sides that lead there and back never meet.
        if det < 1e-9 {
            return None;
        }
        let r = (z.dot(u) - z.dot(v) * k) / det;
        let s = (z.dot(u) * k - z.dot(v)) / det;
        if r < 0.0 || s < 0.0 || r + s > 20.0 * self.size {
            return None;
        }
        Some(Event { q: (b.q + u * r + c.q + v * s) * 0.5, t: 0.0 })
    }

    /// The place on the curve, and which way it goes there, both as seen from something that moves with `u`.
    fn at(&self, p: &[Event], bends: &[Bend], spot: Spot, u: V3) -> (V3, V3) {
        match spot.piece {
            Piece::Side(k) => {
                let e = p[k].lerp(p[k + 1], spot.s);
                let way = p[k + 1].q - p[k].q;
                if self.w.moving { (e.q - u * e.t, way / (p[k + 1].t - p[k].t) - u) } else { (e.q, way) }
            }
            Piece::Arc(k) => {
                let arc = Arc::new(self.turn, p[k - 1], p[k], p[k + 1], bends[k - 1]);
                let (q, way) = (arc.at(spot.s), arc.way(spot.s));
                if self.w.moving { (q - u * (p[k].t + spot.s), way - u) } else { (q, way) }
            }
        }
    }

    /// Where the curve is nearest to the line of an edge.
    fn nearest(&self, p: &[Event], bends: &[Bend], body: usize, edge: usize) -> Spot {
        let b = &self.w.bodies[body];
        let e = &b.edges[edge];
        // Square to the edge, as seen from the body.
        let off = |q: V3| {
            let z = q - e.w;
            z - e.e * z.dot(e.e)
        };
        let mut best = (f64::INFINITY, Spot { piece: Piece::Side(0), s: 0.0 });
        let last = p.len() - 1;
        for k in 0..last {
            // The straight piece between two arcs.
            let long = self.long(p[k], p[k + 1]);
            let half = |k: usize| if k == 0 || k == last { 0.0 } else { bends[k - 1].half };
            let (lo, hi) = ((half(k) / long).min(1.0), (1.0 - half(k + 1) / long).max(0.0));
            if lo < hi {
                let see = |r: f64| off(self.at(p, bends, Spot { piece: Piece::Side(k), s: r }, b.u).0);
                let (x, y) = (see(0.0), see(1.0));
                let d = y - x;
                let r = if d.len2() > 0.0 { (-x.dot(d) / d.len2()).clamp(lo, hi) } else { lo };
                let far = (x + d * r).len2();
                if far < best.0 {
                    best = (far, Spot { piece: Piece::Side(k), s: r });
                }
            }
        }
        // The arcs after all the sides: most of them are farther away than some side at every place.
        for k in 1..last {
            if bends[k - 1].half == 0.0 {
                continue;
            }
            let c = p[k];
            let z = off(if self.w.moving { c.q - b.u * c.t } else { c.q });
            // The whole arc is as close to its corner as the ends are.
            let ends = [p[k - 1], p[k + 1]].map(|e| {
                let r = bends[k - 1].half / self.long(e, c).abs().max(1e-300);
                let d = (e.q - c.q) - if self.w.moving { b.u * (e.t - c.t) } else { V3::ZERO };
                d.len() * r
            });
            let near = z.len() - ends[0].max(ends[1]);
            if near > 0.0 && near * near > best.0 {
                continue;
            }
            let arc = Arc::new(self.turn, p[k - 1], c, p[k + 1], bends[k - 1]);
            let see = |s: f64| off(if self.w.moving { arc.at(s) - b.u * (c.t + s) } else { arc.at(s) });
            // The best of a few places, and from there by the steps of Newton as long as they lead closer.
            let n = 6;
            let step = 2.0 * arc.end / n as f64;
            let (mut m, mut s) = (f64::INFINITY, 0.0);
            for i in 0..=n {
                let x = i as f64 * step - arc.end;
                let f = see(x).len2();
                if f < m {
                    (m, s) = (f, x);
                }
            }
            for _ in 0..12 {
                let (z, v) = (see(s), off(arc.way(s) - if self.w.moving { b.u } else { V3::ZERO } + e.w));
                let (d, dd) = (z.dot(v), v.len2() + z.dot(off(arc.bow(s) + e.w)));
                let go = if dd > 0.0 { (-d / dd).clamp(-step, step) } else { -step.copysign(d) };
                let next = (s + go).clamp(-arc.end, arc.end);
                let f = see(next).len2();
                if f >= m {
                    break;
                }
                let small = (next - s).abs() < 1e-10 * arc.end;
                (m, s) = (f, next);
                if small {
                    break;
                }
            }
            if m < best.0 {
                best = (m, Spot { piece: Piece::Arc(k), s });
            }
        }
        best.1
    }

    /// How far the curve is outside of a tie, where that is, and in which direction it is measured.
    fn outside(&self, p: &[Event], bends: &[Bend], tie: Tie) -> Option<(f64, Spot, V3, V3)> {
        match tie {
            Tie::Edge { body, edge } => {
                let b = &self.w.bodies[body];
                let e = &b.edges[edge];
                let spot = self.nearest(p, bends, body, edge);
                let (q, way) = self.at(p, bends, spot, b.u);
                // Square to the edge and to the curve.
                let n = e.e.cross(way);
                if n.len2() < 1e-20 * way.len2() {
                    return None;
                }
                let n = n.unit();
                let n = if n.dot(e.n[0] + e.n[1]) < 0.0 { n * -1.0 } else { n };
                Some((n.dot(q - e.w), spot, n, b.u))
            }
            Tie::Wall { part, plane } => {
                let part = &self.w.parts[part];
                let f = &part.planes[plane];
                // The place that is deepest behind it counts. If there is none, the one nearest to it: a place far beside the wall is on the
                // way to somewhere else.
                let mut best: Option<(f64, f64, Spot)> = None;
                for k in 1..p.len() - 1 {
                    for (z, spot) in self.tips(p, bends, k, f.n, part.u) {
                        let room = f.n.dot(z) - f.d;
                        let aside = beside(&part.planes, plane, z);
                        let far = if room < 0.0 && aside <= 0.0 { room } else { room.abs() + aside };
                        if best.is_none_or(|b| far < b.0) {
                            best = Some((far, room, spot));
                        }
                    }
                }
                best.map(|(_, room, spot)| (room, spot, f.n, part.u))
            }
            Tie::Border { axis: k, high } => {
                let n = axis(k) * if high { -1.0 } else { 1.0 };
                let wall = if high { self.w.hi } else { self.w.lo };
                // The farthest place of any arc; the corners at the ends lie inside.
                let mut best: Option<(f64, Spot)> = None;
                for k in 1..p.len() - 1 {
                    for (z, spot) in self.tips(p, bends, k, n, V3::ZERO) {
                        let g = n.dot(z - wall);
                        if best.is_none_or(|b| g < b.0) {
                            best = Some((g, spot));
                        }
                    }
                }
                best.map(|(g, s)| (g, s, n, V3::ZERO))
            }
        }
    }

    /// Where the arc at corner `k` can be farthest in the direction `n` or against it, as seen from something that moves with `u`.
    fn tips(&self, p: &[Event], bends: &[Bend], k: usize, n: V3, u: V3) -> Vec<(V3, Spot)> {
        let see = |q: V3, t: f64| if self.w.moving { q - u * t } else { q };
        if bends[k - 1].half == 0.0 {
            return vec![(see(p[k].q, p[k].t), Spot { piece: Piece::Side(k), s: 0.0 })];
        }
        let arc = Arc::new(self.turn, p[k - 1], p[k], p[k + 1], bends[k - 1]);
        arc.turns(n, u).map(|s| (see(arc.at(s), p[k].t + s), Spot { piece: Piece::Arc(k), s })).collect()
    }

    /// Everything that the curve runs into: the edge or the face at which it gets out of each body soonest.
    fn trouble(&self, p: &[Event]) -> Vec<Tie> {
        let bends = self.turn.bends(p);
        let last = p.len() - 1;
        let mut out: Vec<Tie> = Vec::new();
        let mut take = |t: Option<Tie>| {
            if let Some(t) = t.filter(|t| !out.contains(t)) {
                out.push(t);
            }
        };
        let half = |k: usize| if k == 0 || k == last { 0.0 } else { bends[k - 1].half };
        for k in 0..last {
            let (a, b) = (p[k], p[k + 1]);
            let long = self.long(a, b);
            let (lo, hi) = ((half(k) / long).min(1.0), (1.0 - half(k + 1) / long).max(0.0));
            if lo < hi {
                let (x, y) = (a.lerp(b, lo), a.lerp(b, hi));
                self.w.near(x, y, |i| {
                    let part = &self.w.parts[i];
                    if let Some((r, s)) = part.cut(x, y, -TOUCH) {
                        let spot = Spot { piece: Piece::Side(k), s: lo + (hi - lo) * 0.5 * (r + s) };
                        take(self.exit(p, &bends, spot, i));
                    }
                    false
                });
            }
            if k > 0 && bends[k - 1].half > 0.0 {
                let arc = Arc::new(self.turn, p[k - 1], a, b, bends[k - 1]);
                let hull = [a.lerp(p[k - 1], half(k) / self.long(p[k - 1], a)), a, a.lerp(b, half(k) / long)];
                arc.within(self.w, hull, -TOUCH, |i, (r, s)| {
                    take(self.exit(p, &bends, Spot { piece: Piece::Arc(k), s: 0.5 * (r + s) }, i));
                });
                for k in 0..self.w.dim {
                    for s in arc.turns(axis(k), V3::ZERO) {
                        let x = arc.at(s)[k];
                        if x < self.w.lo[k] - 1e-9 {
                            take(Some(Tie::Border { axis: k, high: false }));
                        }
                        if x > self.w.hi[k] + 1e-9 {
                            take(Some(Tie::Border { axis: k, high: true }));
                        }
                    }
                }
            }
        }
        out
    }

    /// The edge of a body over which a place inside of one of its parts is nearest to the outside, square to the way of the curve. Or the
    /// face, if an arc beside that place dips into the part and out again through the same one.
    fn exit(&self, p: &[Event], bends: &[Bend], spot: Spot, part: usize) -> Option<Tie> {
        let body = self.w.parts[part].body;
        let b = &self.w.bodies[body];
        let (q, way) = self.at(p, bends, spot, b.u);
        let mut best: Option<(f64, Tie)> = None;
        let ends = match spot.piece {
            Piece::Side(k) => k..k + 2,
            Piece::Arc(k) => k..k + 1,
        };
        let planes = &self.w.parts[part].planes;
        for (i, f) in planes.iter().enumerate().filter(|(i, _)| self.w.parts[part].hard[*i] > 0.0) {
            for k in ends.clone().filter(|&k| k > 0 && k + 1 < p.len()) {
                // How deep it dips in at most, if that is inside of the part.
                let deep = self.tips(p, bends, k, f.n, b.u).iter().map(|(z, _)| (f.d - f.n.dot(*z), *z)).max_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((deep, z)) = deep
                    && deep > 0.0
                    && beside(planes, i, z) <= 0.0
                    && best.is_none_or(|b| deep < b.0)
                {
                    best = Some((deep, Tie::Wall { part, plane: i }));
                }
            }
        }
        for (j, e) in b.edges.iter().enumerate() {
            let n = e.e.cross(way);
            if n.len2() < 1e-12 * way.len2() {
                continue;
            }
            let n = n.unit();
            let n = if n.dot(e.n[0] + e.n[1]) < 0.0 { n * -1.0 } else { n };
            // Only an edge that stands out in this direction: between the normals of its two faces.
            let (c, x, y) = (e.n[0].dot(e.n[1]), n.dot(e.n[0]), n.dot(e.n[1]));
            if x - c * y < -1e-6 || y - c * x < -1e-6 {
                continue;
            }
            // Beside the end of the edge another one is nearer.
            let z = q - e.w;
            let along = z.dot(e.e);
            let aside = if self.w.dim == 3 { (-along).max(along - e.len).max(0.0) } else { 0.0 };
            let deep = -n.dot(z);
            if deep < -1e-9 * self.size {
                continue;
            }
            let far = deep + aside;
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, Tie::Edge { body, edge: j }));
            }
        }
        best.map(|b| b.1)
    }

    /// How much corner `k` turns, as an angle or as a change of the velocity, and how that changes with the numbers of the three
    /// corners around it.
    fn bow(&self, a: Event, b: Event, c: Event) -> (f64, [[f64; 4]; 3]) {
        let mut g = [[0.0; 4]; 3];
        let mut put = |k: usize, q: V3, t: f64| {
            g[k][0] += q.x;
            g[k][1] += q.y;
            g[k][2] += q.z;
            g[k][3] += t;
        };
        if self.w.moving {
            let (r, s) = (b.t - a.t, c.t - b.t);
            let (u, v) = ((b.q - a.q) / r, (c.q - b.q) / s);
            let jump = v - u;
            let j = jump.len();
            if j < 1e-14 {
                return (0.0, g);
            }
            let n = jump / j;
            // Of `v`: its place comes with 1/s and its time with -v/s, and the same for `u`.
            put(2, n / s, -n.dot(v) / s);
            put(1, n * (-1.0 / s) - n / r, n.dot(v) / s + n.dot(u) / r);
            put(0, n / r, -n.dot(u) / r);
            return (j, g);
        }
        let (r, s) = ((b.q - a.q).len(), (c.q - b.q).len());
        let (u, v) = ((b.q - a.q) / r, (c.q - b.q) / s);
        let (j, m) = ((v - u).len(), (v + u).len());
        let angle = 2.0 * libm::atan2(j, m);
        if j < 1e-12 {
            return (0.0, g);
        }
        // Turning each side away from the other one makes the angle grow.
        let (x, y) = (v - u * u.dot(v), u - v * u.dot(v));
        let sin = x.len().max(1e-14);
        let (x, y) = (x * (-1.0 / (sin * r)), y * (-1.0 / (sin * s)));
        // `x` is what the angle gains per step of `u`, `y` per step of `v`.
        put(1, x - y, 0.0);
        put(0, x * -1.0, 0.0);
        put(2, y, 0.0);
        (angle, g)
    }

    /// How the half of an arc, and what it saves, change with the turn at its corner.
    fn slopes(&self, bow: f64) -> (f64, f64) {
        match self.turn {
            Turn::Radius(r) => {
                let tan = libm::tan(0.5 * bow);
                (0.5 * r * (1.0 + tan * tan), r * tan * tan)
            }
            Turn::Accel(a) => (0.5 / a, bow * bow / (4.0 * a)),
        }
    }

    /// The gradient of the cost.
    fn gradient(&self, p: &[Event]) -> Vec<f64> {
        let last = p.len() - 1;
        let mut g = vec![[0.0f64; 4]; last + 1];
        let mut put = |k: usize, q: V3, t: f64| {
            g[k][0] += q.x;
            g[k][1] += q.y;
            g[k][2] += q.z;
            g[k][3] += t;
        };
        for k in 0..last {
            let d = p[k + 1].q - p[k].q;
            if self.w.moving {
                let v = d / (p[k + 1].t - p[k].t);
                let e = 0.5 * v.len2();
                put(k + 1, v, -e);
                put(k, v * -1.0, e);
            } else {
                let u = d.unit();
                put(k + 1, u, 0.0);
                put(k, u * -1.0, 0.0);
            }
        }
        for k in 1..last {
            let (bow, d) = self.bow(p[k - 1], p[k], p[k + 1]);
            let less = self.slopes(bow).1;
            for (i, d) in d.iter().enumerate() {
                for (x, y) in g[k - 1 + i].iter_mut().zip(d) {
                    *x -= less * y;
                }
            }
        }
        self.flat(&g)
    }

    /// The numbers of the corners between the ends, in units in which a step in time counts as one in space.
    fn flat(&self, g: &[[f64; 4]]) -> Vec<f64> {
        let mut out = Vec::with_capacity(g.len() * self.d);
        for x in &g[1..g.len() - 1] {
            out.extend_from_slice(&x[..self.w.dim]);
            if self.w.moving {
                out.push(x[3] * self.span / self.size);
            }
        }
        out
    }

    /// The path after a step.
    fn moved(&self, p: &[Event], step: &[f64], far: f64) -> Vec<Event> {
        let mut q = p.to_vec();
        for (e, s) in q[1..].iter_mut().zip(step.chunks(self.d)) {
            e.q.x += far * s[0];
            e.q.y += far * s[1];
            if self.w.dim == 3 {
                e.q.z += far * s[2];
            }
            if self.w.moving {
                e.t += far * s[self.d - 1] * self.span / self.size;
            }
        }
        q
    }

    /// Second derivatives of the cost without its arcs, which are never less than those with them.
    fn curvature(&self, p: &[Event]) -> Vec<f64> {
        let (d, m) = (self.d, p.len() - 2);
        let n = m * d;
        let mut h = vec![0.0; n * n];
        for k in 0..=m {
            let way = p[k + 1].q - p[k].q;
            let mut b = [[0.0; 4]; 4];
            if self.w.moving {
                let i = 1.0 / (p[k + 1].t - p[k].t);
                let v = way * i;
                let f = self.span / self.size;
                for x in 0..self.w.dim {
                    b[x][x] = i;
                    b[x][d - 1] = -v[x] * i * f;
                    b[d - 1][x] = b[x][d - 1];
                }
                b[d - 1][d - 1] = v.len2() * i * f * f;
            } else {
                let l = way.len();
                let u = way / l;
                for x in 0..d {
                    for y in 0..d {
                        b[x][y] = ((x == y) as u8 as f64 - u[x] * u[y]) / l;
                    }
                }
            }
            for x in 0..d {
                for y in 0..d {
                    let mut put = |i: usize, j: usize, s: f64| {
                        // The ends stay where they are.
                        if i >= 1 && i <= m && j >= 1 && j <= m {
                            h[((i - 1) * d + x) * n + (j - 1) * d + y] += s * b[x][y];
                        }
                    };
                    put(k, k, 1.0);
                    put(k + 1, k + 1, 1.0);
                    put(k, k + 1, -1.0);
                    put(k + 1, k, -1.0);
                }
            }
        }
        // A corner on a straight way has nothing that holds it.
        let most = (0..n).map(|i| h[i * n + i]).fold(0.0, f64::max);
        for i in 0..n {
            h[i * n + i] += 1e-3 * most;
        }
        h
    }

    /// All conditions that matter at a path.
    fn rules(&self, p: &[Event], ties: &[Tie]) -> Vec<Rule> {
        let bends = self.turn.bends(p);
        let last = p.len() - 1;
        let mut out = Vec::new();
        let zero = || vec![[0.0f64; 4]; last + 1];
        for &tie in ties {
            let Some((room, spot, n, u)) = self.outside(p, &bends, tie) else {
                out.push(Rule { row: vec![0.0; (last - 1) * self.d], room: 0.0 });
                continue;
            };
            let mut g = zero();
            match spot.piece {
                Piece::Side(k) => {
                    for (i, r) in [(k, 1.0 - spot.s), (k + 1, spot.s)] {
                        (g[i][0], g[i][1], g[i][2], g[i][3]) = (n.x * r, n.y * r, n.z * r, -n.dot(u) * r);
                    }
                }
                Piece::Arc(k) => {
                    // By small steps of the three corners that make the arc.
                    let h = 1e-6 * self.size;
                    let f = self.span / self.size;
                    let look = |i: usize, x: usize, h: f64| {
                        let mut q = [p[k - 1], p[k], p[k + 1]];
                        match x {
                            0 => q[i].q.x += h,
                            1 => q[i].q.y += h,
                            2 => q[i].q.z += h,
                            _ => q[i].t += h * f,
                        }
                        let bend = self.turn.bends(&q)[0];
                        let arc = Arc::new(self.turn, q[0], q[1], q[2], bend);
                        // The same share of the arc.
                        let s = spot.s;
                        n.dot(arc.at(s)) - if self.w.moving { n.dot(u) * (q[1].t + s) } else { 0.0 }
                    };
                    for i in 0..3 {
                        for x in (0..self.w.dim).chain(self.w.moving.then_some(3)) {
                            let d = (look(i, x, h) - look(i, x, -h)) / (2.0 * h);
                            g[k - 1 + i][x] = if x == 3 { d / f } else { d };
                        }
                    }
                }
            }
            out.push(Rule { row: self.flat(&g), room });
        }
        // Arcs on their sides, and the speed on them, both as lengths.
        let speed = if self.w.moving { self.size / self.span } else { 1.0 };
        let half = |k: usize| if k == 0 || k == last { 0.0 } else { bends[k - 1].half };
        for k in 0..last {
            let long = self.long(p[k], p[k + 1]);
            let room = long - half(k) - half(k + 1);
            if (k > 0 || k + 1 < last) && room < 0.3 * long {
                let mut g = zero();
                if self.w.moving {
                    g[k + 1][3] += 1.0;
                    g[k][3] -= 1.0;
                } else {
                    let u = (p[k + 1].q - p[k].q).unit();
                    for x in 0..3 {
                        g[k + 1][x] += u[x];
                        g[k][x] -= u[x];
                    }
                }
                for c in [k, k + 1] {
                    if c > 0 && c < last {
                        let (bow, d) = self.bow(p[c - 1], p[c], p[c + 1]);
                        let more = self.slopes(bow).0;
                        for (i, d) in d.iter().enumerate() {
                            for (x, y) in g[c - 1 + i].iter_mut().zip(d) {
                                *x -= more * y;
                            }
                        }
                    }
                }
                let row = self.flat(&g).iter().map(|x| x * speed).collect();
                // A little is kept free, so that the last digits do not matter.
                out.push(Rule { row, room: (room - 1e-7 * long) * speed });
            }
            if self.w.moving {
                let v = (p[k + 1].q - p[k].q) / long;
                let fast = v.len();
                if fast > 0.9 * self.w.vmax {
                    let mut g = zero();
                    let u = v / fast;
                    for (i, s) in [(k + 1, 1.0), (k, -1.0)] {
                        (g[i][0], g[i][1], g[i][2], g[i][3]) = (-s * u.x / long, -s * u.y / long, -s * u.z / long, s * fast / long);
                    }
                    let row = self.flat(&g).iter().map(|x| x * self.span).collect();
                    out.push(Rule { row, room: (self.w.vmax * (1.0 - 1e-9) - fast) * self.span });
                }
            }
        }
        out
    }

    /// Brings the corners to their best places for what ties the path has. False if they find none.
    fn settle(&mut self, p: &mut Vec<Event>, ties: &[Tie]) -> bool {
        if p.len() < 3 {
            return true;
        }
        let heavy = self.heavy();
        let price = |s: &Self, p: &[Event], rules: &[Rule]| s.turn.cost(s.w, p) + heavy * rules.iter().map(|r| (-r.room).max(0.0)).sum::<f64>();
        let mut h = self.curvature(p);
        let mut rules = self.rules(p, ties);
        let mut now = price(self, p, &rules);
        let n = (p.len() - 2) * self.d;
        let small = 1e-9 * self.size;
        let mut hold: Vec<f64> = Vec::new();
        let none = vec![0.0; n];
        // By how much the conditions were broken at best, and for how many steps that has hardly become less.
        let (mut least, mut stuck) = (f64::INFINITY, 0);
        for r in 0..STEPS {
            let lack: f64 = rules.iter().map(|r| (-r.room).max(0.0)).sum();
            stuck = if lack < 0.8 * least || lack < 1e-4 * self.size { 0 } else { stuck + 1 };
            least = least.min(lack);
            if stuck > HOPE {
                return false;
            }
            self.steps += 1;
            if !(self.go)() {
                return false;
            }
            let g = self.gradient(p);
            if hold.len() != rules.len() {
                hold = vec![0.0; rules.len()];
            }
            let Some(step) = quadratic(&h, &g, &rules, &mut hold, heavy) else { return false };
            let far = step.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            let broken = rules.iter().map(|r| -r.room).fold(0.0, f64::max);
            if far < small && broken < 10.0 * small {
                return true;
            }
            if !far.is_finite() {
                return false;
            }
            // No farther than a part of the way, and the times stay in their order.
            let mut share = (0.3 * self.size / far).min(1.0).min(self.room(p, &step));
            let mut done = false;
            for i in 0..12 {
                let mut q = self.moved(p, &step, share);
                let mut next = self.rules(&q, ties);
                let mut cost = price(self, &q, &next);
                // The conditions are curved, so a good step can leave them a little. Then a second one leads back.
                if i == 0
                    && cost > now
                    && let Some(back) = quadratic(&h, &none, &next, &mut vec![0.0; next.len()], heavy)
                {
                    let again = self.moved(&q, &back, 1.0);
                    if self.sane(&again) {
                        let rules = self.rules(&again, ties);
                        let better = price(self, &again, &rules);
                        if better < cost {
                            (q, next, cost) = (again, rules, better);
                        }
                    }
                }
                if cost.is_finite() && cost <= now + 1e-12 * now.abs() {
                    // What the gradient of cost and conditions together has changed by tells how the problem bends.
                    let s: Vec<f64> = step.iter().map(|x| x * share).collect();
                    if next.len() == rules.len() {
                        let (a, b) = (whole(&g, &rules, &hold), whole(&self.gradient(&q), &next, &hold));
                        let y: Vec<f64> = b.iter().zip(&a).map(|(b, a)| b - a).collect();
                        learn(&mut h, &s, &y, n);
                    }
                    done = share == 1.0 || now - cost > 0.0;
                    let gain = now - cost;
                    *p = q;
                    rules = next;
                    now = cost;
                    // What is left is below the rounding of the sum.
                    if gain < 1e-13 * now.abs() && r > 3 {
                        return self.keep(p, ties, &h, heavy);
                    }
                    break;
                }
                share *= 0.4;
            }
            if !done {
                // It can go no further: that is the end, good or bad.
                break;
            }
        }
        self.keep(p, ties, &h, heavy)
    }

    /// Whether the corners are somewhere at all, and their times in order.
    fn sane(&self, p: &[Event]) -> bool {
        p.iter().all(|e| e.q.len2().is_finite()) && p.windows(2).all(|w| if self.w.moving { w[1].t > w[0].t } else { (w[1].q - w[0].q).len2() > 0.0 })
    }

    /// Moves the corners as little as it takes for the conditions to be kept to the last digits. False if they cannot be.
    fn keep(&self, p: &mut Vec<Event>, ties: &[Tie], h: &[f64], heavy: f64) -> bool {
        let none = vec![0.0; (p.len() - 2) * self.d];
        for _ in 0..6 {
            let rules = self.rules(p, ties);
            if rules.iter().all(|r| r.room > -0.3 * TOUCH) {
                return true;
            }
            // Whatever is broken by more than this is so for a reason.
            if rules.iter().any(|r| r.room < -1e-2 * self.size) {
                return false;
            }
            let Some(step) = quadratic(h, &none, &rules, &mut vec![0.0; rules.len()], heavy) else { return false };
            let q = self.moved(p, &step, 1.0);
            if !self.sane(&q) {
                return false;
            }
            *p = q;
        }
        self.rules(p, ties).iter().all(|r| r.room > -0.3 * TOUCH)
    }
}

/// How far a place is beside one plane of a convex part: outside of the others.
fn beside(planes: &[Plane], one: usize, z: V3) -> f64 {
    planes.iter().enumerate().filter(|(i, _)| *i != one).map(|(_, f)| f.n.dot(z) - f.d).fold(0.0, f64::max)
}

/// The gradient of the cost less the forces of the conditions.
fn whole(g: &[f64], rules: &[Rule], hold: &[f64]) -> Vec<f64> {
    let mut g = g.to_vec();
    for (r, l) in rules.iter().zip(hold) {
        for (x, y) in g.iter_mut().zip(&r.row) {
            *x -= l * y;
        }
    }
    g
}

/// The formula of Broyden, Fletcher, Goldfarb and Shanno, damped as Powell does so that the matrix stays positive.
fn learn(h: &mut [f64], s: &[f64], y: &[f64], n: usize) {
    let hs: Vec<f64> = (0..n).map(|i| dot(&h[i * n..(i + 1) * n], s)).collect();
    let (shs, sy) = (dot(s, &hs), dot(s, y));
    if shs <= 1e-300 {
        return;
    }
    let k = if sy >= 0.2 * shs { 1.0 } else { 0.8 * shs / (shs - sy) };
    let r: Vec<f64> = y.iter().zip(&hs).map(|(y, b)| k * y + (1.0 - k) * b).collect();
    let sr = dot(s, &r);
    if !(sr > 1e-300 && sr.is_finite()) {
        return;
    }
    for i in 0..n {
        for j in 0..n {
            h[i * n + j] += r[i] * r[j] / sr - hs[i] * hs[j] / shs;
        }
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The step of least `1/2 d.H.d + g.d` that keeps all conditions. One that cannot be kept is broken as little as `heavy` per unit pays
/// for. `hold` are the forces of the conditions, from the last problem to the next.
fn quadratic(h: &[f64], g: &[f64], rules: &[Rule], hold: &mut [f64], heavy: f64) -> Option<Vec<f64>> {
    let n = g.len();
    // The root of the matrix.
    let mut l = h.to_vec();
    for i in 0..n {
        for j in 0..=i {
            let mut s = l[i * n + j];
            for k in 0..j {
                s -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if s.is_nan() || s <= 0.0 {
                    return None;
                }
                l[i * n + i] = s.sqrt();
            } else {
                l[i * n + j] = s / l[j * n + j];
            }
        }
    }
    let solve = |b: &[f64]| {
        let mut x = b.to_vec();
        for i in 0..n {
            for k in 0..i {
                x[i] -= l[i * n + k] * x[k];
            }
            x[i] /= l[i * n + i];
        }
        for i in (0..n).rev() {
            for k in i + 1..n {
                x[i] -= l[k * n + i] * x[k];
            }
            x[i] /= l[i * n + i];
        }
        x
    };
    let free = solve(g);
    let rows: Vec<Vec<f64>> = rules.iter().map(|r| solve(&r.row)).collect();
    let m = rules.len();
    let ties: Vec<f64> = (0..m * m).map(|i| dot(&rules[i / m.max(1)].row, &rows[i % m.max(1)])).collect();
    // What every condition lacks at the step without any force.
    let need: Vec<f64> = rules.iter().map(|r| dot(&r.row, &free) - r.room).collect();
    for _ in 0..400 {
        let mut most = 0.0f64;
        for i in 0..m {
            let d = ties[i * m + i];
            if d <= 1e-300 {
                continue;
            }
            let x = (hold[i] + (need[i] - dot(&ties[i * m..(i + 1) * m], hold)) / d).clamp(0.0, heavy);
            most = most.max((x - hold[i]).abs());
            hold[i] = x;
        }
        if most < 1e-13 * heavy {
            break;
        }
    }
    let mut step: Vec<f64> = free.iter().map(|x| -x).collect();
    for (r, f) in rows.iter().zip(hold.iter()) {
        for (s, x) in step.iter_mut().zip(r) {
            *s += f * x;
        }
    }
    Some(step)
}
