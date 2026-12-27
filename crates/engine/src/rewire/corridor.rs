//! The best path in the corridor of a path: one convex problem, solved to its end.
//!
//! An obstacle is convex, so whoever is outside of it is beyond one of its faces. A choice of one face for every obstacle is a convex
//! piece of the free space, and there are finitely many of those pieces, which together make up all of it. A path that has some room
//! runs through a sequence of them, none of them twice once its loops are cut off: that is its corridor. The best path in a corridor is
//! the solution of a convex problem. As there are finitely many corridors, their best paths have finitely many costs. So a path that is
//! worse than the best one by less than the step from the least of these costs to the next leads to the best path itself, at once and
//! exactly. The other ways to rewire are quicker, but come to their end only in the limit.
//!
//! The problem is solved by an interior-point method. Its unknowns are the events at which the path goes over from one piece to the
//! next, each of them tied to its neighbors only, so a step costs no more than a few operations per obstacle and event.

use crate::map::world::World;
use crate::math::{Event, V3, ev, v3};
use std::cell::Cell;

/// An event in the units of the solver: place and time.
type Y = [f64; 4];

/// A square block of the equations.
type Block = [[f64; 4]; 4];

/// Events of a corridor beyond which it is given up.
const LONG: usize = 2000;

/// Steps of the solver at most.
const STEPS: usize = 300;

/// Faces nearer than this share of the map are in the problem from the beginning.
const NEAR: f64 = 0.03;

/// How much more the action counts from one balance to the next.
const MORE: f64 = 30.0;

/// What the solver aims at: the gap to the optimum, relative to the cost.
const GAP: f64 = 1e-10;

/// The free side of a face, `n . y >= b`.
#[derive(Clone, Copy, Debug)]
struct Wall {
    n: Y,
    b: f64,
}

#[inline(always)]
fn dot(a: &Y, b: &Y) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

fn between(a: &Y, b: &Y, k: f64) -> Y {
    std::array::from_fn(|i| a[i] + k * (b[i] - a[i]))
}

impl Wall {
    /// Distance from the face, positive on the free side.
    #[inline(always)]
    fn off(&self, y: &Y) -> f64 {
        dot(&self.n, y) - self.b
    }
}

/// The corridor of a path, in the units of the solver.
pub struct Corridor {
    /// First and last event of the path.
    ends: [Event; 2],
    size: f64,
    back: f64,
    /// The greatest speed.
    fast: f64,
    /// The faces of every obstacle that counts.
    bodies: Vec<Vec<Wall>>,
    /// The walls of the map.
    rim: Vec<Wall>,
    /// Events at which the path goes over from one piece to the next, with its ends.
    points: Vec<Y>,
    /// The face of every obstacle that each piece is beyond. With thousands of both, wide numbers would take a hundred megabytes.
    cells: Vec<Vec<u32>>,
}

impl Corridor {
    /// That of a path which must not touch anything. The times of `p` count, also on maps without motion. None if there is no room, or if
    /// it takes more than `most` looks at a face. How many it took is added to `work`.
    pub fn of(w: &World, p: &[Event], most: f64, work: &mut f64) -> Option<Corridor> {
        let ends = [p[0], *p.last()?];
        // Lengths and times of about one.
        let (size, back) = ((w.hi - w.lo).len(), ends[1].t);
        let path: Vec<Y> = p.iter().map(|e| [e.q.x / size, e.q.y / size, e.q.z / size, e.t / back]).collect();
        let bodies = walls(w, p, size, back);
        let (points, cells) = corridor(&path, &bodies, most, work)?;
        let n = |k: usize, s: f64| std::array::from_fn(|i| if i == k { s } else { 0.0 });
        let rim = (0..w.dim).flat_map(|k| [Wall { n: n(k, 1.0), b: w.lo[k] / size }, Wall { n: n(k, -1.0), b: -w.hi[k] / size }]).collect();
        let fast = if w.moving { w.vmax * back / size } else { f64::INFINITY };
        Some(Corridor { ends, size, back, fast, bodies, rim, points, cells })
    }

