//! The network that guesses which of several paths will be the best one after rewiring.
//!
//! Every corner of a path that was contracted once becomes a token of eight numbers. None of them changes if the map
//! is turned, mirrored, scaled, or seen from a moving frame, so the network never has to learn that. The corners of a
//! path attend to each other, and less so the farther apart they are; then the paths attend to each other. The answer
//! for a path is the part of its excess cost that rewiring will leave.
//!
//! The weights come from `research/ranking/rank.py`. Only sums, products and `libm` are used here, so that a run is the same on
//! every machine.

use crate::math::action;
use crate::rewire::taut::{Chain, Rewirer, events};
use std::sync::OnceLock;

/// Numbers per token.
pub const TOKEN: usize = 8;
/// Numbers that describe a path as a whole.
pub const HEAD: usize = 3;
/// Corners beyond this many are left out; such a path is far from a good one.
pub const MOST: usize = 16;

/// What the network sees of one path.
#[derive(Clone, Debug)]
pub struct Sight {
    pub tokens: Vec<[f32; TOKEN]>,
    /// Excess of the cost over the straight way.
    pub excess: f64,
}

/// The tokens of a path whose corners are contacts.
pub fn look(r: &Rewirer, x: &Chain) -> Sight {
    let w = r.probe.w;
    let p = events(x);
    let excess = w.path_cost(&p) - w.floor();
    let (t0, whole) = (p[0].t, p[p.len() - 1].t - p[0].t);
    let speed = |k: usize| (p[k + 1].q - p[k].q) * (1.0 / (p[k + 1].t - p[k].t));
    let slack = |k: usize| {
        let (a, b, c) = (p[k - 1], p[k], p[k + 1]);
        if w.moving { action(a, b) + action(b, c) - action(a, c) } else { (b.q - a.q).len() + (c.q - b.q).len() - (c.q - a.q).len() }
    };
    let cos = |a: crate::math::V3, b: crate::math::V3| {
        let l = (a.len2() * b.len2()).sqrt();
        if l > 1e-18 { a.dot(b) / l } else { 0.0 }
    };
    let tokens = (1..p.len() - 1)
        .take(MOST)
        .map(|k| {
            let (v0, v1) = (speed(k - 1), speed(k));
            let before = if k > 1 { cos(v0 - speed(k - 2), v1 - v0) } else { 0.0 };
            let (mut s, mut goal, mut angle) = (0.0, 0.0, 0.0);
            if let Some((at, best, len, e, u)) = r.on_edge(x, k) {
                angle = cos(e, v0 - u);
                (s, goal) = (at / len, best / len);
                // Every edge runs with the motion.
                if angle < 0.0 {
                    (s, goal, angle) = (1.0 - s, 1.0 - goal, -angle);
                }
            }
            [(p[k].t - t0) / whole, (p[k].t - p[k - 1].t) / whole, (p[k + 1].t - p[k].t) / whole, slack(k) / excess.max(1e-12), before, s, goal, angle]
                .map(|v| v.clamp(-4.0, 4.0) as f32)
        })
        .collect();
    Sight { tokens, excess }
}

/// What is known about each path beside its corners: how it stands among the others, and how many corners it has.
pub fn heads(set: &[Sight]) -> Vec<[f32; HEAD]> {
    let least = set.iter().map(|s| s.excess).fold(f64::INFINITY, f64::min).max(1e-12);
    set.iter().map(|s| [libm::log(s.excess.max(least) / least) as f32, s.tokens.len() as f32 / 8.0, set.len() as f32 / 32.0]).collect()
}

/// Weights by name, as rows.
struct Net {
    d: usize,
    heads: usize,
    own: usize,
    among: usize,
    w: Vec<(String, Vec<usize>, Vec<f32>)>,
}

static NET: OnceLock<Option<Net>> = OnceLock::new();

fn net() -> Option<&'static Net> {
    NET.get_or_init(|| parse(include_bytes!("rank.bin"))).as_ref()
}

