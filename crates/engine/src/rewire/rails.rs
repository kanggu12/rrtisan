//! The parts of the edges of a map at which a path can bend.
//!
//! Bodies overlap, and lie on each other face to face. What of an edge is inside another body no path can touch, and where two
//! faces are one the bodies together are flat there. So every edge is cut into the pieces that are left. On a flat map an edge is
//! a point, and what is cut is the time in which it can be touched.

use crate::map::world::{Part, World};
use crate::math::{Event, V3, v3};
use std::sync::OnceLock;

/// Two faces that are this near to each other are one.
const FLUSH: f64 = 1e-7;

/// What of the edges of a body lies in the open, side by side in memory, so that a processor can price several pieces at once.
/// Where another body that moves with this one covers an edge no path can touch it.
#[derive(Default)]
pub(crate) struct Rails {
    /// One end, the direction, and that between the two normals: x, y and z of all pieces one after the other.
    pub(crate) w: [Vec<f64>; 3],
    pub(crate) e: [Vec<f64>; 3],
    pub(crate) m: [Vec<f64>; 3],
    pub(crate) len: Vec<f64>,
    /// When it is open: the first and the last moment.
    pub(crate) t0: Vec<f64>,
    pub(crate) t1: Vec<f64>,
    /// The edge of each piece, and where on it the piece begins.
    pub(crate) edge: Vec<u32>,
    pub(crate) lo: Vec<f64>,
    /// What closes a piece at its beginning and at its end: the normal of the face there, and its velocity seen from the body. Zero
    /// if nothing does.
    pub(crate) wall: [Vec<(V3, V3)>; 2],
    /// Bodies that cover a part of an edge. Together with this one they are one obstacle, and the way around it can lead over
    /// theirs.
    pub(crate) by: Vec<u32>,
    /// The pieces of edge `k` are those from `of[k]` to `of[k + 1]`.
    pub(crate) of: Vec<u32>,
}

/// The rails of the bodies of a map. They are laid when a path first comes near the body: most bodies are never touched.
pub struct Yarn {
    rails: Vec<OnceLock<Rails>>,
}

impl Yarn {
    pub fn new(w: &World) -> Yarn {
        Yarn { rails: w.bodies.iter().map(|_| OnceLock::new()).collect() }
    }

