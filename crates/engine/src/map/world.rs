//! The map prepared for planning: convex parts that move uniformly, their edges, and a tree of boxes.
//!
//! The vehicle is a point here. The obstacles are grown by its radius instead, as polytopes around the exact
//! rounded shape, so a path that is free here keeps at least the radius from every obstacle.

use crate::geometry::hull::{self, Plane, Poly};
use crate::geometry::polygon::{Region, SEAM};
use crate::map::scene::Scene;
use crate::math::{Box4, Event, V3, action, ev, v3};
use crate::rewire::exact::each;
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Bodies are taken this much larger while planning, so that rounding never puts a path inside one.
pub const MARGIN: f64 = 1e-6;
/// Depth to which a path that touches an obstacle may enter it by rounding.
pub const TOUCH: f64 = 6e-7;
/// Bodies that touch when each grows by this have no gap between them, only a seam.
pub const NEAR: f64 = 2e-6;

/// A straight edge of a body at which a path can bend.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub w: V3,
    /// Unit direction from `w`.
    pub e: V3,
    pub len: f64,
    /// Outward normals of the two faces that meet here.
    pub n: [V3; 2],
    /// Corners at both ends, `usize::MAX` where the edge was cut off by the border of the area.
    pub ends: [usize; 2],
    /// Numbers of the two faces within the body.
    pub f: [usize; 2],
}

/// One solid during one piece of uniform motion.
#[derive(Clone, Debug)]
pub struct Body {
    /// Position in the list of obstacles of the map.
    pub obstacle: usize,
    /// Velocity; the shape is stored where it would be at time zero.
    pub u: V3,
    pub t0: f64,
    pub t1: f64,
    pub parts: std::ops::Range<usize>,
    pub edges: Vec<Edge>,
    pub verts: Vec<V3>,
    /// Edges at every corner, in order around it.
    pub rings: Vec<Vec<usize>>,
    /// Corners of every face, in order around it.
    pub faces: Vec<Vec<V3>>,
    /// For a thin sheet that closes the seam between two bodies: these two, or the same one twice at the border.
    pub seam: Option<[usize; 2]>,
}

/// Convex piece of a body.
#[derive(Clone, Debug)]
pub struct Part {
    pub body: usize,
    pub u: V3,
    pub t0: f64,
    pub t1: f64,
    /// Ball around the piece.
    pub c: V3,
    pub r: f64,
    pub planes: Vec<Plane>,
    /// 1 for a face of the solid, 0 for the cut to the next piece, which must not open when bodies shrink.
    pub hard: Vec<f64>,
    /// Corners.
    pub pts: Vec<V3>,
}

/// A node of the tree while it is made.
struct Node {
    b: Box4,
    /// Children for an inner node, a range of `World::order` for a leaf.
    a: u32,
    z: u32,
    leaf: bool,
}

/// Four boxes of the tree side by side, for the processor compares four numbers as fast as one. They are in single precision, and
/// larger by more than that can be wrong.
struct Four {
    /// By axis, and then by box.
    lo: [[f32; 4]; 4],
    hi: [[f32; 4]; 4],
    /// What is in a box: other boxes, or `n` numbers of parts from here on in `World::order`.
    to: [u32; 4],
    n: [u32; 4],
}

/// Boxes grow by this share of the greatest coordinate. Single precision is wrong by less than a fifth of it.
const COARSE: f64 = 2e-6;
/// More nodes than ever wait: the tree is balanced, so it has at most 32 levels, and each leaves up to three.
const WAIT: usize = 96;
/// Marks the number of a box with parts among those that wait.
const LEAF: u32 = 1 << 31;

/// A segment in single precision, as the tree is asked about it.
struct Ray {
    p: [f32; 4],
    inv: [f32; 4],
    /// Whether it goes up along an axis: then it enters a box at the lower end.
    up: [bool; 4],
    axes: usize,
}

impl Ray {
    fn new(w: &World, a: Event, b: Event) -> Ray {
        let p = [a.q.x, a.q.y, a.q.z, a.t];
        let inv = [b.q.x - a.q.x, b.q.y - a.q.y, b.q.z - a.q.z, b.t - a.t].map(|d| (1.0 / d) as f32);
        // The sign is that of the inverse: a length of zero can have either one, and it decides which end is infinitely far behind.
        Ray { p: p.map(|x| x as f32), inv, up: inv.map(|x| x >= 0.0), axes: w.axes() }
    }

    /// The share of the segment at which it enters each of four boxes, and whether it does so before `most`.
    #[inline(always)]
    fn enters(&self, q: &Four, most: f32) -> ([f32; 4], [bool; 4]) {
        let (mut lo, mut hi) = ([0.0f32; 4], [most; 4]);
        for k in 0..self.axes {
            let (near, far) = if self.up[k] { (&q.lo[k], &q.hi[k]) } else { (&q.hi[k], &q.lo[k]) };
            // Along an axis on which it stands still, both are endless: of different signs if it is between the ends of the box.
            for j in 0..4 {
                let (x, y) = ((near[j] - self.p[k]) * self.inv[k], (far[j] - self.p[k]) * self.inv[k]);
                lo[j] = if x > lo[j] { x } else { lo[j] };
                hi[j] = if y < hi[j] { y } else { hi[j] };
            }
        }
        (lo, [0, 1, 2, 3].map(|j| lo[j] <= hi[j]))
    }
}

pub struct World {
    pub dim: usize,
    pub moving: bool,
    pub lo: V3,
    pub hi: V3,
    pub start: Event,
    pub goal: Event,
    /// Speed limit; without moving obstacles the path has no time and no limit.
    pub vmax: f64,
    /// The greatest acceleration of the vehicle, and the least radius at which it can turn at its top speed.
    pub accel: f64,
    pub tightest: f64,
    pub bodies: Vec<Body>,
    pub parts: Vec<Part>,
    tree: Vec<Four>,
    order: Vec<u32>,
    /// Volume of the space in which samples fall.
    pub volume: f64,
    /// Whether the bodies were grown. Their corners then stand out a little more than the vehicle needs.
    pub grown: bool,
    /// Tells this world from all others of the program.
    pub id: u64,
}

/// The number of the next world. Zero is none.
static NEXT: AtomicU64 = AtomicU64::new(1);

impl Edge {
    /// Direction away from the body that raises the distance from both faces at the same rate.
    pub fn away(&self) -> V3 {
        (self.n[0] + self.n[1]) / (1.0 + self.n[0].dot(self.n[1])).max(1e-3)
    }
}

/// The obstacles of a map, grown by the room that the vehicle needs. They stay the same while their motion changes.
pub struct Shapes(Vec<Vec<Solid>>);

impl Shapes {
    /// `room` tells by how much each obstacle grows.
    pub fn new(s: &Scene, room: &[f64]) -> Result<Shapes, String> {
        // No obstacle needs to know of another one. Threads cost more than they bring where there is little to do.
        let work: usize = s.obstacles.iter().map(|o| 20 * o.points.len() + o.outline.len()).sum();
        let threads = if work < 20_000 { 1 } else { cores() };
        let all: Vec<(usize, f64)> = room.iter().copied().enumerate().collect();
        // The mistake that is told is always that of the first obstacle that has one.
        each(&all, threads, |&(i, r)| solids(s, i, r)).into_iter().collect::<Result<_, _>>().map(Shapes)
    }

