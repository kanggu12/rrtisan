//! BIT* (Gammell, Srinivasa and Barfoot 2015, 2020): samples come in batches, and a search in the order of the
//! possible cost of a path decides which of the lines between them are worth a check.
//!
//! The method needs no more than a cost between two states and a bound of it. Both are exact here, the length on
//! still maps and the kinetic action among moving obstacles, so the same code plans in space and in space-time.

use super::{Ctx, NONE, Tree, ways};
use crate::geometry::kd::Kd;
use crate::math::Event;
use crate::rewire::arcs;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// An entry of a queue: what is to be done, and the keys by which its turn comes, least first.
struct Turn {
    key: [f64; 3],
    from: u32,
    to: u32,
}

impl Ord for Turn {
    fn cmp(&self, o: &Turn) -> Ordering {
        // The heap gives its greatest entry first, so everything is compared the other way round. Equal keys are
        // told apart by numbers, or the run would depend on the inside of the heap.
        let k = |i: usize| o.key[i].total_cmp(&self.key[i]);
        k(0).then(k(1)).then(k(2)).then(o.from.cmp(&self.from)).then(o.to.cmp(&self.to))
    }
}

impl PartialOrd for Turn {
    fn partial_cmp(&self, o: &Turn) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl PartialEq for Turn {
    fn eq(&self, o: &Turn) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl Eq for Turn {}

/// All states, those in the tree and those that are still alone.
#[derive(Default)]
struct States {
    e: Vec<Event>,
    /// Number of the state in the tree.
    node: Vec<u32>,
    /// Came with the present batch.
    fresh: Vec<bool>,
    /// Is in the tree and has offered itself to all states of its time.
    old: Vec<bool>,
    /// The least that the way from the start to it can cost, and that from it to the goal.
    to: Vec<f64>,
    rest: Vec<f64>,
    kd: Kd,
}

impl States {
    fn add(&mut self, c: &Ctx, e: Event) {
        self.kd.push(c.point(e));
        self.to.push(c.w.cost(c.w.start, e));
        self.rest.push(c.w.cost(e, c.w.goal));
        self.e.push(e);
        self.node.push(NONE);
        self.fresh.push(true);
        self.old.push(false);
    }
}

pub fn plan(c: &mut Ctx) {
    c.set.informed = true;
    let mut b = Batches::new(c, 0, false);
    while b.next(c) {}
}

/// The search as it stands between two batches, so that another planner can go on with it in turns of its own.
pub struct Batches {
    s: States,
    tree: Tree,
    /// Which state a node of the tree is.
    state: Vec<u32>,
    /// Best cost when the states were last sorted out.
    pruned: f64,
    near: Vec<u32>,
    /// Neighbors that were looked at. With the checks they are the work of this search.
    pub seen: u64,
    /// Whether batches after the one with the first path end with a path as good as any in the graph of all states so far. BIT* itself
    /// does not look at the lines of a state again when the way to it gets shorter, and lets a later batch find what that brings.
    /// Until there is a path nobody can tell a good one from a bad one, and the plain search gets to the first one with half of the work.
    strict: bool,
    /// Whether every batch is that strict, or only one each time the samples have doubled.
    pub always: bool,
    /// Whether this batch is.
    sharp: bool,
    /// The samples it has drawn, and how many they were at the last strict batch.
    drawn: usize,
    whole: usize,
    /// What the best path costs in the tree, which knows of no arcs.
    least: f64,
    /// The least radius so far, for strict searches: two old states that were near enough once count as looked at.
    reach: f64,
}

impl Batches {
    /// `id` is the number that the tree has in the record of the run.
    pub fn new(c: &mut Ctx, id: u8, strict: bool) -> Batches {
        let w = c.w;
        let mut s = States::default();
        let mut tree = Tree::new(c, w.start, false);
        tree.id = id;
        // The tree writes down whose cost has changed.
        s.add(c, w.start);
        s.node[0] = 0;
        s.add(c, w.goal);
        Batches {
            s,
            tree,
            state: vec![0],
            pruned: f64::INFINITY,
            near: Vec::new(),
            seen: 0,
            strict,
            always: true,
            sharp: false,
            drawn: 0,
            whole: 0,
            least: f64::INFINITY,
            reach: f64::INFINITY,
        }
    }

    /// Draws one batch and uses up what it gives. False when the run is over.
    pub fn next(&mut self, c: &mut Ctx) -> bool {
        let w = c.w;
        let s = &mut self.s;
        // The least that a way over a state can cost.
        let least = |e: Event| w.cost(w.start, e) + w.cost(e, w.goal);
        // A better path makes states useless, and useless ones are thrown away.
        if c.best_cost < self.pruned * 0.999 {
            self.pruned = c.best_cost;
            let keep: Vec<u32> = (0..s.e.len() as u32).filter(|&i| i < 2 || s.node[i as usize] != NONE || least(s.e[i as usize]) < self.pruned).collect();
            let mut t = States::default();
            for i in keep {
                let k = i as usize;
                t.add(c, s.e[k]);
                let j = t.e.len() - 1;
                t.node[j] = s.node[k];
                t.old[j] = s.old[k];
                if s.node[k] != NONE {
                    self.state[s.node[k] as usize] = j as u32;
                }
            }
            *s = t;
        }
        s.fresh.fill(false);
        // The next batch.
        let before = s.e.len();
        // A search of all lines begins anew every time, so it pays only when there are many more states than before.
        let lines = self.strict && c.turn.is_some();
        for _ in 0..c.set.per_batch.max(if lines { s.e.len() / 2 } else { 0 }) {
            if !c.another() {
                break;
            }
            self.drawn += 1;
            let e = c.sample();
            if c.probe.free_at(e) && least(e) < c.best_cost {
                s.add(c, e);
            }
        }
        if s.e.len() == before && (c.stopped() || c.samples >= c.set.samples) {
            return false;
        }
        if lines {
            self.lines(c);
        } else {
            // A strict batch after a plain one gives all lines that were passed over their turn, if a better path can come of them.
            let sharp = self.strict && c.best_cost.is_finite() && (self.always || self.drawn >= 2 * self.whole);
            if sharp != self.sharp {
                self.tree.news = sharp.then(Vec::new);
                self.reach = f64::INFINITY;
                self.sharp = sharp;
                if sharp {
                    self.s.old.fill(false);
                }
            }
            self.search(c);
            if sharp {
                self.whole = self.drawn;
            }
        }
        !(c.done() || c.stopped() || c.samples >= c.set.samples)
    }

    /// The best path in the graph of all states for a vehicle that needs room to turn.
    fn lines(&mut self, c: &mut Ctx) {
        let w = c.w;
        let Batches { s, seen, .. } = self;
        let useful = s.to.iter().zip(&s.rest).filter(|(a, b)| *a + *b < c.best_cost).count();
        let r = (radius(c, useful) * reserve(c, useful)).max(room(c, useful));
        let near = |c: &Ctx, k: usize, side: f64, out: &mut Vec<u32>| {
            let p = c.point(s.e[k]);
            if w.moving { s.kd.around_in_cone(&p, r, side, w.vmax / c.val.pace, out) } else { s.kd.around(&p, r, out) }
        };
        if let Some(p) = ways::best(c, &s.e, &s.to, &near, seen) {
            let cost = c.cost(&p);
            c.offer(p, cost);
        }
    }

    /// Uses up everything that the present states can give.
    fn search(&mut self, c: &mut Ctx) {
        let w = c.w;
        let Batches { s, tree, state, near, seen, sharp, reach, least, .. } = self;
        // Only states that a better path can pass count: the ellipsoid that the radius is made for holds no others.
        let useful = s.to.iter().zip(&s.rest).filter(|(a, b)| *a + *b < c.best_cost).count();
        // Where most states lie close to one time for each place there are more of them around each than the radius is made for.
        let mut r = radius(c, useful) * if w.moving && c.even > 0.0 { DENSER } else { 1.0 };
        if *sharp {
            r = (r * reserve(c, useful)).min(*reach);
            *reach = r;
        }
        let mut nodes: BinaryHeap<Turn> = BinaryHeap::new();
        let mut lines: BinaryHeap<Turn> = BinaryHeap::new();
        // Whether a line can be a part of a better path, and its place in the queue.
        let line = |c: &Ctx, s: &States, tree: &Tree, i: usize, k: usize| {
            let (v, x) = (s.e[i], s.e[k]);
            if k == i || !w.reachable(v, x) {
                return None;
            }
            let g = tree.cost[s.node[i] as usize];
            let (cost, rest) = (w.cost(v, x), s.rest[k]);
            let known = if s.node[k] == NONE { f64::INFINITY } else { tree.cost[s.node[k] as usize] };
            let good = s.to[i] + cost + rest < c.best_cost && g + cost < known;
            good.then_some(Turn { key: [g + cost + rest, g + cost, g], from: i as u32, to: k as u32 })
        };
        // The states that a line can come from (1) or go to (-1). The heap puts the lines in order, whatever comes first here.
        let look = |c: &Ctx, s: &States, k: usize, side: f64, near: &mut Vec<u32>| {
            let p = c.point(s.e[k]);
            if w.moving { s.kd.around_in_cone(&p, r, side, w.vmax / c.val.pace, near) } else { s.kd.around(&p, r, near) }
        };
        let mut asked = 0u32;
        // Nodes of earlier batches have offered themselves to the states of their time; only the new states are left.
        // There are few of those, so they look for the nodes and not the other way round.
        for k in (0..s.e.len()).filter(|&k| s.fresh[k]) {
            look(c, s, k, 1.0, near);
            *seen += near.len() as u64;
            if let Some(t) = &mut c.trace {
                t.ring(s.e[k], r);
            }
            // With large batches there are many of them, and the run may be over before the first line is looked at.
            asked += 1;
            if asked.is_multiple_of(64) && !c.pause() {
                return;
            }
            for &i in near.iter().filter(|&&i| s.old[i as usize]) {
                lines.extend(line(c, s, tree, i as usize, k));
            }
        }
        for (n, &i) in state.iter().enumerate().filter(|x| !s.old[*x.1 as usize]) {
            let g = tree.cost[n];
            nodes.push(Turn { key: [g + s.rest[i as usize], g, 0.0], from: i, to: NONE });
        }
        let mut steps = 0u32;
        loop {
            // Nodes hand in their lines as long as one of them may have a better one than the best that is known.
            while let Some(n) = nodes.peek()
                && lines.peek().is_none_or(|l| n.key[0] <= l.key[0])
            {
                let i = nodes.pop().unwrap().from as usize;
                // It has had its turn since, at a lower cost.
                if s.old[i] {
                    continue;
                }
                look(c, s, i, -1.0, near);
                *seen += near.len() as u64;
                asked += 1;
                if asked.is_multiple_of(64) && !c.pause() {
                    return;
                }
                for &k in near.iter() {
                    lines.extend(line(c, s, tree, i, k as usize));
                }
                s.old[i] = true;
            }
            let Some(l) = lines.pop() else { return };
            // Not even the most promising line leads to a better path.
            if l.key[0] >= c.best_cost {
                return;
            }
            steps += 1;
            if steps.is_multiple_of(256) && !c.pause() {
                return;
            }
            let (i, k) = (l.from as usize, l.to as usize);
            let (v, x) = (s.e[i], s.e[k]);
            let p = s.node[i];
            let had = s.node[k];
            // The tree may have become better since the line was handed in.
            let g = tree.cost[p as usize] + tree.step_cost(w, v, x);
            if g + s.rest[k] >= c.best_cost || (had != NONE && g >= tree.cost[had as usize] * (1.0 - 1e-12)) {
                continue;
            }
            if let Some(t) = &mut c.trace {
                t.now += 1;
            }
            if !tree.free(c, v, x) || !tree.bends(c, p, x) || (had != NONE && !tree.keeps(c, had, p)) {
                continue;
            }
            if had != NONE {
                tree.rehang(c, had, p, g);
                // Whoever is reached for less now may be a better parent for others.
                for n in tree.news.iter_mut().flat_map(|n| n.drain(..)) {
                    let i = state[n as usize];
                    s.old[i as usize] = false;
                    let g = tree.cost[n as usize];
                    nodes.push(Turn { key: [g + s.rest[i as usize], g, 0.0], from: i, to: NONE });
                }
            } else {
                s.node[k] = tree.add(c, x, p, g);
                state.push(k as u32);
                // It is in line anyway.
                tree.news.iter_mut().for_each(Vec::clear);
                nodes.push(Turn { key: [g + s.rest[k], g, 0.0], from: k as u32, to: NONE });
            }
            // The goal is the second state.
            let end = s.node[1];
            if end != NONE && tree.cost[end as usize] < if c.turn.is_some() { *least } else { c.best_cost } * (1.0 - 1e-12) {
                *least = tree.cost[end as usize];
                let mut path = tree.trail(end);
                path.reverse();
                let cost = c.cost(&path);
                c.offer(path, cost);
                if c.done() {
                    return;
                }
            }
        }
    }
}

/// The radius among states with an even speed, as a share of the usual one.
pub(super) const DENSER: f64 = 0.8;

/// What a strict search adds to the radius: the root of the logarithm under the root of the radius, taken as one at a thousand states.
///
/// With the logarithm alone the paths of the graph go to the best one only if `gamma` is large enough, and in time that depends on
/// how close the best path comes to the limit of the speed, which nobody knows before. Any power above one does away with that:
/// the graph then holds paths as good as any, whatever `gamma` is.
fn reserve(c: &Ctx, n: usize) -> f64 {
    let d = (c.w.dim + c.w.moving as usize) as f64;
    libm::pow(libm::log((n as f64).max(2.0)) / libm::log(1000.0), 0.5 / d)
}

/// How far a state looks for others: `gamma` stands for the least radius at which the graph of `n` random states still
/// holds a path as good as any, and a tenth more. Only the part of the map in which a better path can pass counts.
pub(super) fn radius(c: &Ctx, n: usize) -> f64 {
    let d = (c.w.dim + c.w.moving as usize) as f64;
    let n = (n as f64).max(2.0);
    c.val.gamma * libm::pow(share(c) * libm::log(n) / n, 1.0 / d)
}

/// What `room` takes of the least volume that it is made for. On a right angle with an arc of a third of the map, 0.3 found no way with
/// 32,000 states, 1 one with 2,000, and 2 one with the first few hundred. More only costs time.
const ROOM: f64 = 2.0;

/// How far a state looks for others if the vehicle needs room to turn.
///
/// Shorter lines have less room for an arc, so what a line can lead to is not a ball but a narrow part of one: at the distance `l` the
/// arcs with the radius `rho` reach as far as `l * l / rho` to the side. With `n` states in the volume `v` there are some of them in
/// there as long as `l^(2d - 1)` is larger than `v rho^(d - 1) log n / n`. With the radius from above, which is less than that for
/// many states, no line would lead on to another one in the end. Where obstacles move it is the same with a time in place of the
/// distance, and the acceleration times its square to the side.
fn room(c: &Ctx, n: usize) -> f64 {
    let w = c.w;
    let Some(turn) = c.turn else { return 0.0 };
    let d = w.dim as f64;
    let n = (n as f64).max(2.0);
    let some = ROOM * w.volume * share(c) * libm::log(n) / n;
    match turn {
        arcs::Turn::Radius(rho) => libm::pow(some * libm::pow(rho, d - 1.0), 1.0 / (2.0 * d - 1.0)),
        arcs::Turn::Accel(a) => libm::pow(some / libm::pow(a, d), 1.0 / (2.0 * d + 1.0)) * libm::hypot(w.brisk(), c.val.pace),
    }
}

/// Which part of the map a better path can pass.
pub(super) fn share(c: &Ctx) -> f64 {
    let w = c.w;
    let pi = std::f64::consts::PI;
    let whole = w.volume * if w.moving { c.val.pace } else { 1.0 };
    let (best, floor) = (c.best_cost, w.floor());
    let part = if !best.is_finite() {
        whole
    } else if w.moving {
        let t = w.goal.t;
        let k = 2.0 * (best - floor).max(0.0) / t;
        // Balls around the straight motion with the squared radius k s (t - s), summed over the time s.
        c.val.pace * if w.dim == 2 { pi * k * t * t * t / 6.0 } else { pi * pi / 32.0 * k * k.sqrt() * t * t * t * t }
    } else {
        let b2 = (best * best - floor * floor).max(0.0);
        if w.dim == 2 { pi / 4.0 * best * b2.sqrt() } else { pi / 6.0 * best * b2 }
    };
    (part / whole).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::random::random;
    use crate::map::world::World;
    use crate::planner::{Clock, Settings, Values};

    /// The least cost from the start to the goal in the graph of these states: a line leads from each to every one within the radius
    /// that can be reached and is free. Slow and simple.
    fn least(c: &Ctx, s: &States, r: f64) -> f64 {
        let n = s.e.len();
        let mut cost = vec![f64::INFINITY; n];
        let mut done = vec![false; n];
        cost[0] = 0.0;
        loop {
            let Some(i) = (0..n).filter(|&i| !done[i] && cost[i].is_finite()).min_by(|&a, &b| cost[a].total_cmp(&cost[b])) else {
                return cost[1];
            };
            done[i] = true;
            let p = c.point(s.e[i]);
            for k in 0..n {
                let q = c.point(s.e[k]);
                let near = (0..4).map(|j| (p[j] - q[j]).powi(2)).sum::<f64>() <= r * r;
                if near && !done[k] && c.w.reachable(s.e[i], s.e[k]) {
                    let g = cost[i] + c.w.cost(s.e[i], s.e[k]);
                    if g < cost[k] && c.probe.free(s.e[i], s.e[k]) {
                        cost[k] = g;
                    }
                }
            }
        }
    }

    #[test]
    fn more_samples_find_a_way_with_wide_arcs() {
        // A way around a block whose arc is a third of the map. With the radius of other graphs no line there leads on to another one.
        use crate::map::scene::{Obstacle, Pt, Scene};
        use crate::math::v3;
        let mut s = Scene::empty(2, v3(100.0, 100.0, 0.0));
        (s.vehicle.radius, s.vehicle.margin) = (0.0, 0.0);
        s.obstacles.push(Obstacle { outline: vec![[25.0, 0.0], [75.0, 0.0], [75.0, 75.0], [25.0, 75.0]], ..Default::default() });
        (s.start, s.goal) = (Pt(v3(12.0, 2.0, 0.0)), Pt(v3(88.0, 2.0, 0.0)));
        let w = World::new(&s).unwrap();
        for seed in 0..8 {
            let set = Settings {
                planner: "apex-rrt-star".into(),
                seed,
                samples: 2000,
                stop_at_goal: true,
                turn: true,
                turn_radius: Some(35.0),
                ..Default::default()
            };
            let (clock, go): (&Clock, _) = (&|| 0.0, |_: usize, _: f64| true);
            let mut c = Ctx::new(&w, set.clone(), Values::of(&w, &set).unwrap(), seed, false, clock, &go);
            let mut b = Batches::new(&mut c, 0, true);
            while b.next(&mut c) {}
            assert!(!c.best.is_empty() && crate::check::judge(&s, &c.best, c.turn).ok, "seed {seed}");
        }
    }

    #[test]
    fn a_strict_batch_ends_with_the_best_path_of_its_graph() {
        let clock: &Clock = &|| 0.0;
        // How often each of the three kinds has less than its graph gives.
        let mut short = [0; 3];
        let mut seen = [0; 3];
        for (kind, moving) in [("clutter", 0.0), ("clutter", 1.0), ("traffic", 1.0), ("city", 1.0)] {
            for seed in 1..=8 {
                let map = random(kind, seed, 40, moving).unwrap();
                let w = World::new(&map).unwrap();
                // Strict in every batch, strict whenever the samples have doubled, and plain.
                for (n, (strict, always)) in [(true, true), (true, false), (false, true)].into_iter().enumerate() {
                    let set = Settings { planner: "bit-star".into(), informed: true, samples: 1500, stop_at_goal: false, ..Default::default() };
                    let val = Values::of(&w, &set).unwrap();
                    let mut c = Ctx::new(&w, set, val, seed, false, clock, &|_, _| true);
                    let mut b = Batches::new(&mut c, 0, strict);
                    b.always = always;
                    let mut last = 0;
                    let (mut on, mut first) = (true, false);
                    while on {
                        // The radius of the batch is made before its search, when the best cost is still the old one.
                        let old = c.best_cost;
                        on = b.next(&mut c);
                        let useful = b.s.to.iter().zip(&b.s.rest).filter(|(a, b)| *a + *b < old).count();
                        let new = std::mem::replace(&mut c.best_cost, old);
                        let r = if b.sharp { b.reach } else { radius(&c, useful) };
                        c.best_cost = new;
                        let graph = least(&c, &b.s, r);
                        let end = b.s.node[1];
                        let mine = if end == NONE { f64::INFINITY } else { b.tree.cost[end as usize] };
                        // Both have a path as soon as their graph has one. How good it is counts from the next batch on.
                        assert_eq!(mine.is_finite(), graph.is_finite() || first, "{kind} {seed}");
                        if first && (b.sharp || !strict) {
                            seen[n] += 1;
                            short[n] += (mine > graph * (1.0 + 1e-9)) as usize;
                        }
                        // No more than twice the samples lie between two strict batches.
                        assert!(!strict || !first || b.drawn < 2 * last.max(1) || b.sharp || last == 0, "{kind} {seed}");
                        last = if b.sharp { b.drawn } else { last };
                        first |= graph.is_finite();
                    }
                }
            }
        }
        println!("batches that count: {seen:?}, short of their graph: {short:?}");
        assert!(seen[0] > 60 && seen[1] > 60 && seen[1] < seen[0] / 2, "{seen:?}");
        assert_eq!(short[..2], [0, 0]);
        // Without it the test would tell nothing.
        assert!(short[2] > 0);
    }
}
