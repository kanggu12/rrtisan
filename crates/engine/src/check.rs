//! The referee: checks a finished path against the map as it was drawn.
//!
//! It shares only the reading of the shapes with the planners. They ask whether a line enters convex parts that were
//! cut and grown by `world`; this file measures the distance between every segment and the drawn outlines, rims and
//! faces. A path counts as solved only if both agree.
//!
//! Where the vehicle needs room to turn the path has an arc at every corner. Those are drawn here as Bezier curves, of the
//! second degree for a constant acceleration and with a weight for a circle, and not as the planners write them. Lines that
//! stay close to a curve stand for it, and the nearer something is the closer they are.

use crate::geometry::hull::{self, Poly};
use crate::geometry::polygon::{P2, Region};
use crate::map::scene::{Obstacle, Scene};
use crate::math::{Event, V3, action, v3};
use crate::rewire::arcs::Turn;
use serde::Serialize;

/// Rounding that is forgiven, in units of the map.
pub const TOL: f64 = 2e-6;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Verdict {
    pub ok: bool,
    /// What is wrong, in words; empty if nothing is.
    pub fault: String,
    /// Least distance between the surface of the vehicle and an obstacle; negative inside, absent on empty maps.
    pub clearance: Option<f64>,
    /// The obstacle that the fault is about, counted from 0. In the words it is counted from 1, as on the pages.
    pub fault_by: Option<usize>,
    /// Obstacle at the least distance.
    pub nearest: Option<usize>,
    /// Where along the path that is, as segment number plus share.
    pub at: f64,
    pub length: f64,
    /// Kinetic action per mass, for paths with times.
    pub action: Option<f64>,
    pub duration: Option<f64>,
    pub top_speed: Option<f64>,
}

enum Shape {
    Upright(Region, [f64; 2]),
    Hull(Poly),
}

/// The arc at a corner: a Bezier curve between two places on the sides beside it.
struct Bow {
    x: Event,
    c: Event,
    y: Event,
    /// Of the corner: one for a constant acceleration, the cosine of half the angle for a circle.
    weight: f64,
    /// The radius, if it is a circle.
    round: Option<f64>,
    /// Share of the side before the corner that it leaves over, and that of the side after it which it takes.
    from: f64,
    to: f64,
}

impl Bow {
    fn at(&self, u: f64) -> Event {
        let (a, b, c) = ((1.0 - u) * (1.0 - u), 2.0 * u * (1.0 - u) * self.weight, u * u);
        let all = a + b + c;
        Event { q: (self.x.q * a + self.c.q * b + self.y.q * c) / all, t: (self.x.t * a + self.c.t * b + self.y.t * c) / all }
    }

    /// How far a line between two places on it can be from the curve.
    fn sag(&self, u: f64, v: f64) -> f64 {
        if let Some(r) = self.round {
            let half = 0.5 * (self.at(v).q - self.at(u).q).len();
            return r - (r * r - half * half).max(0.0).sqrt();
        }
        (self.x.q - self.c.q * 2.0 + self.y.q).len() / 4.0 * (v - u) * (v - u)
    }

    /// Its length and its action.
    fn measure(&self) -> (f64, f64) {
        let t = self.y.t - self.x.t;
        if let Some(r) = self.round {
            return (2.0 * r * libm::acos(self.weight.clamp(-1.0, 1.0)), 0.0);
        }
        // The velocity goes from that of one side to that of the other, evenly.
        let (v, w) = ((self.c.q - self.x.q) * (2.0 / t), (self.y.q - self.c.q) * (2.0 / t));
        let n = 32;
        let sum: f64 = (0..=n)
            .map(|k| {
                v.lerp(w, k as f64 / n as f64).len()
                    * if k == 0 || k == n {
                        1.0
                    } else if k % 2 == 1 {
                        4.0
                    } else {
                        2.0
                    }
            })
            .sum();
        (sum * t / (3.0 * n as f64), t * (v.len2() + v.dot(w) + w.len2()) / 6.0)
    }
}

/// The arcs of a path at the corners that have one, or what is wrong with them.
fn bows(path: &[Event], turn: Turn) -> Result<Vec<Option<Bow>>, String> {
    let long = |a: Event, b: Event| if let Turn::Accel(_) = turn { b.t - a.t } else { (b.q - a.q).len() };
    let mut out = Vec::new();
    // What the arc before has left of the side.
    let mut taken = 0.0;
    for (k, w) in path.windows(3).enumerate() {
        let (l, m) = (long(w[0], w[1]), long(w[1], w[2]));
        let (u, v) = ((w[1].q - w[0].q) / l, (w[2].q - w[1].q) / m);
        let (half, weight, round) = match turn {
            Turn::Radius(r) => {
                let angle = libm::atan2(u.cross(v).len(), u.dot(v));
                if angle > std::f64::consts::PI - 1e-5 {
                    return Err(format!("the path turns back at point {}", k + 2));
                }
                (r * libm::tan(0.5 * angle), libm::cos(0.5 * angle), Some(r))
            }
            Turn::Accel(a) => ((v - u).len() / (2.0 * a), 1.0, None),
        };
        // The last corner has the whole rest of the side after it.
        if taken + half > l * (1.0 + 1e-6) || (k + 3 == path.len() && half > m * (1.0 + 1e-6)) {
            return Err(format!("there is no room for the vehicle to turn at point {}", k + 2));
        }
        taken = half;
        let (x, y) = ((half / l).min(1.0), (half / m).min(1.0));
        out.push((half > 1e-12 * l).then(|| Bow { x: w[1].lerp(w[0], x), c: w[1], y: w[1].lerp(w[2], y), weight, round, from: 1.0 - x, to: y }));
    }
    Ok(out)
}

