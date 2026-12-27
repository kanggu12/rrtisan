//! The helper: a process that has the card, holds a map on it, and answers one question after the other.

use crate::cuda::{Found, Gpu, Kernel, Ptr};
use crate::wire::*;
use std::ffi::{CStr, c_void};
use std::io::{self, BufReader, BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// The code for the card. `scripts/gpu.sh` makes it from `graph.cu`.
const CODE: &str = concat!(include_str!("graph.ptx"), "\0");

/// Launches of the search between two looks at whether it is done, and how often a thread looks for news in one of them: less often on
/// a large graph, where there is always enough to do.
const LAUNCHES: usize = 2;
const LOOKS: [i32; 2] = [128, 32];
const LARGE: u32 = 150_000;

/// More states than this are never asked for in one round.
pub const MOST: u32 = 4_000_000;

/// A path has no more states than this.
const LONG: usize = 1 << 16;

/// So many states of a path are joined with each other at once.
const PIECE: usize = 1024;

/// Numbers that a block of threads adds up.
const BLOCK: u32 = 2048;

/// The helper ends by itself after so long without a question.
pub const IDLE: Duration = Duration::from_secs(300);

/// Nobody wants the round any more that is in the making.
static OVER: AtomicBool = AtomicBool::new(false);

/// Lines that are checked at once at first, and the least and the most. Between two pieces the helper looks at the clock, so it chooses
/// them by how fast the card is.
const FIRST: u32 = 1 << 18;
const PIECES: (u32, u32) = (1 << 14, 1 << 23);

/// How long a piece should take, in milliseconds.
const PACE: f64 = 4.0;

/// There is room for a graph of so many states and lines from the start, for memory of the card is slow to get.
const STATES: usize = 1 << 16;
const EDGES: usize = 1 << 22;

/// A state as the card has it.
type State = [f32; 4];

/// What every kernel gets first. The same as `Net` in `graph.cu`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Net {
    grow: f64,
    tree: Ptr,
    order: Ptr,
    part: Ptr,
    face: Ptr,
    soft: Ptr,
    side: Ptr,
    seed: u64,
    dim: u32,
    moving: u32,
    vmax: f32,
    pace: f32,
    r: f32,
    best: f32,
    lo: [f32; 4],
    hi: [f32; 4],
    base: [f32; 4],
    start: State,
    goal: State,
    mid: [f32; 3],
    axes: [[f32; 3]; 3],
    half: [f32; 2],
    spare: f32,
    cell: [f32; 4],
    cells: [i32; 4],
}

/// A part in single precision, its faces as they are seen from its center, and how far those can be off.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Soft {
    c: [f32; 3],
    e: f32,
    u: [f32; 3],
    t0: f32,
    t1: f32,
    from: u32,
    n: u32,
}
impl Plain for Soft {}

/// Memory of the card that only ever grows.
#[derive(Default)]
struct Room {
    at: Ptr,
    bytes: usize,
}

impl Room {
    /// Room for so many things of a type. What was in it is lost when it grows.
    fn want(&mut self, g: &Gpu, n: usize, each: usize) -> Result<Ptr, String> {
        let bytes = n * each;
        if bytes > self.bytes {
            if self.at != 0 {
                // Something may still be running on it.
                g.wait()?;
                g.free(self.at);
                *self = Room::default();
            }
            let some = bytes + bytes / 4;
            self.at = g.alloc(some)?;
            self.bytes = some;
        }
        Ok(self.at)
    }
}

/// All the memory of a round, by what is in it.
#[derive(Default)]
struct Rooms {
    drawn: Room,
    states: Room,
    ends: Room,
    cells: Room,
    used: Room,
    many: Room,
    from: Room,
    news: Room,
    best: Room,
    lines: Room,
    to: Room,
    path: Room,
    skips: Room,
    /// Sums of blocks, and of blocks of blocks.
    sums: [[Room; 2]; 3],
}

struct Kernels {
    draw: Kernel,
    tally: Kernel,
    place: Kernel,
    count: Kernel,
    fill: Kernel,
    check: Kernel,
    link: Kernel,
    total: Kernel,
    sums: Kernel,
    relax: Kernel,
    trail: Kernel,
    skip: Kernel,
}

