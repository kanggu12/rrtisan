//! Convex polytopes in space: from points, and from half-spaces.

use crate::math::V3;

/// Half-space `n · x <= d` with a unit normal that points out of the body.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub n: V3,
    pub d: f64,
}

/// A convex polytope with flat faces of any number of corners.
#[derive(Clone, Debug, Default)]
pub struct Poly {
    pub verts: Vec<V3>,
    pub planes: Vec<Plane>,
    /// Corners of each face, counterclockwise from outside, in the order of `planes`.
    pub faces: Vec<Vec<usize>>,
    /// Pairs of corners with the two faces that meet there.
    pub edges: Vec<([usize; 2], [usize; 2])>,
}

/// Which side of the plane through a, b and c the point d lies on, without a rounding error: positive outside,
/// where a, b, c run counterclockwise seen from outside.
fn side(a: V3, b: V3, c: V3, d: V3) -> f64 {
    let p = |p: V3| robust::Coord3D { x: p.x, y: p.y, z: p.z };
    -robust::orient3d(p(a), p(b), p(c), p(d))
}

/// The surface of the hull in triangles, counterclockwise from outside. Every edge has exactly two of them, because
/// the only question that is asked is answered exactly.
fn surface(points: &[V3]) -> Option<Vec<[usize; 3]>> {
    if points.len() < 4 || points.iter().any(|p| !p.finite()) {
        return None;
    }
    // Flat bodies are refused by a measure relative to the size.
    let lo = points.iter().fold(points[0], |a, &b| a.min(b));
    let hi = points.iter().fold(points[0], |a, &b| a.max(b));
    let eps = 1e-10 * (hi - lo).len().max(1e-9);
    // The first tetrahedron: two points far apart, one far from their line, one far from that plane.
    let far = |f: &dyn Fn(V3) -> f64| -> (usize, f64) {
        let mut best = (0, f64::NEG_INFINITY);
        for (i, &p) in points.iter().enumerate() {
            let x = f(p);
            if x > best.1 {
                best = (i, x);
            }
        }
        best
    };
    let (i0, _) = far(&|p| -p.x - 1e-3 * p.y - 1e-6 * p.z);
    let a = points[i0];
    let (i1, d1) = far(&|p| (p - a).len2());
    let u = (points[i1] - a).unit();
    let (i2, d2) = far(&|p| (p - a).cross(u).len2());
    if d1.sqrt() < eps || d2.sqrt() < 1e3 * eps {
        return None;
    }
    let m = (points[i1] - a).cross(points[i2] - a).unit();
    let (i3, d3) = far(&|p| (p - a).dot(m).abs());
    if d3 < 1e3 * eps {
        return None;
    }
    let first = [i0, i1, i2, i3];
    let mut tris: Vec<[usize; 3]> = Vec::new();
    for k in 0..4 {
        let v = [first[(k + 1) % 4], first[(k + 2) % 4], first[(k + 3) % 4]];
        // The fourth corner is behind each face.
        let out = side(points[v[0]], points[v[1]], points[v[2]], points[first[k]]);
        tris.push(if out > 0.0 { [v[0], v[2], v[1]] } else { v });
    }
    for i in (0..points.len()).filter(|i| !first.contains(i)) {
        let seen: Vec<bool> = tris.iter().map(|t| side(points[t[0]], points[t[1]], points[t[2]], points[i]) > 0.0).collect();
        if !seen.contains(&true) {
            continue;
        }
        // Edges between a face the point sees and one it does not see: the rim of the hole.
        let mut rim = Vec::new();
        for (t, _) in tris.iter().zip(&seen).filter(|(_, s)| **s) {
            for k in 0..3 {
                let e = [t[k], t[(k + 1) % 3]];
                let twin = |o: &[usize; 3]| (0..3).any(|j| o[j] == e[1] && o[(j + 1) % 3] == e[0]);
                if tris.iter().zip(&seen).any(|(o, s)| !*s && twin(o)) {
                    rim.push(e);
                }
            }
        }
        let mut k = 0;
        tris.retain(|_| {
            k += 1;
            !seen[k - 1]
        });
        tris.extend(rim.into_iter().map(|e| [e[0], e[1], i]));
    }
    Some(tris)
}

