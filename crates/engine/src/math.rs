//! Vectors, events and random numbers.
//!
//! Only operations that IEEE 754 fixes to the last bit are used here and in the planners, and `libm` for the
//! rest. No fused multiply-add either: a processor with it and one without would round differently.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Div, Index, Mul, Neg, Sub, SubAssign};

/// A point or a direction in space. Flat scenes keep `z` at zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 3]", into = "[f64; 3]")]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Short for a vector literal.
#[inline(always)]
pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

impl From<[f64; 3]> for V3 {
    fn from(a: [f64; 3]) -> V3 {
        v3(a[0], a[1], a[2])
    }
}

impl From<V3> for [f64; 3] {
    fn from(a: V3) -> [f64; 3] {
        [a.x, a.y, a.z]
    }
}

impl Add for V3 {
    type Output = V3;
    #[inline(always)]
    fn add(self, b: V3) -> V3 {
        v3(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}

impl Sub for V3 {
    type Output = V3;
    #[inline(always)]
    fn sub(self, b: V3) -> V3 {
        v3(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}

impl Mul<f64> for V3 {
    type Output = V3;
    #[inline(always)]
    fn mul(self, k: f64) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}

impl Div<f64> for V3 {
    type Output = V3;
    #[inline(always)]
    fn div(self, k: f64) -> V3 {
        v3(self.x / k, self.y / k, self.z / k)
    }
}

impl Neg for V3 {
    type Output = V3;
    #[inline(always)]
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

impl AddAssign for V3 {
    #[inline(always)]
    fn add_assign(&mut self, b: V3) {
        *self = *self + b;
    }
}

impl SubAssign for V3 {
    #[inline(always)]
    fn sub_assign(&mut self, b: V3) {
        *self = *self - b;
    }
}

impl Index<usize> for V3 {
    type Output = f64;
    #[inline(always)]
    fn index(&self, i: usize) -> &f64 {
        match i {
            0 => &self.x,
            1 => &self.y,
            _ => &self.z,
        }
    }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);

    #[inline(always)]
    pub fn dot(self, b: V3) -> f64 {
        self.x * b.x + self.y * b.y + self.z * b.z
    }

    #[inline(always)]
    pub fn cross(self, b: V3) -> V3 {
        v3(
            self.y * b.z - self.z * b.y,
            self.z * b.x - self.x * b.z,
            self.x * b.y - self.y * b.x,
        )
    }

    /// Square of the length: enough to compare two distances, and it needs no root.
    #[inline(always)]
    pub fn len2(self) -> f64 {
        self.dot(self)
    }

    #[inline(always)]
    pub fn len(self) -> f64 {
        self.len2().sqrt()
    }

    /// The direction, or zero for a vector that has none.
    #[inline(always)]
    pub fn unit(self) -> V3 {
        let l = self.len();
        if l > 0.0 { self / l } else { V3::ZERO }
    }

    /// The point at `r` of the way to `b`.
    #[inline(always)]
    pub fn lerp(self, b: V3, r: f64) -> V3 {
        self + (b - self) * r
    }

    #[inline(always)]
    pub fn min(self, b: V3) -> V3 {
        v3(self.x.min(b.x), self.y.min(b.y), self.z.min(b.z))
    }

    #[inline(always)]
    pub fn max(self, b: V3) -> V3 {
        v3(self.x.max(b.x), self.y.max(b.y), self.z.max(b.z))
    }

    pub fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

/// A place at a time. Scenes without moving obstacles use the time only to run along the finished path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Event {
    pub q: V3,
    pub t: f64,
}

#[inline(always)]
pub const fn ev(q: V3, t: f64) -> Event {
    Event { q, t }
}

impl Event {
    #[inline(always)]
    pub fn lerp(self, b: Event, r: f64) -> Event {
        ev(self.q.lerp(b.q, r), self.t + (b.t - self.t) * r)
    }

    /// Distance in space and time together; used only to see whether two events are the same one.
    #[inline(always)]
    pub fn gap2(self, b: Event) -> f64 {
        (b.q - self.q).len2() + (b.t - self.t) * (b.t - self.t)
    }
}

/// Kinetic action of uniform motion between two events: half the squared distance over the duration.
#[inline(always)]
pub fn action(a: Event, b: Event) -> f64 {
    let d2 = (b.q - a.q).len2();
    let dt = b.t - a.t;
    if dt > 0.0 {
        d2 / (2.0 * dt)
    } else if d2 < 1e-18 && dt > -1e-12 {
        // Two events that are one: a corner that has just been removed.
        0.0
    } else {
        f64::INFINITY
    }
}

/// xoshiro256++, seeded through splitmix64. Small, fast, and the same on every machine.
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut x = seed;
        let mut s = [0u64; 4];
        for v in &mut s {
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            *v = z ^ (z >> 31);
        }
        Rng { s }
    }

    #[inline]
    pub fn bits(&mut self) -> u64 {
        let s = &mut self.s;
        let r = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        r
    }

    /// Uniform in [0, 1) with all 53 bits.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    #[inline]
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }

    /// An index below `n`.
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n - 1)
    }

    /// Uniform in the unit ball of dimension 2 or 3, by rejection: no sine or root whose last digit could differ.
    pub fn ball(&mut self, dim: usize) -> V3 {
        loop {
            let p = v3(
                self.range(-1.0, 1.0),
                self.range(-1.0, 1.0),
                if dim == 3 { self.range(-1.0, 1.0) } else { 0.0 },
            );
            if p.len2() <= 1.0 {
                return p;
            }
        }
    }
}

/// Axis-aligned box in space and time.
#[derive(Clone, Copy, Debug)]
pub struct Box4 {
    pub lo: [f64; 4],
    pub hi: [f64; 4],
}

impl Box4 {
    pub const EMPTY: Box4 = Box4 { lo: [f64::INFINITY; 4], hi: [f64::NEG_INFINITY; 4] };

    pub fn add(&mut self, p: [f64; 4]) {
        for (k, &x) in p.iter().enumerate() {
            self.lo[k] = self.lo[k].min(x);
            self.hi[k] = self.hi[k].max(x);
        }
    }

    pub fn join(&mut self, b: &Box4) {
        self.add(b.lo);
        self.add(b.hi);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_numbers_are_fixed() {
        // A changed generator would change every published run without anybody noticing.
        let mut r = Rng::new(1);
        let first: Vec<u64> = (0..3).map(|_| r.bits()).collect();
        assert_eq!(first, [0xcfc5d07f6f03c29b, 0xbf424132963fe08d, 0x19a37d5757aaf520]);
        assert!((0..10_000).map(|_| r.unit()).all(|x| (0.0..1.0).contains(&x)));
    }

    #[test]
    fn action_of_a_corner_is_never_below_its_chord() {
        let mut r = Rng::new(3);
        for _ in 0..1000 {
            let mut p = |t| ev(v3(r.range(0.0, 9.0), r.range(0.0, 9.0), r.range(0.0, 9.0)), t);
            let (a, b, c) = (p(0.0), p(1.5), p(4.0));
            assert!(action(a, b) + action(b, c) >= action(a, c) - 1e-12);
        }
    }
}