/// The file: a line of JSON with the sizes and the names, then all numbers as little-endian halves of 32 bits.
fn parse(b: &[u8]) -> Option<Net> {
    let end = b.iter().position(|&c| c == b'\n')?;
    let j: serde_json::Value = serde_json::from_slice(&b[..end]).ok()?;
    let mut rest = b[end + 1..].as_chunks::<4>().0.iter().map(|&c| f32::from_le_bytes(c));
    let size = |k: &str| Some(j.get(k)?.as_u64()? as usize);
    let mut w = Vec::new();
    for t in j.get("tensors")?.as_array()? {
        let shape: Vec<usize> = t.get(1)?.as_array()?.iter().filter_map(|v| v.as_u64().map(|v| v as usize)).collect();
        let v: Vec<f32> = rest.by_ref().take(shape.iter().product()).collect();
        w.push((t.get(0)?.as_str()?.to_string(), shape, v));
    }
    Some(Net { d: size("d")?, heads: size("heads")?, own: size("own")?, among: size("among")?, w })
}

impl Net {
    fn get(&self, name: &str) -> &[f32] {
        self.w.iter().find(|t| t.0 == name).map_or(&[], |t| &t.2)
    }

    /// Rows of `x` times a matrix, plus a constant row.
    fn linear(&self, name: &str, x: &[f32], from: usize, to: usize) -> Vec<f32> {
        let (m, c) = (self.get(&format!("{name}.weight")), self.get(&format!("{name}.bias")));
        let mut out = vec![0.0; x.len() / from * to];
        for (row, y) in x.chunks_exact(from).zip(out.chunks_exact_mut(to)) {
            for (k, y) in y.iter_mut().enumerate() {
                *y = c[k] + row.iter().zip(&m[k * from..(k + 1) * from]).map(|(a, b)| a * b).sum::<f32>();
            }
        }
        out
    }

    fn norm(&self, name: &str, x: &[f32]) -> Vec<f32> {
        let (m, c) = (self.get(&format!("{name}.weight")), self.get(&format!("{name}.bias")));
        let mut out = x.to_vec();
        for row in out.chunks_exact_mut(self.d) {
            let mean = row.iter().sum::<f32>() / self.d as f32;
            let var = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / self.d as f32;
            let k = 1.0 / (var + 1e-5).sqrt();
            for ((v, m), c) in row.iter_mut().zip(m).zip(c) {
                *v = (*v - mean) * k * m + c;
            }
        }
        out
    }

    /// Attention within a sequence, then a small network on every row. With `fade` the weight of another row falls
    /// with the distance to it.
    fn block(&self, name: &str, x: &mut [f32], fade: bool) {
        let (d, h) = (self.d, self.heads);
        let (n, size) = (x.len() / d, d / h);
        let y = self.norm(&format!("{name}.n1"), x);
        let qkv = self.linear(&format!("{name}.qkv"), &y, d, 3 * d);
        let beta = self.get(&format!("{name}.beta"));
        let scale = 1.0 / (size as f32).sqrt();
        let mut mixed = vec![0.0f32; n * d];
        let mut a = vec![0.0f32; n];
        for j in 0..h {
            // The strength of the fading is kept positive by a softplus.
            let b = if fade { libm::log1pf(libm::expf(beta[j])) } else { 0.0 };
            for r in 0..n {
                let q = &qkv[r * 3 * d + j * size..][..size];
                for (k, a) in a.iter_mut().enumerate() {
                    let key = &qkv[k * 3 * d + d + j * size..][..size];
                    *a = q.iter().zip(key).map(|(a, b)| a * b).sum::<f32>() * scale - b * r.abs_diff(k) as f32;
                }
                soft(&mut a);
                for (k, a) in a.iter().enumerate() {
                    let v = &qkv[k * 3 * d + 2 * d + j * size..][..size];
                    for (m, v) in mixed[r * d + j * size..][..size].iter_mut().zip(v) {
                        *m += a * v;
                    }
                }
            }
        }
        add(x, &self.linear(&format!("{name}.out"), &mixed, d, d));
        let y = self.norm(&format!("{name}.n2"), x);
        let mut y = self.linear(&format!("{name}.up"), &y, d, 2 * d);
        y.iter_mut().for_each(|v| *v = v.max(0.0));
        add(x, &self.linear(&format!("{name}.down"), &y, 2 * d, d));
    }
}

fn soft(a: &mut [f32]) {
    let top = a.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0;
    for v in a.iter_mut() {
        *v = libm::expf(*v - top);
        sum += *v;
    }
    a.iter_mut().for_each(|v| *v /= sum);
}

