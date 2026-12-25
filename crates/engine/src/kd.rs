//! A k-d tree that grows one point at a time, for nearest neighbors in planar, spatial and space-time maps.
//!
//! The points lie in leaves of up to sixteen, side by side for each axis, so that one leaf is looked through with a few
//! vector instructions. A leaf that is full is parted in the middle of its longest side. What the tree answers does not
//! depend on its shape: of equal distances the first point wins, and a list is in the order of the points.

const NONE: u32 = u32::MAX;
/// Set in the number of a leaf; without it the number is that of a split.
const LEAF: u32 = 1 << 31;
/// Points in a leaf.
const ROOM: usize = 16;

pub type P4 = [f64; 4];
/// A point with its number.
type Numbered = (u32, P4);

/// The least box around some points.
#[derive(Clone, Copy)]
struct Bounds {
    lo: P4,
    hi: P4,
}

impl Bounds {
    const EMPTY: Bounds = Bounds { lo: [f64::INFINITY; 4], hi: [f64::NEG_INFINITY; 4] };

    #[inline(always)]
    fn add(&mut self, p: &P4) {
        for ((lo, hi), &x) in self.lo.iter_mut().zip(&mut self.hi).zip(p) {
            *lo = lo.min(x);
            *hi = hi.max(x);
        }
    }

    /// How far each axis of `p` is from the box.
    #[inline(always)]
    fn off(&self, p: &P4) -> P4 {
        let mut d = [0.0; 4];
        for (k, d) in d.iter_mut().enumerate() {
            *d = (self.lo[k] - p[k]).max(p[k] - self.hi[k]).max(0.0);
        }
        d
    }

    /// The least distance, squared, that a point in the box can have. It is summed as `Leaf::far` does it, so that
    /// rounding never makes it greater than the distance of one of them.
    #[inline(always)]
    fn gap2(&self, p: &P4) -> f64 {
        let d = self.off(p);
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + d[3] * d[3]
    }
}

struct Split {
    /// Points whose value on the axis is less are at the left.
    at: f64,
    axis: usize,
    kid: [u32; 2],
    count: u32,
    /// The boxes of the two sides are kept here, where the search needs them.
    around: [Bounds; 2],
}

struct Leaf {
    n: usize,
    id: [u32; ROOM],
    p: [[f64; ROOM]; 4],
    /// More of the same point than there is room for.
    more: u32,
}

impl Leaf {
    const NEW: Leaf = Leaf { n: 0, id: [NONE; ROOM], p: [[0.0; ROOM]; 4], more: NONE };

    fn put(&mut self, id: u32, p: &P4) {
        self.id[self.n] = id;
        for (axis, x) in self.p.iter_mut().zip(p) {
            axis[self.n] = *x;
        }
        self.n += 1;
    }

    fn point(&self, j: usize) -> P4 {
        [self.p[0][j], self.p[1][j], self.p[2][j], self.p[3][j]]
    }

    /// The squared distances of all places from `p`, also of those that are empty.
    #[inline(always)]
    fn far(&self, p: &P4) -> [f64; ROOM] {
        let mut out = [0.0; ROOM];
        for j in 0..ROOM {
            let d = [p[0] - self.p[0][j], p[1] - self.p[1][j], p[2] - self.p[2][j], p[3] - self.p[3][j]];
            out[j] = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + d[3] * d[3];
        }
        out
    }
}

pub struct Kd {
    splits: Vec<Split>,
    leaves: Vec<Leaf>,
    /// Places in both lists that a part of the tree has left when it was built anew.
    spare: [Vec<u32>; 2],
    root: u32,
    n: u32,
}

impl Default for Kd {
    fn default() -> Kd {
        Kd::new()
    }
}

impl Kd {
    pub fn new() -> Kd {
        Kd { splits: Vec::new(), leaves: vec![Leaf::NEW], spare: [Vec::new(), Vec::new()], root: LEAF, n: 0 }
    }

