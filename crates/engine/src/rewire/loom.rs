//! Many tries at weaving, one after the other, and the pool of paths that they leave.
//!
//! A try takes a stretch out of a path of the pool, some obstacles long, and weaves it anew below the cost of what it was. Most
//! mistakes of a path are of that kind: one obstacle passed on the wrong side, whatever the rest does. So the parts of a path that
//! have nothing to do with each other get better one by one, where a restart would have to get all of them right at once. Now and
//! then a try weaves a whole path from nothing, so that no way stays out of reach. And some tries join the beginning of one path of
//! the pool to the end of another: what each of them has got right comes together.
//!
//! How long a try may take follows the sequence of Luby, Sinclair and Zuckerman: whatever the law of the steps that a try needs,
//! this is within a logarithm of the best plan for it. And every try draws its own style, for no one style is best on every map.

use super::taut::{Chain, Contact};
use super::weave::{Style, Weaver, cost, groups};
use crate::math::{Rng, action};

/// Steps of the shortest tries.
const UNIT: usize = 20;

/// Share of the tries from nothing.
const WHOLE: f64 = 0.1;

/// Chance that a stretch takes in one more obstacle.
const SPAN: f64 = 0.5;

/// Share of the tries that take out a stretch by what it could save, and not just any.
const GREEDY: f64 = 0.5;

/// Paths that are kept.
const POOL: usize = 24;

/// Share of the tries that join two paths.
const JOIN: f64 = 0.3;

/// How far a search may fall below its beginning: each try draws one of these.
const DROP: [f64; 3] = [0.25, 0.5, 1.0];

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
    /// Tries from nothing, of stretches and of two paths joined so far, for their lengths.
    count: [u64; 3],
}