struct Desk {
    g: Gpu,
    k: Kernels,
    rooms: Rooms,
    /// The lists of the map, and a few numbers that the kernels write.
    map: [Room; 6],
    few: Ptr,
    net: Net,
    /// The ends of the way in double precision.
    ends: [[f64; 4]; 2],
    /// Lines that there is room for.
    most: usize,
    /// Lines in a piece.
    piece: u32,
}

/// Launches a kernel for `n` things, one per thread. All arguments are given as they are in the kernel.
macro_rules! run {
    ($s:expr, $k:ident, $n:expr, $($a:expr),+) => {{
        let mut args: Vec<*mut c_void> = Vec::new();
        run!(@ $s, $k, $n, args, $($a),+)
    }};
    // Every argument lives in a variable of its own until the call is over.
    (@ $s:expr, $k:ident, $n:expr, $args:ident, $a:expr $(, $b:expr)*) => {{
        let x = $a;
        $args.push(std::ptr::from_ref(&x).cast_mut().cast());
        run!(@ $s, $k, $n, $args $(, $b)*)
    }};
    (@ $s:expr, $k:ident, $n:expr, $args:ident) => {
        $s.g.launch($s.k.$k, ($n as u32).div_ceil(256).max(1), &mut $args)
    };
}

impl Desk {
    fn new(card: Found) -> Result<Desk, String> {
        let g = Gpu::new(card, CStr::from_bytes_with_nul(CODE.as_bytes()).map_err(|e| e.to_string())?)?;
        let k = Kernels {
            draw: g.kernel(c"draw")?,
            tally: g.kernel(c"tally")?,
            place: g.kernel(c"place")?,
            count: g.kernel(c"count")?,
            fill: g.kernel(c"fill")?,
            check: g.kernel(c"check")?,
            link: g.kernel(c"link")?,
            total: g.kernel(c"total")?,
            sums: g.kernel(c"sums")?,
            relax: g.kernel(c"relax")?,
            trail: g.kernel(c"trail")?,
            skip: g.kernel(c"skip")?,
        };
        let few = g.alloc(64)?;
        // The screen and other programs need room too. A line takes 16 bytes with its place among the neighbors.
        let most = (g.room()? / 2 / 16).min((1 << 31) - 1);
        let mut rooms = Rooms::default();
        if most > EDGES {
            for r in [&mut rooms.drawn, &mut rooms.states] {
                r.want(&g, STATES, size_of::<State>())?;
            }
            for r in [&mut rooms.ends, &mut rooms.best] {
                r.want(&g, STATES, 8)?;
            }
            for r in [&mut rooms.cells, &mut rooms.used, &mut rooms.many, &mut rooms.from, &mut rooms.news] {
                r.want(&g, 4 * STATES, 4)?;
            }
            rooms.lines.want(&g, EDGES, 8)?;
            rooms.to.want(&g, EDGES, 8)?;
        }
        Ok(Desk { g, k, rooms, map: Default::default(), few, net: Net::default(), ends: Default::default(), most, piece: FIRST })
    }

