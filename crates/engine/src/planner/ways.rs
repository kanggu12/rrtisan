//! The best way through a graph of states for a vehicle that needs room to turn.
//!
//! A tree keeps one way to every state, the one of least cost. For a vehicle that cannot turn on the spot that is not enough: the
//! cheapest way may come from a side from which it cannot go on, and a longer one from another side can. So here every line between two
//! states is a place of its own in the search, and what leads from one line to the next is a corner that the vehicle can fly. Of all
//! paths in the graph whose arcs take no more than half of each side this finds the best one, and with ever more states there is one as
//! close as anybody likes to any path that the vehicle can fly.
//!
//! There are many more lines than states. So the states come first: what the way from each of them to the goal costs without any arcs is
//! soon known, and it tells the search of the lines where to go.

use super::{Ctx, NONE};
use crate::map::world::MARGIN;
use crate::math::Event;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A line that waits for its turn, with the one that it goes on from.
struct Turn {
    /// The least that a path over it can cost, and what it costs up to its end.
    key: f64,
    cost: f64,
    line: u32,
    from: u32,
}

impl Ord for Turn {
    fn cmp(&self, o: &Turn) -> Ordering {
        // The heap gives its greatest entry first. Equal ones are told apart by numbers, so that every run is the same.
        o.key.total_cmp(&self.key).then(o.line.cmp(&self.line)).then(o.from.cmp(&self.from))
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

/// What is known of a line.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    New,
    Free,
    /// It has had its turn, at the least cost that leads over it.
    Done,
    Blocked,
}

struct Line {
    a: u32,
    b: u32,
    from: u32,
    is: Is,
    cost: f64,
}

/// A state that waits to be reached from the goal, and the state that comes after it.
struct Back {
    key: f64,
    cost: f64,
    state: u32,
    next: u32,
}

impl Ord for Back {
    fn cmp(&self, o: &Back) -> Ordering {
        o.key.total_cmp(&self.key).then(o.state.cmp(&self.state)).then(o.next.cmp(&self.next))
    }
}

impl PartialOrd for Back {
    fn partial_cmp(&self, o: &Back) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl PartialEq for Back {
    fn eq(&self, o: &Back) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl Eq for Back {}

/// What the way from every state to the second one costs in the graph if corners are points. `to` is the least that every state is away
/// from the start. States that no better path can pass have no way.
fn rest(c: &mut Ctx, e: &[Event], to: &[f64], near: &Near, seen: &mut u64) -> Option<Vec<f64>> {
    let w = c.w;
    let mut rest = vec![f64::INFINITY; e.len()];
    let mut heap = BinaryHeap::from([Back { key: 0.0, cost: 0.0, state: 1, next: NONE }]);
    let mut around = Vec::new();
    let mut steps = 0u32;
    while let Some(t) = heap.pop() {
        let k = t.state as usize;
        steps += 1;
        if steps.is_multiple_of(256) && !c.pause() {
            return None;
        }
        if rest[k].is_finite() || (t.next != NONE && !c.probe.free(e[k], e[t.next as usize])) {
            continue;
        }
        rest[k] = t.cost;
        near(c, k, 1.0, &mut around);
        *seen += around.len() as u64;
        for &i in &around {
            let j = i as usize;
            if j != k && rest[j].is_infinite() && w.reachable(e[j], e[k]) {
                let cost = t.cost + w.cost(e[j], e[k]);
                if cost + to[j] < c.best_cost {
                    heap.push(Back { key: cost, cost, state: i, next: t.state });
                }
            }
        }
    }
    Some(rest)
}

/// Lists the states that a line can lead to from a state (-1), or come from (1).
type Near<'a> = dyn Fn(&Ctx, usize, f64, &mut Vec<u32>) + 'a;

/// The best path from the first state to the second one. `seen` counts what was looked at.
pub fn best(c: &mut Ctx, e: &[Event], to: &[f64], near: &Near, seen: &mut u64) -> Option<Vec<Event>> {
    let (w, turn) = (c.w, c.turn?);
    let rest = rest(c, e, to, near, seen)?;
    if rest[0].is_infinite() {
        return None;
    }
    let long = |a: Event, b: Event| if w.moving { b.t - a.t } else { (b.q - a.q).len() };
    let way = |a: Event, b: Event| if w.moving { (b.q - a.q) / (b.t - a.t) } else { b.q - a.q };
    let mut lines: Vec<Line> = Vec::new();
    // Where the lines of every state begin in the list, once it has any.
    let mut first: Vec<(u32, u32)> = vec![(NONE, 0); e.len()];
    let mut heap: BinaryHeap<Turn> = BinaryHeap::new();
    let mut around = Vec::new();
    // The start has no line that leads to it.
    let (mut at, mut come) = (0u32, NONE);
    let mut steps = 0u32;
    loop {
        let k = at as usize;
        if first[k].0 == NONE {
            let begin = lines.len() as u32;
            near(c, k, -1.0, &mut around);
            *seen += around.len() as u64;
            lines.extend(around.iter().filter(|&&b| b != at && b != 0 && rest[b as usize].is_finite() && w.reachable(e[k], e[b as usize])).map(|&b| Line {
                a: at,
                b,
                from: NONE,
                is: Is::New,
                cost: 0.0,
            }));
            first[k] = (begin, lines.len() as u32);
        }
        let had = if come == NONE { None } else { Some((e[lines[come as usize].a as usize], lines[come as usize].cost)) };
        for i in first[k].0..first[k].1 {
            let l = &lines[i as usize];
            if l.is == Is::Done || l.is == Is::Blocked {
                continue;
            }
            let (x, y) = (e[k], e[l.b as usize]);
            let mut cost = w.cost(x, y);
            if let Some((p, before)) = had {
                let bend = turn.bend(way(p, x), way(x, y));
                if bend.half > 0.5 * long(p, x).min(long(x, y)) {
                    continue;
                }
                cost += before - bend.saves;
            }
            let key = cost + rest[l.b as usize];
            if key < c.best_cost {
                heap.push(Turn { key, cost, line: i, from: come });
            }
        }
        *seen += (first[k].1 - first[k].0) as u64 / 4;
        // The next line that can be flown.
        loop {
            let t = heap.pop()?;
            steps += 1;
            if steps.is_multiple_of(256) && !c.pause() {
                return None;
            }
            let l = &lines[t.line as usize];
            let (a, b, is) = (e[l.a as usize], e[l.b as usize], l.is);
            if is == Is::Done || is == Is::Blocked {
                continue;
            }
            if is == Is::New {
                let free = c.probe.free(a, b);
                if let Some(t) = &c.trace {
                    t.check(a, b, free);
                }
                lines[t.line as usize].is = if free { Is::Free } else { Is::Blocked };
                if !free {
                    continue;
                }
            }
            if t.from != NONE {
                c.probe.checks.set(c.probe.checks.get() + 1);
                if !turn.local(w, e[lines[t.from as usize].a as usize], a, b, MARGIN) {
                    continue;
                }
            }
            let l = &mut lines[t.line as usize];
            (l.is, l.cost, l.from) = (Is::Done, t.cost, t.from);
            c.nodes += 1;
            (at, come) = (l.b, t.line);
            break;
        }
        if at == 1 {
            // The goal: back along the lines.
            let mut p = vec![e[1]];
            while come != NONE {
                p.push(e[lines[come as usize].a as usize]);
                come = lines[come as usize].from;
            }
            p.reverse();
            return Some(p);
        }
    }
}