    pub fn set(&mut self, s: &Scene, i: usize, r: f64) -> Result<(), String> {
        self.0[i] = solids(s, i, r)?;
        Ok(())
    }
}

/// How many threads a large map is prepared on.
fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(16))
}

/// What one obstacle is for a vehicle that needs room `r` on all sides.
fn solids(s: &Scene, i: usize, r: f64) -> Result<Vec<Solid>, String> {
    let o = &s.obstacles[i];
    Ok(if o.points.is_empty() {
        let (mut lo, mut hi) = (s.area[0].0, s.area[1].0);
        if s.dim == 2 {
            (lo.z, hi.z) = (0.0, 0.0);
        }
        let g = o.region().ok_or("the outline encloses no area")?;
        let z = o.z.filter(|_| s.dim == 3).map(|[a, b]| [a - r, b + r]);
        if s.dim == 3 && z.is_none() {
            let far = o.climb(s.duration.unwrap_or(0.0));
            (lo.z, hi.z) = (lo.z - far, hi.z + far);
        }
        g.grown(r).iter().map(|g| prism(g, z, s.dim, lo, hi)).collect()
    } else {
        let p = hull::hull(&o.points).ok_or("the points enclose no volume")?;
        vec![polytope(&p.grown(r).ok_or("the body cannot be grown by the radius")?)]
    })
}

impl World {
    pub fn new(s: &Scene) -> Result<World, String> {
        // First, because the shapes of a map with mistakes may have no end.
        s.check()?;
        let r = s.vehicle.radius + s.vehicle.margin;
        let of = |r: f64| World::from(s, &Shapes::new(s, &vec![r; s.obstacles.len()])?, ev(s.start.0, 0.0));
        let w = of(r)?;
        // Where the gaps of several bodies in space end in one point, a vehicle without a size would find a way through that
        // point. A millionth of the map around each body closes it.
        if s.dim == 3 && r == 0.0 && w.bodies.iter().any(|b| b.seam.is_some_and(|[a, b]| a != b)) {
            let mut w = of(1e-6 * (s.area[1].0 - s.area[0].0).len())?;
            w.grown = true;
            return Ok(w);
        }
        Ok(w)
    }

    /// The map as it is from a moment on for a vehicle that is somewhere else by then. That moment is time zero.
    pub fn from(s: &Scene, shapes: &Shapes, start: Event) -> Result<World, String> {
        s.check()?;
        let moving = s.moving();
        let t = if moving { s.duration.unwrap_or(1.0) - start.t } else { 0.0 };
        let (mut lo, mut hi) = (s.area[0].0, s.area[1].0);
        if s.dim == 2 {
            (lo.z, hi.z) = (0.0, 0.0);
        } else {
            lo.z = s.ground(start.q);
        }
        let d = hi - lo;
        let mut w = World {
            dim: s.dim,
            moving,
            lo,
            hi,
            start: ev(start.q, 0.0),
            goal: ev(s.goal.0, t),
            vmax: if moving { s.vehicle.speed } else { f64::INFINITY },
            accel: s.vehicle.accel,
            tightest: s.vehicle.speed * s.vehicle.speed / s.vehicle.accel,
            bodies: Vec::new(),
            parts: Vec::new(),
            tree: Vec::new(),
            order: Vec::new(),
            grown: s.vehicle.radius + s.vehicle.margin > 0.0,
            id: NEXT.fetch_add(1, Relaxed),
            volume: d.x * d.y * if s.dim == 3 { d.z } else { 1.0 } * if moving { t } else { 1.0 },
        };
        for (i, (o, solids)) in s.obstacles.iter().zip(&shapes.0).enumerate() {
            for (t0, t1, by, u) in o.legs() {
                // Seen from the moment of the start.
                let (t0, t1, by) = (t0 - start.t, t1 - start.t, if u == V3::ZERO { by } else { by + u * start.t });
                // Pieces of the motion outside the time of the path.
                if moving && (t1 < 0.0 || t0 > t) {
                    continue;
                }
                for g in solids {
                    w.add(g, i, t0, t1, by, u);
                }
            }
        }
        w.close_seams();
        w.index(t);
        Ok(w)
    }

