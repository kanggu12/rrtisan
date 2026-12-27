//! RRT^X (Otte and Frazzoli 2016): a graph whose tree of shortest ways hangs from the goal, and which is repaired where the obstacles
//! change instead of being built again.
//!
//! Every node knows two costs to the goal: `g`, which its neighbors have been told, and `lmc`, the least one that they offer. A node
//! passes a gain on only if it is greater than `EPS`, which keeps the cascades short. When obstacles change, the ways that they block
//! lose their nodes with all that hangs from them, those that they give back are looked at again, and a queue sorted by cost brings
//! the news to the vehicle.
//!
//! Two things are done in favor of the method. A way is checked for collisions only when it would be used, and a way that was blocked
//! stays in the graph, so that it is found again when the obstacle has left it.

use super::{Ctx, NONE, Values};
use crate::geometry::kd::{Kd, P4};
use crate::map::world::{MARGIN, World};
use crate::math::{Event, ev};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub const ID: &str = "rrtx";

/// Smallest gain that is passed on, as a share of the cost of the straight way.
const EPS: f64 = 1e-4;

/// What is known of a way: not looked at, free, or the number of the obstacle in it and this many more.
const UNSEEN: u32 = 0;
const FREE: u32 = 1;
const FIRST: u32 = 2;

/// A way from an earlier event to a later one, or both ways where nothing moves.
struct Way {
    a: u32,
    b: u32,
    cost: f64,
    /// Length by which neighbors are chosen.
    long: f64,
    state: u32,
    /// Whether `a` was the new node. Its first neighbors stay with it; others leave when the radius has become smaller.
    first: bool,
}

/// An entry of the queue: the smaller of the two costs, then `g`. An entry counts only if its ticket is the last one of its node.
struct Next(f64, f64, u32, u32);

impl PartialEq for Next {
    fn eq(&self, o: &Next) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Next {}
impl PartialOrd for Next {
    fn partial_cmp(&self, o: &Next) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Next {
    fn cmp(&self, o: &Next) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.total_cmp(&self.1)).then(o.2.cmp(&self.2))
    }
}

/// The graph. Its times are those of the first map: a flight goes on, and the graph stays.
pub struct Web {
    e: Vec<Event>,
    g: Vec<f64>,
    lmc: Vec<f64>,
    /// The way that a node takes toward the goal, and the nodes that come through it.
    up: Vec<u32>,
    kids: Vec<Vec<u32>>,
    ways: Vec<Way>,
    out: Vec<Vec<u32>>,
    into: Vec<Vec<u32>>,
    kd: Kd,
    queue: BinaryHeap<Next>,
    ticket: Vec<u32>,
    queued: Vec<bool>,
    lost: Vec<bool>,
    link: Vec<u32>,
    /// The node where the vehicle is.
    bot: u32,
    /// Nodes that the vehicle has not left behind yet.
    alive: usize,
    /// Time of the first map at which the present one begins.
    now: f64,
    /// Lengths are measured as at the beginning, whatever the map of a later cycle would propose.
    val: Values,
    brisk: f64,
    eps: f64,
    /// Whether obstacles can change later.
    lasting: bool,
}

impl Web {
    pub fn new(c: &mut Ctx, lasting: bool) -> Web {
        let w = c.w;
        let mut x = Web {
            e: Vec::new(),
            g: Vec::new(),
            lmc: Vec::new(),
            up: Vec::new(),
            kids: Vec::new(),
            ways: Vec::new(),
            out: Vec::new(),
            into: Vec::new(),
            kd: Kd::new(),
            queue: BinaryHeap::new(),
            ticket: Vec::new(),
            queued: Vec::new(),
            lost: Vec::new(),
            link: Vec::new(),
            bot: NONE,
            alive: 0,
            now: 0.0,
            val: c.val,
            brisk: w.brisk(),
            eps: EPS * w.floor(),
            lasting,
        };
        let goal = x.add(c, w.goal);
        (x.g[goal as usize], x.lmc[goal as usize]) = (0.0, 0.0);
        x.bot = x.add(c, w.start);
        x
    }

    fn point(&self, e: Event) -> P4 {
        [e.q.x, e.q.y, e.q.z, e.t * self.val.pace]
    }

    /// An event in the time of the present map.
    fn here(&self, i: u32) -> Event {
        let e = self.e[i as usize];
        ev(e.q, e.t - self.now)
    }

