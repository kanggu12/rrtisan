//! Many tries at weaving, one after the other, and the pool of paths that they leave.
//!
//! A try takes a stretch out of a path of the pool, some obstacles long, and weaves it anew below the cost of what it was. Most
//! mistakes of a path are of that kind: one obstacle passed on the wrong side, whatever the rest does. So the parts of a path that
//! have nothing to do with each other get better one by one, where a restart would have to get all of them right at once. Now and
//! then a try weaves a whole path from nothing, so that no way stays out of reach.
//!
//! How long a try may take follows the sequence of Luby, Sinclair and Zuckerman: whatever the law of the steps that a try needs,
//! this is within a logarithm of the best plan for it. And every try draws its own style, for no one style is best on every map.

use super::taut::Chain;
use super::weave::{Style, Weaver, cost, groups};
use crate::math::Rng;

/// Steps of the shortest tries.
const UNIT: usize = 10;

/// Share of the tries from nothing.
const WHOLE: f64 = 0.1;

/// Chance that a stretch takes in one more obstacle.
const SPAN: f64 = 0.5;

/// Paths that are kept.
const POOL: usize = 8;

/// Two costs that are this near to each other are those of the same path.
const SAME: f64 = 1e-9;

/// A path of the pool.
#[derive(Clone, Debug)]
pub struct Strand {
    pub cost: f64,
    pub x: Chain,
    /// Whether everything on it is in its place: only then is a stretch of it worth a try.
    pub woven: bool,
    /// Whether it went through the full rewiring.
    pub tight: bool,
    /// Whether it was tried with arcs, for a vehicle that needs room to turn.
    pub swung: bool,
}

pub struct Loom {
    pub rng: Rng,
    /// The best path first.
    pub pool: Vec<Strand>,
    /// How many paths are kept, and the cost from which on none is of use.
    pub room: usize,
    pub most: f64,
    /// The straight way.
    line: Chain,
    /// Tries from nothing and of stretches so far, for their lengths.
    count: [u64; 2],
}

impl Loom {
    pub fn new(line: Chain, seed: u64) -> Loom {
        Loom { rng: Rng::new(seed), pool: Vec::new(), room: POOL, most: f64::INFINITY, line, count: [0; 2] }
    }

    /// The cost of the best path.
    pub fn best(&self) -> f64 {
        self.pool.first().map_or(f64::INFINITY, |p| p.cost)
    }

    /// Takes a free path into the pool. True if it is the best one.
    pub fn offer(&mut self, x: Chain, woven: bool, tight: bool) -> bool {
        let c = cost(&x);
        // One that is there already may have come further this time.
        if let Some(p) = self.pool.iter_mut().find(|p| (p.cost - c).abs() <= SAME * c) {
            p.tight |= tight;
            p.woven |= woven;
            return false;
        }
        let at = self.pool.partition_point(|p| p.cost < c);
        self.pool.insert(at, Strand { cost: c, x, woven, tight, swung: false });
        self.pool.truncate(self.room);
        at == 0
    }

    /// One try, in which the network has its say with the chance `guess`. True if there is a new best path.
    pub fn turn(&mut self, v: &mut Weaver, guess: f64) -> bool {
        let best = self.best();
        let rng = &mut self.rng;
        v.style = Style::draw(rng, guess);
        // The better a path the more often it is taken up.
        let ripe: Vec<usize> = (0..self.pool.len()).filter(|&k| self.pool[k].woven).collect();
        let one = ripe.get((rng.unit() * rng.unit() * ripe.len() as f64) as usize).copied();
        let one = if rng.unit() < WHOLE { None } else { one };
        let (x, limit) = match one {
            None => {
                // From nothing: the limit is drawn over all scales, for a low one keeps the search near the straight way.
                let some = cost(&self.line) * (1.0 + libm::exp(rng.unit() * 8.0 - 5.0));
                // As long as the pool has room a path may be longer than the best one.
                let most = if self.pool.len() < self.room { best * 1.5 } else { self.pool[self.room - 1].cost };
                (self.line.clone(), some.min(most).min(self.most))
            }
            Some(a) => {
                let g = groups(&self.pool[a].x);
                let mut span = 1;
                while span + 1 < g.len() && rng.unit() < SPAN {
                    span += 1;
                }
                let mut x = self.pool[a].x.clone();
                if g.len() > 1 {
                    let k = rng.below(g.len() - span);
                    x.drain(g[k]..g[k + span]);
                }
                (x, self.pool[a].cost)
            }
        };
        let kind = one.is_some() as usize;
        self.count[kind] += 1;
        let steps = UNIT * luby(self.count[kind]) as usize;
        let (Some(x), _) = v.explore(&x, limit * (1.0 - SAME), steps, rng) else { return false };
        // The new path takes the place of the one it came from. Where there is much room both stay, for another one than the best
        // may be the one that is wanted.
        if let Some(a) = one
            && self.room == POOL
        {
            self.pool.remove(a);
        }
        self.offer(x, true, false);
        self.best() < best * (1.0 - SAME)
    }
}

/// The Luby sequence 1 1 2 1 1 2 4 1 1 2 1 1 2 4 8 ..., with `n` from one.
pub fn luby(mut n: u64) -> u64 {
    loop {
        // The sequence up to 2^k - 1 is twice that up to 2^(k-1) - 1, and then 2^(k-1).
        let k = 64 - n.leading_zeros();
        if n == (1 << k) - 1 {
            return 1 << (k - 1);
        }
        n -= (1 << (k - 1)) - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::luby;

    #[test]
    fn the_sequence_is_that_of_luby() {
        let first: Vec<u64> = (1..=15).map(luby).collect();
        assert_eq!(first, [1, 1, 2, 1, 1, 2, 4, 1, 1, 2, 1, 1, 2, 4, 8]);
    }
}