    /// Two bodies that touch leave a gap of no width between them. A line in it enters neither of them, and yet
    /// nothing fits through. A thin sheet closes every such gap, also the one between a body and the border. It ends
    /// a little before the gap does, so that a path around both never meets it.
    fn close_seams(&mut self) {
        let n = self.parts.len();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| (self.parts[a].c.x - self.parts[a].r).total_cmp(&(self.parts[b].c.x - self.parts[b].r)));
        // Each part with those that begin after it, in the order of the list on any number of threads.
        let gaps = |&(k, i): &(usize, usize)| {
            let mut found: Vec<Seam> = Vec::new();
            let p = &self.parts[i];
            for &j in &order[k + 1..] {
                let q = &self.parts[j];
                if q.c.x - q.r > p.c.x + p.r + 2.0 * NEAR {
                    break;
                }
                // Bodies that move apart or along each other have no gap that stays.
                let far = p.r + q.r + 2.0 * NEAR;
                if p.body == q.body || (p.u - q.u).len2() > 1e-18 || p.t0.max(q.t0) >= p.t1.min(q.t1) || (p.c - q.c).len2() > far * far {
                    continue;
                }
                if !can_touch(p, q) {
                    continue;
                }
                let other: Vec<(Plane, f64)> = q.planes.iter().copied().zip(q.hard.iter().copied()).collect();
                if let Some((h, v)) = sheet(p, &other, self.dim) {
                    found.push((h, v, i, [p.body, q.body]));
                }
            }
            // The border is the face of everything outside.
            for axis in 0..self.dim {
                for (at, m) in [(self.lo[axis], -1.0), (self.hi[axis], 1.0)] {
                    let n = [v3(-m, 0.0, 0.0), v3(0.0, -m, 0.0), v3(0.0, 0.0, -m)][axis];
                    if p.u[axis] != 0.0 || (p.c[axis] - at).abs() > p.r + 2.0 * NEAR {
                        continue;
                    }
                    if let Some((h, v)) = sheet(p, &[(Plane { n, d: -m * at }, 1.0)], self.dim) {
                        found.push((h, v, i, [p.body; 2]));
                    }
                }
            }
            found
        };
        let all: Vec<(usize, usize)> = order.iter().copied().enumerate().collect();
        let found = each(&all, if n < 2_000 { 1 } else { cores() }, gaps);
        for (planes, pts, i, seam) in found.into_iter().flatten() {
            let (u, body, first) = (self.parts[i].u, self.bodies.len(), self.parts.len());
            let (t0, t1) = seam.iter().fold((f64::NEG_INFINITY, f64::INFINITY), |t, &b| (t.0.max(self.bodies[b].t0), t.1.min(self.bodies[b].t1)));
            // Its faces are no faces of an obstacle: they stay where they are when bodies shrink.
            let hard = vec![0.0; planes.len()];
            self.parts.push(Part { body, u, t0, t1, ..part(planes, hard, &pts, self.dim) });
            let obstacle = self.bodies[seam[0]].obstacle;
            self.bodies.push(Body {
                obstacle,
                u,
                t0,
                t1,
                parts: first..first + 1,
                edges: Vec::new(),
                verts: Vec::new(),
                rings: Vec::new(),
                faces: Vec::new(),
                seam: Some(seam),
            });
        }
    }

    fn add(&mut self, g: &Solid, obstacle: usize, t0: f64, t1: f64, by: V3, u: V3) {
        let first = self.parts.len();
        for p in &g.parts {
            self.parts.push(Part {
                body: self.bodies.len(),
                u,
                t0,
                t1,
                c: p.c + by,
                r: p.r,
                planes: p.planes.iter().map(|q| Plane { n: q.n, d: q.d + q.n.dot(by) }).collect(),
                hard: p.hard.clone(),
                pts: p.pts.iter().map(|&q| q + by).collect(),
            });
        }
        // Where an edge leaves the area, a path cannot use it. For moving bodies that depends on the time and is
        // tested with the path.
        let mut edges = Vec::new();
        for e in &g.edges {
            let mut e = Edge { w: e.w + by, ..*e };
            if u == V3::ZERO && self.dim == 3 {
                let (mut a, mut b) = (0.0f64, e.len);
                for k in 0..3 {
                    let (x, v) = (e.w[k], e.e[k]);
                    if v.abs() < 1e-12 {
                        if x <= self.lo[k] || x >= self.hi[k] {
                            b = -1.0;
                        }
                    } else {
                        let (p, q) = ((self.lo[k] - x) / v, (self.hi[k] - x) / v);
                        (a, b) = (a.max(p.min(q)), b.min(p.max(q)));
                    }
                }
                if b <= a + 1e-9 {
                    continue;
                }
                if a > 0.0 {
                    e.ends[0] = usize::MAX;
                }
                if b < e.len {
                    e.ends[1] = usize::MAX;
                }
                e.w += e.e * a;
                e.len = b - a;
            } else if u == V3::ZERO && (e.w.x <= self.lo.x || e.w.x >= self.hi.x || e.w.y <= self.lo.y || e.w.y >= self.hi.y) {
                // Nothing passes between a corner on the border and the border.
                continue;
            }
            edges.push(e);
        }
        let verts: Vec<V3> = g.verts.iter().map(|&v| v + by).collect();
        let rings = (0..verts.len()).map(|v| around(&edges, v)).collect();
        let faces = g.faces.iter().map(|f| f.iter().map(|&v| verts[v]).collect()).collect();
        self.bodies.push(Body { obstacle, u, t0, t1, parts: first..self.parts.len(), edges, verts, rings, faces, seam: None });
    }

    /// Builds the tree of boxes over space and time.
    fn index(&mut self, t: f64) {
        let mut items: Vec<(Box4, u32)> = Vec::new();
        for (i, p) in self.parts.iter().enumerate() {
            let (a, b) = (p.t0.max(0.0), p.t1.min(t));
            let ext = p.extent();
            // The box around a long motion is mostly empty; a box per slice of time follows the body.
            let far = (p.u * (b - a)).len();
            let n = if self.moving { ((far / (p.r + 1e-9)).ceil() as usize).clamp(1, 24) } else { 1 };
            for k in 0..n {
                let (s0, s1) = (a + (b - a) * k as f64 / n as f64, a + (b - a) * (k + 1) as f64 / n as f64);
                let mut q = Box4::EMPTY;
                for s in [s0, s1] {
                    let d = p.u * s;
                    q.add([ext.0.x + d.x, ext.0.y + d.y, ext.0.z + d.z, s]);
                    q.add([ext.1.x + d.x, ext.1.y + d.y, ext.1.z + d.z, s]);
                }
                for j in 0..4 {
                    q.lo[j] -= 1e-5;
                    q.hi[j] += 1e-5;
                }
                items.push((q, i as u32));
            }
        }
        self.tree.clear();
        if !items.is_empty() {
            let nodes = self.split(&mut items);
            self.join(&nodes);
        }
        self.order = items.iter().map(|i| i.1).collect();
    }

    /// Where the graphics card has its origin. Single precision is fine near zero and coarse far from it, so a map that lies far away from
    /// zero, such as one in the coordinates of a country, is moved there.
    pub fn origin(&self) -> V3 {
        let (size, far) = (self.hi - self.lo, |x: f64, y: f64| x.abs().max(y.abs()));
        let most = size.x.max(size.y).max(size.z);
        let one = |lo: f64, hi: f64| if far(lo, hi) > 16.0 * most { libm::round((lo + hi) / 2.0) } else { 0.0 };
        v3(one(self.lo.x, self.hi.x), one(self.lo.y, self.hi.y), one(self.lo.z, self.hi.z))
    }

    /// The map as plain numbers, as the graphics card takes it: seen from its origin.
    pub fn flat(&self) -> rrtisan_gpu::Map {
        let o = self.origin();
        let at = |q: V3, t: f64| [q.x - o.x, q.y - o.y, q.z - o.z, t];
        // A box stays as large as it was, or gets larger by the last digit.
        let by = [o.x, o.y, o.z, 0.0];
        let moved = |b: [[f32; 4]; 4], out: fn(f32) -> f32| {
            std::array::from_fn(|k| b[k].map(|x| if by[k] == 0.0 || !x.is_finite() { x } else { out((x as f64 - by[k]) as f32) }))
        };
        let mut faces = Vec::new();
        let parts = self
            .parts
            .iter()
            .map(|p| {
                let from = faces.len() as u32;
                faces.extend(p.planes.iter().zip(&p.hard).map(|(q, &hard)| rrtisan_gpu::Face { n: [q.n.x, q.n.y, q.n.z], d: q.d - q.n.dot(o), hard }));
                rrtisan_gpu::Part {
                    c: [p.c.x - o.x, p.c.y - o.y, p.c.z - o.z],
                    r: p.r,
                    u: [p.u.x, p.u.y, p.u.z],
                    t0: p.t0,
                    t1: p.t1,
                    from,
                    n: p.planes.len() as u32,
                }
            })
            .collect();
        rrtisan_gpu::Map {
            dim: self.dim as u32,
            moving: self.moving,
            lo: at(self.lo, 0.0),
            hi: at(self.hi, self.goal.t),
            start: at(self.start.q, 0.0),
            goal: at(self.goal.q, self.goal.t),
            vmax: self.vmax,
            grow: MARGIN,
            tree: self.tree.iter().map(|q| rrtisan_gpu::Four { lo: moved(q.lo, f32::next_down), hi: moved(q.hi, f32::next_up), to: q.to, n: q.n }).collect(),
            order: self.order.clone(),
            parts,
            faces,
        }
    }

    /// The axes that count: in the plane the third one is empty, but time comes after it.
    fn axes(&self) -> usize {
        if self.moving { 4 } else { 3 }
    }

    /// Makes a tree of four boxes per node out of one of two. The parts keep their order.
    fn join(&mut self, nodes: &[Node]) {
        // How far single precision has to reach along each axis.
        let far = |k: usize| {
            let ends = [self.lo[k.min(2)], self.hi[k.min(2)]].map(|x| if k == 3 { self.goal.t } else { x });
            [nodes[0].b.lo[k], nodes[0].b.hi[k], ends[0], ends[1]].into_iter().filter(|x| x.is_finite()).fold(1e-3, |m: f64, x| m.max(x.abs()))
        };
        let more = [0, 1, 2, 3].map(|k| far(k) * COARSE);
        let area = |i: usize| (0..3).map(|k| (nodes[i].b.hi[k] - nodes[i].b.lo[k]).max(0.0)).sum::<f64>();
        let mut tree: Vec<Four> = Vec::with_capacity(nodes.len() / 2 + 1);
        let none = || Four { lo: [[f32::INFINITY; 4]; 4], hi: [[f32::NEG_INFINITY; 4]; 4], to: [0; 4], n: [0; 4] };
        tree.push(none());
        let mut todo = vec![(0usize, 0usize)];
        while let Some((i, at)) = todo.pop() {
            // The largest of the boxes gives way to its two halves, which stand where it stood, until there are four.
            let mut kids = vec![i];
            while kids.len() < 4 {
                let open = (0..kids.len()).filter(|&j| !nodes[kids[j]].leaf).max_by(|&p, &q| area(kids[p]).total_cmp(&area(kids[q])).then(q.cmp(&p)));
                let Some(j) = open else { break };
                let k = &nodes[kids[j]];
                kids.splice(j..=j, [k.a as usize, k.z as usize]);
            }
            for (j, &k) in kids.iter().enumerate() {
                let q = &nodes[k];
                for x in 0..4 {
                    tree[at].lo[x][j] = (q.b.lo[x] - more[x]) as f32;
                    tree[at].hi[x][j] = (q.b.hi[x] + more[x]) as f32;
                }
                if q.leaf {
                    (tree[at].to[j], tree[at].n[j]) = (q.a, q.z - q.a);
                } else {
                    tree[at].to[j] = tree.len() as u32;
                    todo.push((k, tree.len()));
                    tree.push(none());
                }
            }
        }
        self.tree = tree;
    }

    fn split(&self, items: &mut [(Box4, u32)]) -> Vec<Node> {
        // An explicit stack of ranges: the depth depends on the map.
        let n = items.len();
        let mut nodes: Vec<Node> = Vec::with_capacity(n);
        nodes.push(Node { b: Box4::EMPTY, a: 0, z: n as u32, leaf: true });
        let mut todo = vec![0usize];
        let span: f64 = (0..3).map(|k| (self.hi[k] - self.lo[k]).max(0.0)).fold(0.0, f64::max);
        let tw = if self.goal.t > 0.0 { span / self.goal.t } else { 0.0 };
        while let Some(i) = todo.pop() {
            let (a, z) = (nodes[i].a as usize, nodes[i].z as usize);
            let mut b = Box4::EMPTY;
            let mut mid = Box4::EMPTY;
            for (q, _) in &items[a..z] {
                b.join(q);
                mid.add([0, 1, 2, 3].map(|k| (q.lo[k] + q.hi[k]) * 0.5));
            }
            nodes[i].b = b;
            if z - a <= 2 {
                continue;
            }
            let wide = |k: usize| (mid.hi[k] - mid.lo[k]) * if k == 3 { tw } else { 1.0 };
            let axis = (0..4).max_by(|&p, &q| wide(p).total_cmp(&wide(q))).unwrap_or(0);
            if wide(axis) <= 0.0 {
                continue;
            }
            let m = (z - a) / 2;
            items[a..z].select_nth_unstable_by(m, |p, q| (p.0.lo[axis] + p.0.hi[axis]).total_cmp(&(q.0.lo[axis] + q.0.hi[axis])).then(p.1.cmp(&q.1)));
            let l = nodes.len();
            nodes.push(Node { b, a: a as u32, z: (a + m) as u32, leaf: true });
            nodes.push(Node { b, a: (a + m) as u32, z: z as u32, leaf: true });
            nodes[i].a = l as u32;
            nodes[i].z = l as u32 + 1;
            nodes[i].leaf = false;
            todo.extend([l, l + 1]);
        }
        nodes
    }

    /// Goes through the tree: `pick` tells which of four boxes to open, and `f` has the parts in them, in the order of the tree, until it
    /// returns true.
    #[inline(always)]
    fn walk(&self, pick: impl Fn(&Four) -> [bool; 4], mut f: impl FnMut(usize) -> bool) -> bool {
        if self.tree.is_empty() {
            return false;
        }
        let mut stack = [0u32; WAIT];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let at = stack[n];
            if at & LEAF != 0 {
                let at = (at & !LEAF) as usize;
                let (q, j) = (&self.tree[at / 4], at % 4);
                for &i in &self.order[q.to[j] as usize..(q.to[j] + q.n[j]) as usize] {
                    if f(i as usize) {
                        return true;
                    }
                }
                continue;
            }
            let q = &self.tree[at as usize];
            let good = pick(q);
            // The first one is on top.
            for j in (0..4).rev() {
                if good[j] {
                    stack[n] = if q.n[j] > 0 { LEAF | (at * 4 + j as u32) } else { q.to[j] };
                    n += 1;
                }
            }
        }
        false
    }

    /// Calls `f` with the parts whose box the segment meets, until it returns true. A few more may come, so `f` has to look itself.
    #[inline]
    pub fn near(&self, a: Event, b: Event, f: impl FnMut(usize) -> bool) -> bool {
        let ray = Ray::new(self, a, b);
        self.walk(|q| ray.enters(q, 1.0).1, f)
    }

    /// The part that the segment enters first, and after which share of it. Of two at the same place it is the one with the lower
    /// number. Boxes that begin behind the best one so far are left out, so a long segment through a full map costs little.
    pub fn first(&self, a: Event, b: Event, grow: f64) -> Option<(usize, f64)> {
        if self.tree.is_empty() {
            return None;
        }
        let ray = Ray::new(self, a, b);
        let mut best = (f64::INFINITY, usize::MAX);
        let mut stack = [(0u32, 0.0f32); WAIT];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let (at, from) = stack[n];
            if from as f64 > best.0 {
                continue;
            }
            if at & LEAF != 0 {
                let at = (at & !LEAF) as usize;
                let (q, j) = (&self.tree[at / 4], at % 4);
                for &i in &self.order[q.to[j] as usize..(q.to[j] + q.n[j]) as usize] {
                    if let Some((lo, _)) = self.parts[i as usize].cut(a, b, grow)
                        && (lo, i as usize) < best
                    {
                        best = (lo, i as usize);
                    }
                }
                continue;
            }
            let q = &self.tree[at as usize];
            let (from, good) = ray.enters(q, best.0.min(1.0) as f32);
            let had = n;
            for j in 0..4 {
                if good[j] {
                    // Those that are entered late lie deeper.
                    let mut k = n;
                    while k > had && stack[k - 1].1 < from[j] {
                        stack[k] = stack[k - 1];
                        k -= 1;
                    }
                    stack[k] = (if q.n[j] > 0 { LEAF | (at * 4 + j as u32) } else { q.to[j] }, from[j]);
                    n += 1;
                }
            }
        }
        (best.1 != usize::MAX).then_some((best.1, best.0))
    }

    /// Calls `f` with the parts whose box meets the box around three events. A few more may come.
    pub fn near_three(&self, e: [Event; 3], mut f: impl FnMut(usize)) {
        let mut b = Box4::EMPTY;
        for p in e {
            b.add([p.q.x, p.q.y, p.q.z, p.t]);
        }
        let (lo, hi, axes) = (b.lo.map(|x| x as f32), b.hi.map(|x| x as f32), self.axes());
        let meets = |q: &Four| {
            let mut good = [true; 4];
            for k in 0..axes {
                for j in 0..4 {
                    good[j] &= lo[k] <= q.hi[k][j] && hi[k] >= q.lo[k][j];
                }
            }
            good
        };
        self.walk(meets, |i| {
            f(i);
            false
        });
    }

    /// Calls `f` with the parts whose box meets the triangle of three events. A few more may come.
    ///
    /// In space the box around a long triangle that lies askew holds many times what the triangle meets, so the boxes are also looked at
    /// along its normal and square to its sides.
    pub fn near_triangle(&self, e: [Event; 3], mut f: impl FnMut(usize)) {
        let n = (e[1].q - e[0].q).cross(e[2].q - e[0].q);
        if self.dim == 2 || n.len2() < 1e-18 {
            return self.near_three(e, f);
        }
        let mut b = Box4::EMPTY;
        for p in e {
            b.add([p.q.x, p.q.y, p.q.z, p.t]);
        }
        // Single precision is wrong by far less than this.
        let most = b.lo.iter().chain(&b.hi).fold(0.0f64, |m, x| m.max(x.abs())).max((self.hi - self.lo).len());
        let slack = 1e-5 * most;
        // Twice the ends of the triangle along each direction, for the boxes give twice their middle.
        let sides = [n, n.cross(e[1].q - e[0].q), n.cross(e[2].q - e[1].q), n.cross(e[0].q - e[2].q)].map(|a| {
            let a = a.unit();
            let x = e.map(|p| a.dot(p.q));
            let (lo, hi) = (x[0].min(x[1]).min(x[2]), x[0].max(x[1]).max(x[2]));
            ([a.x as f32, a.y as f32, a.z as f32], (2.0 * (lo - slack)) as f32, (2.0 * (hi + slack)) as f32)
        });
        let (lo, hi, axes) = (b.lo.map(|x| x as f32), b.hi.map(|x| x as f32), self.axes());
        let meets = |q: &Four| {
            let mut good = [true; 4];
            for k in 0..axes {
                for j in 0..4 {
                    good[j] &= lo[k] <= q.hi[k][j] && hi[k] >= q.lo[k][j];
                }
            }
            for (a, lo, hi) in &sides {
                let (mut mid, mut wide) = ([0.0f32; 4], [0.0f32; 4]);
                for k in 0..3 {
                    for j in 0..4 {
                        mid[j] += a[k] * (q.lo[k][j] + q.hi[k][j]);
                        wide[j] += a[k].abs() * (q.hi[k][j] - q.lo[k][j]);
                    }
                }
                for j in 0..4 {
                    good[j] &= mid[j] - wide[j] <= *hi && mid[j] + wide[j] >= *lo;
                }
            }
            good
        };
        self.walk(meets, |i| {
            f(i);
            false
        });
    }

    pub fn inside(&self, q: V3, tol: f64) -> bool {
        q.x >= self.lo.x - tol
            && q.y >= self.lo.y - tol
            && q.x <= self.hi.x + tol
            && q.y <= self.hi.y + tol
            && (self.dim == 2 || (q.z >= self.lo.z - tol && q.z <= self.hi.z + tol))
    }

    /// Whether the segment enters a body that is taken larger by `grow`, which may be negative.
    #[inline]
    pub fn hits(&self, a: Event, b: Event, grow: f64) -> bool {
        !self.inside(a.q, 1e-9) || !self.inside(b.q, 1e-9) || self.near(a, b, |i| self.parts[i].cut(a, b, grow).is_some())
    }

    /// Whether the event is outside all bodies.
    pub fn free_at(&self, a: Event, grow: f64) -> bool {
        self.inside(a.q, 1e-9) && !self.near(a, a, |i| self.parts[i].holds(a, grow))
    }

    /// Whether an event lies inside one obstacle.
    pub fn inside_body(&self, body: usize, a: Event) -> bool {
        self.parts.iter().any(|p| p.body == body && p.holds(a, MARGIN))
    }

    pub fn cost(&self, a: Event, b: Event) -> f64 {
        if self.moving { action(a, b) } else { (b.q - a.q).len() }
    }

    pub fn path_cost(&self, p: &[Event]) -> f64 {
        p.windows(2).map(|w| self.cost(w[0], w[1])).sum()
    }

    /// Cost of the straight way from start to goal: no path can be cheaper.
    pub fn floor(&self) -> f64 {
        self.cost(self.start, self.goal)
    }

    /// Why no path can arrive, whatever the obstacles do: the way is too long for the time.
    pub fn too_far(&self) -> Option<String> {
        let (way, t) = (self.floor_length(), self.goal.t - self.start.t);
        (!self.reachable(self.start, self.goal)).then(|| format!("the goal is {way:.1} m away, too far for {} m/s in {t} s", self.vmax))
    }

    /// How many obstacles some bodies are.
    pub fn obstacles(&self, bodies: &[usize]) -> usize {
        let mut all: Vec<usize> = bodies.iter().map(|&b| self.bodies[b].obstacle).collect();
        all.sort_unstable();
        all.dedup();
        all.len()
    }

    /// How a proof that no path is better begins. It holds for the bodies as they were grown.
    pub fn exact(&self) -> &'static str {
        if self.grown { "exact for the grown outlines:" } else { "exact:" }
    }

    pub fn floor_length(&self) -> f64 {
        (self.goal.q - self.start.q).len()
    }

    /// The speed by which planners weigh time against space: the greatest one, but no more than three times what the
    /// straight way needs. Faster vehicles have more ways open to them, and the good ones among these are not faster.
    pub fn brisk(&self) -> f64 {
        if !self.moving {
            return self.vmax;
        }
        let d = self.hi - self.lo;
        // A vehicle that has to come back to where it is needs no speed at all; then the size of the map counts.
        self.vmax.min(3.0 * self.floor_length().max(0.1 * d.len()) / self.goal.t)
    }

    /// Whether the vehicle can go from `a` to `b` in the time between them.
    #[inline]
    pub fn reachable(&self, a: Event, b: Event) -> bool {
        if !self.moving {
            return true;
        }
        let s = b.t - a.t;
        s > 0.0 && (b.q - a.q).len2() <= self.vmax * self.vmax * s * s * (1.0 + 2e-9)
    }

    pub fn path_free(&self, p: &[Event], grow: f64) -> bool {
        p.windows(2).all(|w| (!self.moving || w[1].t > w[0].t) && !self.hits(w[0], w[1], grow))
    }

    /// Place on an edge at a time.
    #[inline]
    pub fn on(&self, body: usize, edge: usize, s: f64, t: f64) -> Event {
        let b = &self.bodies[body];
        let e = &b.edges[edge];
        ev(e.w + e.e * s + b.u * t, t)
    }
}