    /// About how often `best` will look at a face.
    pub fn work(&self) -> f64 {
        20.0 * (self.points.len() * (self.bodies.len() + 20)) as f64
    }

    /// Its best path, and how often it looked at a face. None if the numbers give out.
    pub fn best(&self, work: &mut f64) -> Option<Vec<Event>> {
        let y = self.solution(work)?;
        let from = |y: &Y| ev(v3(y[0] * self.size, y[1] * self.size, y[2] * self.size), y[3] * self.back);
        let mut out = vec![self.ends[0]];
        let mut a = y[0];
        for k in 1..y.len() - 1 {
            // Most events lie on a straight piece and are of no use any more.
            let (b, c) = (y[k], y[k + 1]);
            let turn: f64 = (0..3).map(|i| ((b[i] - a[i]) / (b[3] - a[3]) - (c[i] - b[i]) / (c[3] - b[3])).powi(2)).sum();
            if turn > 1e-18 {
                out.push(from(&b));
                a = b;
            }
        }
        out.push(self.ends[1]);
        Some(out)
    }

    fn solution(&self, work: &mut f64) -> Option<Vec<Y>> {
        // The faces that count for an event are those of the piece before it and of the piece after it. Hardly any of them is ever
        // touched. So at first there are only those that are near or change here, and those that the solution is beyond come in later:
        // a solution that is beyond none of them is that of the whole problem.
        let all = |k: usize| {
            let (a, b) = (&self.cells[k], &self.cells[k + 1]);
            let of = move |(j, f): (usize, &Vec<Wall>)| [Some((f[a[j] as usize], a[j] != b[j])), (a[j] != b[j]).then(|| (f[b[j] as usize], true))];
            self.bodies.iter().enumerate().flat_map(of).flatten().chain(self.rim.iter().map(|w| (*w, false)))
        };
        let inner = &self.points[1..self.points.len() - 1];
        let near = |(w, new): &(Wall, bool), y: &Y| *new || w.off(y) < NEAR;
        let mut rows: Vec<Vec<Wall>> = inner.iter().enumerate().map(|(k, y)| all(k).filter(|w| near(w, y)).map(|w| w.0).collect()).collect();
        loop {
            let y = solve(self.points.clone(), &rows, self.fast, work)?;
            let mut good = true;
            for (k, y) in y[1..y.len() - 1].iter().enumerate() {
                for (w, _) in all(k) {
                    *work += 1.0;
                    if w.off(y) <= 0.0 {
                        rows[k].push(w);
                        good = false;
                    }
                }
            }
            if good {
                return Some(y);
            }
        }
    }
}

/// The faces of every obstacle that a path as good as `p` can come near to.
fn walls(w: &World, p: &[Event], size: f64, back: f64) -> Vec<Vec<Wall>> {
    let (a, z) = (p[0], p[p.len() - 1]);
    let end = z.t;
    let act = |a: Event, b: Event| (b.q - a.q).len2() / (2.0 * (b.t - a.t));
    let mean = (z.q - a.q) / end;
    // Nothing that costs no more than `p` is ever farther from the straight motion than this.
    let room = (0.5 * end * (p.windows(2).map(|w| act(w[0], w[1])).sum::<f64>() - act(a, z)).max(0.0)).sqrt() * (1.0 + 1e-9);
    let mut out = Vec::new();
    for o in &w.parts {
        let (t0, t1) = (o.t0.max(0.0), o.t1.min(end));
        if t0 >= t1 {
            continue;
        }
        // The least distance of its ball from the straight motion.
        let (d, v): (V3, V3) = (o.c - a.q, o.u - mean);
        let t = if v.len2() > 0.0 { (-d.dot(v) / v.len2()).clamp(t0, t1) } else { t0 };
        if (d + v * t).len() > o.r + room {
            continue;
        }
        let mut b: Vec<Wall> = o
            .planes
            .iter()
            .filter(|h| w.dim == 3 || h.n.z.abs() < 0.5)
            .map(|h| Wall { n: [h.n.x, h.n.y, h.n.z, -h.n.dot(o.u) * back / size], b: h.d / size })
            .collect();
        // Before it is there and after it has gone.
        if o.t0 > 0.0 {
            b.push(Wall { n: [0.0, 0.0, 0.0, -1.0], b: -o.t0 / back });
        }
        if o.t1 < end {
            b.push(Wall { n: [0.0, 0.0, 0.0, 1.0], b: o.t1 / back });
        }
        out.push(b);
    }
    out
}