    fn add(&mut self, c: &mut Ctx, e: Event) -> u32 {
        let id = self.e.len() as u32;
        self.kd.push(self.point(e));
        self.e.push(e);
        self.g.push(f64::INFINITY);
        self.lmc.push(f64::INFINITY);
        self.up.push(NONE);
        self.kids.push(Vec::new());
        self.out.push(Vec::new());
        self.into.push(Vec::new());
        self.ticket.push(0);
        self.queued.push(false);
        self.lost.push(false);
        self.link.push(NONE);
        self.alive += 1;
        c.nodes += 1;
        id
    }

    /// Radius in which a new node looks for neighbors, as for RRT*.
    fn radius(&self, w: &World) -> f64 {
        let n = (self.alive as f64).max(2.0);
        let share = libm::log(n) / n;
        let root = match w.dim + w.moving as usize {
            2 => share.sqrt(),
            3 => libm::cbrt(share),
            _ => share.sqrt().sqrt(),
        };
        (self.val.gamma * root).min(self.val.reach)
    }

    /// Whether a way is free now. The answer is kept until an obstacle changes.
    fn open(&mut self, c: &Ctx, y: u32) -> bool {
        let x = &self.ways[y as usize];
        if x.state == UNSEEN {
            let (a, b) = (self.here(x.a), self.here(x.b));
            let free = c.probe.free(a, b);
            if let Some(t) = &c.trace {
                t.check(a, b, free);
            }
            // Which obstacle it is matters only if one of them can leave.
            let state = if free {
                FREE
            } else {
                c.w.first(a, b, MARGIN).map_or(u32::MAX, |(p, _)| FIRST + c.w.bodies[c.w.parts[p].body].obstacle as u32)
            };
            self.ways[y as usize].state = state;
        }
        self.ways[y as usize].state == FREE
    }

    fn way(&mut self, w: &World, a: u32, b: u32, first: bool) -> u32 {
        let (x, y) = (self.e[a as usize], self.e[b as usize]);
        let (p, q) = (self.point(x), self.point(y));
        let long = (0..4).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
        self.ways.push(Way { a, b, cost: w.cost(x, y), long, state: UNSEEN, first });
        let id = self.ways.len() as u32 - 1;
        self.out[a as usize].push(id);
        self.into[b as usize].push(id);
        id
    }

    /// Lets a node go on by another way, or by none.
    fn hang(&mut self, c: &mut Ctx, v: u32, by: u32) {
        let k = v as usize;
        if self.up[k] != NONE {
            let p = self.ways[self.up[k] as usize].b as usize;
            self.kids[p].retain(|&x| x != v);
            if let Some(t) = &mut c.trace {
                t.cut(self.link[k]);
            }
        }
        self.up[k] = by;
        if by != NONE {
            let p = self.ways[by as usize].b;
            self.kids[p as usize].push(v);
            let (a, b) = (self.here(p), self.here(v));
            if let Some(t) = &mut c.trace {
                self.link[k] = t.link(a, b, 1);
            }
        }
    }

    fn enqueue(&mut self, v: u32) {
        let k = v as usize;
        self.ticket[k] += 1;
        self.queued[k] = true;
        self.queue.push(Next(self.g[k].min(self.lmc[k]), self.g[k], v, self.ticket[k]));
    }

    /// Forgets late neighbors that are farther away than the radius.
    fn cull(&mut self, v: u32, r: f64) {
        let (ways, up) = (&self.ways, self.up[v as usize]);
        self.out[v as usize].retain(|&y| ways[y as usize].first || ways[y as usize].long <= r || y == up);
    }

    /// Looks for the best way on among the neighbors.
    fn choose(&mut self, c: &mut Ctx, v: u32, r: f64) {
        self.cull(v, r);
        let mut best = (self.lmc[v as usize], NONE);
        for k in 0..self.out[v as usize].len() {
            let y = self.out[v as usize][k];
            let (u, cost) = (self.ways[y as usize].b, self.ways[y as usize].cost);
            let on = self.up[u as usize];
            // No node goes on through one that comes through it.
            if self.lost[u as usize] || (on != NONE && self.ways[on as usize].b == v) {
                continue;
            }
            let all = cost + self.lmc[u as usize];
            if all < best.0 && self.open(c, y) {
                best = (all, y);
            }
        }
        if best.1 != NONE {
            self.lmc[v as usize] = best.0;
            self.hang(c, v, best.1);
        }
    }