/// Counts what a planner asks the world, for one thread.
pub struct Probe<'a> {
    pub w: &'a World,
    pub checks: Cell<u64>,
}

impl<'a> Probe<'a> {
    pub fn new(w: &'a World) -> Probe<'a> {
        Probe { w, checks: Cell::new(0) }
    }

    /// Whether the straight way from `a` to `b` is free and can be driven in its time.
    #[inline]
    pub fn free(&self, a: Event, b: Event) -> bool {
        self.checks.set(self.checks.get() + 1);
        self.w.reachable(a, b) && !self.w.hits(a, b, MARGIN)
    }

    #[inline]
    pub fn free_at(&self, a: Event) -> bool {
        self.checks.set(self.checks.get() + 1);
        self.w.free_at(a, MARGIN)
    }

    #[inline]
    pub fn hits(&self, a: Event, b: Event, grow: f64) -> bool {
        self.checks.set(self.checks.get() + 1);
        self.w.hits(a, b, grow)
    }
}

impl Part {
    /// Box around the part where it would be at time zero, from its ball and its axis-parallel planes.
    fn extent(&self) -> (V3, V3) {
        (self.c - v3(self.r, self.r, self.r), self.c + v3(self.r, self.r, self.r))
    }

    /// Part of the segment that lies inside, as two shares of its length.
    #[inline]
    pub fn cut(&self, a: Event, b: Event, grow: f64) -> Option<(f64, f64)> {
        let za = a.q - self.u * a.t;
        let zb = b.q - self.u * b.t;
        let d = zb - za;
        // The ball first: most candidates end here.
        let r = self.c - za;
        let dd = d.len2();
        let s = if dd > 0.0 { (r.dot(d) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let reach = self.r + grow + 1e-3;
        if (r - d * s).len2() > reach * reach {
            return None;
        }
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for (p, h) in self.planes.iter().zip(&self.hard) {
            let f0 = p.n.dot(za) - p.d - grow * h;
            let f1 = p.n.dot(zb) - p.d - grow * h;
            if f0 >= 0.0 {
                if f1 >= 0.0 {
                    return None;
                }
                lo = lo.max(f0 / (f0 - f1));
            } else if f1 >= 0.0 {
                hi = hi.min(f0 / (f0 - f1));
            }
            if lo >= hi {
                return None;
            }
        }
        let dt = b.t - a.t;
        if self.t0 > a.t || self.t1 < b.t {
            if dt <= 0.0 {
                return (a.t >= self.t0 && a.t <= self.t1).then_some((lo, hi));
            }
            lo = lo.max((self.t0 - a.t) / dt);
            hi = hi.min((self.t1 - a.t) / dt);
        }
        (lo < hi).then_some((lo, hi))
    }

    /// Interval of the departure times in [t0, t1] at which a step from `a` to `b` in `dur` seconds enters the part.
    pub fn blocked_departures(&self, a: V3, b: V3, dur: f64, t0: f64, t1: f64, grow: f64) -> Option<(f64, f64)> {
        // Departure and share of the step span a rectangle; the pairs inside the part are a convex piece of it.
        let mut p = vec![[t0, 0.0], [t1.max(t0 + 1e-9), 0.0], [t1.max(t0 + 1e-9), 1.0], [t0, 1.0]];
        let mut clip = |ft: f64, fs: f64, f: f64| -> bool {
            let n = p.len();
            let mut q = Vec::with_capacity(n + 1);
            for i in 0..n {
                let (x, y): ([f64; 2], [f64; 2]) = (p[(i + n - 1) % n], p[i]);
                let (f0, f1) = (ft * x[0] + fs * x[1] + f, ft * y[0] + fs * y[1] + f);
                if (f0 < 0.0) != (f1 < 0.0) {
                    let r = f0 / (f0 - f1);
                    q.push([x[0] + r * (y[0] - x[0]), x[1] + r * (y[1] - x[1])]);
                }
                if f1 < 0.0 {
                    q.push(y);
                }
            }
            p = q;
            !p.is_empty()
        };
        let d = b - a - self.u * dur;
        for (h, hard) in self.planes.iter().zip(&self.hard) {
            if !clip(-h.n.dot(self.u), h.n.dot(d), h.n.dot(a) - h.d - grow * hard) {
                return None;
            }
        }
        if self.t0.is_finite() && !clip(-1.0, -dur, self.t0) {
            return None;
        }
        if self.t1.is_finite() && !clip(1.0, dur, -self.t1) {
            return None;
        }
        Some(p.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, x| (m.0.min(x[0]), m.1.max(x[0]))))
    }

    #[inline]
    pub fn holds(&self, a: Event, grow: f64) -> bool {
        let z = a.q - self.u * a.t;
        a.t >= self.t0 && a.t <= self.t1 && self.planes.iter().zip(&self.hard).all(|(p, h)| p.n.dot(z) < p.d + grow * h)
    }
}

/// Shape of one solid before it is placed.
struct Solid {
    parts: Vec<Part>,
    edges: Vec<Edge>,
    verts: Vec<V3>,
    /// Numbers of the corners of every face, in order around it.
    faces: Vec<Vec<usize>>,
}

fn part(planes: Vec<Plane>, hard: Vec<f64>, pts: &[V3], dim: usize) -> Part {
    let lo = pts.iter().fold(pts[0], |a, &b| a.min(b));
    let hi = pts.iter().fold(pts[0], |a, &b| a.max(b));
    let c = (lo + hi) * 0.5;
    let r = pts.iter().map(|&p| (p - c).len2()).fold(0.0, f64::max).sqrt() + 1e-6;
    // In a flat map nothing leaves the plane, but the ball must not depend on that.
    let r = if dim == 2 { (r * r + 1.0).sqrt() } else { r };
    Part { body: 0, u: V3::ZERO, t0: 0.0, t1: 0.0, c, r, planes, hard, pts: pts.to_vec() }
}

/// Corners of the space inside all planes, if it has a size, as far as it lies in the ball. In a flat map only x and y
/// count.
fn common(planes: &[Plane], (c, r): (V3, f64), dim: usize) -> Vec<V3> {
    let mut out = Vec::new();
    // The part of every plane that lies inside all others.
    for (i, p) in planes.iter().enumerate() {
        let o = c - p.n * (p.n.dot(c) - p.d);
        let far = 2.0 * r + 1.0;
        let mut f = if dim == 2 {
            let a = v3(-p.n.y, p.n.x, 0.0) * far;
            vec![o - a, o + a]
        } else {
            let a = p.n.cross(if p.n.x.abs() < 0.6 { v3(1., 0., 0.) } else { v3(0., 1., 0.) }).unit() * far;
            let b = p.n.cross(a);
            vec![o - a - b, o + a - b, o + a + b, o - a + b]
        };
        for (_, q) in planes.iter().enumerate().filter(|x| x.0 != i) {
            let n = f.len();
            let mut g: Vec<V3> = Vec::with_capacity(n + 1);
            for j in 0..n {
                let (x, y) = (f[(j + n - 1) % n], f[j]);
                let (hx, hy) = (q.n.dot(x) - q.d, q.n.dot(y) - q.d);
                // A line of two points is walked once, a face all around.
                if (hx < 0.0) != (hy < 0.0) && (n > 2 || j == 1) {
                    g.push(x + (y - x) * (hx / (hx - hy)));
                }
                if hy < 0.0 {
                    g.push(y);
                }
            }
            f = g;
            if f.is_empty() {
                break;
            }
        }
        out.extend(f);
    }
    out
}

/// Whether two convex pieces could touch without sharing a space. Says no quickly for most of those that do not: some
/// face of one has all of the other well in front of it, or some point between their middles is well inside both.
fn can_touch(p: &Part, q: &Part) -> bool {
    let clear = |a: &Part, b: &Part| a.planes.iter().any(|h| b.pts.iter().all(|&x| h.n.dot(x) - h.d > 3.0 * NEAR));
    if clear(p, q) || clear(q, p) {
        return false;
    }
    // The part of the line between the middles that lies in both.
    let (mut a, mut b, d) = (0.0f64, 1.0f64, q.c - p.c);
    for h in p.planes.iter().chain(&q.planes) {
        let (f, g) = (h.n.dot(p.c) - h.d + 3.0 * NEAR, h.n.dot(d));
        if g.abs() < 1e-15 {
            if f > 0.0 {
                return true;
            }
        } else if g > 0.0 {
            b = b.min(-f / g);
        } else {
            a = a.max(-f / g);
        }
    }
    a > b
}

/// Planes and corners of a sheet, the piece whose motion it shares, and the two bodies that it joins.
type Seam = (Vec<Plane>, Vec<V3>, usize, [usize; 2]);

/// The sheet between a convex piece and other planes that touch it: nothing if they are apart or if they overlap.
/// With every plane comes what `Part::hard` says of it.
fn sheet(p: &Part, q: &[(Plane, f64)], dim: usize) -> Option<(Vec<Plane>, Vec<V3>)> {
    let all: Vec<(Plane, f64)> = p.planes.iter().copied().zip(p.hard.iter().copied()).chain(q.iter().copied()).collect();
    let by = |r: f64| -> Vec<Plane> { all.iter().map(|(h, _)| Plane { n: h.n, d: h.d + r }).collect() };
    let ball = (p.c, p.r);
    let v = common(&by(NEAR), ball, dim);
    if v.is_empty() || !common(&by(-NEAR), ball, dim).is_empty() {
        return None;
    }
    let planes: Vec<Plane> = all
        .iter()
        .map(|&(h, hard)| {
            // The faces that the gap lies between have all of it close to them. There the sheet goes a little into the
            // bodies. At the other faces it ends before the gap does, but not at a cut to the next piece.
            let deep = v.iter().map(|&x| h.d + NEAR - h.n.dot(x)).fold(0.0, f64::max);
            Plane { n: h.n, d: h.d + if deep < 25.0 * NEAR || hard == 0.0 { NEAR } else { -2.0 * NEAR } }
        })
        .collect();
    let v = common(&planes, ball, dim);
    (!v.is_empty()).then_some((planes, v))
}

fn polytope(p: &Poly) -> Solid {
    let edges = p
        .edges
        .iter()
        .map(|&(v, f)| {
            let d = p.verts[v[1]] - p.verts[v[0]];
            Edge { w: p.verts[v[0]], e: d.unit(), len: d.len(), n: [p.planes[f[0]].n, p.planes[f[1]].n], ends: v, f }
        })
        .collect();
    Solid { parts: vec![part(p.planes.clone(), vec![1.0; p.planes.len()], &p.verts, 3)], edges, verts: p.verts.clone(), faces: p.faces.clone() }
}

/// An upright body over a region. A flat map is the same without lower and upper end.
fn prism(g: &Region, z: Option<[f64; 2]>, dim: usize, lo: V3, hi: V3) -> Solid {
    // A body without ends reaches a little beyond the area.
    let [z0, z1] = z.unwrap_or(if dim == 2 { [-1.0, 1.0] } else { [lo.z - 1.0, hi.z + 1.0] });
    let mut parts = Vec::new();
    for (f, c) in g.parts() {
        let mut planes: Vec<Plane> = f.iter().map(|l| Plane { n: v3(l.n[0], l.n[1], 0.0), d: l.d + if l.seam { SEAM } else { 0.0 } }).collect();
        let mut hard: Vec<f64> = f.iter().map(|l| if l.seam { 0.0 } else { 1.0 }).collect();
        if dim == 3 {
            planes.extend([Plane { n: v3(0., 0., 1.), d: z1 }, Plane { n: v3(0., 0., -1.), d: -z0 }]);
            hard.extend([1.0, 1.0]);
        }
        let ends = if dim == 2 { [0.0, 0.0] } else { [z0, z1] };
        let pts: Vec<V3> = c.iter().flat_map(|p| ends.map(|z| v3(p[0], p[1], z))).collect();
        if !pts.is_empty() {
            parts.push(part(planes, hard, &pts, dim));
        }
    }
    let (mut edges, mut verts) = (Vec::new(), Vec::new());
    // The lower and the upper end first; there only the outer ring counts.
    let mut faces: Vec<Vec<usize>> = [0, 1].map(|k| (0..g.outer.len()).map(|i| 2 * i + k).collect()).to_vec();
    for r in g.rings() {
        let n = r.len();
        let (base, first) = (verts.len(), faces.len());
        faces.extend((0..n).map(|i| [2 * i, 2 * i + 1, 2 * ((i + 1) % n) + 1, 2 * ((i + 1) % n)].map(|v| base + v).to_vec()));
        // Two corners per corner of the ring, lower then upper.
        verts.extend(r.iter().flat_map(|p| [v3(p[0], p[1], z0), v3(p[0], p[1], z1)]));
        let side = |i: usize| {
            let (a, b) = (r[i % n], r[(i + 1) % n]);
            v3(b[1] - a[1], a[0] - b[0], 0.0).unit()
        };
        for i in 0..n {
            let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
            if crate::geometry::polygon::turn(a, b, c) > 0.0 {
                edges.push(Edge {
                    w: v3(b[0], b[1], z0),
                    e: v3(0.0, 0.0, 1.0),
                    len: z1 - z0,
                    n: [side(i + n - 1), side(i)],
                    ends: [base + 2 * i, base + 2 * i + 1],
                    f: [first + (i + n - 1) % n, first + i],
                });
            }
            // Rims exist only where the body ends inside the area.
            if dim == 3 {
                let d = v3(c[0] - b[0], c[1] - b[1], 0.0);
                for (k, up) in [(0usize, -1.0), (1, 1.0)] {
                    if z.is_some() {
                        edges.push(Edge {
                            w: verts[base + 2 * i + k],
                            e: d.unit(),
                            len: d.len(),
                            n: [side(i), v3(0.0, 0.0, up)],
                            ends: [base + 2 * i + k, base + 2 * ((i + 1) % n) + k],
                            f: [first + i, k],
                        });
                    }
                }
            }
        }
    }
    Solid { parts, edges, verts, faces }
}

/// Edges at a corner in order around it: neighbors in the list share a face.
fn around(edges: &[Edge], v: usize) -> Vec<usize> {
    let mut left: Vec<usize> = (0..edges.len()).filter(|&i| edges[i].ends.contains(&v)).collect();
    let mut out: Vec<usize> = Vec::new();
    if left.is_empty() {
        return out;
    }
    out.push(left.remove(0));
    let mut face = edges[out[0]].f[1];
    while let Some(k) = left.iter().position(|&i| edges[i].f.contains(&face)) {
        let i = left.remove(k);
        face = if edges[i].f[0] == face { edges[i].f[1] } else { edges[i].f[0] };
        out.push(i);
    }
    // At a corner that is cut by the border of the area some neighbors are missing.
    out.extend(left);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::scene::{Motion, Obstacle, Pt};
    use crate::math::Rng;

    fn square(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    /// Not on a map of any size either, for the boxes are coarser than the parts.
    #[test]
    fn the_tree_of_boxes_misses_nothing() {
        let mut g = Rng::new(8);
        for (dim, size) in [(2, 1.0), (3, 1.0), (3, 1e4), (3, 0.05)] {
            let mut s = Scene::empty(dim, v3(100.0, 100.0, 40.0) * size);
            s.duration = Some(6.0);
            for k in 0..60 {
                let motion = (k % 3 == 0).then(|| Motion::Velocity(Pt(v3(g.range(-9.0, 9.0), g.range(-9.0, 9.0), 0.0) * size)));
                let o = square(g.range(0.0, 90.0) * size, g.range(0.0, 90.0) * size, g.range(1.0, 9.0) * size);
                s.obstacles.push(Obstacle { outline: o, z: (dim == 3).then_some([0.0, 25.0 * size]), motion, ..Default::default() });
            }
            let w = World::new(&s).unwrap();
            for k in 0..4000 {
                let mut p = |t| ev(v3(g.range(0.0, 100.0), g.range(0.0, 100.0), if dim == 3 { g.range(0.0, 40.0) } else { 0.0 }) * size, t);
                let (mut a, mut b) = (p(0.0), p(6.0));
                // Some stand still along an axis or altogether, and some are short.
                match k % 5 {
                    0 => b.q.x = a.q.x,
                    1 => b.q = a.q,
                    2 => b = a.lerp(b, 0.01),
                    // On the ground, once with the zero that has a sign.
                    3 => (a.q.z, b.q.z) = (0.0, -0.0),
                    _ => {}
                }
                let cut = |i: usize| w.parts[i].cut(a, b, 0.0);
                let all: Vec<(usize, f64)> = (0..w.parts.len()).filter_map(|i| cut(i).map(|c| (i, c.0))).collect();
                let mut near = Vec::new();
                w.near(a, b, |i| {
                    near.extend(cut(i).map(|_| i));
                    false
                });
                // A long motion has several boxes.
                near.sort_unstable();
                near.dedup();
                assert_eq!(near, all.iter().map(|x| x.0).collect::<Vec<_>>(), "{size}: {a:?} {b:?}");
                assert_eq!(w.hits(a, b, 0.0), !all.is_empty());
                assert_eq!(w.first(a, b, 0.0), all.into_iter().min_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(&y.0))));
                // Around three events there are those that any segment between them meets.
                let c = a.lerp(b, 0.5);
                let mut three = Vec::new();
                w.near_three([a, c, b], |i| three.push(i));
                assert!(near.iter().all(|i| three.contains(i)));
            }
        }
    }