/// How long a path stays on the free side of a face from the event at `k` of its piece `i` on, counted in pieces.
fn stay(path: &[Y], f: &Wall, i: usize, k: f64, looks: &Cell<f64>) -> f64 {
    let mut a = f.off(&between(&path[i], &path[i + 1], k));
    let mut from = k;
    for j in i..path.len() - 1 {
        let b = f.off(&path[j + 1]);
        looks.set(looks.get() + 1.0);
        if b <= 0.0 {
            return j as f64 + from + (1.0 - from) * a / (a - b);
        }
        (a, from) = (b, 0.0);
    }
    path.len() as f64
}

/// Events of a path at which it goes over from one convex piece of the free space to the next, with its start and its end, and the
/// face of every obstacle that each piece is beyond.
#[allow(clippy::type_complexity)]
fn corridor(path: &[Y], bodies: &[Vec<Wall>], most: f64, work: &mut f64) -> Option<(Vec<Y>, Vec<Vec<u32>>)> {
    let looks = Cell::new(0.0);
    let out = pieces(path, bodies, most, &looks);
    *work += looks.get();
    out
}

#[allow(clippy::type_complexity)]
fn pieces(path: &[Y], bodies: &[Vec<Wall>], most: f64, looks: &Cell<f64>) -> Option<(Vec<Y>, Vec<Vec<u32>>)> {
    let last = path.len() - 1;
    // The face that the path stays beyond for the longest time.
    let pick = |j: usize, i: usize, k: f64| {
        let y = between(&path[i], &path[i + 1], k);
        let ways = bodies[j].iter().enumerate().filter(|(_, f)| f.off(&y) > 0.0);
        ways.map(|(n, f)| (stay(path, f, i, k, looks), n as u32)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1)
    };
    let mut cell: Vec<u32> = (0..bodies.len()).map(|j| pick(j, 0, 0.0)).collect::<Option<_>>()?;
    let (mut points, mut cells) = (vec![path[0]], vec![cell.clone()]);
    // Where the last event is.
    let (mut i, mut k) = (0usize, 0.0f64);
    loop {
        // The last time at which the path is in this piece. What lies between is a detour or straight already.
        let mut found = None;
        for s in (i..last).rev() {
            let (a, b) = (&path[s], &path[s + 1]);
            let (mut lo, mut hi) = (if s == i { k } else { 0.0 }, 1.0f64);
            let mut seen = 0;
            for (f, c) in bodies.iter().zip(&cell) {
                seen += 1;
                let (x, y) = (f[*c as usize].off(a), f[*c as usize].off(b));
                if x <= 0.0 && y <= 0.0 {
                    hi = -1.0;
                } else if y <= 0.0 {
                    hi = hi.min(x / (x - y));
                } else if x <= 0.0 {
                    lo = lo.max(x / (x - y));
                }
                if lo >= hi {
                    break;
                }
            }
            looks.set(looks.get() + seen as f64);
            if lo < hi {
                found = Some((s, lo, hi));
                break;
            }
        }
        let (s, mut lo, hi) = found?;
        if s == last - 1 && hi >= 1.0 {
            points.push(path[last]);
            return Some((points, cells));
        }
        // There it leaves some faces, and has others in their stead.
        let e = between(&path[s], &path[s + 1], hi);
        let mut change = false;
        for j in 0..bodies.len() {
            let f = &bodies[j][cell[j] as usize];
            if f.off(&e) <= 1e-12 {
                let n = pick(j, s, hi)?;
                let g = &bodies[j][n as usize];
                let (x, y) = (g.off(&path[s]), g.off(&e));
                if x <= 0.0 {
                    lo = lo.max(hi * x / (x - y));
                }
                change |= n != cell[j];
                cell[j] = n;
            }
        }
        // It goes over a little earlier, where it is on the free side of the old and of the new ones.
        let at = 0.5 * (lo + hi);
        looks.set(looks.get() + bodies.len() as f64);
        if !change || lo >= hi || cells.len() > LONG || looks.get() > most {
            return None;
        }
        points.push(between(&path[s], &path[s + 1], at));
        cells.push(cell.clone());
        (i, k) = (s, at);
    }
}

