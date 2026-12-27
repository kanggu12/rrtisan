//! What goes over the pipe between the program and its helper. Both are of the same build, so numbers go over as they lie in memory.

use std::io::{self, Read, Write};

/// Four boxes of the tree side by side, by axis and then by box. In a box are other boxes, or `n` numbers of parts.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Four {
    pub lo: [[f32; 4]; 4],
    pub hi: [[f32; 4]; 4],
    pub to: [u32; 4],
    pub n: [u32; 4],
}

/// A convex part of an obstacle: the ball around it, its velocity, when it is there, and where its faces are.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Part {
    pub c: [f64; 3],
    pub r: f64,
    pub u: [f64; 3],
    pub t0: f64,
    pub t1: f64,
    pub from: u32,
    pub n: u32,
}

/// The plane of a face, and 1 if it moves out when the body grows.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Face {
    pub n: [f64; 3],
    pub d: f64,
    pub hard: f64,
}

/// A map. Places have the time as their fourth number.
#[derive(Clone, Debug, Default)]
pub struct Map {
    pub dim: u32,
    pub moving: bool,
    pub lo: [f64; 4],
    pub hi: [f64; 4],
    pub start: [f64; 4],
    pub goal: [f64; 4],
    /// The limit of the speed, and how far a line stays away from the parts.
    pub vmax: f64,
    pub grow: f64,
    pub tree: Vec<Four>,
    pub order: Vec<u32>,
    pub parts: Vec<Part>,
    pub faces: Vec<Face>,
}

/// One round: a graph of so many random states.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub samples: u32,
    pub seed: u64,
    /// Only paths that cost less are of use.
    pub best: f64,
    /// A state looks this far if it is alone, and by the usual rule less far among many. A second counts as `pace` there.
    pub reach: f64,
    pub pace: f64,
    /// The round may take so many milliseconds.
    pub left: f64,
}

/// What has come of a round.
#[derive(Clone, Debug, Default)]
pub struct Got {
    /// States that were free, and lines between them that were checked.
    pub states: u32,
    pub lines: u64,
    /// Whether the round came to its end: not if the time was over or the memory full.
    pub done: bool,
    pub full: bool,
    pub ms: f64,
    /// The best path from the start to the goal, or nothing.
    pub path: Vec<[f32; 4]>,
}

/// Numbers that may be sent as they are: no holes, and every pattern of bits is one.
pub(crate) trait Plain: Copy + Default {}
impl Plain for u32 {}
impl Plain for u64 {}
impl Plain for f64 {}
impl Plain for [f32; 4] {}
impl Plain for [[f32; 4]; 2] {}
impl Plain for [f64; 4] {}
impl Plain for Four {}
impl Plain for Part {}
impl Plain for Face {}

pub(crate) fn bytes<T: Plain>(x: &[T]) -> &[u8] {
    // SAFETY: a `Plain` type has no holes, and any byte is a valid `u8`.
    unsafe { std::slice::from_raw_parts(x.as_ptr().cast(), size_of_val(x)) }
}

pub(crate) fn bytes_mut<T: Plain>(x: &mut [T]) -> &mut [u8] {
    // SAFETY: as above, and a `Plain` type takes any pattern of bits.
    unsafe { std::slice::from_raw_parts_mut(x.as_mut_ptr().cast(), size_of_val(x)) }
}

pub(crate) fn put<T: Plain>(w: &mut impl Write, x: T) -> io::Result<()> {
    w.write_all(bytes(&[x]))
}

pub(crate) fn get<T: Plain>(r: &mut impl Read) -> io::Result<T> {
    let mut x = [T::default()];
    r.read_exact(bytes_mut(&mut x))?;
    Ok(x[0])
}

pub(crate) fn put_all<T: Plain>(w: &mut impl Write, x: &[T]) -> io::Result<()> {
    put(w, x.len() as u64)?;
    w.write_all(bytes(x))
}

pub(crate) fn get_all<T: Plain>(r: &mut impl Read) -> io::Result<Vec<T>> {
    let n = get::<u64>(r)? as usize;
    if n > 1 << 28 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "a list without an end"));
    }
    let mut x = vec![T::default(); n];
    r.read_exact(bytes_mut(&mut x))?;
    Ok(x)
}

impl Map {
    pub(crate) fn send(&self, w: &mut impl Write) -> io::Result<()> {
        put(w, self.dim)?;
        put(w, self.moving as u32)?;
        for x in [self.lo, self.hi, self.start, self.goal, [self.vmax, self.grow, 0.0, 0.0]] {
            put(w, x)?;
        }
        put_all(w, &self.tree)?;
        put_all(w, &self.order)?;
        put_all(w, &self.parts)?;
        put_all(w, &self.faces)
    }

    pub(crate) fn receive(r: &mut impl Read) -> io::Result<Map> {
        let (dim, moving) = (get::<u32>(r)?, get::<u32>(r)? != 0);
        let mut x = [[0.0; 4]; 5];
        for x in &mut x {
            *x = get(r)?;
        }
        let [lo, hi, start, goal, [vmax, grow, _, _]] = x;
        Ok(Map { dim, moving, lo, hi, start, goal, vmax, grow, tree: get_all(r)?, order: get_all(r)?, parts: get_all(r)?, faces: get_all(r)? })
    }
}