    #[test]
    fn a_triangle_gets_every_part_that_it_meets_and_few_others() {
        let mut g = Rng::new(9);
        // How many parts came for a triangle, and how many for the box around it.
        let (mut few, mut many) = (0, 0);
        for size in [1.0, 1e4, 0.05] {
            let mut s = Scene::empty(3, v3(100.0, 100.0, 40.0) * size);
            s.duration = Some(6.0);
            for k in 0..80 {
                let motion = (k % 3 == 0).then(|| Motion::Velocity(Pt(v3(g.range(-9.0, 9.0), g.range(-9.0, 9.0), 0.0) * size)));
                let o = square(g.range(0.0, 90.0) * size, g.range(0.0, 90.0) * size, g.range(1.0, 5.0) * size);
                s.obstacles.push(Obstacle { outline: o, z: Some([0.0, 25.0 * size]), motion, ..Default::default() });
            }
            let w = World::new(&s).unwrap();
            for k in 0..1000 {
                let mut p = |t| ev(v3(g.range(0.0, 100.0), g.range(0.0, 100.0), g.range(0.0, 40.0)) * size, t);
                let (a, mut b, c) = (p(0.0), p(3.0), p(6.0));
                match k % 4 {
                    // Hardly wider than a line, and one that is a line.
                    0 => b = ev(a.q.lerp(c.q, 0.4) + v3(0.0, 0.0, 1e-7 * size), 3.0),
                    1 => b = a.lerp(c, 0.4),
                    _ => {}
                }
                let mut near = Vec::new();
                w.near_triangle([a, b, c], |i| near.push(i));
                few += near.len();
                w.near_three([a, b, c], |_| many += 1);
                // Segments that lie in it, each from one side to another.
                for _ in 0..12 {
                    let (d, e) = (a.lerp(b, g.unit()), b.lerp(c, g.unit()));
                    let hit = (0..w.parts.len()).filter(|&i| w.parts[i].cut(d, e, 0.0).is_some());
                    assert!(hit.clone().all(|i| near.contains(&i)), "{size}: {a:?} {b:?} {c:?}");
                }
            }
        }
        // Triangles across the whole map are the worst case, and even there a quarter of the parts goes.
        assert!(few * 4 < many * 3, "{few} of {many}");
    }