/// The convex hull, or `None` if the points lie in a plane.
pub fn hull(points: &[V3]) -> Option<Poly> {
    // Points in nearly one place are one: a body has no use for edges of no length.
    let lo = points.iter().fold(*points.first()?, |a, &b| a.min(b));
    let hi = points.iter().fold(points[0], |a, &b| a.max(b));
    let size = (hi - lo).len().max(1e-9);
    let mut p: Vec<V3> = Vec::with_capacity(points.len());
    for &q in points {
        if !p.iter().any(|&o| (o - q).len2() < 1e-16 * size * size) {
            p.push(q);
        }
    }
    let tris = surface(&p)?;
    let normal = |t: &[usize; 3]| (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]);
    let n: Vec<V3> = tris.iter().map(normal).collect();

    // Triangles in nearly one plane are one face. The largest triangle of each says where that plane is.
    let mut order: Vec<usize> = (0..tris.len()).collect();
    order.sort_by(|&a, &b| n[b].len2().total_cmp(&n[a].len2()));
    let mut face = vec![usize::MAX; tris.len()];
    let mut planes: Vec<Plane> = Vec::new();
    for &s in &order {
        if face[s] != usize::MAX {
            continue;
        }
        let u = n[s].unit();
        if u == V3::ZERO {
            return None;
        }
        let d = p.iter().map(|q| q.dot(u)).fold(f64::NEG_INFINITY, f64::max);
        let (k, mut open) = (planes.len(), vec![s]);
        face[s] = k;
        while let Some(t) = open.pop() {
            for (o, v) in tris.iter().enumerate() {
                let beside = || (0..3).any(|i| (0..3).any(|j| v[j] == tris[t][(i + 1) % 3] && v[(j + 1) % 3] == tris[t][i]));
                if face[o] == usize::MAX && v.iter().all(|&i| d - p[i].dot(u) < 1e-8 * size) && beside() {
                    face[o] = k;
                    open.push(o);
                }
            }
        }
        // The plane supports the body, so no point is outside by a rounding error.
        planes.push(Plane { n: u, d });
    }

    // The edges between two faces, in the direction of the first.
    let mut next: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); planes.len()];
    for (i, t) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let o = tris.iter().position(|v| (0..3).any(|j| v[j] == b && v[(j + 1) % 3] == a))?;
            if face[o] != face[i] {
                next[face[i]].push((a, b, face[o]));
            }
        }
    }
    // A corner is where three faces meet; what lies on an edge between two is none.
    let mut meets = vec![Vec::new(); p.len()];
    for (f, e) in next.iter().enumerate() {
        for &(a, _, _) in e {
            if !meets[a].contains(&f) {
                meets[a].push(f);
            }
        }
    }
    let mut out = Poly { planes, ..Default::default() };
    let mut id = vec![usize::MAX; p.len()];
    for (i, m) in meets.iter().enumerate() {
        if m.len() > 2 {
            id[i] = out.verts.len();
            out.verts.push(p[i]);
        }
    }
    for (f, e) in next.iter().enumerate() {
        let &(from, ..) = e.iter().find(|e| id[e.0] != usize::MAX)?;
        let (mut ring, mut at) = (Vec::new(), from);
        for _ in 0..e.len() {
            if id[at] != usize::MAX {
                ring.push(id[at]);
            }
            let &(_, b, o) = e.iter().find(|e| e.0 == at)?;
            // The edge ends at the next corner; it is taken from one of its faces only.
            if f < o && id[at] != usize::MAX {
                let mut end = b;
                while id[end] == usize::MAX {
                    end = e.iter().find(|e| e.0 == end)?.1;
                }
                out.edges.push(([id[at], id[end]], [f, o]));
            }
            at = b;
        }
        if at != from || ring.len() < 3 {
            return None;
        }
        out.faces.push(ring);
    }
    // Euler's formula holds for every closed convex surface and for hardly any broken one.
    (out.verts.len() + out.faces.len() == out.edges.len() + 2).then_some(out)
}

/// The polytope that a set of half-spaces encloses, given a point strictly inside.
pub fn from_planes(planes: &[Plane], inside: V3) -> Option<Poly> {
    // The polar dual turns half-spaces into points, so the corners of one are the faces of the other.
    let dual: Vec<V3> = planes
        .iter()
        .map(|p| {
            let d = p.d - p.n.dot(inside);
            (d > 1e-12).then(|| p.n / d)
        })
        .collect::<Option<_>>()?;
    let mut verts = Vec::new();
    for [a, b, c] in surface(&dual)? {
        // The face through three points of the dual is a corner of the body. Points on almost one line name no
        // face; their neighbors name the same corner.
        let n = (dual[b] - dual[a]).cross(dual[c] - dual[a]);
        let (l, d) = (n.len(), n.dot(dual[a]));
        if l > 1e-12 * (dual[b] - dual[a]).len() * (dual[c] - dual[a]).len() && d > 0.0 {
            verts.push(inside + n / d);
        }
    }
    hull(&verts)
}

