//! A k-d tree that grows one point at a time, for nearest neighbours in planar, spatial and space-time maps.

const NONE: u32 = u32::MAX;

pub type P4 = [f64; 4];

#[derive(Clone, Copy)]
struct Node {
    p: P4,
    left: u32,
    right: u32,
    axis: u8,
}

pub struct Kd {
    n: Vec<Node>,
    root: u32,
    /// Axes that are in use, in the order in which they are split.
    axes: Vec<u8>,
    /// Box around everything below a node, kept only if time is an axis: the search in a cone needs it.
    boxes: Vec<(P4, P4)>,
}

#[inline(always)]
fn d2(a: &P4, b: &P4) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + d[3] * d[3]
}

impl Kd {
    pub fn new(axes: &[u8]) -> Kd {
        Kd { n: Vec::new(), root: NONE, axes: axes.to_vec(), boxes: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.n.len()
    }

    pub fn is_empty(&self) -> bool {
        self.n.is_empty()
    }

    /// Adds a point; its number is the count of points before it.
    pub fn push(&mut self, p: P4) {
        let id = self.n.len() as u32;
        self.n.push(Node { p, left: NONE, right: NONE, axis: self.axes[0] });
        let timed = self.axes.contains(&3);
        if timed {
            self.boxes.push((p, p));
        }
        if self.root == NONE {
            self.root = id;
            return;
        }
        let mut at = self.root;
        let mut depth = 0u32;
        loop {
            let q = self.n[at as usize];
            depth += 1;
            if timed {
                let b = &mut self.boxes[at as usize];
                for k in 0..4 {
                    b.0[k] = b.0[k].min(p[k]);
                    b.1[k] = b.1[k].max(p[k]);
                }
            }
            let low = p[q.axis as usize] < q.p[q.axis as usize];
            let next = if low { q.left } else { q.right };
            if next == NONE {
                let k = self.axes.iter().position(|&a| a == q.axis).unwrap_or(0);
                self.n[id as usize].axis = self.axes[(k + 1) % self.axes.len()];
                if low {
                    self.n[at as usize].left = id
                } else {
                    self.n[at as usize].right = id
                }
                break;
            }
            at = next;
        }
        // Points that arrive in a row along a line would make a list of the tree.
        if depth > 12 + 3 * (32 - id.leading_zeros()) {
            let mut all: Vec<u32> = (0..=id).collect();
            self.root = self.build(&mut all, 0);
        }
    }

    fn build(&mut self, ids: &mut [u32], k: usize) -> u32 {
        if ids.is_empty() {
            return NONE;
        }
        let axis = self.axes[k % self.axes.len()];
        let m = ids.len() / 2;
        let key = |i: u32| self.n[i as usize].p[axis as usize];
        ids.select_nth_unstable_by(m, |&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
        // Equal values belong to the right, so the split is the first of them.
        let v = key(ids[m]);
        let mut m = m;
        for i in 0..m {
            if key(ids[i]) == v {
                // Collect the equal ones behind all smaller ones.
                let mut lo: Vec<u32> = ids.iter().copied().filter(|&j| key(j) < v).collect();
                let c = lo.len();
                lo.extend(ids.iter().copied().filter(|&j| key(j) >= v));
                let f = (c..lo.len()).find(|&j| key(lo[j]) == v).unwrap_or(c);
                lo.swap(c, f);
                ids.copy_from_slice(&lo);
                m = c;
                break;
            }
        }
        let id = ids[m];
        let (l, r) = ids.split_at_mut(m);
        let left = self.build(l, k + 1);
        let right = self.build(&mut r[1..], k + 1);
        let q = &mut self.n[id as usize];
        (q.left, q.right, q.axis) = (left, right, axis);
        if !self.boxes.is_empty() {
            let mut b = (q.p, q.p);
            for i in [left, right].into_iter().filter(|&i| i != NONE) {
                let o = self.boxes[i as usize];
                for k in 0..4 {
                    b.0[k] = b.0[k].min(o.0[k]);
                    b.1[k] = b.1[k].max(o.1[k]);
                }
            }
            self.boxes[id as usize] = b;
        }
        id
    }

    /// The nearest point that `ok` accepts.
    #[inline]
    pub fn nearest(&self, p: &P4, ok: impl Fn(u32) -> bool) -> Option<(u32, f64)> {
        let mut best = (NONE, f64::INFINITY);
        let mut stack: Vec<(u32, f64)> = Vec::with_capacity(64);
        if self.root != NONE {
            stack.push((self.root, 0.0));
        }
        while let Some((mut i, far)) = stack.pop() {
            if far > best.1 {
                continue;
            }
            while i != NONE {
                let q = &self.n[i as usize];
                let d = d2(p, &q.p);
                // Of equal distances the first point wins, whatever the shape of the tree.
                if (d < best.1 || (d == best.1 && i < best.0)) && ok(i) {
                    best = (i, d);
                }
                let x = p[q.axis as usize] - q.p[q.axis as usize];
                let (near, other) = if x < 0.0 { (q.left, q.right) } else { (q.right, q.left) };
                if other != NONE && x * x <= best.1 {
                    stack.push((other, x * x));
                }
                i = near;
            }
        }
        (best.0 != NONE).then_some(best)
    }

    /// Like `nearest`, for points that must come earlier (`side` = 1) or later (-1) on the fourth axis, by at
    /// least the distance in the other three divided by `fast`.
    pub fn nearest_in_cone(&self, p: &P4, side: f64, fast: f64) -> Option<(u32, f64)> {
        let mut best = (NONE, f64::INFINITY);
        let f2 = fast * fast * (1.0 + 2e-9);
        // The least distance that a point in a box can have, or nothing if none of them is in the cone.
        let bound = |i: u32| -> f64 {
            let (lo, hi) = &self.boxes[i as usize];
            let most = if side > 0.0 { p[3] - lo[3] } else { hi[3] - p[3] };
            let least = if side > 0.0 { p[3] - hi[3] } else { lo[3] - p[3] }.max(0.0);
            let mut s2 = 0.0;
            for k in 0..3 {
                let d = (lo[k] - p[k]).max(p[k] - hi[k]).max(0.0);
                s2 += d * d;
            }
            if most <= 0.0 || s2 > f2 * most * most { f64::INFINITY } else { s2 + least * least }
        };
        let mut stack: Vec<(u32, f64)> = Vec::with_capacity(64);
        if self.root != NONE {
            stack.push((self.root, 0.0));
        }
        while let Some((i, far)) = stack.pop() {
            if far > best.1 {
                continue;
            }
            let q = &self.n[i as usize];
            let dt = (p[3] - q.p[3]) * side;
            let d = [p[0] - q.p[0], p[1] - q.p[1], p[2] - q.p[2]];
            let s2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let all = s2 + dt * dt;
            if dt > 0.0 && s2 <= f2 * dt * dt && (all < best.1 || (all == best.1 && i < best.0)) {
                best = (i, all);
            }
            // The nearer box goes on top.
            let mut kids = [q.left, q.right].map(|j| if j == NONE { (NONE, f64::INFINITY) } else { (j, bound(j)) });
            if kids[0].1 < kids[1].1 {
                kids.swap(0, 1);
            }
            stack.extend(kids.into_iter().filter(|k| k.1 < f64::INFINITY && k.1 <= best.1));
        }
        (best.0 != NONE).then_some(best)
    }

    /// All points within `r`, in the order in which they were added.
    pub fn within(&self, p: &P4, r: f64, out: &mut Vec<u32>) {
        out.clear();
        let r2 = r * r;
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        if self.root != NONE {
            stack.push(self.root);
        }
        while let Some(i) = stack.pop() {
            let q = &self.n[i as usize];
            if d2(p, &q.p) <= r2 {
                out.push(i);
            }
            let x = p[q.axis as usize] - q.p[q.axis as usize];
            if q.left != NONE && x <= r {
                stack.push(q.left);
            }
            if q.right != NONE && -x <= r {
                stack.push(q.right);
            }
        }
        out.sort_unstable();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    #[test]
    fn answers_like_a_plain_search() {
        let mut g = Rng::new(3);
        for axes in [&[0u8, 1][..], &[0, 1, 2], &[0, 1, 2, 3]] {
            let mut kd = Kd::new(axes);
            let mut all: Vec<P4> = Vec::new();
            for k in 0..3000 {
                let mut p = [0.0; 4];
                for &a in axes {
                    // Many equal coordinates, and at first a straight line: the worst input for the balance.
                    p[a as usize] = if k < 800 { k as f64 * 0.01 } else { (g.unit() * 40.0).floor() * 0.25 };
                }
                kd.push(p);
                all.push(p);
                if k % 7 == 0 {
                    let q = [g.range(0., 10.), g.range(0., 10.), if axes.len() > 2 { g.range(0., 10.) } else { 0. }, 0.];
                    let odd = |i: u32| i % 3 != 1;
                    let slow = (0..all.len() as u32).filter(|&i| odd(i)).min_by(|&a, &b| d2(&q, &all[a as usize]).total_cmp(&d2(&q, &all[b as usize])));
                    assert_eq!(kd.nearest(&q, odd).map(|x| x.0), slow);
                    if axes.len() == 4 {
                        let q = [q[0], q[1], q[2], g.range(0., 10.)];
                        for side in [1.0, -1.0] {
                            let cone = |i: u32| {
                                let e = all[i as usize];
                                let dt = (q[3] - e[3]) * side;
                                dt > 0.0 && d2(&[q[0], q[1], q[2], 0.0], &[e[0], e[1], e[2], 0.0]) <= 4.0 * dt * dt
                            };
                            let slow =
                                (0..all.len() as u32).filter(|&i| cone(i)).min_by(|&a, &b| d2(&q, &all[a as usize]).total_cmp(&d2(&q, &all[b as usize])));
                            assert_eq!(kd.nearest_in_cone(&q, side, 2.0).map(|x| x.0), slow);
                        }
                    }
                    let mut near = Vec::new();
                    kd.within(&q, 1.3, &mut near);
                    let slow: Vec<u32> = (0..all.len() as u32).filter(|&i| d2(&q, &all[i as usize]) <= 1.3 * 1.3).collect();
                    assert_eq!(near, slow);
                }
            }
        }
    }
}
