//! The RRT family: one or two trees, with or without the best parent, with or without ancestors.
//!
//! The nine members differ in three switches only, so they share every other line, and a difference in a
//! comparison comes from the idea and not from the code. In maps with moving obstacles the nodes are events, a
//! branch must lead forward in time within the speed limit, and the cost is the kinetic action.

use super::{Ctx, NONE, Tree};
use crate::map::world::MARGIN;
use crate::math::Event;

#[derive(Clone, Copy)]
pub struct Kind {
    /// Two trees that run toward each other.
    pair: bool,
    /// Best parent and rewiring among the neighbors.
    star: bool,
    /// Generations of ancestors that are tried as parents.
    up: usize,
}

pub fn plan(c: &mut Ctx, id: &str) {
    let all = usize::MAX;
    let depth = if c.set.depth == 0 { all } else { c.set.depth };
    let k = match id {
        "rrt" => Kind { pair: false, star: false, up: 0 },
        "rrt-connect" => Kind { pair: true, star: false, up: 0 },
        "tri-rrt" => Kind { pair: false, star: false, up: all },
        "tri-rrt-connect" => Kind { pair: true, star: false, up: all },
        "rrt-star-connect" => Kind { pair: true, star: true, up: 0 },
        "quick-rrt-star" => Kind { pair: false, star: true, up: depth },
        "quick-rrt-star-connect" => Kind { pair: true, star: true, up: depth },
        "informed-rrt-star" => {
            c.set.informed = true;
            Kind { pair: false, star: true, up: 0 }
        }
        _ => Kind { pair: false, star: true, up: 0 },
    };
    if k.pair { two(c, k) } else { one(c, k) }
}

/// Radius in which a tree of this size looks for neighbors. It shrinks as the tree becomes dense.
fn radius(c: &Ctx, t: &Tree) -> f64 {
    if c.set.unlimited {
        return c.val.reach;
    }
    let n = t.e.len() as f64;
    let dim = (c.w.dim + c.w.moving as usize) as f64;
    let share = libm::log(n.max(2.0)) / n.max(2.0);
    let root = match dim as usize {
        2 => share.sqrt(),
        3 => libm::cbrt(share),
        _ => share.sqrt().sqrt(),
    };
    (c.val.gamma * root).min(c.val.reach)
}

/// The end of a branch of at most one step from `a` toward `b`, and whether it reaches `b`.
fn steer(c: &Ctx, a: Event, b: Event) -> (Event, bool) {
    // In time a step takes as long as its length does at a fifth of the speed that counts.
    let far = (b.q - a.q).len().max(if c.w.moving { (b.t - a.t).abs() * c.w.brisk() * 0.2 } else { 0.0 });
    if far <= c.val.step { (b, true) } else { (a.lerp(b, c.val.step / far), false) }
}

/// Adds the way from the nearest node toward `to`, if it is free. Returns the new node and whether it is `to`.
fn extend(c: &mut Ctx, t: &mut Tree, k: Kind, to: Event) -> Option<(u32, bool)> {
    let near = t.nearest(c, to)?;
    branch(c, t, k, near, to)
}

/// Runs a tree toward an event, one `branch` after the other, until it is there or something is in the way.
fn run_to(c: &mut Ctx, t: &mut Tree, e: Event, branch: impl Fn(&mut Ctx, &mut Tree, u32) -> Option<(u32, bool)>) -> Option<u32> {
    let mut near = t.nearest(c, e)?;
    for n in 1.. {
        // With small steps one such run can take longer than all that the time limit allows.
        if n % 256 == 0 && !c.pause() {
            return None;
        }
        let (m, there) = branch(c, t, near)?;
        if there {
            return Some(m);
        }
        // Rounding can leave no way on from the end of a branch at the very limit of the speed. Looking for the nearest
        // node once more would find the old one, and put the same branch there again and again.
        if c.stopped() || !t.causal(c.w, t.e[m as usize], e) {
            return None;
        }
        near = m;
    }
    None
}