    /// The rails of body `b`, laid now if nobody has asked for them before.
    pub(crate) fn of(&self, w: &World, b: usize) -> &Rails {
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

/// What of every edge of body `i` lies in other parts that move with it, as `cover` tells it: the edge, both ends, and the part, in the
/// order of the edges and along each of them.
fn covers(w: &World, i: usize, t: f64) -> Vec<(u32, f64, f64, usize)> {
    let b = &w.bodies[i];
    let n = b.edges.len();
    if n == 0 {
        return Vec::new();
    }
    // Both ends of every edge where the body is at time zero, first all beginnings and then all ends.
    let mut z: [Vec<f64>; 3] = std::array::from_fn(|_| vec![0.0; 2 * n]);
    let far = f64::INFINITY;
    let (mut lo, mut hi) = (v3(far, far, far), v3(-far, -far, -far));
    for (k, e) in b.edges.iter().enumerate() {
        for (k, p) in [(k, e.w), (n + k, e.w + e.e * e.len)] {
            (z[0][k], z[1][k], z[2][k]) = (p.x, p.y, p.z);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
    }
    let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let on = |q: V3| Event { q: q + b.u * t, t };
    let mut near: Vec<usize> = Vec::new();
    w.near_three([on(lo), on(hi), on(hi)], |j| {
        let o = &w.parts[j];
        if o.body != i && o.u == b.u && o.t0 <= b.t0 && o.t1 >= b.t1 {
            near.push(j);
        }
    });
    // One comes once per slice of its motion.
    near.sort_unstable();
    near.dedup();
    let mut out = Vec::new();
    // The heights of all ends above the faces of a part, one face after the other.
    let mut far: Vec<f64> = Vec::new();
    'parts: for j in near {
        let o = &w.parts[j];
        // Most of them do not even reach the box around the body.
        let wide = |n: V3| half.x * n.x.abs() + half.y * n.y.abs() + half.z * n.z.abs();
        if o.planes.iter().any(|p| p.n.dot(mid) - p.d > wide(p.n) + FLUSH) {
            continue;
        }
        far.clear();
        for p in &o.planes {
            let at = far.len();
            far.extend(z[0].iter().zip(&z[1]).zip(&z[2]).map(|((x, y), z)| p.n.x * x + p.n.y * y + p.n.z * z - p.d));
            // All of the body lies on the outer side of this face.
            if far[at..].iter().fold(f64::INFINITY, |m, &x| if x < m { x } else { m }) > FLUSH {
                continue 'parts;
            }
        }
        'edges: for k in 0..n {
            let (mut lo, mut hi, mut faces) = (0.0f64, 1.0f64, 0);
            for f in far.chunks_exact(2 * n) {
                let (f0, f1) = (f[k], f[n + k]);
                if f0.abs() <= FLUSH && f1.abs() <= FLUSH {
                    faces += 1;
                } else if f0 >= -FLUSH && f1 >= -FLUSH {
                    continue 'edges;
                } else if f0 > 0.0 {
                    lo = lo.max(f0 / (f0 - f1));
                } else if f1 > 0.0 {
                    hi = hi.min(f0 / (f0 - f1));
                }
            }
            if faces < 2 && lo <= hi {
                out.push((k as u32, lo, hi, j));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    out
}

impl Rails {
    /// Cuts the edges of body `i`.
    fn new(w: &World, i: usize) -> Rails {
        let b = &w.bodies[i];
        let mut r = Rails::default();
        // A moment at which the body is there. What moves with it is where it is now for as long as it is there.
        let t = b.t0.max(0.0);
        let mut cuts: Vec<(f64, f64, usize)> = Vec::new();
        // In space everything is asked at once, for the edges of a body lie close together.
        let all = if w.dim == 3 { covers(w, i, t) } else { Vec::new() };
        let mut all = &all[..];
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
            if flat {
                w.near(p, q, |j| {
                    let o = &w.parts[j];
                    if o.body != i {
                        cuts.extend(cover(o, p, q).map(|c| (c.0, c.1, j)));
                    }
                    false
                });
                cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            } else {
                let mine = all.partition_point(|c| c.0 == k as u32);
                cuts.extend(all[..mine].iter().map(|c| (c.1, c.2, c.3)));
                all = &all[mine..];
            }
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

    /// The pieces of edge `k`.
    pub(crate) fn pieces(&self, k: usize) -> std::ops::Range<usize> {
        self.of[k] as usize..self.of[k + 1] as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::scene::{Motion, Obstacle, Pt, Scene};
    use crate::math::Rng;

    /// Boxes that stand on a coarse grid, so that many overlap or have a face or an edge in common, at rest or on one of two motions.
    #[test]
    fn all_edges_of_a_body_at_once_are_covered_as_each_on_its_own() {
        let mut g = Rng::new(4);
        let mut s = Scene::empty(3, v3(60.0, 60.0, 20.0));
        s.duration = Some(6.0);
        for k in 0..90 {
            let mut on = |from: usize, n: usize| (from + g.below(n)) as f64 * 2.0;
            let (x, y, dx, dy, h) = (on(1, 25), on(1, 25), on(1, 4), on(1, 4), on(1, 8));
            let motion = (k % 3 > 0).then(|| Motion::Velocity(Pt(v3((k % 3) as f64, 1.0, 0.0))));
            let outline = vec![[x, y], [x + dx, y], [x + dx, y + dy], [x, y + dy]];
            s.obstacles.push(Obstacle { outline, z: Some([0.0, h]), motion, ..Default::default() });
        }
        let w = World::new(&s).unwrap();
        let mut found = 0;
        for i in 0..w.bodies.len() {
            let b = &w.bodies[i];
            let t = b.t0.max(0.0);
            let mut one: Vec<(u32, f64, f64, usize)> = Vec::new();
            for (k, e) in b.edges.iter().enumerate() {
                let (p, q) = (Event { q: e.w + b.u * t, t }, Event { q: e.w + e.e * e.len + b.u * t, t });
                for (j, o) in w.parts.iter().enumerate() {
                    if o.body != i && o.u == b.u && o.t0 <= b.t0 && o.t1 >= b.t1 {
                        one.extend(cover(o, p, q).map(|c| (k as u32, c.0, c.1, j)));
                    }
                }
            }
            let mut all = covers(&w, i, t);
            // Those that begin at the same place may come in any order.
            for c in [&mut one, &mut all] {
                c.sort_by(|a, b| (a.0, a.3).cmp(&(b.0, b.3)));
            }
            assert_eq!(all.len(), one.len(), "body {i}");
            for (a, b) in all.iter().zip(&one) {
                assert!((a.0, a.3) == (b.0, b.3) && (a.1 - b.1).abs() < 1e-9 && (a.2 - b.2).abs() < 1e-9, "body {i}: {a:?} {b:?}");
            }
            found += all.len();
        }
        assert!(found > 200, "{found}");
    }

    /// Some bodies of a map have no edge at which a path could bend.
    #[test]
    fn a_body_without_edges_has_no_rails() {
        let w = World::new(&Scene::read(&crate::map::examples::text("trap-3d").unwrap()).unwrap()).unwrap();
        let bare: Vec<usize> = (0..w.bodies.len()).filter(|&i| w.bodies[i].edges.is_empty()).collect();
        assert!(!bare.is_empty());
        assert!(bare.iter().all(|&i| covers(&w, i, 0.0).is_empty() && Rails::new(&w, i).len.is_empty()));
    }
}
