//! The referee: checks a finished path against the map as it was drawn.
//!
//! It shares nothing with the planners. They ask whether a line enters convex parts that were cut and grown by
//! `world`; this file measures the distance between every segment and the drawn outlines, rims and faces. A path
//! counts as solved only if both agree.

use crate::hull::{self, Poly};
use crate::math::{Event, V3, action, v3};
use crate::polygon::{P2, Region};
use crate::scene::{Obstacle, Scene};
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

/// Judges a path. In maps without motion the times of its events are ignored.
pub fn judge(s: &Scene, path: &[Event]) -> Verdict {
    let mut v = Verdict::default();
    let moving = s.moving();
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
    let (lo, hi) = (s.area[0].0, s.area[1].0);
    for (i, p) in path.iter().enumerate() {
        if (0..s.dim).any(|k| p.q[k] < lo[k] - TOL || p.q[k] > hi[k] + TOL) {
            return fail(v, format!("point {} lies outside the area", i + 1));
        }
    }
    let r = s.vehicle.radius;
    let mut worst = f64::INFINITY;
    for (k, o) in s.obstacles.iter().enumerate() {
        let Some(shape) = Shape::of(s, o) else {
            return fail(v, format!("obstacle {} has no volume", k + 1));
        };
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
                let (d, at) = shape.distance(see(x), see(y));
                if d < worst {
                    worst = d;
                    v.nearest = Some(k);
                    v.at = i as f64 + x + (y - x) * at;
                }
            }
        }
    }
    if worst.is_finite() {
        v.clearance = Some(worst - r);
        if worst - r - s.vehicle.margin < -TOL {
            let name = v.nearest.map(|k| if s.obstacles[k].name.is_empty() { format!("obstacle {}", k + 1) } else { s.obstacles[k].name.clone() });
            let how = if worst - r < -TOL { "meets" } else { "comes too close to" };
            return fail(v, format!("the path {how} {}", name.unwrap_or_default()));
        }
    }
    v.ok = true;
    v
}

/// All obstacles as drawn, for many questions about distances.
pub struct Drawn<'a>(&'a Scene, Vec<(Shape, &'a Obstacle)>);

impl<'a> Drawn<'a> {
    pub fn new(s: &'a Scene) -> Drawn<'a> {
        Drawn(s, s.obstacles.iter().filter_map(|o| Some((Shape::of(s, o)?, o))).collect())
    }

    /// Distance between a point at a time and the nearest obstacle; negative inside.
    pub fn distance(&self, e: Event) -> Option<f64> {
        let t = if self.0.moving() { e.t } else { 0.0 };
        self.1.iter().map(|(g, o)| g.point(e.q - o.offset(t))).min_by(f64::total_cmp)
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

impl Shape {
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
    let f = crate::polygon::turn;
    let (p, q) = (f(c, d, a), f(c, d, b));
    ((p > 0.0) != (q > 0.0) && f(a, b, c) * f(a, b, d) <= 0.0).then(|| p / (p - q))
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
    use crate::math::{Rng, ev};
    use crate::scene::{Motion, Pt};
    use crate::world::World;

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
                    let v = judge(&s, &[a, b]);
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
                        let v = judge(&s, &[a, b]);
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
        assert!(judge(&s, &line(5.0)).ok && judge(&s, &line(5.0 - 5e-7)).ok);
        let v = judge(&s, &line(4.99));
        assert!(!v.ok && v.fault.contains("obstacle 1"), "{v:?}");
        // Wholly inside: no edge of the outline is crossed.
        s.start = Pt(v3(4.0, 1.0, 0.0));
        s.goal = Pt(v3(5.0, 4.0, 0.0));
        assert!(!judge(&s, &[ev(s.start.0, 0.0), ev(s.goal.0, 0.0)]).ok);
    }
}