    /// Offers a node that has become better to those that can come through it.
    fn spread(&mut self, c: &mut Ctx, v: u32, r: f64) {
        if self.g[v as usize] - self.lmc[v as usize] <= self.eps {
            return;
        }
        self.cull(v, r);
        for k in 0..self.into[v as usize].len() {
            let y = self.into[v as usize][k];
            let (u, cost) = (self.ways[y as usize].a, self.ways[y as usize].cost);
            let on = self.up[v as usize];
            // What the vehicle has left behind needs no way on.
            if self.e[u as usize].t < self.now || (on != NONE && self.ways[on as usize].b == u) {
                continue;
            }
            let all = cost + self.lmc[v as usize];
            if all < self.lmc[u as usize] && self.open(c, y) {
                self.lmc[u as usize] = all;
                self.hang(c, u, y);
                if self.g[u as usize] - all > self.eps {
                    self.enqueue(u);
                }
            }
        }
    }

    /// Works on the queue until the vehicle knows its best way.
    fn settle(&mut self, c: &mut Ctx, r: f64) {
        while let Some(&Next(least, g, v, ticket)) = self.queue.peek() {
            let k = v as usize;
            if self.ticket[k] != ticket || !self.queued[k] {
                self.queue.pop();
                continue;
            }
            let b = self.bot as usize;
            let own = (self.g[b].min(self.lmc[b]), self.g[b]);
            let news = self.lmc[b] != self.g[b] || self.g[b].is_infinite() || self.queued[b];
            if !news && (least, g) >= own {
                break;
            }
            self.queue.pop();
            self.queued[k] = false;
            if self.g[k] - self.lmc[k] > self.eps {
                self.choose(c, v, r);
                self.spread(c, v, r);
            }
            self.g[k] = self.lmc[k];
        }
    }

    /// Takes the way on from all nodes that hang from those in the list, and lets their other neighbors tell them of theirs.
    fn orphan(&mut self, c: &mut Ctx, mut list: Vec<u32>) {
        list.retain(|&v| !std::mem::replace(&mut self.lost[v as usize], true));
        let mut k = 0;
        while k < list.len() {
            for j in 0..self.kids[list[k] as usize].len() {
                let d = self.kids[list[k] as usize][j];
                if !std::mem::replace(&mut self.lost[d as usize], true) {
                    list.push(d);
                }
            }
            k += 1;
        }
        for &v in &list {
            for j in 0..self.out[v as usize].len() {
                let u = self.ways[self.out[v as usize][j] as usize].b;
                if !self.lost[u as usize] && self.lmc[u as usize].is_finite() {
                    self.g[u as usize] = f64::INFINITY;
                    self.enqueue(u);
                }
            }
        }
        for &v in &list {
            let k = v as usize;
            self.queued[k] = false;
            (self.g[k], self.lmc[k]) = (f64::INFINITY, f64::INFINITY);
            self.hang(c, v, NONE);
        }
        for &v in &list {
            self.lost[v as usize] = false;
        }
    }

    /// Begins a new cycle: the vehicle is at the start of the map at the time `now`, and these obstacles have changed.
    pub fn renew(&mut self, c: &mut Ctx, now: f64, touched: &[bool]) {
        let w = c.w;
        self.now = now;
        let parts: Vec<usize> = (0..w.parts.len()).filter(|&p| touched[w.bodies[w.parts[p].body].obstacle]).collect();
        let (mut cut, mut back) = (Vec::new(), Vec::new());
        for y in 0..self.ways.len() {
            let x = &self.ways[y];
            if x.state == UNSEEN || self.e[x.a as usize].t < now {
                continue;
            }
            if x.state == FREE {
                let (a, b) = (self.here(x.a), self.here(x.b));
                let Some(&p) = parts.iter().find(|&&p| w.parts[p].cut(a, b, MARGIN).is_some()) else { continue };
                let a = x.a;
                if self.up[a as usize] == y as u32 {
                    cut.push(a);
                }
                self.ways[y].state = FIRST + w.bodies[w.parts[p].body].obstacle as u32;
            } else if touched.get((x.state - FIRST) as usize).copied().unwrap_or(false) {
                back.push(x.a);
                self.ways[y].state = UNSEEN;
            }
        }
        self.alive = self.e.iter().filter(|e| e.t >= now).count();
        let r = self.radius(w);
        // The way that the vehicle is on goes on from where it is.
        let old = self.bot;
        let ahead: Vec<u32> = self.chain(old).into_iter().filter(|&v| v != old && self.e[v as usize].t > now + 1e-9).collect();
        self.orphan(c, cut);
        back.sort_unstable();
        back.dedup();
        for v in back {
            self.choose(c, v, r);
            if self.g[v as usize] - self.lmc[v as usize] > self.eps {
                self.enqueue(v);
            }
        }
        if now > self.e[old as usize].t {
            self.bot = self.add(c, ev(w.start.q, now));
            let mut near = Vec::new();
            self.kd.around(&self.point(self.e[self.bot as usize]), r, &mut near);
            near.extend(ahead);
            near.sort_unstable();
            near.dedup();
            for u in near {
                if u != self.bot && w.reachable(self.here(self.bot), self.here(u)) {
                    self.way(w, self.bot, u, true);
                }
            }
        }
        let bot = self.bot;
        self.choose(c, bot, r);
        self.enqueue(bot);
        self.settle(c, r);
        self.tell(c);
    }

