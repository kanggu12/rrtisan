//! The parts of the edges of a map at which a path can bend.
//!
//! Bodies overlap, and lie on each other face to face. What of an edge is inside another body no path can touch, and where two
//! faces are one the bodies together are flat there. So every edge is cut into the pieces that are left. On a flat map an edge is
//! a point, and what is cut is the time in which it can be touched.

use crate::map::world::{Part, World};
use crate::math::{Event, V3};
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

impl Rails {
    /// Cuts the edges of body `i`.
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

    /// The pieces of edge `k`.
    pub(crate) fn pieces(&self, k: usize) -> std::ops::Range<usize> {
        self.of[k] as usize..self.of[k + 1] as usize
    }
}