/// Adds the way from the node `near` toward `to`, if it is free.
fn branch(c: &mut Ctx, t: &mut Tree, k: Kind, near: u32, to: Event) -> Option<(u32, bool)> {
    let from = t.e[near as usize];
    let (new, there) = steer(c, from, to);
    if new.gap2(from) < 1e-24 {
        // The target is a node already, or the step is lost in the rounding.
        return there.then_some((near, true));
    }
    if !t.free(c, from, new) {
        return None;
    }
    // Whether the vehicle can turn from the way to the nearest node into this branch.
    let bends = t.bends(c, near, new);
    if !k.star {
        if !bends {
            return None;
        }
        let mut parent = near;
        for _ in 0..k.up {
            let up = t.parent[parent as usize];
            // The first ancestor out of sight ends the climb, as in the original method.
            if up == NONE || !t.causal(c.w, t.e[up as usize], new) || !t.free(c, t.e[up as usize], new) || !t.bends(c, up, new) {
                break;
            }
            parent = up;
        }
        let cost = t.cost[parent as usize] + t.step_cost(c.w, t.e[parent as usize], new);
        return Some((t.add(c, new, parent, cost), there));
    }

    let r = radius(c, t);
    let mut around = std::mem::take(&mut t.near);
    t.kd.around(&c.point(new), r, &mut around);
    if let Some(tr) = &mut c.trace {
        tr.ring(new, r);
    }
    // Candidates for the parent, cheapest first: the first free one is the best, and the rest need no check. The way
    // from the nearest node is free already, so nothing that costs more than it is ever looked at.
    let price = |i: u32| {
        let e = t.e[i as usize];
        t.causal(c.w, e, new).then(|| (t.cost[i as usize] + t.step_cost(c.w, e, new), i))
    };
    let first = |a: &(f64, u32), b: &(f64, u32)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    let sure = if bends { price(near) } else { None };
    let mut from: Vec<(f64, u32)> = Vec::new();
    let mut consider = |i: u32| {
        // What a node costs is known without a look at the way from it.
        if sure.is_none_or(|s| t.cost[i as usize] <= s.0) {
            from.extend(price(i).filter(|x| sure.is_none_or(|s| first(x, &s).is_lt())));
        }
    };
    for &i in &around {
        let mut j = i;
        for _ in 0..=k.up {
            consider(j);
            j = t.parent[j as usize];
            if j == NONE {
                break;
            }
        }
    }
    let free = |x: &(f64, u32)| t.free(c, t.e[x.1 as usize], new) && t.bends(c, x.1, new);
    // Mostly the cheapest one is free, and the others need no order.
    let best = match from.iter().copied().min_by(first) {
        Some(x) if free(&x) => Some(x),
        Some(x) => {
            from.sort_unstable_by(first);
            from.dedup_by_key(|x| x.1);
            from.iter().copied().filter(|y| y.1 != x.1).find(free).or(sure)
        }
        None => sure,
    };
    let Some((cost, parent)) = best else {
        t.near = around;
        return None;
    };
    let id = t.add(c, new, parent, cost);

    // The new node, and in Quick-RRT* its ancestors, may be better parents for the neighbors.
    let mut roots = vec![id];
    let mut j = parent;
    for _ in 0..k.up {
        if j == NONE {
            break;
        }
        roots.push(j);
        j = t.parent[j as usize];
    }
    // Costs only fall while the neighbors are looked at, so one that has nothing to gain now has nothing to gain later.
    // (An ancestor in Quick-RRT* could become cheaper on the way, which would need two shortcuts in one place.) Of the
    // others there are few, and they take their turns in the order in which they were added.
    let gains = |i: u32| {
        let (e, most) = (t.e[i as usize], t.cost[i as usize] * (1.0 - 1e-12));
        let better = |&q: &u32| {
            let f = t.e[q as usize];
            t.cost[q as usize] < most && t.causal(c.w, f, e) && t.cost[q as usize] + t.step_cost(c.w, f, e) < most
        };
        i != parent && roots.iter().any(better)
    };
    let mut some: Vec<u32> = around.iter().copied().filter(|&i| gains(i)).collect();
    some.sort_unstable();
    for &i in &some {
        let e = t.e[i as usize];
        for &q in &roots {
            let f = t.e[q as usize];
            if q == i || !t.causal(c.w, f, e) {
                continue;
            }
            let cost = t.cost[q as usize] + t.step_cost(c.w, f, e);
            // The margin keeps rounding from turning a branch in circles.
            if cost < t.cost[i as usize] * (1.0 - 1e-12) && t.free(c, f, e) && t.bends(c, q, e) && t.keeps(c, i, q) {
                t.rehang(c, i, q, cost);
            }
        }
    }
    if c.set.mutual {
        around.sort_unstable();
        among(c, t, &around);
    }
    t.near = around;
    Some((id, there))
}

