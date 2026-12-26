//! BIT* (Gammell, Srinivasa and Barfoot 2015, 2020): samples come in batches, and a search in the order of the
//! possible cost of a path decides which of the lines between them are worth a check.
//!
//! The method needs no more than a cost between two states and a bound of it. Both are exact here, the length on
//! still maps and the kinetic action among moving obstacles, so the same code plans in space and in space-time.

use super::{Ctx, NONE, Tree};
use crate::geometry::kd::Kd;
use crate::math::Event;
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
    let mut b = Batches::new(c, 0);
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
}

impl Batches {
    /// `id` is the number that the tree has in the record of the run.
    pub fn new(c: &mut Ctx, id: u8) -> Batches {
        let w = c.w;
        let mut s = States::default();
        let mut tree = Tree::new(c, w.start, false);
        tree.id = id;
        s.add(c, w.start);
        s.node[0] = 0;
        s.add(c, w.goal);
        Batches { s, tree, state: vec![0], pruned: f64::INFINITY, near: Vec::new(), seen: 0 }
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
        for _ in 0..c.set.per_batch {
            if !c.another() {
                break;
            }
            let e = c.sample();
            if c.probe.free_at(e) && least(e) < c.best_cost {
                s.add(c, e);
            }
        }
        if s.e.len() == before && (c.stopped() || c.samples >= c.set.samples) {
            return false;
        }
        self.search(c);
        !(c.done() || c.stopped() || c.samples >= c.set.samples)
    }

    /// Uses up everything that the present states can give.
    fn search(&mut self, c: &mut Ctx) {
        let w = c.w;
        let Batches { s, tree, state, near, seen, .. } = self;
        // Only states that a better path can pass count: the ellipsoid that the radius is made for holds no others.
        let useful = s.to.iter().zip(&s.rest).filter(|(a, b)| *a + *b < c.best_cost).count();
        let r = radius(c, useful);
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
        // Nodes of earlier batches have offered themselves to the states of their time; only the new states are left.
        // There are few of those, so they look for the nodes and not the other way round.
        for k in (0..s.e.len()).filter(|&k| s.fresh[k]) {
            look(c, s, k, 1.0, near);
            *seen += near.len() as u64;
            if let Some(t) = &mut c.trace {
                t.ring(s.e[k], r);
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
                look(c, s, i, -1.0, near);
                *seen += near.len() as u64;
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
            if !tree.free(c, v, x) {
                continue;
            }
            if had != NONE {
                tree.rehang(c, had, p, g);
            } else {
                s.node[k] = tree.add(c, x, p, g);
                state.push(k as u32);
                nodes.push(Turn { key: [g + s.rest[k], g, 0.0], from: k as u32, to: NONE });
            }
            // The goal is the second state.
            let end = s.node[1];
            if end != NONE && tree.cost[end as usize] < c.best_cost * (1.0 - 1e-12) {
                let mut path = tree.trail(end);
                path.reverse();
                let cost = w.path_cost(&path);
                c.offer(path, cost);
                if c.done() {
                    return;
                }
            }
        }
    }
}

/// How far a state looks for others: `gamma` stands for the least radius at which the graph of `n` random states still
/// holds a path as good as any, and a tenth more. Only the part of the map in which a better path can pass counts.
fn radius(c: &Ctx, n: usize) -> f64 {
    let w = c.w;
    let d = (w.dim + w.moving as usize) as f64;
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
    let n = (n as f64).max(2.0);
    c.val.gamma * libm::pow((part / whole).min(1.0) * libm::log(n) / n, 1.0 / d)
}
