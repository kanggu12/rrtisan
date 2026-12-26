//! Flat polygons: union, growth by a radius, and the cut into convex parts.
//!
//! Everywhere in this file the solid lies to the left of a ring's edges: outer rings run counterclockwise and
//! the rings of holes clockwise.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::overlay::FloatOverlay;
use std::collections::HashMap;

pub type P2 = [f64; 2];

/// How far a convex part reaches across the seam to the next one, so that no path slips through between them.
pub const SEAM: f64 = 1e-7;

/// An outer ring and the holes in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Region {
    pub outer: Vec<P2>,
    pub holes: Vec<Vec<P2>>,
}

/// Half-plane `n · x <= d`; `seam` marks the cut to a neighboring part, which is no border of the solid.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub n: P2,
    pub d: f64,
    pub seam: bool,
}

#[inline]
fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

#[inline]
fn dot(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Positive if `c` lies to the left of the line from `a` to `b`.
#[inline]
pub fn turn(a: P2, b: P2, c: P2) -> f64 {
    let (u, v) = (sub(b, a), sub(c, a));
    u[0] * v[1] - u[1] * v[0]
}

fn unit(a: P2) -> P2 {
    let l = dot(a, a).sqrt();
    if l > 0.0 { [a[0] / l, a[1] / l] } else { [0.0, 0.0] }
}

pub fn area(r: &[P2]) -> f64 {
    // Seen from the first corner: the products of large coordinates would swallow the area of a small ring.
    r.iter().skip(1).zip(r.iter().skip(2)).map(|(&a, &b)| turn(r[0], a, b)).sum::<f64>() / 2.0
}

/// Outward normal of the edge from `a` to `b`.
fn normal(a: P2, b: P2) -> P2 {
    let d = unit(sub(b, a));
    [d[1], -d[0]]
}

/// The ring without repeated corners and without corners that do not turn, in the given sense of rotation.
fn tidy(r: &[P2], left: bool) -> Vec<P2> {
    let mut p: Vec<P2> = r.to_vec();
    loop {
        let n = p.len();
        if n < 3 {
            return Vec::new();
        }
        // One at a time: taking one out may make its neighbor straight.
        let flat = (0..n).find(|&i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let long = dot(sub(c, a), sub(c, a)).sqrt();
            sub(a, b) == [0.0, 0.0] || turn(a, b, c).abs() <= 1e-12 * long.max(1e-9) * dot(sub(b, a), sub(b, a)).sqrt()
        });
        match flat {
            Some(i) => p.remove(i),
            None => break,
        };
    }
    if (area(&p) > 0.0) != left {
        p.reverse();
    }
    p
}

impl Region {
    /// A region from rings as people write them: any sense of rotation, with superfluous corners.
    pub fn new(outer: &[P2], holes: &[Vec<P2>]) -> Option<Region> {
        let outer = tidy(outer, true);
        let holes = holes.iter().map(|h| tidy(h, false)).filter(|h| h.len() > 2).collect();
        (outer.len() > 2).then_some(Region { outer, holes })
    }

    pub fn rings(&self) -> impl Iterator<Item = &Vec<P2>> {
        std::iter::once(&self.outer).chain(&self.holes)
    }

    /// Whether the point is in the solid; on the border either answer is possible.
    pub fn contains(&self, p: P2) -> bool {
        let mut odd = false;
        for r in self.rings() {
            for i in 0..r.len() {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                // The half-open test counts a corner on the ray once.
                if (a[1] > p[1]) != (b[1] > p[1]) && (turn(a, b, p) > 0.0) == (b[1] > a[1]) {
                    odd = !odd;
                }
            }
        }
        odd
    }