/// The path as the vehicle flies it, in lines, and where on the path each of their ends is.
fn flown(s: &Scene, path: &[Event], bows: &[Option<Bow>]) -> (Vec<Event>, Vec<f64>) {
    let limit = s.vehicle.radius + s.vehicle.margin + 2.0 * TOL;
    let moving = s.moving();
    let all: Vec<_> = s.obstacles.iter().filter_map(|o| Shape::of(s, o).map(|g| (g.bounds(), g, o.legs()))).collect();
    let (mut lo, hi) = (s.area[0].0, s.area[1].0);
    if s.dim == 3 {
        lo.z = lo.z.max(s.ground(path[0].q));
    }
    // Whether the line leaves it open how close the curve comes, `d` being what it has more than it needs. Where it is far inside of
    // something the curve is there too, and to a thousandth as deep.
    let open = |d: f64, sag: f64| d <= sag && d > -1000.0 * sag;
    let near = |a: Event, b: Event, sag: f64| {
        (0..s.dim).any(|k| open(a.q[k].min(b.q[k]) - lo[k], sag) || open(hi[k] - a.q[k].max(b.q[k]), sag))
            || all.iter().any(|(bounds, shape, legs)| {
                legs.iter().any(|&(t0, t1, by, u)| {
                    let (mut p, mut q) = (a, b);
                    if moving {
                        let dt = b.t - a.t;
                        let (x, y) = (((t0 - a.t) / dt).max(0.0), ((t1 - a.t) / dt).min(1.0));
                        if x > y {
                            return false;
                        }
                        (p, q) = (a.lerp(b, x), a.lerp(b, y));
                    }
                    let see = |e: Event| e.q - by - if moving { u * e.t } else { V3::ZERO };
                    bounds.gap(see(p), see(q)) <= limit + sag && open(shape.distance(see(p), see(q)).0 - limit, sag)
                })
            })
    };
    let (mut out, mut at) = (vec![path[0]], vec![0.0]);
    for (k, bow) in bows.iter().enumerate() {
        let k = k as f64;
        let Some(b) = bow else {
            out.push(path[k as usize + 1]);
            at.push(k + 1.0);
            continue;
        };
        // Where a share of the curve is on the path: the first half before the corner, the other one after it.
        let place = |u: f64| if u < 0.5 { k + b.from + (1.0 - b.from) * 2.0 * u } else { k + 1.0 + b.to * (2.0 * u - 1.0) };
        let mut todo = vec![(0.5, 1.0), (0.0, 0.5)];
        out.push(b.x);
        at.push(place(0.0));
        while let Some((u, v)) = todo.pop() {
            let sag = b.sag(u, v);
            if sag > 0.2 * TOL && near(b.at(u), b.at(v), sag) {
                let m = 0.5 * (u + v);
                todo.extend([(m, v), (u, m)]);
            } else {
                out.push(b.at(v));
                at.push(place(v));
            }
        }
    }
    out.push(path[path.len() - 1]);
    at.push((path.len() - 1) as f64);
    // Two arcs may follow each other without anything between them. The last point stays in any case.
    let mut kept: Vec<usize> = Vec::with_capacity(out.len());
    for k in 0..out.len() {
        if let Some(&j) = kept.last()
            && out[k].gap2(out[j]) < 1e-20
        {
            if k + 1 < out.len() {
                continue;
            }
            kept.pop();
        }
        kept.push(k);
    }
    (kept.iter().map(|&k| out[k]).collect(), kept.iter().map(|&k| at[k]).collect())
}

/// The points of a path that are not at the same place as the one before, by their numbers; both ends at least.
pub fn once(path: &[Event], moving: bool) -> Vec<usize> {
    let same = |k: usize| path[k - 1].q == path[k].q && (!moving || path[k - 1].t == path[k].t);
    let mut out: Vec<usize> = (0..path.len()).filter(|&k| k == 0 || !same(k)).collect();
    if out.len() == 1 && path.len() > 1 {
        out.push(path.len() - 1);
    }
    out
}