    /// Brings a map onto the card.
    fn take(&mut self, m: &Map) -> Result<(), String> {
        let g = &self.g;
        let far = (0..3).flat_map(|k| [m.lo[k].abs(), m.hi[k].abs()]).fold(1.0, f64::max);
        let mut side: Vec<[f32; 4]> = Vec::with_capacity(m.faces.len());
        let soft: Vec<Soft> = m
            .parts
            .iter()
            .map(|p| {
                // A place is rounded once in every sum and product that leads to the distance from a face: less than ten times by 2^-24
                // of the greatest number there. A part can be larger than the map, and lie far out of it.
                let most = |x: [f64; 3]| x.iter().fold(0.0, |a: f64, x| a.max(x.abs()));
                let s = Soft {
                    c: p.c.map(|x| x as f32),
                    e: (2e-6 * (far + most(p.u) * m.goal[3] + most(p.c) + p.r) + 1e-5 + m.grow) as f32,
                    u: p.u.map(|x| x as f32),
                    t0: p.t0 as f32,
                    t1: p.t1 as f32,
                    from: side.len() as u32,
                    n: p.n,
                };
                for f in &m.faces[p.from as usize..(p.from + p.n) as usize] {
                    // Seen from the center as single precision has it, so its rounding costs nothing.
                    let d = f.d - (0..3).map(|k| f.n[k] * s.c[k] as f64).sum::<f64>();
                    side.push([f.n[0] as f32, f.n[1] as f32, f.n[2] as f32, d as f32]);
                }
                s
            })
            .collect();
        let lists: [(&[u8], usize); 6] =
            [(bytes(&m.tree), 0), (bytes(&m.order), 1), (bytes(&m.parts), 2), (bytes(&m.faces), 3), (bytes(&soft), 4), (bytes(&side), 5)];
        for (b, i) in lists {
            let to = self.map[i].want(g, b.len(), 1)?;
            g.up(to, b)?;
        }
        let at = |i: usize| self.map[i].at;
        let few = |x: [f64; 4]| x.map(|x| x as f32);
        let (start, goal) = (few(m.start), few(m.goal));
        // The axis of the ellipsoid and two that are square to it.
        let way: Vec<f64> = (0..3).map(|k| m.goal[k] - m.start[k]).collect();
        let len = way.iter().map(|x| x * x).sum::<f64>().sqrt();
        let x = if len > 0.0 { [way[0] / len, way[1] / len, way[2] / len] } else { [1.0, 0.0, 0.0] };
        let flat = x[0].hypot(x[1]);
        let y = if flat > 1e-9 { [-x[1] / flat, x[0] / flat, 0.0] } else { [1.0, 0.0, 0.0] };
        let z = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
        self.ends = [m.start, m.goal];
        self.net = Net {
            grow: m.grow,
            tree: at(0),
            order: at(1),
            part: at(2),
            face: at(3),
            soft: at(4),
            side: at(5),
            dim: m.dim,
            moving: m.moving as u32,
            vmax: if m.vmax.is_finite() { m.vmax as f32 } else { f32::MAX },
            lo: few(m.lo),
            hi: few(m.hi),
            start,
            goal,
            mid: [0, 1, 2].map(|k| ((m.start[k] + m.goal[k]) / 2.0) as f32),
            axes: [x, y, z].map(|a| a.map(|x| x as f32)),
            ..Net::default()
        };
        Ok(())
    }

    fn number(&self, at: Ptr) -> Result<u32, String> {
        let mut x = [0u32];
        self.g.down(bytes_mut(&mut x), at)?;
        Ok(x[0])
    }

    /// Replaces every number of a list by the sum of all before it.
    fn scan(&mut self, a: Ptr, n: u32, out: Ptr, level: usize) -> Result<(), String> {
        let blocks = n.div_ceil(BLOCK);
        let mut base: Ptr = 0;
        if blocks > 1 {
            let own = self.rooms.sums[level][0].want(&self.g, blocks as usize, 4)?;
            base = self.rooms.sums[level][1].want(&self.g, blocks as usize, 4)?;
            run!(self, total, blocks * 256, a, n, own)?;
            self.scan(own, blocks, base, level + 1)?;
        }
        run!(self, sums, blocks * 256, a, n, base, out)
    }