/// Gives every neighbor of a new node the best parent among the others. RRT* tries only the new node for that.
fn among(c: &mut Ctx, t: &mut Tree, around: &[u32]) {
    for &i in around {
        let e = t.e[i as usize];
        // Only what makes the branch shorter, cheapest first: the first free one is the best. A node below this one costs
        // more than it, so none of them can be its parent.
        let most = t.cost[i as usize] * (1.0 - 1e-12);
        // Without a limit the neighbors are all nodes, every time. One that was no better parent the last time, or had
        // something in the way, is none now either unless its own cost has changed since.
        let whom = match &t.news {
            Some(n) => &n[t.read[i as usize]..],
            None => around,
        };
        let mut from: Vec<(f64, u32)> = whom
            .iter()
            .filter(|&&q| q != i && t.causal(c.w, t.e[q as usize], e))
            .map(|&q| (t.cost[q as usize] + t.step_cost(c.w, t.e[q as usize], e), q))
            .filter(|x| x.0 < most)
            .collect();
        t.read[i as usize] = t.news.as_ref().map_or(0, Vec::len);
        from.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        from.dedup();
        if let Some(&(cost, q)) = from.iter().find(|&&(_, q)| t.free(c, t.e[q as usize], e) && t.bends(c, q, e) && t.keeps(c, i, q)) {
            t.rehang(c, i, q, cost);
        }
    }
}

fn one(c: &mut Ctx, k: Kind) {
    let goal = c.w.goal;
    let mut t = Tree::new(c, c.w.start, false);
    let mut end = NONE;
    // What the best path costs in the tree, which knows of no arcs.
    let mut least = f64::INFINITY;
    while c.another() {
        // Once the goal is a node, going there again would only add copies of it.
        let to = if end == NONE && c.set.goal_bias > 0.0 && c.rng.unit() < c.set.goal_bias { goal } else { c.sample() };
        let Some((new, _)) = extend(c, &mut t, k, to) else {
            continue;
        };
        let e = t.e[new as usize];
        if end == NONE {
            if e == goal {
                end = new;
            } else if steer(c, e, goal).1 && t.causal(c.w, e, goal) && t.free(c, e, goal) && t.bends(c, new, goal) {
                let up = climb(c, &t, k, new, goal);
                let cost = t.cost[up as usize] + t.step_cost(c.w, t.e[up as usize], goal);
                end = t.add(c, goal, up, cost);
            }
        } else if new != end && steer(c, e, goal).1 && t.causal(c.w, e, goal) {
            // The goal is a node like any other; one that is out of the radius still gets its chance.
            let cost = t.cost[new as usize] + t.step_cost(c.w, e, goal);
            if cost < t.cost[end as usize] * (1.0 - 1e-12) && t.free(c, e, goal) && t.bends(c, new, goal) {
                let up = climb(c, &t, k, new, goal);
                let cost = t.cost[up as usize] + t.step_cost(c.w, t.e[up as usize], goal);
                if t.keeps(c, end, up) {
                    t.rehang(c, end, up, cost);
                }
            }
        }
        if end != NONE && t.cost[end as usize] < if c.turn.is_some() { least } else { c.best_cost } {
            least = t.cost[end as usize];
            let mut p = t.trail(end);
            p.reverse();
            let cost = c.cost(&p);
            c.offer(p, cost);
        }
        if c.done() {
            break;
        }
    }
}