    /// Whether two edges of the same outline cross: such a drawing has no clear inside.
    pub fn crosses_itself(&self) -> bool {
        let mut e: Vec<(usize, usize, P2, P2)> =
            self.rings().enumerate().flat_map(|(k, r)| (0..r.len()).map(move |i| (k, i, r[i], r[(i + 1) % r.len()]))).collect();
        // From left to right, so that every edge meets only those that begin before it ends. A picture gives outlines with
        // tens of thousands of edges.
        let from = |e: &(usize, usize, P2, P2)| e.2[0].min(e.3[0]);
        e.sort_by(|x, y| from(x).total_cmp(&from(y)));
        for (x, one) in e.iter().enumerate() {
            let to = one.2[0].max(one.3[0]);
            for two in e[x + 1..].iter().take_while(|y| from(y) <= to) {
                let (&(k, i, a, b), &(l, j, c, d)) = if (one.0, one.1) < (two.0, two.1) { (one, two) } else { (two, one) };
                let n = if k == 0 { self.outer.len() } else { self.holes[k - 1].len() };
                // Edges that follow each other share a corner.
                if k == l && (j == i + 1 || (i == 0 && j == n - 1)) {
                    continue;
                }
                // Edges on one line pass the test of the sides wherever they are, so their boxes have to meet too.
                let meet = |k: usize| a[k].min(b[k]) <= c[k].max(d[k]) && c[k].min(d[k]) <= a[k].max(b[k]);
                if meet(0) && meet(1) && turn(a, b, c) * turn(a, b, d) <= 0.0 && turn(c, d, a) * turn(c, d, b) <= 0.0 {
                    return true;
                }
            }
        }
        false
    }

    pub fn is_convex(&self) -> bool {
        let r = &self.outer;
        let n = r.len();
        self.holes.is_empty() && (0..n).all(|i| turn(r[i], r[(i + 1) % n], r[(i + 2) % n]) >= 0.0)
    }

    /// All corners at which the solid is convex, with the normals of the edge before and after.
    pub fn corners(&self) -> Vec<(P2, P2, P2)> {
        let mut out = Vec::new();
        for r in self.rings() {
            let n = r.len();
            for i in 0..n {
                let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
                if turn(a, b, c) > 0.0 {
                    out.push((b, normal(a, b), normal(b, c)));
                }
            }
        }
        out
    }

    /// Convex parts that together cover the solid exactly, apart from the small overlap at the seams, each as its
    /// lines and its corners.
    pub fn parts(&self) -> Vec<(Vec<Line>, Vec<P2>)> {
        let (pts, next, prev) = self.linked();
        let mut polys = clip_ears(&pts, self.bridged(&pts));
        join_convex(&pts, &mut polys);
        polys
            .iter()
            .map(|f| {
                let n = f.len();
                let mut lines: Vec<Line> = Vec::new();
                let line = |a: usize, b: usize, seam: bool| {
                    let m = normal(pts[a], pts[b]);
                    Line { n: m, d: dot(m, pts[a]), seam }
                };
                for i in 0..n {
                    let (a, b) = (f[i], f[(i + 1) % n]);
                    lines.push(line(a, b, next[a] != b));
                }
                for i in 0..n {
                    let (a, v, b) = (f[(i + n - 1) % n], f[i], f[(i + 1) % n]);
                    let seam = next[a] != v || next[v] != b;
                    // Where a seam ends at a convex corner, the overlap would poke out of the solid. The two
                    // borders that meet there hold it back; the part lies on their inner side anyway.
                    if seam && turn(pts[prev[v]], pts[v], pts[next[v]]) > 0.0 {
                        for (x, y) in [(prev[v], v), (v, next[v])] {
                            if !(0..n).any(|k| f[k] == x && f[(k + 1) % n] == y) {
                                lines.push(line(x, y, false));
                            }
                        }
                    }
                }
                (lines, f.iter().map(|&v| pts[v]).collect())
            })
            .collect()
    }

    /// All corners in one list, each with the one after and before it on its ring.
    fn linked(&self) -> (Vec<P2>, Vec<usize>, Vec<usize>) {
        let (mut pts, mut next, mut prev) = (Vec::new(), Vec::new(), Vec::new());
        for r in self.rings() {
            let (o, n) = (pts.len(), r.len());
            pts.extend(r);
            next.extend((0..n).map(|i| o + (i + 1) % n));
            prev.extend((0..n).map(|i| o + (i + n - 1) % n));
        }
        (pts, next, prev)
    }

