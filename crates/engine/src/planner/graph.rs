//! Planners that search a graph: the visibility graph, and grids with A* and Theta*.

use super::Ctx;
use crate::math::{Event, V3, ev, v3};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Distance from a corner at which lines past it are tested.
const HAIR: f64 = 2e-6;

/// Entry of an open list; the heap gives the smallest key first and, of equal keys, the oldest node.
struct Open(f64, u32);

impl PartialEq for Open {
    fn eq(&self, o: &Open) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Open) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Open {
    fn cmp(&self, o: &Open) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

/// A* over the corners of the obstacles. A line between two corners is tested only when the search gets there,
/// and only if a shortest path can turn around both of them.
pub fn visibility(c: &mut Ctx) {
    let w = c.w;
    // Corners with the normals of their two sides; start and goal have none. The third entry is the place a hair
    // outside the corner from which lines are tested. Without it a line could slip between two obstacles that
    // touch: each is only touched by it, and yet nothing fits through.
    let mut v: Vec<(V3, Option<[V3; 2]>, V3)> = vec![(w.start.q, None, w.start.q), (w.goal.q, None, w.goal.q)];
    for b in &w.bodies {
        for e in &b.edges {
            let q = v3(e.w.x, e.w.y, 0.0);
            let off = q + e.away() * HAIR;
            // A corner inside another obstacle is no corner of the free space.
            if w.free_at(ev(off, 0.0), 0.0) {
                v.push((q, Some(e.n), off));
            }
        }
    }
    let n = v.len();
    let goal = w.goal.q;
    let (mut g, mut up, mut done) = (vec![f64::INFINITY; n], vec![0usize; n], vec![false; n]);
    g[0] = 0.0;
    let mut open = BinaryHeap::from([Open((goal - w.start.q).len(), 0)]);
    // A line along a side of the obstacle, or past the corner with the obstacle on one side. Any other line
    // through the corner could be shortened there.
    let passes = |i: usize, d: V3| match v[i].1 {
        None => true,
        Some([a, b]) => a.dot(d) * b.dot(d) <= 1e-9 * d.len2(),
    };
    while let Some(Open(_, i)) = open.pop() {
        let i = i as usize;
        if done[i] {
            continue;
        }
        done[i] = true;
        c.nodes += 1;
        if let Some(t) = &mut c.trace {
            t.now += 1;
        }
        if i == 1 || !c.pause() {
            break;
        }
        for j in 1..n {
            let d = v[j].0 - v[i].0;
            let cost = g[i] + d.len();
            if done[j] || cost >= g[j] * (1.0 - 1e-12) || !passes(i, d) || !passes(j, d) {
                continue;
            }
            let (a, b) = (ev(v[i].2, 0.0), ev(v[j].2, 0.0));
            let free = !c.probe.hits(a, b, 0.0);
            if let Some(t) = &c.trace {
                t.check(a, b, free);
            }
            if free {
                if let Some(t) = &mut c.trace {
                    t.link(a, b, 0);
                }
                g[j] = cost;
                up[j] = i;
                open.push(Open(cost + (goal - v[j].0).len(), j as u32));
            }
        }
    }
    if done[1] {
        let mut p = vec![ev(goal, 0.0)];
        let mut i = 1;
        while i != 0 {
            i = up[i];
            p.push(ev(v[i].0, 0.0));
        }
        p.reverse();
        let cost = w.path_cost(&p);
        c.offer(p, cost);
        c.bound = cost;
        c.note = "exact: no shorter path exists".into();
    }
}

/// A* or Theta* over a grid whose lines go through the start.
pub fn grid(c: &mut Ctx, any_angle: bool) {
    let w = c.w;
    let h = c.val.cell;
    let s = w.start.q;
    let dims: Vec<usize> = (0..w.dim).collect();
    // Numbers of cells below and above the start along every axis.
    let (mut lo, mut size) = ([0i64; 3], [1i64; 3]);
    for &k in &dims {
        lo[k] = libm::floor((s[k] - w.lo[k]) / h + 1e-9) as i64;
        size[k] = lo[k] + libm::floor((w.hi[k] - s[k]) / h + 1e-9) as i64 + 1;
    }
    let total = size[0] as i128 * size[1] as i128 * size[2] as i128;
    if total > 40_000_000 {
        c.note = format!("the grid would have {total} cells; choose a larger cell");
        return;
    }
    let total = total as usize;
    let at = |i: usize| -> Event {
        let i = i as i64;
        let (x, y, z) = (i % size[0], i / size[0] % size[1], i / size[0] / size[1]);
        let p = v3((x - lo[0]) as f64 * h, (y - lo[1]) as f64 * h, (z - lo[2]) as f64 * h);
        ev(s + p, 0.0)
    };
    // The goal lies between grid points as a node of its own.
    let goal = total;
    let place = |i: usize| if i == goal { w.goal } else { at(i) };
    let near_goal = h * (w.dim as f64).sqrt() * 1.0001;
    let start = ((lo[2] * size[1] + lo[1]) * size[0] + lo[0]) as usize;
    let mut g = vec![f64::INFINITY; total + 1];
    let mut up = vec![u32::MAX; total + 1];
    let mut done = vec![false; total + 1];
    g[start] = 0.0;
    up[start] = start as u32;
    let mut open = BinaryHeap::from([Open((w.goal.q - s).len(), start as u32)]);
    let mut count = 0usize;
    while let Some(Open(_, i)) = open.pop() {
        let i = i as usize;
        if done[i] {
            continue;
        }
        done[i] = true;
        c.nodes += 1;
        count += 1;
        let e = place(i);
        if let Some(t) = &mut c.trace {
            t.now += 1;
            if up[i] as usize != i {
                t.link(place(up[i] as usize), e, 0);
            }
        }
        if i == goal || (count % 256 == 0 && !c.pause()) {
            break;
        }
        let mut try_one = |c: &mut Ctx, j: usize| {
            let f = place(j);
            if done[j] {
                return;
            }
            let p = up[i] as usize;
            // Theta*: straight from the ancestor if it can see the neighbour. The triangle inequality makes this
            // the better way whenever it is free.
            let mut from = i;
            let mut cost = g[i] + (f.q - e.q).len();
            if any_angle && p != i {
                let a = place(p);
                let short = g[p] + (f.q - a.q).len();
                if short < g[j] * (1.0 - 1e-12) && c.probe.free(a, f) {
                    (from, cost) = (p, short);
                }
            }
            if cost < g[j] * (1.0 - 1e-12) && (from != i || c.probe.free(e, f)) {
                g[j] = cost;
                up[j] = from as u32;
                open.push(Open(cost + (w.goal.q - f.q).len(), j as u32));
            }
        };
        let k = i as i64;
        let (x, y, z) = (k % size[0], k / size[0] % size[1], k / size[0] / size[1]);
        let zs = if w.dim == 3 { -1..=1 } else { 0..=0 };
        for dz in zs {
            for dy in -1..=1 {
                for dx in -1..=1i64 {
                    let (a, b, d) = (x + dx, y + dy, z + dz);
                    if (dx, dy, dz) != (0, 0, 0) && a >= 0 && b >= 0 && d >= 0 && a < size[0] && b < size[1] && d < size[2] {
                        try_one(c, ((d * size[1] + b) * size[0] + a) as usize);
                    }
                }
            }
        }
        if (w.goal.q - e.q).len() <= near_goal {
            try_one(c, goal);
        }
    }
    if done[goal] {
        let mut p = vec![w.goal];
        let mut i = goal;
        while i != start {
            i = up[i] as usize;
            p.push(place(i));
        }
        p.reverse();
        // Straight rows of cells are one line.
        let mut q: Vec<Event> = Vec::new();
        for e in p {
            while q.len() >= 2 {
                let (a, b) = (q[q.len() - 2].q, q[q.len() - 1].q);
                if (b - a).cross(e.q - b).len() <= 1e-9 * h * h && (b - a).dot(e.q - b) > 0.0 { q.pop() } else { break };
            }
            q.push(e);
        }
        let cost = w.path_cost(&q);
        c.offer(q, cost);
    }
}
