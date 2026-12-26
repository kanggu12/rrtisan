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

    /// Ends the branches that are still alive when a planner starts over. The graph beside it stays.
    pub fn clear(&mut self) {
        let now = self.now as f32;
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