/// The farthest ancestor in sight of `to`, for the triangular methods.
fn climb(c: &Ctx, t: &Tree, k: Kind, mut i: u32, to: Event) -> u32 {
    if k.star {
        return i;
    }
    for _ in 0..k.up {
        let up = t.parent[i as usize];
        if up == NONE || !t.causal(c.w, t.e[up as usize], to) || !t.free(c, t.e[up as usize], to) || !t.bends(c, up, to) {
            break;
        }
        i = up;
    }
    i
}

fn two(c: &mut Ctx, k: Kind) {
    let mut a = Tree::new(c, c.w.start, false);
    let mut b = Tree::new(c, c.w.goal, true);
    grow(c, k, &mut a, &mut b);
}

/// Grows two trees until they meet, or longer if the run goes on.
pub fn grow(c: &mut Ctx, k: Kind, a: &mut Tree, b: &mut Tree) {
    // Pairs of nodes at the same event, one of each tree. Rewiring can make an old pair the best one.
    let mut joins: Vec<(u32, u32)> = Vec::new();
    let mut forward = true;
    // What the best path costs in the trees, which know of no arcs.
    let mut least = f64::INFINITY;
    while c.another() {
        let to = c.sample();
        let (t, o) = if forward { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
        if let Some((new, _)) = extend(c, t, k, to) {
            let e = t.e[new as usize];
            // The other tree runs toward the new node.
            if let Some(m) = run_to(c, o, e, |c, o, near| branch(c, o, k, near, e)) {
                joins.push(if forward { (new, m) } else { (m, new) });
            }
        }
        // The best pair now, not only the newest.
        let sum = |j: &(u32, u32)| a.cost[j.0 as usize] + b.cost[j.1 as usize];
        let known = if c.turn.is_some() { least } else { c.best_cost } * (1.0 - 1e-12);
        let best = if c.turn.is_some() {
            joins.iter().copied().filter(|j| sum(j) < known && joint(c, a, b, *j)).min_by(|x, y| sum(x).total_cmp(&sum(y)))
        } else {
            joins.iter().copied().min_by(|x, y| sum(x).total_cmp(&sum(y)))
        };
        if let Some(j) = best
            && sum(&j) < known
        {
            least = sum(&j);
            let mut p = a.trail(j.0);
            p.reverse();
            p.extend(b.trail(j.1).into_iter().skip(1));
            if k.up > 0 && !k.star {
                let q = merged(c, &p);
                // Whoever needs room to turn may not find it at the corners that are left.
                if c.turn.is_none_or(|t| t.free(c.w, &q, MARGIN)) {
                    p = q;
                }
            }
            let cost = c.cost(&p);
            c.offer(p, cost);
        }
        if joins.len() > 512 {
            joins.sort_by(|x, y| sum(x).total_cmp(&sum(y)));
            joins.truncate(64);
        }
        if c.done() {
            return;
        }
        forward = !forward;
    }
}

/// Whether the vehicle can turn from one tree into the other where they meet.
fn joint(c: &Ctx, a: &Tree, b: &Tree, (i, j): (u32, u32)) -> bool {
    let next = b.parent[j as usize];
    next == NONE || a.bends(c, i, b.e[next as usize])
}

/// Triangular RRT-Connect appends the second tree to the first node by node, and every appended node climbs too.
fn merged(c: &Ctx, p: &[Event]) -> Vec<Event> {
    let mut out: Vec<Event> = Vec::new();
    for &e in p {
        while out.len() >= 2 && c.probe.free(out[out.len() - 2], e) {
            out.pop();
        }
        out.push(e);
    }
    out
}

pub const CONNECT: Kind = Kind { pair: true, star: false, up: 0 };

/// The trees of a restart whose vehicle needs room to turn: a node that is near may lie the wrong way round, so every new one looks
/// for a parent from which it can be flown to.
const WIDE: Kind = Kind { pair: true, star: true, up: 1 };

/// Two trees that grow toward each other until they meet. They can stop on the way and go on later.
pub struct Pair {
    a: Tree,
    b: Tree,
    /// Whether the tree of the start has its turn.
    forward: bool,
}

/// One fresh pair of trees, grown until they meet. The path is returned and not offered.
pub fn restart(c: &mut Ctx) -> Option<Vec<Event>> {
    // Long branches leave the most room for an arc, and in narrow ways short ones find more places for it. Neither is always better.
    if c.turn.is_some() && c.rng.unit() < 0.5 {
        c.boundless();
    }
    let mut p = pair(c);
    meet(c, &mut p)
}

/// The roots of a pair.
pub fn pair(c: &mut Ctx) -> Pair {
    Pair { a: Tree::new(c, c.w.start, false), b: Tree::new(c, c.w.goal, true), forward: true }
}

/// Grows a pair until its trees meet or the samples of the search are used up.
pub fn meet(c: &mut Ctx, p: &mut Pair) -> Option<Vec<Event>> {
    let kind = if c.turn.is_some() { WIDE } else { CONNECT };
    let Pair { a, b, forward } = p;
    while c.another() {
        let to = c.sample();
        let (t, o) = if *forward { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
        if let Some((new, _)) = extend(c, t, kind, to) {
            let e = t.e[new as usize];
            if let Some(m) = run_to(c, o, e, |c, o, near| branch(c, o, kind, near, e)) {
                let (i, j) = if *forward { (new, m) } else { (m, new) };
                if !joint(c, a, b, (i, j)) {
                    *forward = !*forward;
                    continue;
                }
                let mut p = a.trail(i);
                p.reverse();
                p.extend(b.trail(j).into_iter().skip(1));
                return Some(p);
            }
        }
        *forward = !*forward;
    }
    None
}

/// One fresh tree of the start alone, which now and then grows toward the goal until it is there. Two trees are quicker. This one
/// is simple enough for a proof that it comes near every way that leaves some room, the best one included.
pub fn lone(c: &mut Ctx) -> Option<Vec<Event>> {
    let kind = Kind { pair: false, star: false, up: 0 };
    let mut t = Tree::new(c, c.w.start, false);
    while c.another() {
        let last = c.rng.unit() < c.set.goal_bias;
        let to = if last { c.w.goal } else { c.sample() };
        if let Some((new, true)) = extend(c, &mut t, kind, to)
            && last
        {
            let mut p = t.trail(new);
            p.reverse();
            return Some(p);
        }
    }
    None
}

/// ST-RRT*: the goal tree has a root for every arrival time that was tried, and its nodes hang from the earliest
/// root they can reach. The cost of a path is its arrival, so the tree of the start needs no rewiring.
pub fn earliest(c: &mut Ctx) {
    let w = c.w;
    let (s, g, end, vmax) = (w.start, w.goal, w.goal.t, w.vmax);
    // Whoever arrives stays, so an arrival counts only once nothing runs over the goal any more.
    let mut busy = 0.0f64;
    let (g0, g1) = (Event { t: 0.0, ..g }, Event { t: end, ..g });
    w.near(g0, g1, |i| {
        if let Some((_, y)) = w.parts[i].cut(g0, g1, crate::map::world::MARGIN) {
            busy = busy.max(y * end);
        }
        false
    });
    let least = ((g.q - s.q).len() / vmax).max(busy);
    let mut a = Tree::new(c, s, false);
    let mut b = Tree::new(c, g, true);
    b.cost[0] = end;
    // Arrival that has to be beaten.
    let mut last = end * (1.0 + 1e-9);
    let mut forward = true;
    while c.another() {
        // A new root now and then, somewhere between the earliest possible arrival and the best one.
        if c.samples.is_multiple_of(8) {
            let t = c.rng.range(least, last.min(end));
            let e = Event { q: g.q, t };
            if c.probe.free_at(e) {
                b.add(c, e, NONE, t);
            }
        }
        // Only events that can lie on a way from the start to a root that is good enough.
        let mut to = c.sample();
        let (t0, t1) = (s.t + (to.q - s.q).len() / vmax, last.min(end) - (g.q - to.q).len() / vmax);
        if t0 >= t1 {
            continue;
        }
        to.t = t0 + (t1 - t0) * (to.t / end);
        let hit = if forward {
            extend(c, &mut a, CONNECT, to).and_then(|(i, _)| {
                let e = a.e[i as usize];
                run_to(c, &mut b, e, |c, b, near| branch_early(c, b, near, e, last)).map(|j| (i, j))
            })
        } else {
            b.nearest(c, to).and_then(|near| branch_early(c, &mut b, near, to, last)).and_then(|(j, _)| {
                let e = b.e[j as usize];
                run_to(c, &mut a, e, |c, a, near| branch(c, a, CONNECT, near, e)).map(|i| (i, j))
            })
        };
        if let Some((i, j)) = hit
            && b.cost[j as usize] < last
            && joint(c, &a, &b, (i, j))
        {
            last = b.cost[j as usize];
            let mut p = a.trail(i);
            p.reverse();
            p.extend(b.trail(j).into_iter().skip(1));
            // The record of best costs is kept in arrival times; the cost of the run is still the action.
            c.best_cost = f64::INFINITY;
            let cost = c.cost(&p);
            c.offer(p, cost);
            if c.set.stop_at_goal {
                break;
            }
        }
        forward = !forward;
    }
    if last <= end {
        c.note = format!("arrives after {last:.3} s; no way takes less than {least:.3} s");
    }
}

/// Adds a node to the tree of the goal under the neighbor with the earliest arrival, and rewires by it.
fn branch_early(c: &mut Ctx, t: &mut Tree, near: u32, to: Event, last: f64) -> Option<(u32, bool)> {
    let from = t.e[near as usize];
    let (new, there) = steer(c, from, to);
    if new.gap2(from) < 1e-24 {
        return there.then_some((near, true));
    }
    if !t.free(c, from, new) {
        return None;
    }
    let mut around = Vec::new();
    let r = radius(c, t);
    t.kd.within(&c.point(new), r, &mut around);
    // Where the vehicle cannot turn into the new branch from the nearest node, it may from another one.
    let mut parent = t.bends(c, near, new).then_some(near);
    for &i in &around {
        if parent.is_none_or(|p| t.cost[i as usize] < t.cost[p as usize])
            && t.causal(c.w, t.e[i as usize], new)
            && t.free(c, t.e[i as usize], new)
            && t.bends(c, i, new)
        {
            parent = Some(i);
        }
    }
    let parent = parent?;
    let cost = t.cost[parent as usize];
    let id = t.add(c, new, parent, cost);
    for &i in &around {
        // Roots stay roots.
        if i != parent
            && t.parent[i as usize] != NONE
            && cost < t.cost[i as usize].min(last)
            && t.causal(c.w, new, t.e[i as usize])
            && t.free(c, new, t.e[i as usize])
            && t.bends(c, id, t.e[i as usize])
            && t.keeps(c, i, id)
        {
            t.rehang(c, i, id, cost);
        }
    }
    Some((id, there))
}