    /// Makes a graph of random states and looks for the best path in it.
    fn round(&mut self, ask: &Ask) -> Result<Got, String> {
        let began = Instant::now();
        let ms = || began.elapsed().as_secs_f64() * 1e3;
        let late = || ms() >= ask.left || OVER.load(Relaxed);
        let mut got = Got::default();
        let few = self.few;
        // How the best cost is known here: never as more than it is.
        let best = if ask.best < f32::MAX as f64 { (ask.best * (1.0 - 1e-7)) as f32 } else { f32::INFINITY };
        let mut w = self.net;
        let [s, e] = self.ends;
        let far = (0..3).map(|k| (e[k] - s[k]).powi(2)).sum::<f64>();
        let dim = (w.dim + w.moving) as f64;
        w.seed = ask.seed;
        w.best = best;
        w.pace = if w.moving != 0 { ask.pace as f32 } else { 0.0 };
        if ask.best.is_finite() {
            w.half = [ask.best / 2.0, (ask.best * ask.best - far).max(0.0).sqrt() / 2.0].map(|x| x as f32);
            w.spare = (ask.best - far / (2.0 * e[3])).max(0.0) as f32;
        }

        // States that are free, after the start and the goal.
        let most = ask.samples.min(MOST);
        let drawn = self.rooms.drawn.want(&self.g, most as usize + 2, size_of::<State>())?;
        self.g.up(drawn, bytes(&[w.start, w.goal]))?;
        self.g.set(few, 2, 1)?;
        run!(self, draw, most, w, most, drawn, few)?;
        let n = self.number(few)?;
        got.states = n;

        // Where the states can be: around the way there, if a path is known. Without this all could be in a few cells of a large map.
        let mut hi = w.hi;
        w.base = w.lo;
        if best.is_finite() {
            for k in 0..3 {
                let (mid, wide) = if w.moving != 0 {
                    ((s[k] + e[k]) / 2.0, (e[k] - s[k]).abs() / 2.0 + (e[3] * w.spare as f64 / 2.0).sqrt())
                } else {
                    let [a, b, c] = [0, 1, 2].map(|i| w.axes[i][k] as f64);
                    let [long, thin] = w.half.map(|x| x as f64);
                    (w.mid[k] as f64, ((a * long).powi(2) + (b * b + c * c) * thin * thin).sqrt())
                };
                (w.base[k], hi[k]) = (w.lo[k].max((mid - wide) as f32), w.hi[k].min((mid + wide) as f32).max(w.lo[k]));
            }
        }
        // Cells as wide as a state looks, but not many more of them than states.
        w.r = (ask.reach * ((n.max(2) as f64).ln() / n as f64).powf(1.0 / dim)) as f32;
        let size = [0, 1, 2, 3].map(|k| (hi[k] - w.base[k]).max(0.0) as f64);
        let mut wide = w.r as f64 * 1.0001;
        loop {
            let cell = [wide, wide, wide, if w.moving != 0 { wide / w.pace as f64 } else { 1.0 }];
            let many = [0, 1, 2, 3].map(|k| (size[k] / cell[k]).floor() + 1.0);
            if many.iter().product::<f64>() <= 4.0 * n as f64 + 64.0 {
                w.cell = cell.map(|x| x as f32);
                w.cells = many.map(|x| x as i32);
                break;
            }
            wide *= 1.3;
        }
        let cells = w.cells.iter().map(|&x| x as u32).product::<u32>();
        let g = &self.g;
        let from = self.rooms.cells.want(g, cells as usize + 1, 4)?;
        let used = self.rooms.used.want(g, (cells.max(n)) as usize + 1, 4)?;
        let q = self.rooms.states.want(g, n as usize, size_of::<State>())?;
        let ends = self.rooms.ends.want(g, n as usize, 8)?;
        g.set(used, 0, cells as usize + 1)?;
        run!(self, tally, n, w, n, drawn, used)?;
        self.scan(used, cells + 1, from, 0)?;
        self.g.set(used, 0, cells as usize)?;
        run!(self, place, n, w, n, drawn, from, used, q, ends, few + 8)?;

        // The lines between neighbors.
        let many = self.rooms.many.want(&self.g, n as usize + 1, 4)?;
        let at = self.rooms.from.want(&self.g, n as usize + 1, 4)?;
        self.g.set(many, 0, n as usize + 1)?;
        self.g.set(few + 16, 0, 2)?;
        run!(self, count, n, w, n, q, ends, from, many, few + 16)?;
        self.scan(many, n + 1, at, 0)?;
        let mut lines = [0u64];
        self.g.down(bytes_mut(&mut lines), few + 16)?;
        if lines[0] > self.most as u64 {
            got.full = true;
            return Ok(got);
        }
        let lines = lines[0] as u32;
        if late() || lines == 0 {
            got.done = lines == 0;
            got.ms = ms();
            return Ok(got);
        }
        let line = self.rooms.lines.want(&self.g, lines as usize, 8)?;
        run!(self, fill, n, w, n, q, ends, from, at, line)?;
        self.g.set(many, 0, n as usize + 1)?;
        // Not all at once, so that nobody waits long for the end of the time.
        let mut a = 0;
        while a < lines {
            let (some, t) = ((lines - a).min(self.piece), Instant::now());
            run!(self, check, some, w, some, q, line + 8 * a as u64, many)?;
            (a, got.lines) = (a + some, got.lines + some as u64);
            if a < lines {
                self.g.wait()?;
                if late() {
                    got.ms = ms();
                    return Ok(got);
                }
                let took = t.elapsed().as_secs_f64() * 1e3;
                let next = if took < PACE / 2.0 {
                    some * 2
                } else if took > PACE * 2.0 {
                    some / 2
                } else {
                    some
                };
                self.piece = next.clamp(PIECES.0, PIECES.1);
            }
        }

        // The free ones, state by state.
        self.scan(many, n + 1, at, 0)?;
        let to = self.rooms.to.want(&self.g, lines as usize * if w.moving != 0 { 1 } else { 2 }, 4)?;
        self.g.set(used, 0, n as usize)?;
        run!(self, link, lines, w, lines, line, at, used, to)?;

        // The best path.
        let mut name = [0u32; 2];
        self.g.down(bytes_mut(&mut name), few + 8)?;
        let [start, goal] = name.map(|x| x as u64);
        let cost = self.rooms.best.want(&self.g, n as usize, 8)?;
        if !self.search(&w, n, [q, ends, at, to, cost], [start, goal], &late)? {
            got.ms = ms();
            return Ok(got);
        }
        let mut b = [0u64];
        self.g.down(bytes_mut(&mut b), cost + 8 * goal)?;
        if b[0] != alone(best) {
            let path = self.rooms.path.want(&self.g, LONG, size_of::<State>())?;
            run!(self, trail, 1, q, cost, goal as u32, LONG as u32, path, few)?;
            let mut p = vec![State::default(); self.number(few)? as usize];
            self.g.down(bytes_mut(&mut p), path)?;
            if p.len() < LONG {
                p.reverse();
                got.path = self.short(&w, p)?;
            }
        }
        got.done = true;
        got.ms = ms();
        Ok(got)
    }