impl Loom {
    pub fn new(line: Chain, seed: u64) -> Loom {
        Loom { rng: Rng::new(seed), pool: Vec::new(), room: POOL, most: f64::INFINITY, line, count: [0; 3] }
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
        // The better a path the more often it is taken up. But the way to the best one often leads over one that is not among the first.
        let ripe: Vec<usize> = (0..self.pool.len()).filter(|&k| self.pool[k].woven).collect();
        let u = rng.unit();
        let one = ripe.get((u * libm::sqrt(u) * ripe.len() as f64) as usize).copied();
        let one = if rng.unit() < WHOLE { None } else { one };
        // One to go on with, if this is to be a try with two.
        let other = one.filter(|_| ripe.len() > 1 && rng.unit() < JOIN).map(|a| {
            let k = rng.below(ripe.len() - 1);
            if ripe[k] < a { ripe[k] } else { ripe[k + 1] }
        });
        // Where the best path without arcs is not the one that is wanted, a search may go as far as it likes.
        if one.is_some() && self.room == POOL {
            v.style.drop = DROP[rng.below(DROP.len())];
        }
        let (x, limit) = match one {
            None => {
                // From nothing: the limit is drawn over all scales, for a low one keeps the search near the straight way.
                let some = cost(&self.line) * (1.0 + libm::exp(rng.unit() * 8.0 - 5.0));
                // As long as the pool has room a path may be longer than the best one.
                let most = if self.pool.len() < self.room { best * 1.5 } else { self.pool[self.room - 1].cost };
                (self.line.clone(), some.min(most).min(self.most))
            }
            Some(a) if let Some(b) = other => {
                let (p, q) = if rng.unit() < 0.5 { (a, b) } else { (b, a) };
                (join(&self.pool[p].x, &self.pool[q].x, rng.unit()), self.pool[a].cost)
            }
            Some(a) => {
                let g = groups(&self.pool[a].x);
                let mut span = 1;
                while span + 1 < g.len() && rng.unit() < SPAN {
                    span += 1;
                }
                let mut x = self.pool[a].x.clone();
                if g.len() > 1 {
                    let k = if rng.unit() < GREEDY { dear(&x, &g, span, rng) } else { rng.below(g.len() - span) };
                    x.drain(g[k]..g[k + span]);
                }
                (x, self.pool[a].cost)
            }
        };
        let kind = one.is_some() as usize + other.is_some() as usize;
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

/// The beginning of one path up to a share of the time, and the end of another from there on. If both touch the same edge, the one
/// before that time and the other after it, they meet there.
fn join(p: &[Contact], q: &[Contact], share: f64) -> Chain {
    let t = p[p.len() - 1].y.t * share;
    let end = q.len() - 1;
    let mut x: Chain = p.iter().filter(|c| c.y.t < t).copied().collect();
    let mut from = q.iter().position(|c| c.y.t >= t).unwrap_or(end).max(1);
    let same = |c: &Contact, d: &Contact| c.touches() && d.touches() && (c.body, c.piece) == (d.body, d.piece);
    if let Some((i, j)) = (from..end).find_map(|j| x.iter().position(|c| same(c, &q[j])).map(|i| (i, j))) {
        x.truncate(i);
        from = j;
    }
    // Everything in the order of time, or the first path stays what it is.
    if x.last().is_none_or(|c| c.y.t >= q[from].y.t) {
        return p.to_vec();
    }
    x.extend_from_slice(&q[from..]);
    x
}

/// Draws one of the stretches of so many obstacles, each as often as what it costs more than the straight way past them: no try can save
/// more than that. `g` tells where the contacts on each obstacle begin.
fn dear(x: &[Contact], g: &[usize], span: usize, rng: &mut Rng) -> usize {
    let n = g.len() - span;
    let more = |k: usize| {
        let (a, b) = (g[k] - 1, g[k + span]);
        (cost(&x[a..=b]) - action(x[a].y, x[b].y)).max(0.0)
    };
    let mut left = rng.unit() * (0..n).map(more).sum::<f64>();
    (0..n)
        .find(|&k| {
            left -= more(k);
            left <= 0.0
        })
        .unwrap_or(n - 1)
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
    use super::*;
    use crate::math::{ev, v3};
    use crate::rewire::taut::chain_of;

    #[test]
    fn the_sequence_is_that_of_luby() {
        let first: Vec<u64> = (1..=15).map(luby).collect();
        assert_eq!(first, [1, 1, 2, 1, 1, 2, 4, 1, 1, 2, 1, 1, 2, 4, 8]);
    }

    #[test]
    fn joined_paths_meet_on_an_edge_of_both() {
        // Contacts by body and place on the way; all of the first path lie at y = 0 and all of the second at y = 1.
        let path = |bodies: &[usize], y: f64| -> Chain {
            let mut x = chain_of(&(0..bodies.len() + 2).map(|i| ev(v3(i as f64, y, 0.0), i as f64)).collect::<Vec<_>>());
            x.iter_mut().skip(1).zip(bodies).for_each(|(c, &b)| c.body = b);
            x
        };
        let (p, q) = (path(&[1, 2, 3, 4], 0.0), path(&[5, 6, 2, 7], 1.0));
        let bodies = |x: &Chain| x[1..x.len() - 1].iter().map(|c| c.body).collect::<Vec<_>>();
        // Early on nothing is shared: the first contact of the one, and all of the other from there on.
        assert_eq!(bodies(&join(&p, &q, 0.3)), [1, 6, 2, 7]);
        // After the contact on the second body the other path comes to it as well, and it is taken once.
        assert_eq!(bodies(&join(&p, &q, 0.5)), [1, 2, 7]);
        // Whatever comes out begins and ends where both do, in the order of time.
        for k in 0..=20 {
            let x = join(&p, &q, k as f64 / 20.0);
            assert!(x.windows(2).all(|w| w[0].y.t < w[1].y.t) && x[0].y.t == 0.0 && x[x.len() - 1].y.t == 5.0);
        }
    }

    #[test]
    fn stretches_that_cost_much_are_drawn_often() {
        // Straight but for one corner at the third contact.
        let x = chain_of(&[0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0].iter().enumerate().map(|(i, &y)| ev(v3(i as f64, y, 0.0), i as f64)).collect::<Vec<_>>());
        let g: Vec<usize> = (1..x.len()).collect();
        let mut rng = Rng::new(3);
        let mut n = [0; 5];
        for _ in 0..4000 {
            n[dear(&x, &g, 1, &mut rng)] += 1;
        }
        // Taking out the corner saves four times what taking out one of its neighbors saves, and the others save nothing.
        assert!(n[0] + n[4] == 0 && n[2] > 2500 && n[1] > 500 && n[3] > 500, "{n:?}");
    }
}
