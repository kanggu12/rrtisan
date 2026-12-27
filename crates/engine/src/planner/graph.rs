//! Planners that search a graph: the visibility graph, and grids with A* and Theta*.

use super::Ctx;
use crate::map::world::{MARGIN, Probe, World};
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

/// A corner, the normals of its two sides, and the place a hair outside of it from which lines are tested. Without that a
/// line could slip between two obstacles that touch: each is only touched by it, and yet nothing fits through.
type Corner = (V3, Option<[V3; 2]>, V3);

/// Start, goal, and every corner that a shortest path can turn around; start and goal have no sides.
fn corners(w: &World) -> Vec<Corner> {
    let mut v: Vec<Corner> = vec![(w.start.q, None, w.start.q), (w.goal.q, None, w.goal.q)];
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
    v
}

/// Whether a shortest path can leave a corner in this direction: along a side of the obstacle, or past the corner with
/// the obstacle on one side. Any other line through the corner could be shortened there.
fn passes(c: &Corner, d: V3) -> bool {
    c.1.is_none_or(|[a, b]| a.dot(d) * b.dot(d) <= 1e-9 * d.len2())
}

/// Every line of the visibility graph, both ends of each as x, y, z, t. The search itself tests only those it needs, so
/// this is for the picture. Maps with more corners than a picture can show get none.
pub fn sights(w: &World) -> Vec<f32> {
    let v = corners(w);
    let mut out = Vec::new();
    if v.len() > 2000 {
        return out;
    }
    let probe = Probe::new(w);
    for (i, a) in v.iter().enumerate() {
        for b in &v[i + 1..] {
            let d = b.0 - a.0;
            if passes(a, d) && passes(b, d) && !probe.hits(ev(a.2, 0.0), ev(b.2, 0.0), 0.0) {
                out.extend([a.0.x as f32, a.0.y as f32, 0.0, 0.0, b.0.x as f32, b.0.y as f32, 0.0, 0.0]);
            }
        }
    }
    out
}

/// A* over the corners of the obstacles. A line between two corners is tested only when the search gets there,
/// and only if a shortest path can turn around both of them.
pub fn visibility(c: &mut Ctx) {
    let w = c.w;
    let v = corners(w);
    let n = v.len();
    let goal = w.goal.q;
    let (mut g, mut up, mut done) = (vec![f64::INFINITY; n], vec![0usize; n], vec![false; n]);
    g[0] = 0.0;
    let mut open = BinaryHeap::from([Open((goal - w.start.q).len(), 0)]);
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
            if done[j] || cost >= g[j] * (1.0 - 1e-12) || !passes(&v[i], d) || !passes(&v[j], d) {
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
        c.note = format!("{} no shorter path exists", w.exact());
    }
}

/// A grid whose lines go through the start: the numbers of cells below the start, those along every axis, and
/// how many there are. One with too many is not made.
type Grid = ([i64; 3], [i64; 3], usize);

fn cells(c: &mut Ctx, h: f64, most: usize) -> Option<Grid> {
    let w = c.w;
    let s = w.start.q;
    let (mut lo, mut size) = ([0.0f64; 3], [1.0f64; 3]);
    for k in 0..w.dim {
        lo[k] = libm::floor((s[k] - w.lo[k]) / h + 1e-9);
        size[k] = lo[k] + libm::floor((w.hi[k] - s[k]) / h + 1e-9) + 1.0;
    }
    // Counted before they become integers, which a tiny cell would overflow.
    let total = size[0] * size[1] * size[2];
    if total > most as f64 {
        let many = if total < 1e15 { format!("{total:.0}") } else { "far too many".into() };
        c.note = format!("the grid would have {many} cells; choose a larger cell");
        return None;
    }
    Some((lo.map(|x| x as i64), size.map(|x| x as i64), total as usize))
}