    /// One ring through all corners: every hole is tied to the outside by a cut that is walked twice.
    fn bridged(&self, pts: &[P2]) -> Vec<usize> {
        let mut ring: Vec<usize> = (0..self.outer.len()).collect();
        let mut o = self.outer.len();
        let mut holes: Vec<Vec<usize>> = Vec::new();
        for h in &self.holes {
            holes.push((o..o + h.len()).collect());
            o += h.len();
        }
        let right = |h: &Vec<usize>| h.iter().copied().max_by(|&a, &b| pts[a][0].total_cmp(&pts[b][0])).unwrap();
        // From right to left, so that there always is a cut that passes no hole that is not tied yet.
        holes.sort_by(|a, b| pts[right(b)][0].total_cmp(&pts[right(a)][0]));
        for (k, h) in holes.iter().enumerate() {
            let m = right(h);
            // The nearest corner of the ring that is seen from the hole's rightmost one.
            let mut order: Vec<usize> = (0..ring.len()).collect();
            let far = |i: usize| dot(sub(pts[ring[i]], pts[m]), sub(pts[ring[i]], pts[m]));
            order.sort_by(|&a, &b| far(a).total_cmp(&far(b)));
            let clear = |i: usize| {
                let (a, b) = (pts[m], pts[ring[i]]);
                let n = ring.len();
                // Into the solid at the ring's corner, which decides between the two copies of a cut's end.
                let (p, q) = (pts[ring[(i + n - 1) % n]], pts[ring[(i + 1) % n]]);
                let wide = turn(p, b, q) <= 0.0;
                let into = if wide { turn(p, b, a) > 0.0 || turn(b, q, a) > 0.0 } else { turn(p, b, a) > 0.0 && turn(b, q, a) > 0.0 };
                let blocks =
                    |c: P2, d: P2| c != b && d != b && c != a && d != a && turn(a, b, c) * turn(a, b, d) <= 0.0 && turn(c, d, a) * turn(c, d, b) <= 0.0;
                let open = |g: &[usize]| (0..g.len()).all(|k| !blocks(pts[g[k]], pts[g[(k + 1) % g.len()]]));
                // The nearest corner can lie behind this hole or behind one that has its turn later.
                into && open(&ring) && holes[k..].iter().all(|g| open(g))
            };
            let i = order.iter().copied().find(|&i| clear(i)).unwrap_or(order[0]);
            let at = h.iter().position(|&x| x == m).unwrap();
            let mut tie: Vec<usize> = (0..=h.len()).map(|k| h[(at + k) % h.len()]).collect();
            tie.push(ring[i]);
            ring.splice(i + 1..i + 1, tie);
        }
        ring
    }

    /// The region grown by `r` on all sides, as straight edges around the exact rounded one. Growing may join
    /// arms of one region or close a gap, so the result can have other holes than the original.
    pub fn grown(&self, r: f64) -> Vec<Region> {
        if r <= 0.0 {
            return vec![self.clone()];
        }
        let mut rings: Vec<Vec<P2>> = Vec::new();
        for g in self.rings() {
            let n = g.len();
            let mut out = Vec::new();
            for i in 0..n {
                let (a, b, c) = (g[(i + n - 1) % n], g[i], g[(i + 1) % n]);
                let (n0, n1) = (normal(a, b), normal(b, c));
                if turn(a, b, c) > 0.0 {
                    round(b, n0, n1, r, &mut out);
                } else {
                    // Back through the corner: the small loop that this makes has the wrong sense and is dropped.
                    out.extend([[b[0] + n0[0] * r, b[1] + n0[1] * r], b, [b[0] + n1[0] * r, b[1] + n1[1] * r]]);
                }
            }
            rings.push(out);
        }
        combine(&rings, &[], OverlayRule::Subject, FillRule::Positive)
    }
}

/// How far a corner of a grown outline may stand out, as a multiple of the radius that it goes around. A right angle
/// gets two corners. Finer ones cost planners time and shorten paths by less than a thousandth.
const BLUNT: f64 = 1.1;

/// Corners of straight edges around the arc from normal `n0` to `n1`: one if the turn is mild, more if a single
/// corner would stand out by more than `BLUNT` allows.
fn round(b: P2, n0: P2, n1: P2, r: f64, out: &mut Vec<P2>) {
    let mut m = unit([n0[0] + n1[0], n0[1] + n1[1]]);
    if m == [0.0, 0.0] {
        // A full turn: straight on.
        m = [-n0[1], n0[0]];
    }
    let c = dot(m, n0);
    if c * BLUNT > 1.0 {
        out.push([b[0] + m[0] * r / c, b[1] + m[1] * r / c]);
    } else {
        round(b, n0, m, r, out);
        round(b, m, n1, r, out);
    }
}