    #[test]
    fn a_moving_body_is_met_where_it_is() {
        let mut s = Scene::empty(2, v3(20.0, 20.0, 0.0));
        s.duration = Some(10.0);
        s.obstacles.push(Obstacle { outline: square(0.0, 9.0, 2.0), motion: Some(Motion::Velocity(Pt(v3(1.0, 0.0, 0.0)))), ..Default::default() });
        let w = World::new(&s).unwrap();
        // Across the lane of the body before it, and while it is there.
        let cross = |t: f64| w.hits(ev(v3(8.0, 5.0, 0.0), t - 1.0), ev(v3(8.0, 15.0, 0.0), t + 1.0), 0.0);
        assert!(!cross(4.0) && cross(7.0) && !cross(9.5));
    }

    #[test]
    fn corners_of_a_prism_have_three_edges_in_order() {
        let mut s = Scene::empty(3, v3(20.0, 20.0, 20.0));
        s.obstacles.push(Obstacle { outline: square(5.0, 5.0, 4.0), z: Some([2.0, 8.0]), ..Default::default() });
        let w = World::new(&s).unwrap();
        assert_eq!((w.bodies[0].edges.len(), w.bodies[0].verts.len()), (12, 8));
        assert!(w.bodies[0].rings.iter().all(|r| r.len() == 3));
        // A building from the ground: the lower rim is below the area and no path can bend there.
        s.obstacles[0].z = Some([-1.0, 8.0]);
        assert_eq!(World::new(&s).unwrap().bodies[0].edges.len(), 8);
    }
}