    pub fn len(&self) -> usize {
        self.n as usize
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// Adds a point; its number is the count of points before it.
    pub fn push(&mut self, p: P4) {
        let id = self.n;
        self.n += 1;
        let mut depth = 0;
        // The split that leads to the place, and on which side.
        let mut from = (NONE, 0);
        let mut at = self.root;
        while at & LEAF == 0 {
            let q = &mut self.splits[at as usize];
            let side = (p[q.axis] >= q.at) as usize;
            q.around[side].add(&p);
            q.count += 1;
            from = (at, side);
            at = q.kid[side];
            depth += 1;
        }
        let mut leaf = (at ^ LEAF) as usize;
        if self.leaves[leaf].n == ROOM {
            let all: Vec<Numbered> = self.gather(at).into_iter().chain([(id, p)]).collect();
            self.leave(at);
            let new = self.build(all);
            self.hang(from, new);
            // Points that arrive in a row along a line would make a list of the tree.
            if depth > 6 + 2 * (32 - (id / ROOM as u32).leading_zeros()) {
                self.balance(&p);
            }
            return;
        }
        // A chain of equal points: the last one has room, or gets another behind it.
        while self.leaves[leaf].more != NONE {
            leaf = self.leaves[leaf].more as usize;
        }
        self.leaves[leaf].put(id, &p);
    }

    fn hang(&mut self, (split, side): (u32, usize), new: u32) {
        if split == NONE { self.root = new } else { self.splits[split as usize].kid[side] = new }
    }

    fn count(&self, at: u32) -> u32 {
        if at & LEAF == 0 {
            return self.splits[at as usize].count;
        }
        let (mut n, mut i) = (0, at ^ LEAF);
        while i != NONE {
            n += self.leaves[i as usize].n as u32;
            i = self.leaves[i as usize].more;
        }
        n
    }

    /// Builds anew the highest part on the way to `p` that has most of its points on one side.
    fn balance(&mut self, p: &P4) {
        let mut from = (NONE, 0);
        let mut at = self.root;
        while at & LEAF == 0 {
            let q = &self.splits[at as usize];
            if q.kid.iter().any(|&k| self.count(k) as f64 > 0.7 * q.count as f64) {
                let all = self.gather(at);
                self.leave(at);
                let new = self.build(all);
                return self.hang(from, new);
            }
            let side = (p[q.axis] >= q.at) as usize;
            (from, at) = ((at, side), q.kid[side]);
        }
    }

    /// All points below a place of the tree.
    fn gather(&self, at: u32) -> Vec<Numbered> {
        let mut out = Vec::new();
        let mut stack = vec![at];
        while let Some(i) = stack.pop() {
            if i & LEAF == 0 {
                stack.extend(self.splits[i as usize].kid);
                continue;
            }
            let l = &self.leaves[(i ^ LEAF) as usize];
            out.extend((0..l.n).map(|j| (l.id[j], l.point(j))));
            if l.more != NONE {
                stack.push(l.more | LEAF);
            }
        }
        out
    }

    /// Gives back everything below a place of the tree.
    fn leave(&mut self, at: u32) {
        let mut stack = vec![at];
        while let Some(i) = stack.pop() {
            if i & LEAF == 0 {
                stack.extend(self.splits[i as usize].kid);
                self.spare[0].push(i);
            } else {
                let i = i ^ LEAF;
                if self.leaves[i as usize].more != NONE {
                    stack.push(self.leaves[i as usize].more | LEAF);
                }
                self.leaves[i as usize] = Leaf::NEW;
                self.spare[1].push(i);
            }
        }
    }

    fn leaf(&mut self) -> u32 {
        self.spare[1].pop().unwrap_or_else(|| {
            self.leaves.push(Leaf::NEW);
            self.leaves.len() as u32 - 1
        })
    }

    fn build(&mut self, mut all: Vec<Numbered>) -> u32 {
        let mut b = Bounds::EMPTY;
        all.iter().for_each(|x| b.add(&x.1));
        let axis = (0..4).fold(0, |a, k| if b.hi[k] - b.lo[k] > b.hi[a] - b.lo[a] { k } else { a });
        if all.len() <= ROOM || b.hi[axis] <= b.lo[axis] {
            let first = self.leaf();
            let mut i = first;
            for (k, (id, p)) in all.iter().enumerate() {
                if k > 0 && k % ROOM == 0 {
                    let next = self.leaf();
                    self.leaves[i as usize].more = next;
                    i = next;
                }
                self.leaves[i as usize].put(*id, p);
            }
            return first | LEAF;
        }
        let m = all.len() / 2;
        let key = |x: &Numbered| x.1[axis];
        all.select_nth_unstable_by(m, |a, b| key(a).total_cmp(&key(b)));
        // Equal values belong to one side. If the middle one is also the least, the next greater one parts them.
        let mut at = key(&all[m]);
        if at <= b.lo[axis] {
            at = all.iter().map(key).filter(|&x| x > at).fold(f64::INFINITY, f64::min);
        }
        let (left, right): (Vec<Numbered>, Vec<Numbered>) = all.into_iter().partition(|x| key(x) < at);
        let mut around = [Bounds::EMPTY; 2];
        for (b, side) in around.iter_mut().zip([&left, &right]) {
            side.iter().for_each(|x| b.add(&x.1));
        }
        let count = (left.len() + right.len()) as u32;
        let kid = [self.build(left), self.build(right)];
        let q = Split { at, axis, kid, count, around };
        match self.spare[0].pop() {
            Some(i) => {
                self.splits[i as usize] = q;
                i
            }
            None => {
                self.splits.push(q);
                self.splits.len() as u32 - 1
            }
        }
    }

    /// Goes to the leaves, the nearer side first, as long as `bound` of a box is no more than what `look` has left.
    /// Nothing below a box with an infinite bound is looked at.
    #[inline(always)]
    fn walk(&self, mut most: f64, bound: impl Fn(&Bounds) -> f64, mut look: impl FnMut(&Leaf, f64) -> f64) {
        // Deep enough for any tree that `balance` keeps.
        let mut stack = [(0u32, 0.0f64); 128];
        stack[0] = (self.root, 0.0);
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let (mut at, far) = stack[n];
            if far > most {
                continue;
            }
            // Down on the nearer side, with the other one kept for later.
            while at & LEAF == 0 {
                let q = &self.splits[at as usize];
                let b = [bound(&q.around[0]), bound(&q.around[1])];
                let near = (b[1] < b[0]) as usize;
                if b[1 - near] <= most && b[1 - near] < f64::INFINITY {
                    stack[n] = (q.kid[1 - near], b[1 - near]);
                    n += 1;
                }
                if b[near] > most || b[near] == f64::INFINITY {
                    at = NONE;
                    break;
                }
                at = q.kid[near];
            }
            while at != NONE {
                let l = &self.leaves[(at & !LEAF) as usize];
                most = look(l, most);
                at = l.more;
            }
        }
    }

