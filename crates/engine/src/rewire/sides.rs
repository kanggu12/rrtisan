//! The network that says which way around an obstacle to try first.
//!
//! Every way is a token of numbers that do not change if the map is moved, turned, mirrored, or scaled in space or in time. The ways
//! attend to each other, and each gets a number: the greater, the more likely it is the side on which the best path passes.
//!
//! The weights come from `research/sides/sides.py`. Only sums, products and `libm` are used, so that a run is the same on every
//! machine.

use std::sync::OnceLock;

/// Numbers of a way.
pub const LOOK: usize = 12;

/// Width of the network, and its heads.
const D: usize = 16;
const H: usize = 2;
type Row = [f32; D];

/// A matrix by columns, and the constant row: a product is then a sum of columns, which a processor does several numbers at a time.
struct Lin<const I: usize, const O: usize> {
    m: [[f32; O]; I],
    c: [f32; O],
}

impl<const I: usize, const O: usize> Lin<I, O> {
    #[inline(always)]
    fn of(&self, x: &[f32; I]) -> [f32; O] {
        let mut y = self.c;
        for (x, m) in x.iter().zip(&self.m) {
            for (y, m) in y.iter_mut().zip(m) {
                *y += x * m;
            }
        }
        y
    }
}

struct Norm {
    m: Row,
    c: Row,
}

impl Norm {
    #[inline(always)]
    fn of(&self, x: &Row) -> Row {
        let mean = x.iter().sum::<f32>() / D as f32;
        let var = x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / D as f32;
        let k = 1.0 / (var + 1e-5).sqrt();
        std::array::from_fn(|i| (x[i] - mean) * k * self.m[i] + self.c[i])
    }
}

struct Net {
    inp: Lin<LOOK, D>,
    n1: Norm,
    qkv: Lin<D, { 3 * D }>,
    out: Lin<D, D>,
    n2: Norm,
    up: Lin<D, { 2 * D }>,
    down: Lin<{ 2 * D }, D>,
    last: Norm,
    ans: Lin<D, 1>,
}

static NET: OnceLock<Option<Net>> = OnceLock::new();

fn net() -> Option<&'static Net> {
    NET.get_or_init(|| parse(include_bytes!("sides.bin"))).as_ref()
}

/// The file: all numbers as little-endian halves of 32 bits, in the order of the fields above, matrices by rows.
fn parse(b: &[u8]) -> Option<Net> {
    let mut v = b.as_chunks::<4>().0.iter().map(|&c| f32::from_le_bytes(c));
    fn lin<const I: usize, const O: usize>(v: &mut impl Iterator<Item = f32>) -> Option<Lin<I, O>> {
        let mut m = [[0.0; O]; I];
        for o in 0..O {
            for row in &mut m {
                row[o] = v.next()?;
            }
        }
        let mut c = [0.0; O];
        for c in &mut c {
            *c = v.next()?;
        }
        Some(Lin { m, c })
    }
    fn norm(v: &mut impl Iterator<Item = f32>) -> Option<Norm> {
        let l: Lin<1, D> = lin(v)?;
        Some(Norm { m: l.m[0], c: l.c })
    }
    let v = &mut v;
    Some(Net { inp: lin(v)?, n1: norm(v)?, qkv: lin(v)?, out: lin(v)?, n2: norm(v)?, up: lin(v)?, down: lin(v)?, last: norm(v)?, ans: lin(v)? })
}

/// So many ways at most.
pub const MOST: usize = 24;

/// Width of one head.
const S: usize = D / H;

/// Gives a number for each way. Only their differences mean something: a way is chosen with the chance `exp` of its number, divided by
/// the sum of all.
pub fn weigh(sees: &[[f32; LOOK]], out: &mut [f32]) {
    let m = sees.len().min(MOST);
    let Some(n) = net() else { return };
    let mut x = [[0.0f32; D]; MOST];
    let mut qkv = [[0.0f32; 3 * D]; MOST];
    for ((x, qkv), sees) in x.iter_mut().zip(&mut qkv).zip(&sees[..m]) {
        *x = n.inp.of(sees);
        *qkv = n.qkv.of(&n.n1.of(x));
    }
    let scale = 1.0 / (S as f32).sqrt();
    for k in 0..m {
        // What this way takes over from all of them, itself included.
        let mut mixed = [0.0f32; D];
        for h in 0..H {
            let at = h * S..(h + 1) * S;
            let q = &qkv[k][at.clone()];
            let mut a = [0.0f32; MOST];
            for (a, other) in a.iter_mut().zip(&qkv[..m]) {
                *a = q.iter().zip(&other[D..][at.clone()]).map(|(a, b)| a * b).sum::<f32>() * scale;
            }
            // Attention: the greatest becomes one, so that nothing overflows.
            let top = a[..m].iter().copied().fold(f32::NEG_INFINITY, f32::max);
            a[..m].iter_mut().for_each(|a| *a = libm::expf(*a - top));
            let sum: f32 = a[..m].iter().sum();
            for (a, other) in a.iter().zip(&qkv[..m]) {
                for (y, v) in mixed[at.clone()].iter_mut().zip(&other[2 * D..][at.clone()]) {
                    *y += a / sum * v;
                }
            }
        }
        let add = |y: &mut Row, o: Row| y.iter_mut().zip(&o).for_each(|(y, o)| *y += o);
        let mut y = x[k];
        add(&mut y, n.out.of(&mixed));
        // Two layers for each way by itself, with a kink at zero between them.
        let mut u = n.up.of(&n.n2.of(&y));
        u.iter_mut().for_each(|v| *v = v.max(0.0));
        add(&mut y, n.down.of(&u));
        out[k] = n.ans.of(&n.last.of(&y))[0];
    }
}

#[cfg(test)]
mod tests {
    use super::{D, H, LOOK, weigh};

    #[test]
    fn the_file_has_exactly_the_weights() {
        let lin = |i: usize, o: usize| i * o + o;
        let all = lin(LOOK, D) + 4 * D + lin(D, 3 * D) + lin(D, D) + lin(D, 2 * D) + lin(2 * D, D) + 2 * D + lin(D, 1);
        assert_eq!((include_bytes!("sides.bin").len(), D % H), (4 * all, 0));
    }

    #[test]
    fn the_order_of_the_ways_does_not_matter() {
        let sees: Vec<[f32; LOOK]> = (0..4).map(|k| std::array::from_fn(|i| ((k * 7 + i * 3) % 5) as f32 / 5.0 - 0.3)).collect();
        let turned: Vec<_> = sees.iter().rev().copied().collect();
        let (mut a, mut b) = ([0.0; 4], [0.0; 4]);
        weigh(&sees, &mut a);
        weigh(&turned, &mut b);
        b.reverse();
        assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-4), "{a:?} {b:?}");
    }
}