    /// Which lines are free.
    fn free(&mut self, lines: &[[State; 2]]) -> Result<Vec<u32>, String> {
        let n = lines.len();
        // Each has two states of its own, and is counted at the first one.
        let q = self.rooms.states.want(&self.g, 2 * n, size_of::<State>())?;
        self.g.up(q, bytes(lines))?;
        let line = self.rooms.lines.want(&self.g, n, 8)?;
        self.g.up(line, bytes(&(0..2 * n as u32).collect::<Vec<_>>()))?;
        let many = self.rooms.many.want(&self.g, 2 * n, 4)?;
        self.g.set(many, 0, 2 * n)?;
        run!(self, check, n, self.net, n as u32, q, line, many)?;
        let mut x = vec![0u32; 2 * n];
        self.g.down(bytes_mut(&mut x), many)?;
        Ok(x.iter().step_by(2).copied().collect())
    }

    /// Searches from one state until nothing changes, or gives up when it is late.
    fn search(&mut self, w: &Net, n: u32, [q, ends, at, to, cost]: [Ptr; 5], [start, goal]: [u64; 2], late: &dyn Fn() -> bool) -> Result<bool, String> {
        let news = self.rooms.news.want(&self.g, n as usize, 4)?;
        self.g.set(cost, 0x7f7f_7f7f, 2 * n as usize)?;
        self.g.up(cost + 8 * start, bytes(&[alone(0.0)]))?;
        self.g.up(cost + 8 * goal, bytes(&[alone(w.best)]))?;
        self.g.set(news, 0, n as usize)?;
        self.g.set(news + 4 * start, 1, 1)?;
        let looks = LOOKS[(n > LARGE) as usize];
        loop {
            for k in 0..LAUNCHES {
                // Only the last one counts: if it had nothing to do, nobody has.
                if k + 1 == LAUNCHES {
                    self.g.set(self.few, 0, 1)?;
                }
                run!(self, relax, n, *w, n, q, ends, at, to, cost, news, goal as u32, looks, self.few)?;
            }
            if self.number(self.few)? == 0 {
                return Ok(true);
            }
            if late() {
                return Ok(false);
            }
        }
    }

