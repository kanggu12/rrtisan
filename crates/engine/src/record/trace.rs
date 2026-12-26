//! The record of a run for the picture.
//!
//! Every branch carries the moment at which it appeared and the one at which it went. A picture of any moment is
//! then a comparison per branch, which the graphics card does, and a time bar can jump anywhere at no cost.

use crate::math::Event;
use std::cell::RefCell;

/// Kinds of paths.
pub const BEST: u32 = 0;
pub const CANDIDATE: u32 = 1;
pub const STEP: u32 = 2;

/// Number of a tree that goes on while others start over.
pub const GRAPH: u8 = 2;

/// Beyond these a picture shows no more and the memory of a browser is at stake.
const MAX_LINKS: usize = 4_000_000;
const MAX_CHECKS: usize = 1_000_000;

/// Still alive.
pub const EVER: f32 = 1e9;

#[derive(Default)]
pub struct Trace {
    /// Counter of moments: samples, and steps of a path that is being pulled tight.
    pub now: u32,
    /// Per branch: both ends as x, y, z, t; then the moments of its birth and end, and the number of its tree.
    pub ends: Vec<f32>,
    pub life: Vec<f32>,
    /// Per sample: x, y, z, t; then its moment.
    pub samples: Vec<f32>,
    pub sampled: Vec<f32>,
    /// Per tested line: both ends; then its moment and 1 if it was free.
    pub checks: RefCell<Vec<f32>>,
    pub checked: RefCell<Vec<f32>>,
    /// Per search for neighbors: x, y, z, t; then the moment and the radius.
    pub rings: Vec<f32>,
    pub ringed: Vec<f32>,
    pub paths: Vec<PathAt>,
    /// Now and then: the moment, the milliseconds until then and the samples until then, for races by time.
    pub clocked: Vec<f32>,
}

pub struct PathAt {
    pub at: u32,
    pub cost: f64,
    pub kind: u32,
    pub p: Vec<Event>,
}

fn put(v: &mut Vec<f32>, e: Event) {
    v.extend([e.q.x as f32, e.q.y as f32, e.q.z as f32, e.t as f32]);
}

impl Trace {
    pub fn link(&mut self, a: Event, b: Event, tree: u8) -> u32 {
        let id = self.life.len() / 3;
        if id >= MAX_LINKS {
            return u32::MAX;
        }
        put(&mut self.ends, a);
        put(&mut self.ends, b);
        self.life.extend([self.now as f32, EVER, tree as f32]);
        id as u32
    }

    pub fn cut(&mut self, link: u32) {
        if let Some(l) = self.life.get_mut(link as usize * 3 + 1) {
            *l = self.now as f32;
        }
    }

    /// Ends the branches that are still alive when a planner starts over: they go with its next step, so that the last one
    /// before still has its tree. The graph beside it stays.
    pub fn clear(&mut self) {
        let now = self.now as f32 + 1.0;
        self.life.chunks_mut(3).filter(|l| l[1] == EVER && l[2] != GRAPH as f32).for_each(|l| l[1] = now);
    }

    /// Appends the record of a part of the run that was computed apart, after the last moment of this one.
    pub fn append(&mut self, o: Trace) {
        let at = self.now as f32;
        self.now += o.now;
        self.ends.extend(o.ends);
        self.life.extend(o.life.chunks(3).flat_map(|l| [l[0] + at, if l[1] == EVER { EVER } else { l[1] + at }, l[2]]));
        self.samples.extend(o.samples);
        self.sampled.extend(o.sampled.iter().map(|t| t + at));
        self.checks.get_mut().extend(o.checks.into_inner());
        self.checked.get_mut().extend(o.checked.into_inner().chunks(2).flat_map(|c| [c[0] + at, c[1]]));
        self.rings.extend(o.rings);
        self.ringed.extend(o.ringed.chunks(2).flat_map(|c| [c[0] + at, c[1]]));
        self.paths.extend(o.paths.into_iter().map(|p| PathAt { at: p.at + at as u32, ..p }));
    }

    pub fn sample(&mut self, e: Event) {
        put(&mut self.samples, e);
        self.sampled.push(self.now as f32);
    }

    pub fn check(&self, a: Event, b: Event, free: bool) {
        let mut c = self.checks.borrow_mut();
        if c.len() < MAX_CHECKS * 8 {
            put(&mut c, a);
            put(&mut c, b);
            self.checked.borrow_mut().extend([self.now as f32, free as u8 as f32]);
        }
    }

    pub fn ring(&mut self, e: Event, r: f64) {
        put(&mut self.rings, e);
        self.ringed.extend([self.now as f32, r as f32]);
    }

