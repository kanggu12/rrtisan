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
    /// Per search for neighbours: x, y, z, t; then the moment and the radius.
    pub rings: Vec<f32>,
    pub ringed: Vec<f32>,
    pub paths: Vec<PathAt>,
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

    /// Ends all branches that are still alive, when a planner starts over.
    pub fn clear(&mut self) {
        let now = self.now as f32;
        self.life.chunks_mut(3).filter(|l| l[1] == EVER).for_each(|l| l[1] = now);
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