impl Ask {
    pub(crate) fn send(&self, w: &mut impl Write) -> io::Result<()> {
        put(w, self.samples as u64)?;
        put(w, self.seed)?;
        put(w, [self.best, self.reach, self.pace, self.left])
    }

    pub(crate) fn receive(r: &mut impl Read) -> io::Result<Ask> {
        let (samples, seed, [best, reach, pace, left]) = (get::<u64>(r)? as u32, get(r)?, get(r)?);
        Ok(Ask { samples, seed, best, reach, pace, left })
    }
}

impl Got {
    pub(crate) fn send(&self, w: &mut impl Write) -> io::Result<()> {
        put(w, self.states)?;
        put(w, self.done as u32 | (self.full as u32) << 1)?;
        put(w, self.lines)?;
        put(w, self.ms)?;
        put_all(w, &self.path)
    }

    pub(crate) fn receive(r: &mut impl Read) -> io::Result<Got> {
        let (states, how, lines, ms) = (get(r)?, get::<u32>(r)?, get(r)?, get(r)?);
        Ok(Got { states, lines, done: how & 1 != 0, full: how & 2 != 0, ms, path: get_all(r)? })
    }
}

/// What a question begins with. The last one ends the round that is in the making.
pub(crate) const MAP: u32 = 1;
pub(crate) const ROUND: u32 = 2;
pub(crate) const LINES: u32 = 3;
pub(crate) const STOP: u32 = 4;

/// What the helper says. The name of the card comes first, then that all is ready, and then one answer to every question. After an error
/// it ends, for nothing that is on the card can be trusted.
#[derive(Debug)]
pub(crate) enum Answer {
    Name(String),
    Good,
    Got(Got),
    Free(Vec<u32>),
}

impl Answer {
    pub(crate) fn send(a: &Result<Answer, String>, w: &mut impl Write) -> io::Result<()> {
        match a {
            Err(e) => put(w, 0u32).and_then(|()| put_text(w, e)),
            Ok(Answer::Name(n)) => put(w, 1u32).and_then(|()| put_text(w, n)),
            Ok(Answer::Good) => put(w, 2u32),
            Ok(Answer::Got(g)) => put(w, 3u32).and_then(|()| g.send(w)),
            Ok(Answer::Free(x)) => put(w, 4u32).and_then(|()| put_all(w, x)),
        }?;
        w.flush()
    }

    pub(crate) fn receive(r: &mut impl Read) -> io::Result<Result<Answer, String>> {
        Ok(Ok(match get::<u32>(r)? {
            0 => return Ok(Err(get_text(r)?)),
            1 => Answer::Name(get_text(r)?),
            2 => Answer::Good,
            3 => Answer::Got(Got::receive(r)?),
            4 => Answer::Free(get_all(r)?),
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "no such answer")),
        }))
    }
}

fn put_text(w: &mut impl Write, s: &str) -> io::Result<()> {
    put(w, s.len() as u64)?;
    w.write_all(s.as_bytes())
}

fn get_text(r: &mut impl Read) -> io::Result<String> {
    let mut b = vec![0; get::<u64>(r)?.min(1 << 16) as usize];
    r.read_exact(&mut b)?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sent_arrives() {
        let m = Map {
            dim: 3,
            moving: true,
            lo: [1.0, 2.0, 3.0, 0.0],
            goal: [0.5; 4],
            vmax: f64::INFINITY,
            grow: 0.25,
            tree: vec![Four { to: [7; 4], ..Four::default() }; 3],
            order: vec![4, 5, 6],
            parts: vec![Part { r: 2.5, from: 9, ..Part::default() }],
            ..Map::default()
        };
        let mut b = Vec::new();
        m.send(&mut b).unwrap();
        let r = Map::receive(&mut b.as_slice()).unwrap();
        // Every field, by its name.
        assert_eq!(format!("{r:?}"), format!("{m:?}"));

        let ask = Ask { samples: 9, seed: u64::MAX, best: f64::INFINITY, reach: 2.0, pace: 3.0, left: 4.0 };
        let mut b = Vec::new();
        ask.send(&mut b).unwrap();
        assert_eq!(format!("{:?}", Ask::receive(&mut b.as_slice()).unwrap()), format!("{ask:?}"));

        let got = Got { states: 3, lines: 1 << 40, done: true, full: false, ms: 1.5, path: vec![[1.0; 4], [2.0; 4]] };
        for a in [Err("broken".into()), Ok(Answer::Name("card".into())), Ok(Answer::Good), Ok(Answer::Got(got)), Ok(Answer::Free(vec![0, 1, 1]))] {
            let mut b = Vec::new();
            Answer::send(&a, &mut b).unwrap();
            assert_eq!(format!("{:?}", Answer::receive(&mut b.as_slice()).unwrap()), format!("{a:?}"));
            // A pipe that breaks off in the middle is an error.
            assert!(Answer::receive(&mut &b[..b.len() - 1]).is_err());
        }
    }
}