    pub fn path(&mut self, p: &[Event], cost: f64, kind: u32) {
        self.paths.push(PathAt { at: self.now, cost, kind, p: p.to_vec() });
    }
}

/// What one step of a search did.
#[derive(Default, Clone)]
pub struct Step {
    /// The points that were drawn; planners that work in batches draw many.
    pub samples: Vec<[f32; 4]>,
    /// Lines that were tested, and how many of them met an obstacle.
    pub tested: u32,
    pub blocked: u32,
    /// Branches to new nodes, those that a node got in place of another one, and those that went for good.
    pub grown: u32,
    pub rewired: u32,
    pub gone: u32,
    /// The planner started over: the tree of the step before is gone.
    pub again: bool,
    /// Costs of a new best path, of a path to choose from, and of one that is being pulled tight.
    pub best: Option<f64>,
    pub candidate: Option<f64>,
    pub tight: Option<f64>,
}

impl Trace {
    /// The search told step by step, from the state before the first one on.
    pub fn steps(&self) -> Vec<Step> {
        let n = self.now as usize + 1;
        let mut out = vec![Step::default(); n];
        // A record can end in the step after the last one, which nobody sees.
        let at = |t: f32| (t < n as f32).then_some(t as usize);
        for (p, &t) in self.samples.chunks(4).zip(&self.sampled) {
            if let Some(k) = at(t) {
                out[k].samples.push([p[0], p[1], p[2], p[3]]);
            }
        }
        for c in self.checked.borrow().chunks(2) {
            if let Some(k) = at(c[0]) {
                out[k].tested += 1;
                out[k].blocked += (c[1] == 0.0) as u32;
            }
        }
        // Where the new branches of each step end: a branch that goes from such a node has been replaced.
        let end = |i: usize| -> [u32; 4] { std::array::from_fn(|k| self.ends[i * 8 + 4 + k].to_bits()) };
        let mut new: std::collections::HashSet<(usize, [u32; 4])> = Default::default();
        let (mut born, mut died) = (vec![0u32; n], vec![0u32; n]);
        for (i, l) in self.life.chunks(3).enumerate() {
            let Some(k) = at(l[0]) else { continue };
            out[k].grown += 1;
            new.insert((k, end(i)));
            born[k] += (l[2] != GRAPH as f32) as u32;
        }
        for (i, l) in self.life.chunks(3).enumerate() {
            let Some(k) = at(l[1]) else { continue };
            died[k] += (l[2] != GRAPH as f32) as u32;
            if new.contains(&(k, end(i))) {
                out[k].rewired += 1;
                out[k].grown -= 1;
            } else {
                out[k].gone += 1;
            }
        }
        let mut alive = 0;
        for k in 0..n {
            // All that there was before this step is gone, and not because it hangs elsewhere now.
            out[k].again = died[k] > 0 && died[k] == alive && out[k].gone > 0;
            alive = alive + born[k] - died[k];
        }
        for p in &self.paths {
            let s = &mut out[p.at as usize];
            match p.kind {
                BEST => s.best = Some(p.cost),
                CANDIDATE => s.candidate = Some(p.cost),
                _ => s.tight = Some(p.cost),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{ev, v3};

    fn e(x: f64) -> Event {
        ev(v3(x, 0.0, 0.0), 0.0)
    }

    #[test]
    fn a_search_is_told_step_by_step() {
        // Two branches, the second in a step that also tests a line that is blocked.
        let mut t = Trace { now: 1, ..Default::default() };
        t.sample(e(1.0));
        let a = t.link(e(0.0), e(1.0), 0);
        t.now = 2;
        t.sample(e(2.0));
        t.check(e(1.0), e(2.0), false);
        t.check(e(0.0), e(2.0), true);
        t.link(e(0.0), e(2.0), 0);
        // The first node gets another parent.
        t.now = 3;
        t.cut(a);
        t.link(e(2.0), e(1.0), 0);
        t.path(&[e(0.0), e(1.0)], 5.0, BEST);
        // It starts over, beside a graph that stays.
        t.link(e(0.0), e(7.0), GRAPH);
        t.clear();
        t.now = 4;
        t.link(e(0.0), e(4.0), 0);
        let s = t.steps();
        assert_eq!(s.len(), 5);
        assert_eq!((s[1].samples.len(), s[1].grown, s[1].rewired, s[1].again), (1, 1, 0, false));
        assert_eq!((s[2].tested, s[2].blocked, s[2].grown), (2, 1, 1));
        assert_eq!((s[3].grown, s[3].rewired, s[3].gone, s[3].best), (1, 1, 0, Some(5.0)));
        assert_eq!((s[4].grown, s[4].gone, s[4].again), (1, 2, true));
    }
}
