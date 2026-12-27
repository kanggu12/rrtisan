//! A graph of random states whose lines are all checked at once, for many cores and one map.
//!
//! BIT* asks for one line after the other, the most promising one first. That is the least work, but no two cores can share it. Where
//! nearly every line is blocked the order saves little. Here every round draws half as many states as there were, and the cores check
//! the lines together, spreading from the start and from the goal like water: most states of such a map lie in gaps that nothing
//! leads to, and their lines need no check. Only then a search looks for the best path among the free lines. What was found free stays
//! so for all later rounds.
//!
//! This is for maps on which nothing moves. With time as one more dimension a state has so many neighbors that the order is worth more.

use super::batch::radius;
use super::{Ctx, NONE, Settings, Values};
use crate::math::{Event, V3};
use crate::rewire::exact::each;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed, Ordering::SeqCst};

/// Samples of the first round, and the least of every one.
const BEGIN: usize = 2000;

/// No more states than this: their lines would take gigabytes.
const MOST: usize = 1_000_000;

/// The states of a map in square cells as wide as the radius, so that all neighbors of one lie in the cells around its own.
struct Grid {
    lo: V3,
    wide: f64,
    n: [usize; 3],
    /// Where the states of every cell begin in `ids`.
    from: Vec<u32>,
    ids: Vec<(V3, u32)>,
}

impl Grid {
    fn new(c: &Ctx, e: &[Event], r: f64) -> Grid {
        let (lo, size) = (c.w.lo, c.w.hi - c.w.lo);
        // Far more cells than states would only be empty ones.
        let mut wide = r;
        let of = |wide: f64| [size.x, size.y, if c.w.dim == 3 { size.z } else { 0.0 }].map(|x| (x / wide) as usize + 1);
        while of(wide).iter().map(|&x| x as f64).product::<f64>() > 4.0 * e.len() as f64 + 64.0 {
            wide *= 1.5;
        }
        let n = of(wide);
        let mut g = Grid { lo, wide, n, from: vec![0; n[0] * n[1] * n[2] + 1], ids: vec![(V3::default(), 0); e.len()] };
        let at: Vec<u32> = e.iter().map(|x| g.cell(g.place(x.q)) as u32).collect();
        at.iter().for_each(|&k| g.from[k as usize + 1] += 1);
        for k in 1..g.from.len() {
            g.from[k] += g.from[k - 1];
        }
        let mut next = g.from.clone();
        for (i, &k) in at.iter().enumerate() {
            g.ids[next[k as usize] as usize] = (e[i].q, i as u32);
            next[k as usize] += 1;
        }
        g
    }

    fn place(&self, q: V3) -> [usize; 3] {
        let d = q - self.lo;
        let at = |x: f64, k: usize| ((x / self.wide).max(0.0) as usize).min(self.n[k] - 1);
        [at(d.x, 0), at(d.y, 1), at(d.z, 2)]
    }

    fn cell(&self, p: [usize; 3]) -> usize {
        (p[2] * self.n[1] + p[1]) * self.n[0] + p[0]
    }

    /// Calls `f` with all states in the cells around a place. Those of a cell come in the order of their numbers.
    fn around(&self, q: V3, mut f: impl FnMut(&[(V3, u32)])) {
        let p = self.place(q);
        let span = |k: usize| p[k].saturating_sub(1)..=(p[k] + 1).min(self.n[k] - 1);
        for z in span(2) {
            for y in span(1) {
                // The cells of a row lie side by side.
                let (a, b) = (self.cell([*span(0).start(), y, z]), self.cell([*span(0).end(), y, z]));
                f(&self.ids[self.from[a] as usize..self.from[b + 1] as usize]);
            }
        }
    }
}

/// The graph as it stands between two rounds.
pub struct Bulk<'a> {
    pub c: Ctx<'a>,
    /// All states. The first is the start and the second the goal.
    e: Vec<Event>,
    /// Whether free lines lead from the start or from the goal to it. Only the lines of such states are worth a check.
    wet: Vec<bool>,
    /// The free lines from it that were found when its turn came, and their lengths.
    lines: Vec<Vec<(u32, f32)>>,
    /// The least radius so far: a line that was longer than it once was never asked for.
    reach: f64,
    drawn: usize,
    /// What its best path cost so far.
    own: f64,
}

/// What the cores share while the water spreads.
struct Flood {
    /// States that were reached, each once, in the order of their turns. One that is on its way in is still `NONE`.
    queue: Vec<AtomicU32>,
    head: AtomicUsize,
    tail: AtomicUsize,
    /// Those that were reached and have not had their turn to the end.
    open: AtomicUsize,
    wet: Vec<AtomicBool>,
    /// When the turn of a state began. Of two states the one that came first asks for the line between them.
    rank: Vec<AtomicU32>,
    clock: AtomicU32,
    over: AtomicBool,
    checks: AtomicU64,
}