/// Judges a path. In maps without motion the times of its events are ignored. With `turn` it has an arc at every corner.
pub fn judge(s: &Scene, path: &[Event], turn: Option<Turn>) -> Verdict {
    let mut v = Verdict::default();
    let moving = s.moving();
    // A corner that is there twice is one corner: without this neither of the two has an angle, and nobody would look at its arc.
    let once = if turn.is_some() { once(path, moving) } else { Vec::new() };
    if (2..path.len()).contains(&once.len()) {
        let mut v = judge(s, &once.iter().map(|&k| path[k]).collect::<Vec<_>>(), turn);
        // Its place is told by the numbers that the points have in the path that was given.
        let leg = v.at.floor() as usize;
        if let Some(&next) = once.get(leg + 1) {
            v.at += (next - 1 - leg) as f64;
        }
        return v;
    }
    let fail = |mut v: Verdict, why: String| {
        v.fault = why;
        v
    };
    if path.len() < 2 {
        return fail(v, "there is no path".into());
    }
    v.length = path.windows(2).map(|w| (w[1].q - w[0].q).len()).sum();
    let (a, z) = (path[0], path[path.len() - 1]);
    if (a.q - s.start.0).len() > TOL || (z.q - s.goal.0).len() > TOL {
        return fail(v, "the path does not lead from the start to the goal".into());
    }
    if moving {
        let t = s.duration.unwrap_or(0.0);
        v.action = Some(path.windows(2).map(|w| action(w[0], w[1])).sum());
        v.duration = Some(z.t - a.t);
        if a.t.abs() > TOL || z.t > t + TOL {
            return fail(v, "the path does not fit into the time of the map".into());
        }
        let mut top = 0.0f64;
        for (i, w) in path.windows(2).enumerate() {
            let dt = w[1].t - w[0].t;
            if dt <= 0.0 {
                return fail(v, format!("segment {} does not go forward in time", i + 1));
            }
            top = top.max((w[1].q - w[0].q).len() / dt);
        }
        v.top_speed = Some(top);
        if top > s.vehicle.speed * (1.0 + 1e-6) {
            return fail(v, format!("the path needs a speed of {top:.3}"));
        }
    }
    // From here on the path is what the vehicle flies, and `spot` tells where on the given one a place of it is.
    let (fine, places);
    let mut path = path;
    let mut spots: Option<&[f64]> = None;
    if let Some(turn) = turn.filter(|_| path.len() > 2) {
        let bows = match bows(path, turn) {
            Ok(b) => b,
            Err(why) => return fail(v, why),
        };
        for (w, b) in path.windows(3).zip(&bows) {
            let Some(b) = b else { continue };
            let (length, act) = b.measure();
            v.length += length - (w[1].q - b.x.q).len() - (b.y.q - w[1].q).len();
            v.action = v.action.map(|a| a + act - action(b.x, b.c) - action(b.c, b.y));
        }
        (fine, places) = flown(s, path, &bows);
        (path, spots) = (&fine, Some(places.as_slice()));
    }
    let spot = |i: usize, share: f64| spots.map_or(i as f64 + share, |p| p[i] + (p[i + 1] - p[i]) * share);
    let (lo, hi) = (s.area[0].0, s.area[1].0);
    for (i, p) in path.iter().enumerate() {
        let i = spots.map_or(i, |p| p[i].round() as usize);
        if (0..s.dim).any(|k| p.q[k] < lo[k] - TOL || p.q[k] > hi[k] + TOL) {
            return fail(v, format!("point {} lies outside the area", i + 1));
        }
        if s.dim == 3 && p.q.z < s.ground(path[0].q) - TOL {
            return fail(v, format!("the path comes too close to the ground at point {}", i + 1));
        }
    }
    if moving && z.t < s.duration.unwrap_or(0.0) - TOL {
        // Whoever is early stays at the goal.
        let end = Event { t: s.duration.unwrap_or(0.0), ..z };
        if let Some(k) = (0..s.obstacles.len()).find(|&k| crossed(s, k, z, end)) {
            v.fault_by = Some(k);
            return fail(v, format!("{} runs over the goal after the arrival", called(s, k)));
        }
    }
    let r = s.vehicle.radius;
    // Closer than this a path touches.
    let limit = r + s.vehicle.margin + 2.0 * TOL;
    let mut touches: Vec<Touch> = Vec::new();
    let mut worst = f64::INFINITY;
    for (k, o) in s.obstacles.iter().enumerate() {
        let Some(shape) = Shape::of(s, o) else {
            v.fault_by = Some(k);
            return fail(v, format!("obstacle {} has no volume", k + 1));
        };
        let bounds = shape.bounds();
        for (t0, t1, by, u) in o.legs() {
            for (i, w) in path.windows(2).enumerate() {
                let (mut x, mut y) = (0.0, 1.0);
                if moving {
                    let dt = w[1].t - w[0].t;
                    x = ((t0 - w[0].t) / dt).max(0.0);
                    y = ((t1 - w[0].t) / dt).min(1.0);
                    if x > y {
                        continue;
                    }
                }
                // The segment as the obstacle sees it.
                let see = |r: f64| {
                    let e = w[0].lerp(w[1], r);
                    e.q - by - if moving { u * e.t } else { V3::ZERO }
                };
                if bounds.gap(see(x), see(y)) > worst.max(limit) {
                    continue;
                }
                let (d, at) = shape.distance(see(x), see(y));
                if d < limit {
                    let at = shape.shares(see(x), see(y), limit).into_iter().map(|c| x + (y - x) * c).collect();
                    touches.push(Touch { obstacle: k, segment: i, u: if moving { u } else { V3::ZERO }, at });
                }
                if d < worst {
                    worst = d;
                    v.nearest = Some(k);
                    v.at = spot(i, x + (y - x) * at);
                }
            }
        }
    }
    if worst.is_finite() {
        v.clearance = Some(worst - r);
        if worst - r - s.vehicle.margin < -TOL {
            let name = v.nearest.map(|k| called(s, k));
            let how = if worst - r < -TOL { "meets" } else { "comes too close to" };
            v.fault_by = v.nearest;
            return fail(v, format!("the path {how} {}", name.unwrap_or_default()));
        }
    }
    if let Some((k, at)) = squeezed(s, path, &touches, limit) {
        (v.nearest, v.fault_by) = (Some(k), Some(k));
        v.at = spot((at as usize).min(path.len() - 2), at - (at as usize).min(path.len() - 2) as f64);
        return fail(v, format!("the path runs through a gap without width at obstacle {}", k + 1));
    }
    v.ok = true;
    v
}