    /// The nodes from one of them to the goal, as far as it goes.
    fn chain(&self, mut v: u32) -> Vec<u32> {
        let mut out = vec![v];
        while self.up[v as usize] != NONE && out.len() <= self.e.len() {
            v = self.ways[self.up[v as usize] as usize].b;
            out.push(v);
        }
        out
    }

    /// Offers the way of the vehicle, if there is one.
    fn tell(&mut self, c: &mut Ctx) {
        if self.lmc[self.bot as usize].is_infinite() {
            return;
        }
        let way = self.chain(self.bot);
        // The goal is the first node.
        if way.last() != Some(&0) {
            return;
        }
        let p: Vec<Event> = way.into_iter().map(|v| self.here(v)).collect();
        let cost = c.cost(&p);
        c.offer(p, cost);
    }

    /// Puts one sample into the graph.
    fn grow(&mut self, c: &mut Ctx) {
        let w = c.w;
        let bot = self.bot;
        // Now and then toward the vehicle, as long as it has no way.
        let to = if self.lmc[bot as usize].is_infinite() && c.rng.unit() < c.set.goal_bias {
            self.e[bot as usize]
        } else {
            let e = c.sample();
            ev(e.q, e.t + self.now)
        };
        let p = self.point(to);
        let near = if w.moving { self.kd.nearest_in_cone(&p, -1.0, w.vmax / self.val.pace) } else { self.kd.nearest(&p, |i| i != bot) };
        let Some((near, _)) = near else { return };
        // At most one step from there toward the sample.
        let from = self.e[near as usize];
        let far = (to.q - from.q).len().max(if w.moving { (to.t - from.t).abs() * self.brisk * 0.2 } else { 0.0 });
        let e = if far <= self.val.step { to } else { from.lerp(to, self.val.step / far) };
        if e.gap2(from) < 1e-24 || e == self.e[bot as usize] {
            // The vehicle is a node already; the way to it is all that is new.
            if e == self.e[bot as usize] && near != bot && !self.out[bot as usize].iter().any(|&y| self.ways[y as usize].b == near) {
                self.way(w, bot, near, true);
                let r = self.radius(w);
                self.choose(c, bot, r);
                self.enqueue(bot);
                self.settle(c, r);
                self.tell(c);
            }
            return;
        }
        if !c.probe.free_at(ev(e.q, e.t - self.now)) {
            return;
        }
        let r = self.radius(w);
        let mut around = Vec::new();
        self.kd.around(&self.point(e), r, &mut around);
        if !around.contains(&near) {
            around.push(near);
        }
        if let Some(t) = &mut c.trace {
            t.ring(ev(e.q, e.t - self.now), r);
        }
        let v = self.add(c, e);
        for u in around {
            // What lies behind the vehicle is of no use.
            if self.e[u as usize].t < self.now {
                continue;
            }
            let (x, y) = (self.here(v), self.here(u));
            if w.reachable(x, y) {
                self.way(w, v, u, true);
            }
            if w.reachable(y, x) {
                self.way(w, u, v, false);
            }
        }
        // The vehicle takes every node within a step, as the goal does in RRT*.
        let b = self.here(bot);
        if (b.q - e.q).len() <= self.val.step && w.reachable(b, self.here(v)) && !self.into[v as usize].iter().any(|&y| self.ways[y as usize].a == bot) {
            self.way(w, bot, v, false);
        }
        self.choose(c, v, r);
        if self.lmc[v as usize].is_infinite() && !self.lasting {
            return;
        }
        self.spread(c, v, r);
        self.g[v as usize] = self.lmc[v as usize];
        self.settle(c, r);
        self.tell(c);
    }