impl Flood {
    fn push(&self, k: u32) {
        if !self.wet[k as usize].swap(true, Relaxed) {
            self.open.fetch_add(1, SeqCst);
            self.queue[self.tail.fetch_add(1, SeqCst)].store(k, SeqCst);
        }
    }

    /// The next state whose turn it is, or none when all are done.
    fn pop(&self) -> Option<u32> {
        let mut spins = 0u32;
        loop {
            if self.over.load(Relaxed) {
                return None;
            }
            let h = self.head.load(SeqCst);
            if h < self.tail.load(SeqCst) {
                if self.head.compare_exchange(h, h + 1, SeqCst, SeqCst).is_err() {
                    continue;
                }
                loop {
                    let k = self.queue[h].load(SeqCst);
                    if k != NONE {
                        return Some(k);
                    }
                    std::hint::spin_loop();
                }
            }
            if self.open.load(SeqCst) == 0 {
                return None;
            }
            spins += 1;
            if spins.is_multiple_of(256) { std::thread::yield_now() } else { std::hint::spin_loop() }
        }
    }
}

impl<'a> Bulk<'a> {
    pub fn new(c: &Ctx<'a>, seed: u64) -> Bulk<'a> {
        // The radius is that of BIT*. The settings have been checked with the others.
        let set = Settings { planner: "bit-star".into(), stop_at_goal: false, informed: true, gamma: None, ..c.set.clone() };
        let val = Values::of(c.w, &set).unwrap_or(c.val);
        let mut mine = Ctx::new(c.w, set, val, seed, false, c.clock, c.go);
        mine.born = c.born;
        Bulk { c: mine, e: vec![c.w.start, c.w.goal], wet: vec![true; 2], lines: vec![Vec::new(); 2], reach: f64::INFINITY, drawn: 0, own: f64::INFINITY }
    }

    /// Whether another round would be too large.
    pub fn full(&self) -> bool {
        self.e.len() >= MOST
    }

    /// Draws new states, checks the lines of all that can be reached on so many threads, and gives the best path of the graph if it
    /// costs less than `best`. Nothing comes of a round for which the time is too short.
    pub fn round(&mut self, best: f64, threads: usize) -> Option<Vec<Event>> {
        let Bulk { c, e, wet, lines, reach, drawn, own } = self;
        let best = best.min(*own);
        let w = c.w;
        c.best_cost = best;
        // The least that a way over a state can cost.
        let (to, rest) = (|x: Event| w.cost(w.start, x), |x: Event| w.cost(x, w.goal));
        // A better path makes states useless.
        if best.is_finite() {
            let mut name = vec![NONE; e.len()];
            let mut n = 0;
            for i in 0..e.len() {
                if i < 2 || to(e[i]) + rest(e[i]) < best {
                    name[i] = n as u32;
                    (e[n], wet[n]) = (e[i], wet[i]);
                    lines.swap(n, i);
                    n += 1;
                }
            }
            e.truncate(n);
            wet.truncate(n);
            lines.truncate(n);
            for l in lines.iter_mut() {
                l.retain_mut(|x| {
                    x.0 = name[x.0 as usize];
                    x.0 != NONE
                });
            }
        }
        // The new states.
        let more = (*drawn / 2).max(BEGIN).min(c.set.samples.saturating_sub(c.samples));
        let old = e.len();
        let some: Vec<Event> = (0..more).map(|_| c.sample()).collect();
        c.samples += more;
        *drawn += more;
        let good = each(&some, threads, |&x| to(x) + rest(x) < best && w.free_at(x, super::MARGIN));
        e.extend(some.iter().zip(&good).filter(|x| *x.1).map(|x| *x.0));
        wet.resize(e.len(), false);
        lines.resize(e.len(), Vec::new());
        let r = radius(c, e.len()).min(*reach);
        *reach = r;
        lines.iter_mut().take(old).for_each(|l| l.retain(|x| x.1 as f64 <= r));
        let grid = Grid::new(c, e, r);
        let n = e.len();
        let f = Flood {
            queue: (0..n).map(|_| AtomicU32::new(NONE)).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            open: AtomicUsize::new(1),
            wet: wet.iter().map(|&x| AtomicBool::new(x)).collect(),
            rank: wet.iter().map(|&x| AtomicU32::new(if x { 0 } else { NONE })).collect(),
            clock: AtomicU32::new(1),
            over: AtomicBool::new(false),
            checks: AtomicU64::new(more as u64),
        };
        // A round can take longer than what is left of the time.
        let (clock, born, end) = (c.clock, c.born, c.set.time_ms);
        let e = &*e;
        // The free lines from a state to those that `ask` lets through.
        let look = |i: u32, ask: &dyn Fn(u32) -> bool| {
            let mut out = Vec::new();
            let v = e[i as usize];
            let (tv, rv) = (to(v), rest(v));
            let mut asked = 0;
            grid.around(v.q, |some| {
                for &(q, k) in some {
                    let l2 = (q - v.q).len2();
                    if l2 > r * r || k == i || !ask(k) {
                        continue;
                    }
                    let x = e[k as usize];
                    let l = l2.sqrt();
                    // Whether it can be a part of a better path, in one direction or the other.
                    if best.is_finite() && (tv + rest(x)).min(to(x) + rv) + l >= best {
                        continue;
                    }
                    asked += 1;
                    if !w.hits(v, x, super::MARGIN) {
                        out.push((k, l as f32));
                    }
                }
            });
            f.checks.fetch_add(asked, Relaxed);
            out
        };
        let next = AtomicUsize::new(old);
        let first = AtomicUsize::new(threads);
        let work = || {
            let mut out: Vec<(u32, Vec<(u32, f32)>)> = Vec::new();
            // The new ones first ask those that were reached in earlier rounds.
            loop {
                let a = next.fetch_add(32, Relaxed);
                if a >= n {
                    break;
                }
                if end.is_some_and(|m| clock() - born >= m) {
                    f.over.store(true, Relaxed);
                    break;
                }
                for i in a..(a + 32).min(n) {
                    let l = look(i as u32, &|k| (k as usize) < old && wet[k as usize]);
                    if !l.is_empty() {
                        out.push((i as u32, l));
                        f.push(i as u32);
                    }
                }
            }
            // Until all have done that the queue may be empty for a moment without being done.
            if first.fetch_sub(1, SeqCst) == 1 {
                f.open.fetch_sub(1, SeqCst);
            }
            let mut turns = 0u32;
            while let Some(i) = f.pop() {
                turns += 1;
                if turns.is_multiple_of(32) && end.is_some_and(|m| clock() - born >= m) {
                    f.over.store(true, Relaxed);
                }
                let mine = f.clock.fetch_add(1, SeqCst);
                f.rank[i as usize].store(mine, SeqCst);
                // Whoever had its turn before has asked for the line already.
                let l = look(i, &|k| f.rank[k as usize].load(SeqCst) > mine);
                l.iter().for_each(|x| f.push(x.0));
                out.push((i, l));
                f.open.fetch_sub(1, SeqCst);
            }
            out
        };
        let all: Vec<_> = std::thread::scope(|s| {
            let others: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
            let mut all = work();
            others.into_iter().for_each(|h| all.extend(h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))));
            all
        });
        for (i, l) in all {
            lines[i as usize].extend(l);
        }
        for (x, y) in wet.iter_mut().zip(&f.wet) {
            *x = y.load(Relaxed);
        }
        c.probe.checks.set(c.probe.checks.get() + f.checks.into_inner());
        if f.over.into_inner() || !c.keep_going() {
            return None;
        }
        let p = best_path(e, lines, &rest, best);
        if let Some(p) = &p {
            *own = own.min(w.path_cost(p));
        }
        p
    }
}