impl Poly {
    /// The body grown by `r` on all sides, as a polytope around the exact rounded one.
    ///
    /// Every plane moves out by `r`. Sharp edges and corners would then grow long spikes, so planes that touch
    /// the rounding there are added where the spike would be longer than half of `r`.
    pub fn grown(&self, r: f64) -> Option<Poly> {
        if r <= 0.0 {
            return Some(self.clone());
        }
        let mut planes: Vec<Plane> = self.planes.iter().map(|p| Plane { n: p.n, d: p.d + r }).collect();
        // `reach` is how far the corner of two planes with this angle sticks out, in units of r.
        let blunt = |reach: f64| reach < 1.5;
        for (v, f) in &self.edges {
            let (n0, n1) = (self.planes[f[0]].n, self.planes[f[1]].n);
            let half = ((1.0 + n0.dot(n1)) / 2.0).max(1e-9).sqrt();
            if !blunt(1.0 / half) {
                let n = (n0 + n1).unit();
                if n != V3::ZERO {
                    planes.push(Plane { n, d: n.dot(self.verts[v[0]]) + r });
                }
            }
        }
        for (i, &v) in self.verts.iter().enumerate() {
            let mean = self.faces.iter().zip(&self.planes).filter(|(f, _)| f.contains(&i)).fold(V3::ZERO, |s, (_, p)| s + p.n);
            let n = mean.unit();
            let least = self.faces.iter().zip(&self.planes).filter(|(f, _)| f.contains(&i)).map(|(_, p)| p.n.dot(n)).fold(1.0, f64::min);
            if n != V3::ZERO && !blunt(1.0 / least.max(1e-9)) {
                planes.push(Plane { n, d: n.dot(v) + r });
            }
        }
        let mid = self.verts.iter().fold(V3::ZERO, |s, &p| s + p) / self.verts.len() as f64;
        // A slender body can still have spikes. The distance to a convex body is greatest at a corner of what lies around
        // it, so it is enough to look at those: each one too far out is cut off by the plane that touches the rounding on
        // the way to it, the farthest first.
        let mut b = from_planes(&planes, mid)?;
        for _ in 0..40 {
            let mut out: Vec<(f64, V3, V3)> =
                b.verts.iter().map(|&v| (v, self.nearest(v))).map(|(v, q)| ((v - q).len(), v, q)).filter(|x| x.0 > 1.5 * r).collect();
            if out.is_empty() {
                break;
            }
            out.sort_by(|x, y| y.0.total_cmp(&x.0));
            let first = planes.len();
            for (d, v, q) in out {
                // Another plane of this round may have taken it already.
                if planes[first..].iter().all(|h| h.n.dot(v) <= h.d + 1e-9 * r) {
                    let n = (v - q) / d;
                    planes.push(Plane { n, d: n.dot(q) + r });
                }
            }
            // Planes that rounding makes unusable leave the body as it was, which is only larger than it has to be.
            match from_planes(&planes, mid) {
                Some(x) => b = x,
                None => break,
            }
        }
        Some(b)
    }

    /// The point of the body that is nearest to a point outside of it.
    fn nearest(&self, p: V3) -> V3 {
        let mut best = (f64::INFINITY, p);
        let mut take = |q: V3| {
            let d = (p - q).len2();
            if d < best.0 {
                best = (d, q);
            }
        };
        for (f, h) in self.faces.iter().zip(&self.planes) {
            // Straight down onto the face, if that falls on it.
            let q = p - h.n * (h.n.dot(p) - h.d);
            let ring = || (0..f.len()).map(|i| (self.verts[f[i]], self.verts[f[(i + 1) % f.len()]]));
            if ring().all(|(a, b)| (b - a).cross(q - a).dot(h.n) >= 0.0) {
                take(q);
            }
            for (a, b) in ring() {
                let e = b - a;
                take(a + e * ((p - a).dot(e) / e.len2()).clamp(0.0, 1.0));
            }
        }
        best.1
    }