/// A* or Theta* over a grid whose lines go through the start.
pub fn grid(c: &mut Ctx, any_angle: bool) {
    let w = c.w;
    let h = c.val.cell;
    let s = w.start.q;
    let Some((lo, size, total)) = cells(c, h, 40_000_000) else { return };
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
        if i == goal || (count.is_multiple_of(256) && !c.pause()) {
            break;
        }
        let mut try_one = |c: &mut Ctx, j: usize| {
            let f = place(j);
            if done[j] {
                return;
            }
            let p = up[i] as usize;
            // Theta*: straight from the ancestor if it can see the neighbor. The triangle inequality makes this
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
                if (b - a).cross(e.q - b).len() <= 1e-9 * h * h && (b - a).dot(e.q - b) > 0.0 {
                    q.pop()
                } else {
                    break;
                };
            }
            q.push(e);
        }
        let cost = w.path_cost(&q);
        c.offer(q, cost);
    }
}

/// Periods in which a place is free.
pub fn free_spans(c: &Ctx, q: V3) -> Vec<(f64, f64)> {
    let (w, end) = (c.w, c.w.goal.t);
    let (a, b) = (ev(q, 0.0), ev(q, end));
    c.probe.checks.set(c.probe.checks.get() + 1);
    let mut busy: Vec<(f64, f64)> = Vec::new();
    w.near(a, b, |i| {
        if let Some((x, y)) = w.parts[i].cut(a, b, MARGIN) {
            busy.push((x * end, y * end));
        }
        false
    });
    busy.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut out, mut t) = (Vec::new(), 0.0);
    for (x, y) in busy {
        if x > t + 1e-9 {
            out.push((t, x));
        }
        t = f64::max(t, y);
    }
    if t < end || (out.is_empty() && t == 0.0) {
        out.push((t, end));
    }
    out
}

/// The first departure between two times at which the step from one place to another, which takes `dur`, meets no obstacle; or the last
/// one, for a search that comes from the goal.
pub fn departure(c: &Ctx, (a, b): (V3, V3), dur: f64, (t0, t1): (f64, f64), last: bool) -> Option<f64> {
    let w = c.w;
    c.probe.checks.set(c.probe.checks.get() + 1);
    let mut busy: Vec<(f64, f64)> = Vec::new();
    w.near_three([ev(a, t0), ev(b, t1 + dur), ev(b, t0)], |i| {
        if let Some(x) = w.parts[i].blocked_departures(a, b, dur, t0, t1, MARGIN) {
            busy.push(x);
        }
    });
    if last {
        busy.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut t = t1;
        for (x, y) in busy {
            if y < t {
                break;
            }
            t = f64::min(t, x - 1e-9);
        }
        return (t >= t0).then_some(t);
    }
    busy.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut t = t0;
    for (x, y) in busy {
        if x > t {
            break;
        }
        t = f64::max(t, y + 1e-9);
    }
    (t <= t1).then_some(t)
}