/// The best path from the first state to the second one, by the order of what a path over a state can cost.
fn best_path(e: &[Event], lines: &[Vec<(u32, f32)>], rest: &impl Fn(Event) -> f64, best: f64) -> Option<Vec<Event>> {
    // The lines of every state in both directions, one state after the other.
    let mut from = vec![0u32; e.len() + 1];
    for (i, l) in lines.iter().enumerate() {
        from[i + 1] += l.len() as u32;
        l.iter().for_each(|x| from[x.0 as usize + 1] += 1);
    }
    for k in 1..from.len() {
        from[k] += from[k - 1];
    }
    let mut next = from.clone();
    let mut all = vec![(0u32, 0.0f32); from[e.len()] as usize];
    for (i, l) in lines.iter().enumerate() {
        for &(k, d) in l {
            all[next[i] as usize] = (k, d);
            all[next[k as usize] as usize] = (i as u32, d);
            next[i] += 1;
            next[k as usize] += 1;
        }
    }
    let mut cost = vec![f64::INFINITY; e.len()];
    let mut before = vec![u32::MAX; e.len()];
    // Costs are not negative, so the order of their bits is theirs.
    let mut queue = BinaryHeap::from([(Reverse(rest(e[0]).to_bits()), 0u32, 0u64)]);
    cost[0] = 0.0;
    while let Some((Reverse(f), i, g)) = queue.pop() {
        if f64::from_bits(f) >= best {
            return None;
        }
        if i == 1 {
            let mut path = vec![e[1]];
            let mut k = 1;
            while before[k] != u32::MAX {
                k = before[k] as usize;
                path.push(e[k]);
            }
            path.reverse();
            return Some(path);
        }
        let g = f64::from_bits(g);
        if g > cost[i as usize] {
            continue;
        }
        for &(k, d) in &all[from[i as usize] as usize..from[i as usize + 1] as usize] {
            let d = d as f64;
            if g + d < cost[k as usize] {
                (cost[k as usize], before[k as usize]) = (g + d, i);
                queue.push((Reverse((g + d + rest(e[k as usize])).to_bits()), k, (g + d).to_bits()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::random::random;
    use crate::map::world::World;
    use crate::planner::{Clock, MARGIN};

    /// The least cost in the graph of all states: a line leads from each to every one within the radius if it is free. Slow and simple.
    fn least(w: &World, e: &[Event], r: f64) -> f64 {
        let mut cost = vec![f64::INFINITY; e.len()];
        let mut done = vec![false; e.len()];
        cost[0] = 0.0;
        while let Some(i) = (0..e.len()).filter(|&i| !done[i] && cost[i].is_finite()).min_by(|&a, &b| cost[a].total_cmp(&cost[b])) {
            done[i] = true;
            for k in 0..e.len() {
                let d = (e[i].q - e[k].q).len();
                if !done[k] && d <= r && cost[i] + d < cost[k] && !w.hits(e[i], e[k], MARGIN) {
                    cost[k] = cost[i] + d;
                }
            }
        }
        cost[1]
    }

    #[test]
    fn any_number_of_threads_finds_the_best_path_of_the_graph() {
        let clock: &Clock = &|| 0.0;
        // Rounds that found a path, and those that had to do without one.
        let mut seen = [0; 2];
        for (kind, count) in [("clutter", 250), ("maze", 200), ("forest", 60)] {
            for seed in 1..=4 {
                let w = World::new(&random(kind, seed, count, 0.0).unwrap()).unwrap();
                let set = Settings { planner: "apex-rrt-star".into(), ..Default::default() };
                let val = Values::of(&w, &set).unwrap();
                let go = |_: usize, _: f64| true;
                let c = Ctx::new(&w, set, val, seed, false, clock, &go);
                let (mut one, mut four) = (Bulk::new(&c, seed), Bulk::new(&c, seed));
                // Few states in the first round, so that some of them find no way.
                let mut best = f64::INFINITY;
                for _ in 0..3 {
                    let a = one.round(best, 1);
                    let b = four.round(best, 4);
                    let cost = |p: &Option<Vec<Event>>| p.as_ref().map_or(f64::INFINITY, |p| w.path_cost(p));
                    let (a, b, graph) = (cost(&a), cost(&b), least(&w, &one.e, one.reach));
                    assert!(a == b || (a - b).abs() < 1e-5 * a, "{kind} {seed}: {a} on one, {b} on four");
                    // A path as good as the last one is none.
                    let good = if graph < best * (1.0 - 1e-6) { (a - graph).abs() < 1e-5 * a } else { a >= best * (1.0 - 1e-5) };
                    assert!(good, "{kind} {seed}: {a} in the graph with {graph}, after {best}");
                    seen[a.is_finite() as usize] += 1;
                    best = best.min(a);
                }
            }
        }
        assert!(seen[1] >= 12, "{seen:?}");
    }

    #[test]
    fn a_round_ends_with_the_time() {
        // The clock stands at the limit after so many looks at it.
        let looks = AtomicU64::new(0);
        let clock: &Clock = &|| if looks.fetch_add(1, Relaxed) > 40 { 10.0 } else { 0.0 };
        let w = World::new(&random("clutter", 1, 2000, 0.0).unwrap()).unwrap();
        let set = Settings { planner: "apex-rrt-star".into(), time_ms: Some(5.0), ..Default::default() };
        let val = Values::of(&w, &set).unwrap();
        let go = |_: usize, _: f64| true;
        let mut b = Bulk::new(&Ctx::new(&w, set, val, 1, false, clock, &go), 1);
        assert!(b.round(f64::INFINITY, 3).is_none());
        assert!(b.wet.iter().filter(|x| **x).count() < b.e.len() / 2);
    }
}