/// What an obstacle is called in the words of a fault.
fn called(s: &Scene, k: usize) -> String {
    if s.obstacles[k].name.is_empty() { format!("obstacle {}", k + 1) } else { s.obstacles[k].name.clone() }
}

/// The first place on a way at which the vehicle is closer to an obstacle than it may be, with that obstacle. The way leads from
/// anywhere to anywhere; a single point is a place.
pub fn blocked(s: &Scene, path: &[Event]) -> Option<(usize, Event)> {
    let (moving, least) = (s.moving(), s.vehicle.radius + s.vehicle.margin - TOL);
    let ends: Vec<[Event; 2]> = if let [e] = path { vec![[*e, *e]] } else { path.windows(2).map(|w| [w[0], w[1]]).collect() };
    ends.iter().find_map(|&[a, b]| {
        let mut first: Option<(usize, f64)> = None;
        for (k, o) in s.obstacles.iter().enumerate() {
            let Some(shape) = Shape::of(s, o) else { continue };
            for (t0, t1, by, u) in o.legs() {
                // The part of the segment in which the obstacle moves like this.
                let (mut x, mut y) = (0.0f64, 1.0f64);
                if moving && b.t > a.t {
                    (x, y) = (((t0 - a.t) / (b.t - a.t)).max(0.0), ((t1 - a.t) / (b.t - a.t)).min(1.0));
                } else if moving && !(t0..=t1).contains(&a.t) {
                    continue;
                }
                if x > y {
                    continue;
                }
                let see = |r: f64| {
                    let e = a.lerp(b, r);
                    e.q - by - if moving { u * e.t } else { V3::ZERO }
                };
                let (d, at) = shape.distance(see(x), see(y));
                let at = x + (y - x) * at;
                if d < least && first.is_none_or(|f| at < f.1) {
                    first = Some((k, at));
                }
            }
        }
        first.map(|(k, at)| (k, a.lerp(b, at)))
    })
}

/// Whether an obstacle comes too close to a vehicle that waits from one event to another at the same place.
fn crossed(s: &Scene, k: usize, a: Event, b: Event) -> bool {
    let o = &s.obstacles[k];
    let Some(shape) = Shape::of(s, o) else { return false };
    o.legs().into_iter().any(|(t0, t1, by, u)| {
        let (x, y) = (t0.max(a.t), t1.min(b.t));
        x <= y && shape.distance(a.q - by - u * x, a.q - by - u * y).0 < s.vehicle.radius + s.vehicle.margin - TOL
    })
}

/// Places on a segment of the path at which it touches an obstacle.
struct Touch {
    obstacle: usize,
    segment: usize,
    /// Velocity of the obstacle.
    u: V3,
    at: Vec<f64>,
}