/// Least action over the events between the first and the last, each beyond its walls and none faster than `fast`.
///
/// Every wall, every limit of the speed and every duration gets a barrier, the logarithm of the room that is left. For a weight `t` of
/// the action there is one point at which action and barriers are in balance, and its action is above the least one by no more than the
/// number of barriers over `t`. Newton's method follows that point while `t` grows. An action weighed by `t` less the logarithm of its
/// duration is self-concordant, so this ends even where events come together, at which the action itself has no derivative.
fn solve(mut y: Vec<Y>, rows: &[Vec<Wall>], fast: f64, work: &mut f64) -> Option<Vec<Y>> {
    let n = y.len() - 2;
    if n == 0 {
        return Some(y);
    }
    let many = rows.iter().map(Vec::len).sum::<usize>() + (n + 1) * if fast.is_finite() { 3 } else { 1 };
    let total = |y: &[Y]| y.windows(2).map(|w| act(&w[0], &w[1])).sum::<f64>();
    // At first the barriers count about as much as the action.
    let mut t = many as f64 / total(&y);
    let mut now = height(&y, rows, fast, t)?;
    let (mut near, mut end) = (false, 0);
    // The last events that were in balance, and with what weight: that alone says how far from the least action they can be.
    let mut sure: Option<(Vec<Y>, f64)> = None;
    for _ in 0..STEPS {
        *work += many as f64;
        let (f, rhs) = steep(&y, rows, fast, t);
        // At the very end rounding can take away what holds the matrix up.
        let Some(f) = Tied::new(f.0, f.1) else { break };
        let d = f.solve(&rhs);
        // The decrement: what the step promises, whatever the units.
        let more: f64 = rhs.iter().zip(&d).map(|(a, b)| dot(a, b)).sum();
        if !more.is_finite() {
            break;
        }
        if more < 0.5 {
            // In balance, or near enough to go on.
            near = many as f64 <= GAP * t * total(&y);
            if near && (more < 1e-3 || end > 5) {
                break;
            }
            end += near as usize;
            if !near {
                sure = Some((y.clone(), t));
                t *= MORE;
                now = height(&y, rows, fast, t)?;
                continue;
            }
        }
        // As far as the walls let it, and then as far as it pays.
        let mut k = 1.0f64;
        for i in 0..n {
            for w in &rows[i] {
                let ds = dot(&w.n, &d[i]);
                if ds < 0.0 {
                    k = k.min(-0.99 * w.off(&y[i + 1]) / ds);
                }
            }
        }
        let mut good = false;
        for _ in 0..40 {
            let mut z = y.clone();
            (0..n).for_each(|i| (0..4).for_each(|a| z[i + 1][a] += k * d[i][a]));
            *work += 0.3 * many as f64;
            // Rounding alone can stand in the way of the last steps.
            if let Some(h) = height(&z, rows, fast, t).filter(|h| *h <= now - 0.1 * k * more) {
                (y, now, good) = (z, h, true);
                break;
            }
            k *= 0.5;
        }
        if !good {
            break;
        }
    }
    if near {
        return Some(y);
    }
    // It stopped before the end: what was in balance last may be near enough, and what came after it is taken if it is better.
    let (z, t) = sure?;
    (many as f64 <= 1e-8 * t * total(&z)).then(|| if total(&y) < total(&z) { y } else { z })
}