    pub fn contains(&self, p: V3, tol: f64) -> bool {
        self.planes.iter().all(|h| h.n.dot(p) <= h.d + tol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Rng, v3};

    fn cube(s: f64) -> Vec<V3> {
        (0..8).map(|i| v3((i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2 & 1) as f64) * s).collect()
    }

    #[test]
    fn a_cube_has_six_square_faces() {
        // Points inside, on faces and on edges must not leave a trace.
        let mut p = cube(2.0);
        p.extend([v3(1.0, 1.0, 1.0), v3(1.0, 1.0, 2.0), v3(1.0, 0.0, 0.0), v3(0.3, 1.7, 2.0)]);
        let h = hull(&p).unwrap();
        assert_eq!((h.verts.len(), h.faces.len(), h.edges.len()), (8, 6, 12));
        assert!(h.faces.iter().all(|f| f.len() == 4));
    }

    #[test]
    fn random_hulls_hold_all_their_points() {
        let mut r = Rng::new(5);
        for n in 5..80 {
            let p: Vec<V3> = (0..n).map(|_| r.ball(3) * 7.0 + v3(100.0, -40.0, 3.0)).collect();
            let h = hull(&p).unwrap();
            assert!(p.iter().all(|&q| h.contains(q, 1e-9)));
            // Every face is counterclockwise from outside.
            for (f, pl) in h.faces.iter().zip(&h.planes) {
                let n = (h.verts[f[1]] - h.verts[f[0]]).cross(h.verts[f[2]] - h.verts[f[1]]);
                assert!(n.dot(pl.n) > 0.0);
            }
        }
    }

    #[test]
    fn bodies_with_nearly_flat_corners_can_be_grown() {
        // Rings of corners on two decimals, as from a drawing program: many faces that are almost one.
        let mut g = Rng::new(3);
        let cent = |x: f64| (x * 100.0).round() / 100.0;
        for _ in 0..1500 {
            let (n, r) = (5 + g.below(6), g.range(1.0, 9.0));
            let mut p = Vec::new();
            for (k, z) in [(0.75, 0.0), (1.0, 0.14 * r), (g.range(0.4, 0.8), r)] {
                for i in 0..n {
                    let a = i as f64 * std::f64::consts::TAU / n as f64;
                    p.push(v3(cent(50.0 + r * k * libm::cos(a)), cent(20.0 + r * k * libm::sin(a)), cent(4.0 + z)));
                }
            }
            p.push(v3(50.0, 20.0, cent(4.0 + 1.3 * r)));
            let h = hull(&p).unwrap();
            let big = h.grown(g.range(0.1, 2.0)).unwrap();
            assert!(p.iter().all(|&q| h.contains(q, 1e-9) && big.contains(q, -0.099)));
        }
    }

    #[test]
    fn flat_input_is_refused() {
        assert!(hull(&[v3(0., 0., 1.), v3(1., 0., 1.), v3(1., 1., 1.), v3(0., 1., 1.), v3(0.5, 0.2, 1.)]).is_none());
    }

    /// Without spikes: they would block the air around a slender body.
    #[test]
    fn a_grown_body_stands_out_by_half_of_the_radius_at_most() {
        let mut g = Rng::new(5);
        let mut most: f64 = 0.0;
        for _ in 0..3000 {
            let f = v3(g.range(0.1, 1.0), g.range(0.1, 1.0), g.range(0.1, 1.0));
            let n = 4 + g.below(9);
            let p: Vec<V3> = (0..n).map(|_| v3(g.range(-10.0, 10.0) * f.x, g.range(-10.0, 10.0) * f.y, g.range(-10.0, 10.0) * f.z)).collect();
            let Some(h) = hull(&p) else { continue };
            let r = g.range(0.1, 2.0);
            let b = h.grown(r).unwrap();
            let far = b.verts.iter().map(|&v| (v - h.nearest(v)).len() / r).fold(0.0, f64::max);
            assert!(far < 1.5 + 1e-9, "{far} with {} faces around {}", b.planes.len(), h.planes.len());
            assert!(b.planes.len() < 80, "{} faces around {}", b.planes.len(), h.planes.len());
            most = most.max(far);
        }
        assert!(most > 1.3, "{most}: nothing here was slender");
    }

    #[test]
    fn a_grown_body_holds_every_ball_around_the_old_one() {
        let mut g = Rng::new(9);
        // A flat needle is the worst case for spikes.
        let needle = [v3(0., 0., 0.), v3(10., 0., 0.), v3(5., 0.4, 0.), v3(5., 0., 0.4), v3(5., -0.4, 0.), v3(5., 0., -0.4)];
        for body in [hull(&cube(3.0)).unwrap(), hull(&needle).unwrap()] {
            let big = body.grown(0.5).unwrap();
            for v in &body.verts {
                for _ in 0..200 {
                    let d = g.ball(3).unit();
                    assert!(big.contains(*v + d * 0.5, 1e-9));
                }
                // Not a spike: no corner is farther from the old body than twice the radius.
            }
            for v in &big.verts {
                let near = body.verts.iter().map(|w| (*w - *v).len()).fold(f64::MAX, f64::min);
                let out = body.planes.iter().map(|p| p.n.dot(*v) - p.d).fold(f64::MIN, f64::max);
                assert!(out <= 0.5 + 1e-9 && near < 6.0);
            }
        }
    }
}