fn add(x: &mut [f32], y: &[f32]) {
    x.iter_mut().zip(y).for_each(|(a, b)| *a += b);
}

/// The part of the excess cost that is expected to stay after rewiring, for each path of a set.
pub fn guess(set: &[Sight]) -> Option<Vec<f64>> {
    let n = net()?;
    let d = n.d;
    let ask = n.get("ask");
    let mut rows = n.linear("head", heads(set).as_flattened(), HEAD, d);
    for (s, row) in set.iter().zip(rows.chunks_exact_mut(d)) {
        if s.tokens.is_empty() {
            continue;
        }
        let mut x = n.linear("token", s.tokens.as_flattened(), TOKEN, d);
        for k in 0..n.own {
            n.block(&format!("own.{k}"), &mut x, true);
        }
        // One vector for the path: the mean of its corners, weighted by how well they answer a learned question.
        let mut a: Vec<f32> = x.chunks_exact(d).map(|r| r.iter().zip(ask).map(|(a, b)| a * b).sum()).collect();
        soft(&mut a);
        for (r, a) in x.chunks_exact(d).zip(&a) {
            row.iter_mut().zip(r).for_each(|(y, v)| *y += a * v);
        }
    }
    for k in 0..n.among {
        n.block(&format!("among.{k}"), &mut rows, false);
    }
    let y = n.norm("last", &rows);
    Some(n.linear("answer", &y, d, 1).iter().map(|&v| 1.0 / (1.0 + libm::exp(-v as f64))).collect())
}

/// The place of the path that promises the least cost.
pub fn choose(set: &[Sight]) -> Option<usize> {
    let g = guess(set)?;
    (0..set.len()).min_by(|&a, &b| (g[a] * set[a].excess).total_cmp(&(g[b] * set[b].excess)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::random::random;
    use crate::map::scene::{Motion, Pt, Scene};
    use crate::map::world::{Probe, World};
    use crate::math::{ev, v3};
    use crate::planner::{self, Settings};
    use crate::rewire::taut::chain_of;

    /// The same map, mirrored and twice as large.
    fn other(s: &Scene) -> Scene {
        let f = |p: &mut crate::math::V3| (p.x, p.y) = (2.0 * p.y, 2.0 * p.x);
        let mut s = s.clone();
        s.vehicle.radius *= 2.0;
        s.vehicle.margin *= 2.0;
        s.vehicle.speed *= 2.0;
        f(&mut s.area[1].0);
        f(&mut s.start.0);
        f(&mut s.goal.0);
        for o in &mut s.obstacles {
            o.outline.iter_mut().for_each(|p| *p = [2.0 * p[1], 2.0 * p[0]]);
            if let Some(Motion::Velocity(Pt(v))) = &mut o.motion {
                f(v);
            }
        }
        s
    }

    #[test]
    fn a_turned_and_scaled_map_looks_the_same() {
        let s = random("clutter", 5, 40, 0.4).unwrap();
        let (w, w2) = (World::new(&s).unwrap(), World::new(&other(&s)).unwrap());
        let set = Settings { samples: 20_000, ..Default::default() };
        let (run, _) = planner::run(&s, &w, &set, false, &|| 0.0, &|_, _| true).unwrap();
        let (p, p2) = (Probe::new(&w), Probe::new(&w2));
        let (mut r, r2) = (Rewirer::new(&p), Rewirer::new(&p2));
        let mut x = chain_of(&run.path);
        r.contract(&mut x, 1, 0.0, true);
        // The same path, drawn into the other map.
        let y: Chain = x
            .iter()
            .map(|c| {
                let e = ev(v3(2.0 * c.y.q.y, 2.0 * c.y.q.x, 0.0), c.y.t);
                if c.touches() { r2.touch(w.bodies[c.body].obstacle, e, 1e-3) } else { chain_of(&[e])[0] }
            })
            .collect();
        let (a, b) = (look(&r, &x), look(&r2, &y));
        assert!(a.tokens.len() > 2);
        for (a, b) in a.tokens.iter().zip(&b.tokens) {
            assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4), "{a:?}\n{b:?}");
        }
        assert!((guess(&[a]).unwrap()[0] - guess(&[b]).unwrap()[0]).abs() < 1e-4);
    }
}