/// Action weighed by `t` and barriers of a point. None if it is beyond one.
fn height(y: &[Y], rows: &[Vec<Wall>], fast: f64, t: f64) -> Option<f64> {
    let mut sum = 0.0;
    for w in y.windows(2) {
        let dt = w[1][3] - w[0][3];
        if dt <= 0.0 {
            return None;
        }
        let e = act(&w[0], &w[1]);
        sum += t * e - libm::log(dt);
        if fast.is_finite() {
            let s = fast * fast * dt * dt - 2.0 * e * dt;
            if s <= 0.0 {
                return None;
            }
            sum -= libm::log(s);
        }
    }
    for (r, y) in rows.iter().zip(&y[1..]) {
        // The logarithm of a product costs one call for many walls.
        let mut all = 1.0f64;
        for w in r {
            let s = w.off(y);
            if s <= 0.0 {
                return None;
            }
            all *= s;
            if !(1e-200..1e200).contains(&all) {
                sum -= libm::log(all);
                all = 1.0;
            }
        }
        sum -= libm::log(all);
    }
    sum.is_finite().then_some(sum)
}

/// Second derivatives, a block for every event and one for each pair of neighbors, and the way down.
#[allow(clippy::type_complexity)]
fn steep(y: &[Y], rows: &[Vec<Wall>], fast: f64, t: f64) -> ((Vec<Block>, Vec<Block>), Vec<Y>) {
    let n = y.len() - 2;
    let mut diag: Vec<Block> = vec![[[0.0; 4]; 4]; n];
    let mut side: Vec<Block> = vec![[[0.0; 4]; 4]; n];
    let mut down = vec![[0.0; 4]; n];
    for i in 0..n {
        for w in &rows[i] {
            let k = 1.0 / w.off(&y[i + 1]);
            let v = w.n.map(|x| k * x);
            for a in 0..4 {
                for b in 0..=a {
                    diag[i][a][b] += v[a] * v[b];
                }
                down[i][a] += v[a];
            }
        }
        for a in 0..4 {
            for b in a + 1..4 {
                diag[i][a][b] = diag[i][b][a];
            }
        }
        // A flat map has no height.
        if diag[i][2][2] == 0.0 {
            diag[i][2][2] = 1.0;
        }
    }
    for i in 0..=n {
        let (g, h) = bend(&y[i], &y[i + 1]);
        let dt = y[i + 1][3] - y[i][3];
        let mut g = g.map(|x| t * x);
        let mut h = h.map(|r| r.map(|x| t * x));
        g[3] -= 1.0 / dt;
        h[3][3] += 1.0 / (dt * dt);
        if fast.is_finite() {
            let d: Y = std::array::from_fn(|a| y[i + 1][a] - y[i][a]);
            let v2 = fast * fast;
            let s = v2 * dt * dt - d[0] * d[0] - d[1] * d[1] - d[2] * d[2];
            // Of the room below the greatest speed.
            let e: Y = [-2.0 * d[0] / s, -2.0 * d[1] / s, -2.0 * d[2] / s, 2.0 * v2 * dt / s];
            for a in 0..4 {
                g[a] -= e[a];
                h[a][a] -= if a == 3 { 2.0 * v2 } else { -2.0 } / s;
                (0..4).for_each(|b| h[a][b] += e[a] * e[b]);
            }
        }
        for a in 0..4 {
            // It pulls at the event before it and at the one after it.
            if i > 0 {
                down[i - 1][a] += g[a];
            }
            if i < n {
                down[i][a] -= g[a];
            }
            for b in 0..4 {
                if i > 0 {
                    diag[i - 1][a][b] += h[a][b];
                }
                if i < n {
                    diag[i][a][b] += h[a][b];
                }
                if i > 0 && i < n {
                    side[i - 1][a][b] -= h[a][b];
                }
            }
        }
    }
    ((diag, side), down)
}