fn combine(a: &[Vec<P2>], b: &[Vec<P2>], how: OverlayRule, fill: FillRule) -> Vec<Region> {
    let mut o = FloatOverlay::<P2, i64>::from_subj_and_clip(&a.to_vec(), &b.to_vec());
    o.overlay(how, fill)
        .into_iter()
        .filter_map(|s| {
            let mut c = s.into_iter();
            Region::new(&c.next()?, &c.collect::<Vec<_>>())
        })
        .collect()
}

/// All regions as one drawing, without overlaps.
pub fn union(all: &[Region]) -> Vec<Region> {
    let rings: Vec<Vec<P2>> = all.iter().flat_map(|r| r.rings().cloned()).collect();
    apart(combine(&rings, &[], OverlayRule::Subject, FillRule::Positive))
}

/// The solid that outlines enclose together: counterclockwise ones add their inside, clockwise ones take it away. What
/// stands in a hole of another is there as well.
pub fn enclosed(rings: &[Vec<P2>]) -> Vec<Region> {
    apart(combine(rings, &[], OverlayRule::Subject, FillRule::Positive))
}

/// The regions that an outline encloses if it crosses itself: a place is inside if a line from there to far away meets
/// the outline an odd number of times. That is how a star drawn in one stroke gets a hole in its middle.
pub fn untangle(r: &Region) -> Vec<Region> {
    apart(combine(std::slice::from_ref(&r.outer), &r.holes, OverlayRule::Difference, FillRule::EvenOdd))
}

/// What is left of `a` when `b` is taken away, and what both have in common.
pub fn split(a: &[Region], b: &[Region]) -> [Vec<Region>; 2] {
    let rings = |v: &[Region]| v.iter().flat_map(|r| r.rings().cloned()).collect::<Vec<_>>();
    let (a, b) = (rings(a), rings(b));
    [OverlayRule::Difference, OverlayRule::Intersect].map(|how| apart(combine(&a, &b, how, FillRule::Positive)))
}

/// The same regions, open where an outline touches itself or a hole in a single point. The solid has no width there, and
/// what goes around such an outline could not tell its two sides apart.
fn apart(all: Vec<Region>) -> Vec<Region> {
    all.into_iter().flat_map(|r| if r.crosses_itself() { open(&r) } else { vec![r] }).collect()
}

/// Takes a tiny square out of a region at every point in which it touches itself.
fn open(r: &Region) -> Vec<Region> {
    let first = r.outer[0];
    let size = r.outer.iter().fold(0.0, |m: f64, p| m.max((p[0] - first[0]).abs()).max((p[1] - first[1]).abs()));
    // Half a side of the square: far less than anyone can see, and enough to stay open where the page rounds corners to a
    // ten-thousandth of a body.
    let h = size * 2e-4;
    // Ring and number of the corner in which an edge begins, that in which it ends, and both corners.
    let edges: Vec<(usize, usize, usize, P2, P2)> = r
        .rings()
        .enumerate()
        .flat_map(|(k, g)| {
            (0..g.len()).map(move |i| {
                let j = (i + 1) % g.len();
                (k, i, j, g[i], g[j])
            })
        })
        .collect();
    // The edges by the strips of the drawing that they pass, for outlines with many.
    let strips = (edges.len() as f64).sqrt().ceil() as usize;
    let left = r.outer.iter().fold(f64::INFINITY, |m, p| m.min(p[0]));
    let strip = |x: f64| ((x - left) / (2.0 * size).max(f64::MIN_POSITIVE) * strips as f64).max(0.0).min((strips - 1) as f64) as usize;
    let mut passing: Vec<Vec<usize>> = vec![Vec::new(); strips];
    for (n, &(_, _, _, a, b)) in edges.iter().enumerate() {
        let near = size * 1e-9;
        passing[strip(a[0].min(b[0]) - near)..=strip(a[0].max(b[0]) + near)].iter_mut().for_each(|s| s.push(n));
    }
    let mut cut: Vec<Vec<P2>> = Vec::new();
    for &(k, i, _, p, _) in &edges {
        // The two edges of the corner itself do not count.
        let touches = |&(l, from, to, a, b): &(usize, usize, usize, P2, P2)| !(k == l && (i == from || i == to)) && apart_by(p, a, b) < size * 1e-9;
        if passing[strip(p[0])].iter().any(|&n| touches(&edges[n])) {
            cut.push(vec![[p[0] - h, p[1] - h], [p[0] + h, p[1] - h], [p[0] + h, p[1] + h], [p[0] - h, p[1] + h]]);
        }
    }
    let rings: Vec<Vec<P2>> = r.rings().cloned().collect();
    combine(&rings, &cut, OverlayRule::Difference, FillRule::NonZero)
        .into_iter()
        .map(|g| {
            // The corners along the square become one again.
            let one = Region::new(&blend(&g.outer, 4.0 * h), &g.holes.iter().map(|x| blend(x, 4.0 * h)).collect::<Vec<_>>());
            one.filter(|x| !x.crosses_itself()).unwrap_or(g)
        })
        .collect()
}