/// Where two obstacles touch, or one touches the border, a line between them meets neither, and yet nothing fits
/// through. Beside a place where a path may pass there is room on one side at least.
fn squeezed(s: &Scene, path: &[Event], touches: &[Touch], limit: f64) -> Option<(usize, f64)> {
    let (lo, hi) = (s.area[0].0, s.area[1].0);
    let border = |q: V3| (0..s.dim).any(|k| q[k] < lo[k] + 2.0 * TOL || q[k] > hi[k] - 2.0 * TOL);
    let inside = |q: V3| (0..s.dim).all(|k| q[k] >= lo[k] && q[k] <= hi[k]);
    let mut all: Option<Drawn> = None;
    for t in touches {
        let w = &path[t.segment..t.segment + 2];
        for &at in &t.at {
            let e = w[0].lerp(w[1], at);
            let near = |o: usize| distance_to(s, &s.obstacles[o], e).is_some_and(|d| d < limit);
            let others: Vec<V3> = touches.iter().filter(|o| o.segment == t.segment && o.obstacle != t.obstacle && near(o.obstacle)).map(|o| o.u).collect();
            let edge = border(e.q);
            if !near(t.obstacle) || (others.is_empty() && !edge) {
                continue;
            }
            // Two that come together at this moment were apart before it, and two that part are so after it. Then
            // the way through is beside the path in time: a little earlier or later, where the obstacle was then.
            let still = edge.then_some(V3::ZERO);
            let apart = others.into_iter().chain(still).map(|u| (u - t.u).len()).filter(|&c| s.moving() && c > 1e-9);
            let when: Vec<f64> = std::iter::once(0.0).chain(apart.flat_map(|c| [-40.0, -4.0, 4.0, 40.0].map(|k| k / c))).collect();
            // Beside the way as the obstacle sees it.
            let d = (w[1].q - w[0].q - t.u * (w[1].t - w[0].t)).unit();
            let a = if s.dim == 2 { v3(-d.y, d.x, 0.0) } else { d.cross(if d.x.abs() < 0.6 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 1.0, 0.0) }).unit() };
            let b = d.cross(a);
            let n = if s.dim == 2 { 2 } else { 32 };
            let all = all.get_or_insert_with(|| Drawn::new(s));
            let room = |k: usize, late: f64| {
                let turn = std::f64::consts::TAU * k as f64 / n as f64;
                let side = a * libm::cos(turn) + if s.dim == 2 { V3::ZERO } else { b * libm::sin(turn) };
                [2e-5, 2e-4].iter().all(|&h| {
                    let p = Event { q: e.q + side * h + t.u * (late * h), t: e.t + late * h };
                    inside(p.q) && all.distance(p).is_none_or(|d| d > limit + 0.1 * h)
                })
            };
            // Who does not move against the obstacle passes nothing, nor does one who only starts to: a planner lets the
            // vehicle wait for a billionth of a second behind a body that has just made way.
            if (w[1].q - w[0].q - t.u * (w[1].t - w[0].t)).len() > TOL && !when.iter().any(|&late| (0..n).any(|k| room(k, late))) {
                return Some((t.obstacle, t.segment as f64 + at));
            }
        }
    }
    None
}

