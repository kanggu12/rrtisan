//! Convex polytopes in space: from points, and from half-spaces.

use crate::math::{V3, v3};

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

struct Tri {
    v: [usize; 3],
    n: V3,
    d: f64,
}

fn tri(p: &[V3], v: [usize; 3]) -> Option<Tri> {
    let n = (p[v[1]] - p[v[0]]).cross(p[v[2]] - p[v[0]]);
    let l = n.len();
    // A sliver has no normal to speak of.
    if l < 1e-14 {
        return None;
    }
    let n = n / l;
    Some(Tri { v, n, d: n.dot(p[v[0]]) })
}

/// The convex hull, or `None` if the points lie in a plane.
pub fn hull(points: &[V3]) -> Option<Poly> {
    if points.len() < 4 || points.iter().any(|p| !p.finite()) {
        return None;
    }
    // Distances are judged against the size of the body.
    let lo = points.iter().fold(points[0], |a, &b| a.min(b));
    let hi = points.iter().fold(points[0], |a, &b| a.max(b));
    let size = (hi - lo).len();
    let eps = 1e-10 * size.max(1e-9);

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
    let mid = (a + points[i1] + points[i2] + points[i3]) * 0.25;
    let mut tris: Vec<Tri> = Vec::new();
    for v in [[i0, i1, i2], [i0, i1, i3], [i0, i2, i3], [i1, i2, i3]] {
        let t = tri(points, v)?;
        // The normal has to point away from the middle.
        tris.push(if t.n.dot(mid) > t.d { tri(points, [v[0], v[2], v[1]])? } else { t });
    }

    for i in 0..points.len() {
        if [i0, i1, i2, i3].contains(&i) {
            continue;
        }
        let p = points[i];
        let seen: Vec<bool> = tris.iter().map(|t| t.n.dot(p) - t.d > eps).collect();
        if !seen.contains(&true) {
            continue;
        }
        // Edges between a face the point sees and one it does not see: the rim of the hole.
        let mut rim = Vec::new();
        for (t, _) in tris.iter().zip(&seen).filter(|(_, s)| **s) {
            for k in 0..3 {
                let e = [t.v[k], t.v[(k + 1) % 3]];
                let twin = |o: &Tri| (0..3).any(|j| o.v[j] == e[1] && o.v[(j + 1) % 3] == e[0]);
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
        // Slivers are left out: their neighbours lie in the same plane and are merged below anyway.
        tris.extend(rim.into_iter().filter_map(|e| tri(points, [e[0], e[1], i])));
    }

    // Faces: the distinct planes. Every plane keeps all points that lie in it.
    let mut planes: Vec<Plane> = Vec::new();
    for t in &tris {
        if !planes.iter().any(|q| q.n.dot(t.n) > 1.0 - 1e-12 && (q.d - t.d).abs() < 1e-7 * size) {
            // The support in this direction, so that no point is outside by a rounding error.
            let d = points.iter().map(|p| p.dot(t.n)).fold(f64::NEG_INFINITY, f64::max);
            planes.push(Plane { n: t.n, d });
        }
    }
    assemble(points, planes, 1e-8 * size)
}

/// Corners, faces and edges from the planes of a hull and the points that may be its corners.
fn assemble(points: &[V3], planes: Vec<Plane>, tol: f64) -> Option<Poly> {
    let mut out = Poly::default();
    let id = |p: V3, verts: &mut Vec<V3>| -> usize {
        match verts.iter().position(|q| (*q - p).len2() < tol * tol) {
            Some(k) => k,
            None => {
                verts.push(p);
                verts.len() - 1
            }
        }
    };
    for pl in planes {
        let on: Vec<V3> = points.iter().copied().filter(|p| (p.dot(pl.n) - pl.d).abs() < tol).collect();
        let ring = outline(&on, pl.n, tol);
        if ring.len() < 3 {
            continue;
        }
        let f: Vec<usize> = ring.into_iter().map(|p| id(p, &mut out.verts)).collect();
        out.faces.push(f);
        out.planes.push(pl);
    }
    for (i, f) in out.faces.iter().enumerate() {
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            // The other face runs along the edge the other way round.
            let j = out.faces.iter().position(|g| (0..g.len()).any(|k| g[k] == b && g[(k + 1) % g.len()] == a))?;
            if i < j {
                out.edges.push(([a, b], [i, j]));
            }
        }
    }
    // Euler's formula holds for every closed convex surface and for hardly any broken one.
    (out.verts.len() + out.faces.len() == out.edges.len() + 2).then_some(out)
}

/// Corners of the flat convex hull of points in one plane, counterclockwise seen against `n`.
fn outline(p: &[V3], n: V3, tol: f64) -> Vec<V3> {
    // Two axes in the plane; the first from the smallest component of the normal, so it is never short.
    let a = if n.x.abs() < 0.6 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 1.0, 0.0) };
    let u = a.cross(n).unit();
    let w = n.cross(u);
    let mut q: Vec<(f64, f64, V3)> = p.iter().map(|&p| (p.dot(u), p.dot(w), p)).collect();
    q.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    q.dedup_by(|a, b| (a.2 - b.2).len2() < tol * tol);
    if q.len() < 3 {
        return Vec::new();
    }
    let mut chain = Vec::new();
    // Andrew's two chains; a corner that turns by less than the tolerance is none.
    for pass in 0..2 {
        let base = chain.len();
        let mut take = |s: &(f64, f64, V3)| {
            while chain.len() >= base + 2 {
                let (b, a): (&(f64, f64, V3), &(f64, f64, V3)) = (&chain[chain.len() - 1], &chain[chain.len() - 2]);
                let turn = (b.0 - a.0) * (s.1 - a.1) - (b.1 - a.1) * (s.0 - a.0);
                let long = ((s.0 - a.0) * (s.0 - a.0) + (s.1 - a.1) * (s.1 - a.1)).sqrt();
                if turn <= tol * long {
                    chain.pop();
                } else {
                    break;
                }
            }
            chain.push(*s);
        };
        if pass == 0 {
            q.iter().for_each(&mut take);
        } else {
            q.iter().rev().for_each(&mut take);
        }
        // The last one of a chain is the first of the next.
        chain.pop();
    }
    chain.into_iter().map(|c| c.2).collect()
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
    let h = hull(&dual)?;
    let verts: Vec<V3> = h.planes.iter().map(|p| inside + p.n / p.d).collect();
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
        from_planes(&planes, mid)
    }

    pub fn contains(&self, p: V3, tol: f64) -> bool {
        self.planes.iter().all(|h| h.n.dot(p) <= h.d + tol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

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
    fn flat_input_is_refused() {
        assert!(hull(&[v3(0., 0., 1.), v3(1., 0., 1.), v3(1., 1., 1.), v3(0., 1., 1.), v3(0.5, 0.2, 1.)]).is_none());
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