/// The action of a straight piece.
#[inline(always)]
fn act(a: &Y, b: &Y) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / (2.0 * (b[3] - a[3]))
}

/// First and second derivatives of the action of a straight piece by the difference of its ends.
#[inline(always)]
fn bend(a: &Y, b: &Y) -> (Y, Block) {
    let k = 1.0 / (b[3] - a[3]);
    let v = [(b[0] - a[0]) * k, (b[1] - a[1]) * k, (b[2] - a[2]) * k];
    let e = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let mut h = [[0.0; 4]; 4];
    for i in 0..3 {
        h[i][i] = k;
        h[i][3] = -k * v[i];
        h[3][i] = -k * v[i];
    }
    h[3][3] = k * e;
    ([v[0], v[1], v[2], -0.5 * e], h)
}

/// Equations in which each block is tied to its neighbors only, taken apart so that they can be solved for many right sides.
struct Tied {
    /// Triangular root of every block, freed of the one before it.
    root: Vec<Block>,
    /// What the event after it changes at each.
    link: Vec<Block>,
    side: Vec<Block>,
}

impl Tied {
    /// None if they are not positive definite.
    fn new(mut diag: Vec<Block>, side: Vec<Block>) -> Option<Tied> {
        let n = diag.len();
        let (mut all, mut link): (Vec<Block>, Vec<Block>) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            if i > 0 {
                // `side[i - 1]` ties the event before (rows) to this one (columns).
                let (c, x): (&Block, &Block) = (&side[i - 1], &link[i - 1]);
                for a in 0..4 {
                    for b in 0..4 {
                        diag[i][a][b] -= (0..4).map(|k| c[k][a] * x[k][b]).sum::<f64>();
                    }
                }
            }
            let l = root(&diag[i])?;
            let mut x = [[0.0; 4]; 4];
            if i + 1 < n {
                for b in 0..4 {
                    let c = under(&l, &std::array::from_fn(|a| side[i][a][b]));
                    (0..4).for_each(|a| x[a][b] = c[a]);
                }
            }
            all.push(l);
            link.push(x);
        }
        Some(Tied { root: all, link, side })
    }

    fn solve(&self, rhs: &[Y]) -> Vec<Y> {
        let n = self.root.len();
        let mut x = rhs.to_vec();
        for i in 0..n {
            if i > 0 {
                let before = x[i - 1];
                (0..4).for_each(|a| x[i][a] -= (0..4).map(|k| self.side[i - 1][k][a] * before[k]).sum::<f64>());
            }
            x[i] = under(&self.root[i], &x[i]);
        }
        for i in (0..n - 1).rev() {
            let next = x[i + 1];
            (0..4).for_each(|a| x[i][a] -= dot(&self.link[i][a], &next));
        }
        x
    }
}

/// The triangular root of a positive definite block.
fn root(m: &Block) -> Option<Block> {
    let mut l = [[0.0; 4]; 4];
    for a in 0..4 {
        for b in 0..=a {
            let s = m[a][b] - (0..b).map(|k| l[a][k] * l[b][k]).sum::<f64>();
            if a == b {
                if s.is_nan() || s <= 0.0 {
                    return None;
                }
                l[a][a] = s.sqrt();
            } else {
                l[a][b] = s / l[b][b];
            }
        }
    }
    Some(l)
}