    /// The nearest point that `ok` accepts.
    #[inline]
    pub fn nearest(&self, p: &P4, ok: impl Fn(u32) -> bool) -> Option<(u32, f64)> {
        let mut best = (NONE, f64::INFINITY);
        self.walk(
            f64::INFINITY,
            |b| b.gap2(p),
            |l, _| {
                let d = l.far(p);
                for (&d, &i) in d.iter().zip(&l.id).take(l.n) {
                    if (d < best.1 || (d == best.1 && i < best.0)) && ok(i) {
                        best = (i, d);
                    }
                }
                best.1
            },
        );
        (best.0 != NONE).then_some(best)
    }

    /// Like `nearest`, for points that must come earlier (`side` = 1) or later (-1) on the fourth axis, by at
    /// least the distance in the other three divided by `fast`.
    pub fn nearest_in_cone(&self, p: &P4, side: f64, fast: f64) -> Option<(u32, f64)> {
        let mut best = (NONE, f64::INFINITY);
        let f2 = fast * fast * (1.0 + 2e-9);
        // The least distance that a point in a box can have, or nothing if none of them is in the cone.
        let bound = |b: &Bounds| -> f64 {
            let most = if side > 0.0 { p[3] - b.lo[3] } else { b.hi[3] - p[3] };
            let least = if side > 0.0 { p[3] - b.hi[3] } else { b.lo[3] - p[3] }.max(0.0);
            let d = b.off(p);
            let s2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if most <= 0.0 || s2 > f2 * most * most { f64::INFINITY } else { s2 + least * least }
        };
        self.walk(f64::INFINITY, bound, |l, _| {
            let (mut s2, mut dt) = ([0.0; ROOM], [0.0; ROOM]);
            for j in 0..ROOM {
                let d = [p[0] - l.p[0][j], p[1] - l.p[1][j], p[2] - l.p[2][j]];
                s2[j] = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                dt[j] = (p[3] - l.p[3][j]) * side;
            }
            for j in 0..l.n {
                let all = s2[j] + dt[j] * dt[j];
                if dt[j] > 0.0 && s2[j] <= f2 * dt[j] * dt[j] && (all < best.1 || (all == best.1 && l.id[j] < best.0)) {
                    best = (l.id[j], all);
                }
            }
            best.1
        });
        (best.0 != NONE).then_some(best)
    }