/// Safe-interval path planning: A* over cells and the periods in which a cell stays free.
///
/// The vehicle flies from cell to cell at one speed or waits. A period of a cell needs one state only, because
/// whoever arrives earlier can wait until later. The departure times at which a step meets an obstacle form an
/// interval for every convex part, so the first safe departure is computed and not searched.
pub fn sipp(c: &mut Ctx) {
    let w = c.w;
    let h = c.val.cell;
    let s = w.start.q;
    let end = w.goal.t;
    let v = c.val.speed;
    let Some((lo, size, goal)) = cells(c, h, 4_000_000) else { return };
    let place = |i: usize| -> V3 {
        if i == goal {
            return w.goal.q;
        }
        let i = i as i64;
        let (x, y, z) = (i % size[0], i / size[0] % size[1], i / size[0] / size[1]);
        s + v3((x - lo[0]) as f64 * h, (y - lo[1]) as f64 * h, (z - lo[2]) as f64 * h)
    };
    struct State {
        cell: usize,
        until: f64,
        t: f64,
        /// Departure from the state before, and its number.
        left: f64,
        up: u32,
        done: bool,
    }
    let mut spans: std::collections::HashMap<usize, Vec<(f64, f64, u32)>> = Default::default();
    let mut st: Vec<State> = Vec::new();
    let start = ((lo[2] * size[1] + lo[1]) * size[0] + lo[0]) as usize;
    let Some(&(_, until)) = free_spans(c, s).first() else {
        return;
    };
    st.push(State { cell: start, until, t: 0.0, left: 0.0, up: 0, done: false });
    let mut open = BinaryHeap::from([Open((w.goal.q - s).len() / v, 0)]);
    let near_goal = h * (w.dim as f64).sqrt() * 1.0001;
    let mut found = None;
    let mut count = 0usize;
    while let Some(Open(_, i)) = open.pop() {
        let k = i as usize;
        if st[k].done {
            continue;
        }
        st[k].done = true;
        c.nodes += 1;
        count += 1;
        let (cell, t, until) = (st[k].cell, st[k].t, st[k].until);
        let q = place(cell);
        if let Some(tr) = &mut c.trace {
            tr.now += 1;
            if k > 0 {
                let u = &st[st[k].up as usize];
                tr.link(ev(place(u.cell), st[k].left), ev(q, t), 0);
            }
        }
        // The goal counts if the vehicle can stay there until the end.
        if cell == goal && until >= end - 1e-9 {
            found = Some(k);
            break;
        }
        if count.is_multiple_of(256) && !c.pause() {
            break;
        }
        let g = cell as i64;
        let (x, y, z) = (g % size[0], g / size[0] % size[1], g / size[0] / size[1]);
        let mut next: Vec<usize> = Vec::with_capacity(28);
        if cell != goal {
            for dz in if w.dim == 3 { -1..=1 } else { 0..=0 } {
                for dy in -1..=1 {
                    for dx in -1..=1i64 {
                        let (a, b, d) = (x + dx, y + dy, z + dz);
                        if (dx, dy, dz) != (0, 0, 0) && a >= 0 && b >= 0 && d >= 0 && a < size[0] && b < size[1] && d < size[2] {
                            next.push(((d * size[1] + b) * size[0] + a) as usize);
                        }
                    }
                }
            }
            if (w.goal.q - q).len() <= near_goal {
                next.push(goal);
            }
        }
        for n in next {
            let p = place(n);
            let dur = (p - q).len() / v;
            // The place of the goal can be the current one.
            if t + dur > end {
                continue;
            }
            let list = spans.entry(n).or_insert_with(|| free_spans(c, p).into_iter().map(|(a, b)| (a, b, u32::MAX)).collect());
            for span in list.iter_mut() {
                let (a, b) = (f64::max(t, span.0 - dur), f64::min(until, span.1 - dur));
                if a > b {
                    continue;
                }
                let known = span.2 != u32::MAX;
                if known && (st[span.2 as usize].done || st[span.2 as usize].t <= a + dur) {
                    continue;
                }
                let Some(left) = departure(c, (q, p), dur, (a, b), false) else {
                    continue;
                };
                let there = left + dur;
                if known {
                    let o = &mut st[span.2 as usize];
                    if there >= o.t {
                        continue;
                    }
                    (o.t, o.left, o.up) = (there, left, i);
                } else {
                    span.2 = st.len() as u32;
                    st.push(State { cell: n, until: span.1, t: there, left, up: i, done: false });
                }
                open.push(Open(there + (w.goal.q - p).len() / v, span.2));
            }
        }
    }
    let Some(mut k) = found else { return };
    let mut p = Vec::new();
    if end - st[k].t > 1e-9 {
        p.push(ev(w.goal.q, end));
    }
    loop {
        p.push(ev(place(st[k].cell), if p.is_empty() { end } else { st[k].t }));
        if k == 0 {
            break;
        }
        let u = st[k].up as usize;
        // Waiting is a line that stands still in space.
        if st[k].left - st[u].t > 1e-9 {
            p.push(ev(place(st[u].cell), st[k].left));
        }
        k = u;
    }
    p.reverse();
    // Where the goal is the start, the step between the two takes no time.
    p.dedup_by(|b, a| b.t <= a.t);
    let cost = w.path_cost(&p);
    c.offer(p, cost);
    c.note = format!("cells of {h:.3} at a speed of {v:.3}");
}