/// Solves the equations of a block with its root.
fn under(l: &Block, r: &Y) -> Y {
    let mut x = *r;
    for a in 0..4 {
        x[a] = (x[a] - (0..a).map(|k| l[a][k] * x[k]).sum::<f64>()) / l[a][a];
    }
    for a in (0..4).rev() {
        x[a] = (x[a] - (a + 1..4).map(|k| l[k][a] * x[k]).sum::<f64>()) / l[a][a];
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::examples;
    use crate::map::random::random;
    use crate::map::scene::Scene;
    use crate::planner::{Settings, run};

    /// The path of a planner, with times as long as the ways where nothing moves, and its cost.
    fn path(map: &Scene, w: &World, id: &str, samples: usize, seed: u64) -> Option<(Vec<Event>, f64)> {
        let set = Settings { planner: id.into(), samples, seed, stop_at_goal: false, post: "none".into(), ..Default::default() };
        let r = run(map, w, &set, false, &|| 0.0, &|_, _| true).unwrap().0;
        let mut p = r.path.clone();
        if !w.moving {
            let mut t = 0.0;
            for k in 1..p.len() {
                t += (p[k].q - p[k - 1].q).len();
                p[k].t = t;
            }
        }
        Some((p, r.cost?))
    }

    /// Rounding must not take the answer away at the very end, as it did where blocks stand wall to wall.
    #[test]
    fn every_corridor_is_solved() {
        for name in ["cobbles-3d", "columns-3d", "pass-3d", "spiral-3d", "trap-3d", "city", "air-corridor"] {
            let map = Scene::read(&examples::text(name).unwrap()).unwrap();
            let w = World::new(&map).unwrap();
            for seed in 1..=5 {
                for id in ["bit-star", "rrt", "rrt-connect"] {
                    let Some((p, cost)) = path(&map, &w, id, 500, seed).filter(|p| p.0.len() > 2) else { continue };
                    let q = Corridor::of(&w, &p, f64::INFINITY, &mut 0.0).and_then(|c| c.best(&mut 0.0)).unwrap_or_else(|| panic!("{name} {id} {seed}"));
                    assert!(w.path_free(&q, -1e-9) && w.path_cost(&q) <= cost * (1.0 + 1e-12), "{name} {id} {seed}");
                }
            }
        }
    }

    #[test]
    fn a_loose_path_becomes_the_best_one_of_its_corridor() {
        let (mut seen, mut exact, mut worst) = (0, 0, 0.0f64);
        for (kind, moving) in [("clutter", 0.0), ("clutter", 0.6), ("traffic", 0.6), ("city", 0.0), ("city", 0.6)] {
            for seed in 1..=6 {
                let map = random(kind, seed, 30, moving).unwrap();
                let w = World::new(&map).unwrap();
                let best = path(&map, &w, "apex-rrt-star", 30_000, seed).unwrap().1;
                let Some((p, cost)) = path(&map, &w, "bit-star", 3000, seed).filter(|p| p.0.len() > 2) else { continue };
                let q = Corridor::of(&w, &p, f64::INFINITY, &mut 0.0).and_then(|c| c.best(&mut 0.0)).unwrap_or_else(|| panic!("{kind} {moving} {seed}"));
                let c = w.path_cost(&q);
                seen += 1;
                // Free by a hair's breadth, not worse, and not better than the best path.
                assert!(w.path_free(&q, -1e-9), "{kind} {moving} {seed}");
                assert!(c <= cost * (1.0 + 1e-12) && c >= best * (1.0 - 1e-7), "{kind} {moving} {seed}: {cost} {c} {best}");
                exact += (c <= best * (1.0 + 1e-7)) as usize;
                worst = worst.max(c / best - 1.0);
            }
        }
        println!("{exact} of {seen} exact, worst {:.3} %", worst * 100.0);
        assert!(seen > 20 && exact > 5 && worst < 0.02, "{exact} of {seen}, {worst}");
    }
}