    /// The best path that goes only through some states of this one. The path of a graph has a corner in every state, and most of them are
    /// not needed.
    fn short(&mut self, w: &Net, mut p: Vec<State>) -> Result<Vec<State>, String> {
        let path = self.rooms.path.want(&self.g, LONG, size_of::<State>())?;
        // One piece after the other where all pairs would be too many.
        let mut out = vec![p[0]];
        while p.len() > 1 {
            let m = p.len().min(PIECE);
            let rest = p.split_off(m - 1);
            p.push(rest[0]);
            let free = self.rooms.skips.want(&self.g, m * m, 1)?;
            self.g.up(path, bytes(&p))?;
            run!(self, skip, m * m, *w, m as u32, path, free)?;
            let mut good = vec![0u8; m * m];
            self.g.down(&mut good, free)?;
            // What it costs to get to each, and from which one.
            let mut best = vec![(0.0f64, 0usize); m];
            for j in 1..m {
                best[j] = (0..j)
                    .filter(|&i| good[i * m + j] != 0)
                    .map(|i| (best[i].0 + cost(w, p[i], p[j]), i))
                    .fold((f64::INFINITY, j - 1), |a, b| if b.0 < a.0 { b } else { a });
            }
            let mut way = vec![m - 1];
            while way[way.len() - 1] > 0 {
                way.push(best[way[way.len() - 1]].1);
            }
            out.extend(way.iter().rev().skip(1).map(|&k| p[k]));
            p = rest;
        }
        Ok(out)
    }
}

/// A cost in the upper half of the number, and nobody in the lower one.
fn alone(x: f32) -> u64 {
    (x.to_bits() as u64) << 32 | u32::MAX as u64
}

/// What the straight way costs: its length, or the kinetic action.
fn cost(w: &Net, a: State, b: State) -> f64 {
    let d = [0, 1, 2, 3].map(|k| b[k] as f64 - a[k] as f64);
    let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if w.moving == 0 { d2.sqrt() } else { d2 / (2.0 * d[3]) }
}

/// Answers questions from the standard input on the standard output, until the input ends or the card fails.
///
/// It also ends when nobody has asked for a while, for it takes memory of the card that others may need.
pub fn work() {
    let (to, asked) = channel();
    std::thread::spawn(move || hear(&mut BufReader::with_capacity(1 << 16, io::stdin().lock()), &to));
    // The other side has gone if this fails, so there is nobody to tell.
    let _ = serve(&asked, &mut BufWriter::with_capacity(1 << 16, io::stdout().lock()));
}

/// A question with all that belongs to it.
enum Asked {
    Map(Box<Map>),
    Round(Ask),
    Lines(Vec<[State; 2]>),
}

/// Reads the questions, also while the card is at work, so that a round can be ended.
fn hear(r: &mut impl io::Read, to: &Sender<Asked>) {
    let mut next = || -> io::Result<Asked> {
        loop {
            match get::<u32>(r)? {
                MAP => return Ok(Asked::Map(Box::new(Map::receive(r)?))),
                ROUND => {
                    let ask = Ask::receive(r)?;
                    // Whatever was said before this was about the last one.
                    OVER.store(false, Relaxed);
                    return Ok(Asked::Round(ask));
                }
                LINES => return Ok(Asked::Lines(get_all(r)?)),
                STOP => OVER.store(true, Relaxed),
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
    };
    while let Ok(x) = next() {
        if to.send(x).is_err() {
            return;
        }
    }
    // The other side has gone, and a round that is in the making is for nobody.
    OVER.store(true, Relaxed);
}

fn serve(asked: &Receiver<Asked>, w: &mut impl Write) -> io::Result<()> {
    let card = match Found::new() {
        Ok(c) => c,
        Err(e) => return Answer::send(&Err(e), w),
    };
    Answer::send(&Ok(Answer::Name(card.name.clone())), w)?;
    let mut desk = match Desk::new(card) {
        Ok(d) => d,
        Err(e) => return Answer::send(&Err(e), w),
    };
    Answer::send(&Ok(Answer::Good), w)?;
    while let Ok(x) = asked.recv_timeout(IDLE) {
        let a = match x {
            Asked::Map(m) => desk.take(&m).map(|()| Answer::Good),
            Asked::Round(ask) => match desk.round(&ask) {
                // Others use the card too. A smaller graph may still have room.
                Err(e) if e.contains("OUT_OF_MEMORY") => Ok(Answer::Got(Got { full: true, ..Got::default() })),
                r => r.map(Answer::Got),
            },
            Asked::Lines(x) => desk.free(&x).map(Answer::Free),
        };
        Answer::send(&a, w)?;
        if a.is_err() {
            break;
        }
    }
    Ok(())
}