/// The ring with every run of corners that lie within `near` of each other drawn together to their middle.
fn blend(g: &[P2], near: f64) -> Vec<P2> {
    let n = g.len();
    let close = |i: usize| {
        let d = sub(g[(i + 1) % n], g[i % n]);
        dot(d, d).sqrt() < near
    };
    // Begin after a gap, so that no run goes over the end of the list.
    let Some(first) = (0..n).find(|&i| !close(i)) else {
        return g.to_vec();
    };
    let mut out = Vec::new();
    let mut run: Vec<P2> = Vec::new();
    for i in first + 1..=first + n {
        run.push(g[i % n]);
        if !close(i) {
            let k = run.len() as f64;
            out.push([run.iter().map(|p| p[0]).sum::<f64>() / k, run.iter().map(|p| p[1]).sum::<f64>() / k]);
            run.clear();
        }
    }
    out
}

/// Distance of a point from an edge.
fn apart_by(p: P2, a: P2, b: P2) -> f64 {
    let (d, q) = (sub(b, a), sub(p, a));
    let s = (dot(q, d) / dot(d, d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    let v = [q[0] - d[0] * s, q[1] - d[1] * s];
    dot(v, v).sqrt()
}

/// Cuts a simple ring into triangles by taking off one corner after the other.
fn clip_ears(pts: &[P2], mut ring: Vec<usize>) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let ear = |ring: &[usize], i: usize| -> Option<f64> {
        let n = ring.len();
        let (a, b, c) = (pts[ring[(i + n - 1) % n]], pts[ring[i]], pts[ring[(i + 1) % n]]);
        let size = turn(a, b, c);
        if size <= 0.0 {
            return None;
        }
        // Prefer well-shaped triangles: the area against the longest side.
        let side = [sub(b, a), sub(c, b), sub(a, c)].iter().map(|&v| dot(v, v)).fold(0.0, f64::max);
        // No other corner in the triangle, nor on its border, where rounding can put one to either side; copies of its
        // own corners do not count.
        let hair = -1e-12 * side;
        let held = |p: P2| p != a && p != b && p != c && turn(a, b, p) >= hair && turn(b, c, p) >= hair && turn(c, a, p) >= hair;
        if ring.iter().any(|&k| held(pts[k])) {
            return None;
        }
        Some(size / side)
    };
    let all = |ring: &[usize]| -> Vec<Option<f64>> { (0..ring.len()).map(|i| ear(ring, i)).collect() };
    // What each corner is worth. Taking one off changes its two neighbors; that it can free others is noticed only
    // when no ear is left.
    let mut worth = all(&ring);
    let mut fresh = true;
    while ring.len() > 3 {
        let n = ring.len();
        let mut best: Option<(usize, f64)> = None;
        for (i, w) in worth.iter().enumerate() {
            if let Some(q) = *w
                && best.is_none_or(|b| q > b.1)
            {
                best = Some((i, q));
            }
        }
        let i = match best {
            Some((i, _)) => {
                out.push(vec![ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]);
                i
            }
            None if !fresh => {
                worth = all(&ring);
                fresh = true;
                continue;
            }
            // Only corners without area are left: take off the flattest.
            None => (0..n)
                .min_by(|&i, &j| {
                    let t = |i: usize| turn(pts[ring[(i + n - 1) % n]], pts[ring[i]], pts[ring[(i + 1) % n]]).abs();
                    t(i).total_cmp(&t(j))
                })
                .unwrap_or(0),
        };
        ring.remove(i);
        worth.remove(i);
        fresh = false;
        let n = ring.len();
        for k in [(i + n - 1) % n, i % n] {
            worth[k] = ear(&ring, k);
        }
    }
    if ring.len() == 3 && turn(pts[ring[0]], pts[ring[1]], pts[ring[2]]) > 0.0 {
        out.push(ring);
    }
    out
}

/// Joins neighbors as long as the result is convex (Hertel and Mehlhorn). At most four times the least number
/// of parts remain.
///
/// The angles at the two ends of an edge only grow when parts are joined. So an edge that could not be taken out once
/// never can be, and nobody has to go back to a part that is done.
fn join_convex(pts: &[P2], polys: &mut Vec<Vec<usize>>) {
    // Which part has an edge in this direction. No two have the same one.
    let mut owner: HashMap<(usize, usize), usize> = HashMap::new();
    let edges = |f: &[usize]| -> Vec<(usize, usize)> { (0..f.len()).map(|k| (f[k], f[(k + 1) % f.len()])).collect() };
    for (i, f) in polys.iter().enumerate() {
        owner.extend(edges(f).into_iter().map(|e| (e, i)));
    }
    let left = |a: usize, b: usize, c: usize| turn(pts[a], pts[b], pts[c]) > 0.0;
    for i in 0..polys.len() {
        let mut k = 0;
        while k < polys[i].len() {
            let f = &polys[i];
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            k += 1;
            // Those before this one have been through all their edges.
            let Some(&j) = owner.get(&(b, a)).filter(|&&j| j > i) else { continue };
            let g = &polys[j];
            let m = (0..g.len()).find(|&m| g[m] == b && g[(m + 1) % g.len()] == a).expect("the owner has the edge");
            // Around f from b to a, then around g from a to b. The corners at a and b decide; the others were convex.
            let n = f.len();
            if !left(f[(k + n - 2) % n], a, g[(m + 2) % g.len()]) || !left(g[(m + g.len() - 1) % g.len()], b, f[(k + 1) % n]) {
                continue;
            }
            let mut u: Vec<usize> = (0..n).map(|x| f[(k + x) % n]).collect();
            u.extend((2..g.len()).map(|x| g[(m + x) % g.len()]));
            let n = u.len();
            if !(0..n).all(|x| left(u[x], u[(x + 1) % n], u[(x + 2) % n])) {
                continue;
            }
            owner.remove(&(a, b));
            owner.remove(&(b, a));
            owner.extend(edges(&u).into_iter().map(|e| (e, i)));
            polys[i] = u;
            // It keeps its place in the list, without corners, until all are done.
            polys[j].clear();
            k = 0;
        }
    }
    polys.retain(|f| !f.is_empty());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    /// Whether the parts say the same about a point as the ring itself.
    fn agree(r: &Region, seed: u64) {
        let parts = r.parts();
        assert!(!parts.is_empty());
        let mut g = Rng::new(seed);
        let (lo, hi) = r.outer.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
        for _ in 0..4000 {
            let p = [g.range(lo[0] - 1.0, hi[0] + 1.0), g.range(lo[1] - 1.0, hi[1] + 1.0)];
            let slack = |l: &Line| if l.seam { SEAM } else { 0.0 };
            let inside = parts.iter().any(|(f, _)| f.iter().all(|l| dot(l.n, p) - l.d <= slack(l)));
            assert_eq!(inside, r.contains(p), "{p:?}");
        }
    }

    /// A star-shaped outline with corners in and out.
    fn star(g: &mut Rng, n: usize, c: P2, s: f64) -> Vec<P2> {
        (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                let r = s * g.range(0.3, 1.0);
                [c[0] + r * libm::cos(a), c[1] + r * libm::sin(a)]
            })
            .collect()
    }

    #[test]
    fn parts_cover_the_solid_and_nothing_else() {
        let mut g = Rng::new(2);
        for k in 0..60 {
            let r = Region::new(&star(&mut g, 5 + k, [40.0, -10.0], 30.0), &[]).unwrap();
            agree(&r, k as u64);
        }
        // A frame with two holes, one behind the other.
        let sq = |x: f64, y: f64, s: f64| vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
        agree(&Region::new(&sq(0.0, 0.0, 20.0), &[sq(2.0, 4.0, 5.0), sq(11.0, 5.0, 6.0)]).unwrap(), 7);
    }

    #[test]
    fn parts_go_around_many_holes() {
        // Coordinates on a coarse raster, as people draw them: corners in line, and holes that hide one another.
        let mut g = Rng::new(11);
        let mut most = 0;
        for k in 0..4000 {
            let outer = vec![[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]];
            // One hole at most in each of twelve fields, so that none touches another.
            let mut holes: Vec<Vec<P2>> = Vec::new();
            for f in 0..12 {
                if g.range(0.0, 1.0) < 0.6 {
                    let at = [5.0 + 10.0 * (f % 4) as f64, 5.0 + 10.0 * (f / 4) as f64];
                    let r: Vec<P2> = star(&mut g, 3 + k % 5, at, 4.5).iter().map(|p| [(p[0] * 2.0).round() / 2.0, (p[1] * 2.0).round() / 2.0]).collect();
                    let one = Region::new(&r, &[]);
                    if one.is_some_and(|r| !r.crosses_itself()) {
                        holes.push(r);
                    }
                }
            }
            most = most.max(holes.len());
            let whole = 1200.0 - holes.iter().map(|h| area(h).abs()).sum::<f64>();
            let r = Region::new(&outer, &holes).unwrap();
            let sum: f64 = r.parts().iter().map(|(_, p)| area(p)).sum();
            assert!((sum - whole).abs() < 1e-6, "{k}: {sum} of {whole}, {holes:?}");
        }
        assert!(most > 8);
    }

    /// The plain way: after every join from the beginning again.
    fn join_slowly(pts: &[P2], polys: &mut Vec<Vec<usize>>) {
        'again: loop {
            for i in 0..polys.len() {
                for k in 0..polys[i].len() {
                    let (a, b) = (polys[i][k], polys[i][(k + 1) % polys[i].len()]);
                    let twin = |g: &Vec<usize>| (0..g.len()).position(|m| g[m] == b && g[(m + 1) % g.len()] == a);
                    let Some((j, m)) = polys.iter().enumerate().skip(i + 1).find_map(|(j, g)| twin(g).map(|m| (j, m))) else {
                        continue;
                    };
                    let (f, g) = (&polys[i], &polys[j]);
                    // Around f from b to a, then around g from a to b.
                    let mut u: Vec<usize> = (0..f.len()).map(|x| f[(k + 1 + x) % f.len()]).collect();
                    u.extend((2..g.len()).map(|x| g[(m + x) % g.len()]));
                    let n = u.len();
                    if (0..n).all(|x| turn(pts[u[x]], pts[u[(x + 1) % n]], pts[u[(x + 2) % n]]) > 0.0) {
                        polys[i] = u;
                        polys.remove(j);
                        continue 'again;
                    }
                }
            }
            return;
        }
    }

    #[test]
    fn parts_are_joined_as_by_the_plain_way() {
        let mut g = Rng::new(5);
        let sq = |x: f64, y: f64, s: f64| vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
        let round = |n: usize| (0..n).map(|i| i as f64 / n as f64 * std::f64::consts::TAU).map(|a| [9.0 * a.cos(), 9.0 * a.sin()]).collect::<Vec<P2>>();
        let mut all: Vec<Region> = (0..200).map(|k| Region::new(&star(&mut g, 4 + k % 90, [0.0, 0.0], 30.0), &[]).unwrap()).collect();
        all.push(Region::new(&round(100), &[]).unwrap());
        all.push(Region::new(&round(60), &[sq(-3.0, -2.0, 2.0), sq(1.0, 1.0, 3.0)]).unwrap());
        all.push(Region::new(&sq(0.0, 0.0, 20.0), &[sq(2.0, 4.0, 5.0), sq(11.0, 5.0, 6.0)]).unwrap());
        for r in all {
            let (pts, ..) = r.linked();
            let mut fast = clip_ears(&pts, r.bridged(&pts));
            let mut plain = fast.clone();
            join_convex(&pts, &mut fast);
            join_slowly(&pts, &mut plain);
            assert_eq!(fast, plain);
        }
    }

    #[test]
    fn a_convex_outline_stays_in_one_piece() {
        let r = Region::new(&[[0.0, 0.0], [4.0, 0.0], [5.0, 3.0], [2.0, 5.0], [-1.0, 2.0]], &[]).unwrap();
        assert_eq!(r.parts().len(), 1);
        assert!(r.is_convex() && r.parts()[0].0.iter().all(|l| !l.seam));
    }

    #[test]
    fn growth_holds_every_disc_around_the_solid() {
        let mut g = Rng::new(4);
        for k in 0..30 {
            let r = Region::new(&star(&mut g, 7 + k, [0.0, 0.0], 20.0), &[]).unwrap();
            let big = r.grown(1.3);
            for i in 0..r.outer.len() {
                let (a, b) = (r.outer[i], r.outer[(i + 1) % r.outer.len()]);
                for _ in 0..40 {
                    let (s, d) = (g.unit(), g.ball(2).unit());
                    let p = [a[0] + (b[0] - a[0]) * s + d.x * 1.2999, a[1] + (b[1] - a[1]) * s + d.y * 1.2999];
                    assert!(big.iter().any(|q| q.contains(p)));
                }
            }
            // And not much more than that.
            assert!(big.iter().map(|q| area(&q.outer)).sum::<f64>() < area(&r.outer) + 1.3 * 1.5 * 40.0 * (7 + k) as f64);
        }
    }

    #[test]
    fn an_outline_that_crosses_itself_falls_into_plain_ones() {
        let ring = |p: &[P2]| Region::new(p, &[]).unwrap();
        // A bow tie is two triangles that touch in one point.
        let tie = untangle(&ring(&[[0., 0.], [4., 4.], [4., 0.], [0., 4.]]));
        assert_eq!(tie.len(), 2);
        assert!(tie.iter().all(|r| !r.crosses_itself() && (area(&r.outer) - 4.0).abs() < 1e-6));
        // A star in one stroke: its middle is met twice and is free.
        let star: Vec<P2> = (0..5).map(|i| f64::from(i) * 0.8 * std::f64::consts::PI).map(|a| [10.0 * a.sin(), 10.0 * a.cos()]).collect();
        let points = untangle(&ring(&star));
        assert!(points.iter().all(|r| !r.contains([0.0, 0.0])));
        assert!(points.iter().any(|r| r.contains([0.0, 8.0])));
        // A plain outline stays as it is.
        let plain = untangle(&ring(&[[0., 0.], [4., 0.], [4., 4.], [0., 4.]]));
        assert!(plain.len() == 1 && (area(&plain[0].outer) - 16.0).abs() < 1e-9);
    }

    #[test]
    fn what_comes_out_never_touches_itself() {
        let mut g = Rng::new(9);
        let mut opened = 0;
        for k in 0..3000 {
            // Corners on a coarse raster: many of them fall on other edges, and edges on one another.
            let raster = [6.0, 40.0, 1e6][k % 3];
            let p: Vec<P2> = (0..4 + k % 7).map(|_| [g.range(0.0, raster).floor() * 10.0, g.range(0.0, raster).floor() * 10.0]).collect();
            // A drawing that lies in one line has no inside at all.
            let Some(r) = Region::new(&p, &[]) else { continue };
            let all = untangle(&r);
            opened += usize::from(combine(std::slice::from_ref(&r.outer), &[], OverlayRule::Subject, FillRule::EvenOdd).iter().any(Region::crosses_itself));
            assert!(all.iter().all(|x| !x.crosses_itself()), "{p:?}");
            // The same places are inside, and the parts for the planners agree.
            for x in &all {
                agree(x, k as u64);
            }
            for _ in 0..50 {
                let q = [g.range(0.0, raster) * 10.0, g.range(0.0, raster) * 10.0];
                assert_eq!(all.iter().any(|x| x.contains(q)), r.contains(q), "{p:?} at {q:?}");
            }
        }
        // The case that this is about has to be among them.
        assert!(opened > 40, "{opened}");
    }

    #[test]
    fn a_union_can_enclose_a_hole() {
        let bar = |x: f64, y: f64, w: f64, h: f64| Region::new(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], &[]).unwrap();
        let u = union(&[bar(0., 0., 10., 2.), bar(0., 8., 10., 2.), bar(0., 0., 2., 10.), bar(8., 0., 2., 10.)]);
        assert_eq!((u.len(), u[0].holes.len()), (1, 1));
        assert!(!u[0].contains([5.0, 5.0]) && u[0].contains([1.0, 5.0]));
        agree(&u[0], 3);
        let [cut, common] = split(&[bar(0., 0., 10., 10.)], &[bar(4., -1., 2., 12.)]);
        assert!(common.len() == 1 && (area(&common[0].outer) - 20.0).abs() < 1e-9);
        assert_eq!(cut.len(), 2);
    }

    #[test]
    fn a_bow_tie_is_noticed() {
        let r = Region { outer: vec![[0., 0.], [4., 4.], [4., 0.], [0., 4.]], holes: vec![] };
        assert!(r.crosses_itself());
        assert!(!Region::new(&[[0., 0.], [4., 0.], [4., 4.], [0., 4.]], &[]).unwrap().crosses_itself());
    }
}