/// All obstacles as drawn, for many questions about distances.
pub struct Drawn<'a>(&'a Scene, Vec<(Shape, Box3, &'a Obstacle)>);

impl<'a> Drawn<'a> {
    pub fn new(s: &'a Scene) -> Drawn<'a> {
        let one = |o: &'a Obstacle| {
            let g = Shape::of(s, o)?;
            let b = g.bounds();
            Some((g, b, o))
        };
        Drawn(s, s.obstacles.iter().filter_map(one).collect())
    }

    /// Distance between a point at a time and the nearest obstacle; negative inside.
    pub fn distance(&self, e: Event) -> Option<f64> {
        let t = if self.0.moving() { e.t } else { 0.0 };
        let seen = |o: &Obstacle| e.q - o.offset(t);
        // The one whose box is nearest is measured first, and then those whose boxes are nearer than what came of it.
        let gaps: Vec<f64> = self.1.iter().map(|(_, b, o)| b.gap(seen(o), seen(o))).collect();
        let first = (0..gaps.len()).min_by(|&a, &b| gaps[a].total_cmp(&gaps[b]))?;
        let mut best = self.1[first].0.point(seen(self.1[first].2));
        for (k, (g, _, o)) in self.1.iter().enumerate() {
            // Inside of one, another that holds the place as well can reach deeper, and its box is no nearer than nothing.
            if k != first && gaps[k] <= best.max(0.0) {
                best = best.min(g.point(seen(o)));
            }
        }
        Some(best)
    }
}

/// The same for a single question.
pub fn distance_at(s: &Scene, e: Event) -> Option<f64> {
    s.obstacles.iter().filter_map(|o| distance_to(s, o, e)).min_by(f64::total_cmp)
}

/// The same for a single obstacle.
pub fn distance_to(s: &Scene, o: &Obstacle, e: Event) -> Option<f64> {
    Some(Shape::of(s, o)?.point(e.q - o.offset(if s.moving() { e.t } else { 0.0 })))
}

/// A box around a shape, which tells of most obstacles that they are too far away to be measured.
struct Box3(V3, V3);

impl Box3 {
    /// No point between `a` and `b` is closer to what is in the box than this.
    fn gap(&self, a: V3, b: V3) -> f64 {
        let along = |k: usize| (self.0[k] - a[k].max(b[k])).max(a[k].min(b[k]) - self.1[k]).max(0.0);
        // A little less, for the rounding of the exact distance.
        v3(along(0), along(1), along(2)).len() * (1.0 - 1e-9) - 1e-9
    }
}

impl Shape {
    fn bounds(&self) -> Box3 {
        let (mut lo, mut hi) = (v3(f64::INFINITY, f64::INFINITY, f64::INFINITY), v3(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
        let mut take = |p: V3| {
            lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        };
        match self {
            Shape::Upright(g, z) => g.outer.iter().for_each(|p| z.iter().for_each(|&h| take(v3(p[0], p[1], h)))),
            Shape::Hull(p) => p.verts.iter().for_each(|&q| take(q)),
        }
        Box3(lo, hi)
    }

    fn of(s: &Scene, o: &Obstacle) -> Option<Shape> {
        if o.points.is_empty() {
            let far = 1e9;
            o.region().map(|g| Shape::Upright(g, o.z.filter(|_| s.dim == 3).unwrap_or([-far, far])))
        } else {
            hull::hull(&o.points).map(Shape::Hull)
        }
    }

    /// Least signed distance from the segment to the solid and where on the segment it is.
    fn distance(&self, a: V3, b: V3) -> (f64, f64) {
        // The distance along the segment is least at an end, or at an edge of the surface, or the segment enters.
        let mut best = (self.point(a), 0.0);
        let mut take = |d: f64, s: f64| {
            if d < best.0 {
                best = (d, s);
            }
        };
        take(self.point(b), 1.0);
        let mut cuts = vec![0.0, 1.0];
        match self {
            Shape::Upright(g, z) => {
                let dz = b.z - a.z;
                // Shares at which the segment passes the height of the lower and of the upper face.
                let (mut x, mut y) = (0.0f64, 1.0f64);
                if dz != 0.0 {
                    let (p, q) = ((z[0] - a.z) / dz, (z[1] - a.z) / dz);
                    x = x.max(p.min(q));
                    y = y.min(p.max(q));
                    cuts.extend([p, q]);
                } else if a.z < z[0] || a.z > z[1] {
                    y = -1.0;
                }
                for r in g.rings() {
                    for i in 0..r.len() {
                        let (c, d) = (r[i], r[(i + 1) % r.len()]);
                        for h in z {
                            let (dist, s) = lines(a, b, v3(c[0], c[1], *h), v3(d[0], d[1], *h));
                            take(dist, s);
                        }
                        if x <= y {
                            let flat = |s: f64| {
                                let p = a.lerp(b, s);
                                v3(p.x, p.y, 0.0)
                            };
                            let (dist, s) = lines(flat(x), flat(y), v3(c[0], c[1], 0.0), v3(d[0], d[1], 0.0));
                            take(dist, x + (y - x) * s);
                        }
                        if let Some(s) = cross([a.x, a.y], [b.x, b.y], c, d) {
                            cuts.push(s);
                        }
                    }
                }
            }
            Shape::Hull(p) => {
                for (e, _) in &p.edges {
                    let (dist, s) = lines(a, b, p.verts[e[0]], p.verts[e[1]]);
                    take(dist, s);
                }
                for h in &p.planes {
                    let (f0, f1) = (h.n.dot(a) - h.d, h.n.dot(b) - h.d);
                    if (f0 < 0.0) != (f1 < 0.0) {
                        cuts.push(f0 / (f0 - f1));
                    }
                }
            }
        }
        // Between two passages through the surface the segment is either inside or outside all the way.
        cuts.retain(|c| (0.0..=1.0).contains(c));
        cuts.sort_by(f64::total_cmp);
        for w in cuts.windows(2) {
            let mid = 0.5 * (w[0] + w[1]);
            if self.point(a.lerp(b, mid)) < 0.0 {
                // How deep: a path that touches a wall runs a rounding error inside it.
                for k in 0..=32 {
                    let s = w[0] + (w[1] - w[0]) * k as f64 / 32.0;
                    take(self.point(a.lerp(b, s)), s);
                }
            }
        }
        best
    }

    /// Shares of the segment at which it is closer than `limit`: where it passes the corners and edges, the ends, and
    /// between them.
    fn shares(&self, a: V3, b: V3, limit: f64) -> Vec<f64> {
        let mut out = vec![0.0, 1.0];
        let dd = (b - a).len2();
        let mut take = |c: V3, d: V3, flat: bool| {
            let f = |p: V3| if flat { v3(p.x, p.y, 0.0) } else { p };
            let ab = f(b - a).len2();
            for p in [c, d] {
                if ab > 0.0 {
                    out.push((f(p - a).dot(f(b - a)) / ab).clamp(0.0, 1.0));
                }
            }
            out.push(lines(f(a), f(b), c, d).1);
        };
        match self {
            Shape::Upright(g, z) => {
                for r in g.rings() {
                    for i in 0..r.len() {
                        let (c, d) = (r[i], r[(i + 1) % r.len()]);
                        take(v3(c[0], c[1], 0.0), v3(d[0], d[1], 0.0), true);
                        for h in z.iter().filter(|h| h.abs() < 1e8) {
                            take(v3(c[0], c[1], *h), v3(d[0], d[1], *h), false);
                        }
                    }
                }
            }
            Shape::Hull(p) => p.edges.iter().for_each(|(e, _)| take(p.verts[e[0]], p.verts[e[1]], false)),
        }
        if dd == 0.0 {
            return vec![0.0];
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
        let mid: Vec<f64> = out.windows(2).map(|w| 0.5 * (w[0] + w[1])).collect();
        out.extend(mid);
        out.retain(|&c| self.point(a.lerp(b, c)) < limit);
        out
    }

    /// Signed distance of a point to the solid.
    fn point(&self, p: V3) -> f64 {
        match self {
            Shape::Upright(g, z) => {
                let mut flat = f64::INFINITY;
                for r in g.rings() {
                    for i in 0..r.len() {
                        flat = flat.min(to_line([p.x, p.y], r[i], r[(i + 1) % r.len()]));
                    }
                }
                let high = (z[0] - p.z).max(p.z - z[1]);
                let side = if g.contains([p.x, p.y]) { -flat } else { flat };
                match (side > 0.0, high > 0.0) {
                    (true, true) => (side * side + high * high).sqrt(),
                    (true, false) => side,
                    (false, true) => high,
                    (false, false) => side.max(high),
                }
            }
            Shape::Hull(h) => {
                let deep = h.planes.iter().map(|q| q.n.dot(p) - q.d).fold(f64::NEG_INFINITY, f64::max);
                if deep <= 0.0 {
                    return deep;
                }
                let mut d = f64::INFINITY;
                for f in &h.faces {
                    for k in 1..f.len() - 1 {
                        d = d.min((p - on_triangle(p, h.verts[f[0]], h.verts[f[k]], h.verts[f[k + 1]])).len());
                    }
                }
                d
            }
        }
    }
}

fn to_line(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let s = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (x, y) = (a[0] + dx * s - p[0], a[1] + dy * s - p[1]);
    (x * x + y * y).sqrt()
}

/// Share of the way from `a` to `b` at which it crosses the line through `c` and `d` between them.
fn cross(a: P2, b: P2, c: P2, d: P2) -> Option<f64> {
    let f = crate::geometry::polygon::turn;
    let (p, q) = (f(c, d, a), f(c, d, b));
    ((p > 0.0) != (q > 0.0) && f(a, b, c) * f(a, b, d) <= 0.0).then_some(p / (p - q))
}

/// Least distance between two line segments and the share on the first where it is reached.
fn lines(a: V3, b: V3, c: V3, d: V3) -> (f64, f64) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let det = uu * vv - uv * uv;
    let mut best = (f64::INFINITY, 0.0);
    let mut take = |s: f64, t: f64| {
        let l = (a + u * s - c - v * t).len();
        if l < best.0 {
            best = (l, s);
        }
    };
    if det > 1e-14 * uu * vv {
        let (s, t) = ((uv * vw - vv * uw) / det, (uu * vw - uv * uw) / det);
        if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
            take(s, t);
        }
    }
    // Otherwise one of the four ends is nearest.
    let near = |x: f64, l: f64| {
        if l > 0.0 { (x / l).clamp(0.0, 1.0) } else { 0.0 }
    };
    take(0.0, near(vw, vv));
    take(1.0, near(vw + uv, vv));
    take(near(-uw, uu), 0.0);
    take(near(uv - uw, uu), 1.0);
    best
}

/// Nearest point of a triangle.
fn on_triangle(p: V3, a: V3, b: V3, c: V3) -> V3 {
    let n = (b - a).cross(c - a);
    let q = p - n * (n.dot(p - a) / n.len2().max(1e-300));
    let inside = [(a, b), (b, c), (c, a)].iter().all(|(x, y)| (*y - *x).cross(q - *x).dot(n) >= 0.0);
    if inside {
        return q;
    }
    let mut best = (f64::INFINITY, a);
    for (x, y) in [(a, b), (b, c), (c, a)] {
        let d = y - x;
        let r = x + d * (d.dot(p - x) / d.len2().max(1e-300)).clamp(0.0, 1.0);
        if (r - p).len2() < best.0 {
            best = ((r - p).len2(), r);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::scene::{Motion, Pt};
    use crate::map::world::World;
    use crate::math::{Rng, ev};

    #[test]
    fn many_distances_are_the_same_as_single_ones() {
        let mut g = Rng::new(4);
        for dim in [2, 3] {
            let s = crowd(dim, 0.5, &mut g);
            let d = Drawn::new(&s);
            // The obstacles of a crowd overlap, and there the depth is that of the one that reaches deepest.
            let mut within = 0;
            for _ in 0..4000 {
                let q = v3(g.range(0.0, 60.0), g.range(0.0, 60.0), if dim == 3 { g.range(0.0, 30.0) } else { 0.0 });
                let e = ev(q, g.range(0.0, 5.0));
                let (many, one) = (d.distance(e).unwrap(), distance_at(&s, e).unwrap());
                assert!((many - one).abs() < 1e-9, "{e:?}: {many} and {one}");
                within += (one < 0.0) as usize;
            }
            assert!(within > 100, "{within}");
        }
    }

    /// A crowded map with every kind of obstacle.
    fn crowd(dim: usize, radius: f64, g: &mut Rng) -> Scene {
        let mut s = Scene::empty(dim, v3(60.0, 60.0, 30.0));
        s.duration = Some(5.0);
        s.vehicle.radius = radius;
        s.vehicle.speed = 1e3;
        for k in 0..14 {
            let c = [g.range(5.0, 55.0), g.range(5.0, 55.0)];
            let n = 4 + k % 5;
            let ring = |g: &mut Rng, big: f64| -> Vec<P2> {
                (0..n)
                    .map(|i| {
                        let a = std::f64::consts::TAU * i as f64 / n as f64;
                        let r = big * g.range(0.4, 1.0);
                        [c[0] + r * libm::cos(a), c[1] + r * libm::sin(a)]
                    })
                    .collect()
            };
            let mut o = Obstacle { outline: ring(g, 7.0), ..Default::default() };
            if dim == 3 {
                if k % 2 == 0 {
                    o.outline.clear();
                    o.points = (0..12).map(|_| v3(c[0], c[1], 12.0) + g.ball(3) * 7.0).collect();
                } else if k % 3 == 0 {
                    o.z = Some([4.0, 15.0]);
                }
            }
            if k % 3 != 1 {
                o.motion = Some(Motion::Velocity(Pt(v3(g.range(-4.0, 4.0), g.range(-4.0, 4.0), 0.0))));
            }
            s.obstacles.push(o);
        }
        s
    }

    #[test]
    fn referee_and_world_agree_on_random_lines() {
        let mut g = Rng::new(12);
        let (mut free, mut met) = (0, 0);
        for dim in [2, 3] {
            for round in 0..12 {
                let mut s = crowd(dim, 0.0, &mut g);
                for _ in 0..300 {
                    let mut p = |t| ev(v3(g.range(0.0, 60.0), g.range(0.0, 60.0), if dim == 3 { g.range(0.0, 30.0) } else { 0.0 }), t);
                    let (a, b) = (p(0.0), p(5.0));
                    (s.start, s.goal) = (Pt(a.q), Pt(b.q));
                    let w = World::new(&s).unwrap();
                    let v = judge(&s, &[a, b], None);
                    // Without a radius both know the exact shape. Lines that just graze may differ.
                    let deep = v.clearance.unwrap();
                    if deep.abs() > 1e-4 {
                        assert_eq!(w.hits(a, b, 0.0), !v.ok, "dim {dim} round {round}: {v:?}");
                    }
                    if v.ok { free += 1 } else { met += 1 }
                }
            }
        }
        assert!(free > 300 && met > 300, "{free} {met}");
    }

    #[test]
    fn a_path_that_is_free_for_the_planner_keeps_the_radius() {
        let mut g = Rng::new(13);
        let mut free = 0;
        for dim in [2, 3] {
            for _ in 0..12 {
                let mut s = crowd(dim, 1.5, &mut g);
                for _ in 0..200 {
                    let mut p = |t| ev(v3(g.range(0.0, 60.0), g.range(0.0, 60.0), if dim == 3 { g.range(0.0, 30.0) } else { 0.0 }), t);
                    let (a, b) = (p(0.0), p(5.0));
                    (s.start, s.goal) = (Pt(a.q), Pt(b.q));
                    if !World::new(&s).unwrap().hits(a, b, 0.0) {
                        free += 1;
                        let v = judge(&s, &[a, b], None);
                        assert!(v.ok, "{v:?}");
                    }
                }
            }
        }
        assert!(free > 200, "{free}");
    }

    #[test]
    fn touching_a_wall_is_no_collision_but_entering_is() {
        let mut s = Scene::empty(2, v3(10.0, 10.0, 0.0));
        s.obstacles.push(Obstacle { outline: vec![[3., 0.], [6., 0.], [6., 5.], [3., 5.]], ..Default::default() });
        s.start = Pt(v3(1.0, 5.0, 0.0));
        s.goal = Pt(v3(9.0, 5.0, 0.0));
        let line = |y: f64| [ev(v3(1.0, 5.0, 0.0), 0.0), ev(v3(3.0, y, 0.0), 0.0), ev(v3(6.0, y, 0.0), 0.0), ev(v3(9.0, 5.0, 0.0), 0.0)];
        assert!(judge(&s, &line(5.0), None).ok && judge(&s, &line(5.0 - 5e-7), None).ok);
        let v = judge(&s, &line(4.99), None);
        assert!(!v.ok && v.fault.contains("obstacle 1"), "{v:?}");
        // Wholly inside: no edge of the outline is crossed.
        s.start = Pt(v3(4.0, 1.0, 0.0));
        s.goal = Pt(v3(5.0, 4.0, 0.0));
        assert!(!judge(&s, &[ev(s.start.0, 0.0), ev(s.goal.0, 0.0)], None).ok);
    }
}