    /// All points within `r`, in the order in which they were added.
    pub fn within(&self, p: &P4, r: f64, out: &mut Vec<u32>) {
        self.around(p, r, out);
        out.sort_unstable();
    }

    /// The same points in no order, for those who do not ask for one: to sort them takes longer than to find them.
    pub fn around(&self, p: &P4, r: f64, out: &mut Vec<u32>) {
        self.list(r, |b| b.gap2(p), p, out);
    }

    /// The same without most of those that `nearest_in_cone` would not find. Some of these can be left: only boxes that
    /// have no other points are passed over.
    pub fn around_in_cone(&self, p: &P4, r: f64, side: f64, fast: f64, out: &mut Vec<u32>) {
        // A little more than the cone, for what rounding does to the times.
        let (f2, hair) = (fast * fast * (1.0 + 1e-6), 1e-12 * p[3].abs() + 1e-300);
        let bound = |b: &Bounds| -> f64 {
            let most = if side > 0.0 { p[3] - b.lo[3] } else { b.hi[3] - p[3] } + hair;
            let d = b.off(p);
            let s2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if most <= 0.0 || s2 > f2 * most * most { f64::INFINITY } else { s2 + d[3] * d[3] }
        };
        self.list(r, bound, p, out);
    }

    #[inline(always)]
    fn list(&self, r: f64, bound: impl Fn(&Bounds) -> f64, p: &P4, out: &mut Vec<u32>) {
        out.clear();
        let r2 = r * r;
        self.walk(r2, bound, |l, _| {
            let d = l.far(p);
            // All sixteen are written, and only those that count are kept: no branch that could be guessed wrong.
            let at = out.len();
            out.resize(at + ROOM, 0);
            let (to, mut n) = (&mut out[at..at + ROOM], 0);
            for j in 0..l.n.min(ROOM) {
                to[n & (ROOM - 1)] = l.id[j];
                n += (d[j] <= r2) as usize;
            }
            out.truncate(at + n);
            r2
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    fn d2(a: &P4, b: &P4) -> f64 {
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + d[3] * d[3]
    }

    #[test]
    fn answers_like_a_plain_search() {
        let mut g = Rng::new(3);
        for axes in [&[0u8, 1][..], &[0, 1, 2], &[0, 1, 2, 3]] {
            let mut kd = Kd::new();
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
                            // Every one in the cone, and none beyond the radius.
                            let mut some = Vec::new();
                            kd.around_in_cone(&q, 3.0, side, 2.0, &mut some);
                            some.sort_unstable();
                            let near = |i: &u32| d2(&q, &all[*i as usize]) <= 9.0;
                            assert!(some.iter().all(near) && (0..all.len() as u32).filter(near).all(|i| !cone(i) || some.binary_search(&i).is_ok()));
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

    #[test]
    fn a_line_of_points_does_not_make_a_list_and_equal_ones_are_kept() {
        let mut kd = Kd::new();
        // In a row, then all at one place, then in a row backward.
        let all: Vec<P4> = (0..60_000)
            .map(|k| {
                if k < 30_000 {
                    [k as f64, 0., 0., k as f64]
                } else if k < 30_100 {
                    [-1.0; 4]
                } else {
                    [-(k as f64), 1., 0., 0.]
                }
            })
            .collect();
        all.iter().for_each(|&p| kd.push(p));
        assert_eq!(kd.len(), all.len());
        let mut deep = 0;
        let mut stack = vec![(kd.root, 0)];
        let mut seen = 0;
        while let Some((i, d)) = stack.pop() {
            deep = deep.max(d);
            if i & LEAF == 0 {
                let q = &kd.splits[i as usize];
                assert_eq!(q.count, kd.count(q.kid[0]) + kd.count(q.kid[1]));
                stack.extend(q.kid.map(|k| (k, d + 1)));
            } else {
                seen += kd.count(i) as usize;
            }
        }
        assert!(seen == all.len() && deep < 40, "{seen} points, {deep} deep");
        let mut near = Vec::new();
        kd.within(&[-1.0; 4], 0.5, &mut near);
        assert_eq!(near, (30_000..30_100).collect::<Vec<u32>>());
        assert_eq!(kd.nearest(&[-1.0; 4], |_| true), Some((30_000, 0.0)));
    }
}
