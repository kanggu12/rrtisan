//! The network that says which way around an obstacle to try first.
//!
//! Every way is a token of numbers that do not change if the map is turned, mirrored, scaled, or seen from a moving frame. The ways
//! attend to each other, and each gets a number: the greater, the more likely it is the side on which the best path passes.
//!
//! The weights come from `research/sides/sides.py`. Only sums, products and `libm` are used, so that a run is the same on every
//! machine.

use super::weave::LOOK;
use std::sync::OnceLock;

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

/// A number for each way; `out` gets as many as there are ways.
pub fn weigh(sees: &[[f32; LOOK]], out: &mut [f32]) -> bool {
    let Some(n) = net() else { return false };
    let m = sees.len();
    if m > MOST {
        return false;
    }
    let mut x = [[0.0f32; D]; MOST];
    let mut qkv = [[0.0f32; 3 * D]; MOST];
    for k in 0..m {
        x[k] = n.inp.of(&sees[k]);
        qkv[k] = n.qkv.of(&n.n1.of(&x[k]));
    }
    const S: usize = D / H;
    let scale = 1.0 / (S as f32).sqrt();
    for k in 0..m {
        let mut mixed = [0.0f32; D];
        for h in 0..H {
            let q = &qkv[k][h * S..(h + 1) * S];
            let mut a = [0.0f32; MOST];
            for j in 0..m {
                let key = &qkv[j][D + h * S..D + (h + 1) * S];
                a[j] = q.iter().zip(key).map(|(a, b)| a * b).sum::<f32>() * scale;
            }
            let top = a[..m].iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let mut sum = 0.0;
            for a in &mut a[..m] {
                *a = libm::expf(*a - top);
                sum += *a;
            }
            for j in 0..m {
                let v = &qkv[j][2 * D + h * S..2 * D + (h + 1) * S];
                let w = a[j] / sum;
                for (y, v) in mixed[h * S..(h + 1) * S].iter_mut().zip(v) {
                    *y += w * v;
                }
            }
        }
        let o = n.out.of(&mixed);
        let mut y = x[k];
        y.iter_mut().zip(&o).for_each(|(y, o)| *y += o);
        let mut u = n.up.of(&n.n2.of(&y));
        u.iter_mut().for_each(|v| *v = v.max(0.0));
        let o = n.down.of(&u);
        y.iter_mut().zip(&o).for_each(|(y, o)| *y += o);
        out[k] = n.ans.of(&n.last.of(&y))[0];
    }
    true
}