    /// Samples until the run is over.
    pub fn search(&mut self, c: &mut Ctx) {
        while !c.done() && c.another() {
            self.grow(c);
        }
    }
}

/// A single run, in which nothing changes.
pub fn plan(c: &mut Ctx) {
    Web::new(c, false).search(c);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::examples::text;
    use crate::map::scene::Scene;
    use crate::planner::Settings;

    /// The least cost from the vehicle to the goal over the ways that are free, of all nodes and with fresh checks. `all` also takes
    /// the ways that a node has given up since because they had become longer than the radius.
    fn least(x: &Web, c: &Ctx, all: bool) -> f64 {
        let mut cost = vec![f64::INFINITY; x.e.len()];
        cost[0] = 0.0;
        // Every way leads to a later event, so the latest node comes first and is done then.
        let mut order: Vec<usize> = (0..x.e.len()).collect();
        order.sort_by(|&a, &b| x.e[b].t.total_cmp(&x.e[a].t));
        let kept: std::collections::HashSet<u32> = x.out.iter().flatten().copied().collect();
        let mut from = vec![Vec::new(); x.e.len()];
        (0..x.ways.len()).filter(|&y| all || kept.contains(&(y as u32))).for_each(|y| from[x.ways[y].a as usize].push(y));
        for v in order {
            for &y in &from[v] {
                let on = x.ways[y].cost + cost[x.ways[y].b as usize];
                if on < cost[v] && c.probe.free(x.here(x.ways[y].a), x.here(x.ways[y].b)) {
                    cost[v] = on;
                }
            }
        }
        cost[x.bot as usize]
    }

    #[test]
    fn the_vehicle_has_the_best_way_of_the_graph_also_after_a_change() {
        for (name, seed) in [("low-altitude-traffic", 1), ("low-altitude-traffic", 2), ("air-corridor", 3), ("lanes", 4)] {
            let map = Scene::read(&text(name).unwrap()).unwrap();
            let w = World::new(&map).unwrap();
            let set = Settings { planner: ID.into(), samples: 3000, stop_at_goal: false, seed, ..Default::default() };
            let val = Values::of(&w, &set).unwrap();
            let mut c = Ctx::new(&w, set.clone(), val, seed, false, &|| 0.0, &|_, _| true);
            let mut x = Web::new(&mut c, true);
            x.search(&mut c);
            let right = |x: &Web, c: &Ctx, when: &str| {
                let (has, kept, all) = (x.lmc[x.bot as usize], least(x, c, false), least(x, c, true));
                assert!(kept.is_finite(), "{name}: no way {when}");
                // Every node on the way may keep a gain to itself that is not worth passing on.
                let slack = x.eps * x.chain(x.bot).len() as f64;
                assert!(has >= all * (1.0 - 1e-12) && has <= kept + slack, "{name} {when}: {has}, but {kept} or {all}");
            };
            right(&x, &c, "at first");
            // Every other obstacle gets another course, one that blocks the best way among them. Then all have the first one again.
            let other = |k: usize| {
                let mut m = map.clone();
                for o in m.obstacles.iter_mut().skip(1).step_by(2) {
                    if let Some(crate::map::scene::Motion::Velocity(v)) = &mut o.motion {
                        v.0 = v.0 * [0.4, 1.0][k];
                    }
                }
                m
            };
            let touched: Vec<bool> = (0..map.obstacles.len()).map(|i| i % 2 == 1).collect();
            for k in 0..2 {
                let now = World::new(&other(k)).unwrap();
                let mut c = Ctx::new(&now, set.clone(), val, seed + 9, false, &|| 0.0, &|_, _| true);
                x.renew(&mut c, 0.0, &touched);
                right(&x, &c, "after a change");
                // It goes on growing from there.
                c.set.samples = 500;
                x.search(&mut c);
                right(&x, &c, "after more samples");
            }
        }
    }
}
