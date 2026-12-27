//! The experiments behind ApexRRT*, on any map: how a path becomes tight, how good it is, and what other ways of choosing its
//! corners lose.
//!
//! Each of them answers with numbers that the pages draw and the command prints. All are repeatable: equal maps, settings
//! and requests give equal answers, on any number of threads.

use crate::map::scene::{Motion, Obstacle, Pt, Scene};
use crate::map::world::{Edge, Probe, TOUCH, World};
use crate::math::{Event, Rng, V3, action, ev, v3};
use crate::planner::apex_rrt;
use crate::planner::{Clock, Go, Settings, round, run, threads};
use crate::rewire::exact::{each, tally};
use crate::rewire::loom::Loom;
use crate::rewire::rails::Yarn;
use crate::rewire::sides::{self, MOST};
use crate::rewire::taut::{Chain, Contact, Rewirer, chain_of, events};
use crate::rewire::weave::{Node, Weaver, cost};
use serde::Deserialize;
use serde_json::{Value, json};

/// Drafts after which weaving does not try any longer to come to the best path.
const DRAFTS: usize = 100_000;

/// Points as they come in a request.
type Points = Vec<Vec<f64>>;

/// Where a path is asked for, none means the best one that the settings find. Contacts count from 1 along the path.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case", deny_unknown_fields)]
pub enum Study {
    /// The law at every contact of a tight path.
    Contacts {
        #[serde(default)]
        path: Option<Points>,
    },
    /// Many first paths, each improved by several rules, and the orders in which the tight ones touch the edges.
    Rules {
        #[serde(default = "Study::runs")]
        runs: usize,
        /// Attempts of the random shortcuts.
        #[serde(default = "Study::tries")]
        tries: usize,
    },
    /// What the proof has to do, for growing sets of obstacles.
    Search {
        /// Names of the obstacles of each set. Without any the sets grow by one obstacle at a time.
        #[serde(default)]
        sets: Vec<Vec<String>>,
        /// Whether to search without the rule about neighbors as well.
        #[serde(default)]
        bare: bool,
        /// Problems after which a search is given up.
        #[serde(default = "Study::most")]
        most: u64,
    },
    /// The action as a function of the place and the time of one contact.
    Action {
        #[serde(default)]
        path: Option<Points>,
        #[serde(default)]
        contact: Option<usize>,
    },
    /// One obstacle changes its course: how far that moves the contacts, and how many of them have to be rewired.
    Change {
        #[serde(default)]
        path: Option<Points>,
        /// The contact whose obstacle changes.
        #[serde(default)]
        contact: Option<usize>,
        /// Change of its velocity.
        #[serde(default)]
        by: Option<Pt>,
        /// Time from which it is known.
        #[serde(default)]
        from: Option<f64>,
    },
    /// What is lost if a contact is replaced by the best of many random points.
    Samples {
        #[serde(default)]
        path: Option<Points>,
        #[serde(default)]
        contact: Option<usize>,
        #[serde(default = "Study::points")]
        most: usize,
        #[serde(default = "Study::repeats")]
        repeats: usize,
    },
    /// What is lost if the path can bend only at the times of a grid.
    Steps {
        #[serde(default)]
        path: Option<Points>,
        #[serde(default = "Study::finest")]
        most: usize,
    },
    /// How weaving comes to the path: every path that was better than all before, with the drafts that led to it, the ways around what
    /// was in the way of each, how likely the network found them, and which one was taken.
    Ways {
        #[serde(default)]
        path: Option<Points>,
    },
}

impl Study {
    fn runs() -> usize {
        200
    }
    fn tries() -> usize {
        4000
    }
    fn most() -> u64 {
        1_000_000
    }
    fn points() -> usize {
        100_000
    }
    fn repeats() -> usize {
        100
    }
    fn finest() -> usize {
        1000
    }
}

/// Everything that an experiment needs beside its own settings.
struct Lab<'a> {
    s: &'a Scene,
    w: World,
    set: &'a Settings,
    clock: &'a Clock<'a>,
    go: &'a Go<'a>,
}

pub fn study(s: &Scene, set: &Settings, what: &Study, clock: &Clock, go: &Go) -> Result<Value, String> {
    let w = World::new(s)?;
    set.check(&w)?;
    if set.turn {
        return Err("these experiments take corners as points; turn means nothing there".into());
    }
    let lab = Lab { s, w, set, clock, go };
    let answer = match what {
        Study::Contacts { path } => lab.contacts(path),
        Study::Rules { runs, tries } => lab.rules(*runs, *tries),
        Study::Search { sets, bare, most } => lab.search(sets, *bare, *most),
        Study::Action { path, contact } => lab.action(path, *contact),
        Study::Change { path, contact, by, from } => lab.change(path, *contact, by.map(|b| b.0), *from),
        Study::Samples { path, contact, most, repeats } => lab.samples(path, *contact, *most, *repeats),
        Study::Steps { path, most } => lab.steps(path, *most),
        Study::Ways { path } => lab.ways(path),
    };
    // What was cut short says nothing about the map, whatever it has come to.
    if go(0, f64::INFINITY) { answer } else { Err("stopped".into()) }
}

/// An event as the pages and the files have it.
fn put(e: Event) -> [f64; 4] {
    [e.q.x, e.q.y, e.q.z, e.t]
}

fn line(p: &[Event]) -> Value {
    json!(p.iter().map(|&e| put(e)).collect::<Vec<_>>())
}

fn velocity(a: Event, b: Event) -> V3 {
    (b.q - a.q) * (1.0 / (b.t - a.t))
}

fn between(name: &str, x: usize, lo: usize, hi: usize) -> Result<(), String> {
    if (lo..=hi).contains(&x) { Ok(()) } else { Err(format!("{name} must lie between {lo} and {hi}")) }
}

impl Lab<'_> {
    /// The arc length serves as the time where nothing moves.
    fn timed(&self, p: &[Event]) -> Vec<Event> {
        let mut p = p.to_vec();
        if !self.w.moving {
            p.dedup_by(|b, a| (b.q - a.q).len2() < 1e-24);
            let mut t = 0.0;
            for k in 0..p.len() {
                if k > 0 {
                    t += (p[k].q - p[k - 1].q).len();
                }
                p[k].t = t;
            }
        }
        p
    }

    /// The tight path that an experiment is about, each corner of which is a contact with one edge.
    fn subject(&self, path: &Option<Points>) -> Result<Chain, String> {
        let x = self.tight(path)?;
        if !x[1..x.len() - 1].iter().all(Contact::touches) {
            return Err("a corner of this path lies where edges meet, and cannot be told from others".into());
        }
        Ok(x)
    }

    /// Refuses a map on which the vehicle is where it wants to be: there is no path to look at.
    fn somewhere(&self) -> Result<(), String> {
        let there = !self.w.moving && self.w.start.q == self.w.goal.q;
        if there { Err("the straight way is free, so the path touches nothing".into()) } else { Ok(()) }
    }

    /// The given path or the best one that the planner finds, pulled tight.
    fn tight(&self, path: &Option<Points>) -> Result<Chain, String> {
        self.somewhere()?;
        let p = match path {
            Some(p) => {
                let p = crate::api::points(self.s, p)?;
                crate::api::whole(self.s, &p)?;
                p
            }
            None => run(self.s, &self.w, self.set, false, self.clock, self.go)?.0.path,
        };
        if p.len() < 2 {
            return Err("the planner found no path".into());
        }
        if !self.w.path_free(&p, -TOUCH) {
            return Err("the path is not free, so it cannot be pulled tight".into());
        }
        let probe = Probe::new(&self.w);
        let mut r = Rewirer::new(&probe);
        let mut x = chain_of(&self.timed(&p));
        r.rewire(&mut x, false);
        if !self.w.moving {
            // The path got shorter and kept its duration. With its new length as the duration the speed is 1 everywhere.
            let p = self.timed(&events(&x));
            if p.len() == x.len() {
                x.iter_mut().zip(&p).for_each(|(c, e)| c.y.t = e.t);
            }
        }
        if x.len() == 2 {
            return Err("the straight way is free, so the path touches nothing".into());
        }
        Ok(x)
    }

    /// The same for the experiments about the times of the contacts.
    fn moving(&self, path: &Option<Points>) -> Result<Chain, String> {
        if !self.w.moving {
            return Err("this experiment needs obstacles that move".into());
        }
        self.subject(path)
    }

    /// Which contact is meant: the given one, or the one with the greatest jump of the velocity.
    fn chosen(&self, x: &Chain, contact: Option<usize>) -> Result<usize, String> {
        let k = x.len() - 2;
        match contact {
            Some(n) => between("contact", n, 1, k).map(|()| n),
            None => {
                let jump = |n: usize| (velocity(x[n].y, x[n + 1].y) - velocity(x[n - 1].y, x[n].y)).len2();
                Ok((1..=k).max_by(|&a, &b| jump(a).total_cmp(&jump(b))).unwrap_or(1))
            }
        }
    }

    fn obstacle(&self, c: &Contact) -> usize {
        self.w.bodies[c.body].obstacle
    }

    /// The order of a path: obstacle and edge of every contact.
    fn order(&self, x: &Chain) -> Vec<[usize; 2]> {
        x[1..x.len() - 1].iter().map(|c| [if c.touches() { self.obstacle(c) } else { usize::MAX }, c.edge]).collect()
    }

    fn contacts(&self, path: &Option<Points>) -> Result<Value, String> {
        let x = self.subject(path)?;
        let list: Vec<Value> = (1..x.len() - 1)
            .map(|n| {
                let c = &x[n];
                let b = &self.w.bodies[c.body];
                let e = &b.edges[c.edge];
                let (v0, v1) = (velocity(x[n - 1].y, c.y), velocity(c.y, x[n + 1].y));
                let end = |s: f64| {
                    let q = self.w.on(c.body, c.edge, s, c.y.t).q;
                    [q.x, q.y, q.z]
                };
                // Seen along the edge, with the obstacle below and at rest, and the path from left to right.
                let (r0, r1) = (v0 - b.u, v1 - b.u);
                let up = e.away().unit();
                let right = up.cross(e.e);
                let right = if (r0 + r1).dot(right) < 0.0 { -right } else { right };
                // To the right, upward, and along the edge.
                let seen = |v: V3| [v.dot(right), v.dot(up), v.dot(e.e)];
                // From the edge along a face: away from where the other one looks.
                let face = |k: usize| {
                    let d = e.n[k].cross(e.e);
                    seen(if d.dot(e.n[1 - k]) > 0.0 { -d } else { d })
                };
                json!({
                    "obstacle": self.obstacle(c),
                    "edge": c.edge,
                    "at": put(c.y),
                    "section": { "before": seen(r0), "after": seen(r1), "faces": [face(0), face(1)] },
                    "line": [end(0.0), end(e.len)],
                    // What the law keeps: the speed as seen from the obstacle, and the velocity along the edge.
                    "before": (v0 - b.u).len(),
                    "after": (v1 - b.u).len(),
                    "along": [v0.dot(e.e), v1.dot(e.e)],
                    // The jump, which points into the obstacle.
                    "jump": (v1 - v0).len(),
                })
            })
            .collect();
        let p = events(&x);
        // What it was before: the given path, or the first one of a planner that knows nothing of contacts.
        let first = match path {
            Some(q) => crate::api::points(self.s, q)?,
            None => run(self.s, &self.w, &self.plain(), false, self.clock, self.go)?.0.path,
        };
        Ok(
            json!({ "what": "contacts", "cost": self.w.path_cost(&p), "path": self.flat(&p), "first": self.flat(&first), "first_cost": self.w.path_cost(&self.timed(&first)), "contacts": list }),
        )
    }

    /// A path as others expect it: without times where nothing moves.
    fn flat(&self, p: &[Event]) -> Value {
        let t = |e: &Event| if self.w.moving { *e } else { ev(e.q, 0.0) };
        line(&p.iter().map(t).collect::<Vec<_>>())
    }

    /// The settings that give the first path of a planner that knows nothing of contacts.
    fn plain(&self) -> Settings {
        let id = if self.set.planner == apex_rrt::ID { "rrt-connect" } else { &self.set.planner };
        Settings { planner: id.into(), stop_at_goal: true, post: "none".into(), threads: 1, ..self.set.clone() }
    }

    fn rules(&self, runs: usize, tries: usize) -> Result<Value, String> {
        self.somewhere()?;
        between("runs", runs, 1, 100_000)?;
        between("tries", tries, 0, 1_000_000)?;
        let set = self.plain();
        let seeds: Vec<u64> = (0..runs as u64).map(|k| self.set.seed.wrapping_add(k)).collect();
        struct Row {
            seed: u64,
            /// Costs of the first path, after random shortcuts, after contraction and after rewiring.
            cost: [f64; 4],
            taut: bool,
            x: Chain,
        }
        let one = |&seed: &u64| -> Result<Option<Row>, String> {
            if !(self.go)(0, f64::INFINITY) {
                return Ok(None);
            }
            let p = run(self.s, &self.w, &Settings { seed, ..set.clone() }, false, self.clock, self.go)?.0.path;
            if p.len() < 2 {
                return Ok(None);
            }
            let p = self.timed(&p);
            let probe = Probe::new(&self.w);
            let mut r = Rewirer::new(&probe);
            let cost = |x: &Chain| self.w.path_cost(&events(x));
            let cut = self.shortcuts(&p, tries, seed);
            let mut chords = chain_of(&p);
            r.chords(&mut chords);
            let mut x = chain_of(&p);
            let out = r.rewire(&mut x, false);
            Ok(Some(Row { seed, cost: [self.w.path_cost(&p), self.w.path_cost(&cut), cost(&chords), cost(&x)], taut: out.taut, x }))
        };
        let mut rows = Vec::new();
        for r in each(&seeds, threads(), one) {
            rows.extend(r?);
        }
        if rows.is_empty() {
            return Err("no run found a path".into());
        }
        // Paths with one order have one cost; the least comes first.
        let mut orders: Vec<(Vec<[usize; 2]>, Vec<usize>)> = Vec::new();
        for (k, r) in rows.iter().enumerate().filter(|(_, r)| r.taut) {
            let o = self.order(&r.x);
            match orders.iter_mut().find(|x| x.0 == o) {
                Some(x) => x.1.push(k),
                None => orders.push((o, vec![k])),
            }
        }
        orders.sort_by(|a, b| rows[a.1[0]].cost[3].total_cmp(&rows[b.1[0]].cost[3]));
        // The best path that is known: of these runs, or of the planner with all of its samples.
        let own = Settings { planner: apex_rrt::ID.into(), stop_at_goal: false, post: "none".into(), prove: false, ..self.set.clone() };
        let known = run(self.s, &self.w, &own, false, self.clock, self.go)?.0.cost.unwrap_or(f64::INFINITY);
        let best = rows.iter().map(|r| r.cost[3]).fold(known, f64::min);
        let place = |k: usize| orders.iter().position(|o| o.1.contains(&k));
        let list: Vec<Value> = rows
            .iter()
            .enumerate()
            .map(|(k, r)| json!({ "seed": r.seed, "first": r.cost[0], "shortcut": r.cost[1], "contracted": r.cost[2], "tight": r.cost[3], "taut": r.taut, "order": place(k) }))
            .collect();
        let told: Vec<Value> = orders
            .iter()
            .map(|(o, k)| {
                let mean = k.iter().map(|&k| rows[k].cost[0]).sum::<f64>() / k.len() as f64;
                json!({ "contacts": o, "runs": k.len(), "before": mean, "cost": rows[k[0]].cost[3], "path": self.flat(&events(&rows[k[0]].x)) })
            })
            .collect();
        Ok(json!({ "what": "rules", "planner": set.planner, "floor": self.w.floor(), "best": best, "lost": runs - rows.len(), "runs": list, "orders": told }))
    }

    /// Two random points of the path at a time are joined by a straight line where it is free.
    fn shortcuts(&self, p: &[Event], tries: usize, seed: u64) -> Vec<Event> {
        let mut p = p.to_vec();
        let mut g = Rng::new(seed ^ 0x5407);
        for _ in 0..tries {
            // Where nothing moves the time is the arc length, and that gets shorter as well.
            let end = p[p.len() - 1].t;
            let (a, b) = (g.unit() * end, g.unit() * end);
            let (a, b) = (a.min(b), a.max(b));
            // The sides on which the two lie.
            let side = |t: f64| p.partition_point(|e| e.t < t).clamp(1, p.len() - 1) - 1;
            let (i, j) = (side(a), side(b));
            if i == j || b - a < 1e-4 * end {
                continue;
            }
            let on = |k: usize, t: f64| p[k].lerp(p[k + 1], (t - p[k].t) / (p[k + 1].t - p[k].t));
            let (u, v) = (on(i, a), on(j, b));
            if self.w.reachable(u, v) && !self.w.hits(u, v, -1e-9) {
                p.splice(i + 1..j + 1, [u, v]);
                if !self.w.moving {
                    p = self.timed(&p);
                }
            }
        }
        p
    }

    /// The obstacle with this name, or with this number where it has none.
    fn named(&self, name: &str) -> Result<usize, String> {
        let o = &self.s.obstacles;
        let number = || name.parse::<usize>().ok().filter(|n| (1..=o.len()).contains(n)).map(|n| n - 1);
        o.iter().position(|o| !name.is_empty() && o.name == name).or_else(number).ok_or_else(|| format!("there is no obstacle \"{name}\""))
    }

    fn search(&self, sets: &[Vec<String>], bare: bool, most: u64) -> Result<Value, String> {
        between("most", most as usize, 1, 1_000_000_000)?;
        let mut list: Vec<Vec<usize>> = sets.iter().map(|s| s.iter().map(|n| self.named(n)).collect()).collect::<Result<_, _>>()?;
        if list.is_empty() {
            // Those that the best path touches: first what stands still, and the large ones before the small ones.
            let x = self.subject(&None)?;
            let mut all: Vec<usize> = x[1..x.len() - 1].iter().map(|c| self.obstacle(c)).collect();
            all.sort_unstable();
            all.dedup();
            let size = |o: usize| self.w.parts.iter().filter(|p| self.w.bodies[p.body].obstacle == o).map(|p| p.r).fold(0.0, f64::max);
            let moves = |o: usize| self.s.obstacles[o].motion.is_some();
            all.sort_by(|&a, &b| moves(a).cmp(&moves(b)).then(size(b).total_cmp(&size(a))));
            list = (1..=all.len()).map(|n| all[..n].to_vec()).collect();
        }
        let mut rows = Vec::new();
        for ids in &list {
            // The map with these obstacles alone.
            let mut s = Scene { obstacles: ids.iter().map(|&i| self.s.obstacles[i].clone()).collect(), ..self.s.clone() };
            if self.w.moving && !s.moving() {
                // It stays one that takes time, or its costs could not be compared with those of the others.
                s.obstacles.iter_mut().take(1).for_each(|o| o.motion = Some(Motion::Velocity(Pt(V3::ZERO))));
            }
            let w = World::new(&s)?;
            // The search needs a good path to begin with: the better it is, the more is closed.
            let set = Settings { planner: apex_rrt::ID.into(), stop_at_goal: false, prove: false, ..self.set.clone() };
            let (r, _) = run(&s, &w, &set, false, self.clock, self.go)?;
            if r.path.len() < 2 {
                return Err("the planner found no path".into());
            }
            let look = |rule: bool| tally(&w, &r.path, rule, most, threads(), &|_| (self.go)(0, r.cost.unwrap_or(f64::INFINITY)));
            let t = look(true)?;
            let path = t.path.clone().unwrap_or_else(|| r.path.clone());
            let told = |t: &crate::rewire::exact::Tally| json!({ "problems": t.problems, "done": t.done, "open": t.open });
            rows.push(json!({
                "obstacles": ids,
                "edges": t.edges,
                "cost": w.path_cost(&path),
                "contacts": path.len() - 2,
                "path": self.flat(&path),
                "fitting": t.fitting,
                "ruled": told(&t),
                "bare": if bare { told(&look(false)?) } else { Value::Null },
            }));
        }
        Ok(json!({ "what": "search", "floor": self.w.floor(), "sets": rows }))
    }

    fn action(&self, path: &Option<Points>, contact: Option<usize>) -> Result<Value, String> {
        let x = self.moving(path)?;
        let n = self.chosen(&x, contact)?;
        let probe = Probe::new(&self.w);
        let r = Rewirer::new(&probe);
        let (a, k, c) = (x[n - 1].y, x[n], x[n + 1].y);
        let len = self.w.bodies[k.body].edges[k.edge].len;
        let (s, t) = (r.along(&k), k.y.t);
        let cost = |s: f64, t: f64| {
            let y = self.w.on(k.body, k.edge, s, t);
            action(a, y) + action(y, c)
        };
        let least = cost(s, t);
        // The window reaches so far that the action rises by what the whole corner costs.
        let h = Order::new(&self.w, &x, &[n]).second(&x);
        let extra = least - action(a, c);
        let reach = |v: f64| (2.0 * extra / v).sqrt();
        let flat = self.w.dim == 2;
        let (hs, ht) = if flat { (f64::INFINITY, h[0][0]) } else { (h[0][0], h[1][1]) };
        let (s0, s1) = if flat { (s, s) } else { ((s - reach(hs)).max(0.0), (s + reach(hs)).min(len)) };
        // It stays off the times of the neighbors, where the speed would have no end, but always has the best time in it: one of the two
        // lines can be a small part of the whole.
        let gap = |line: f64| (0.02 * (c.t - a.t)).min(0.25 * line);
        let (t0, t1) = ((t - reach(ht)).max(a.t + gap(t - a.t)), (t + reach(ht)).min(c.t - gap(c.t - t)));
        let grid = |a: f64, b: f64, n: usize| -> Vec<f64> { (0..n).map(|k| a + (b - a) * k as f64 / (n.max(2) - 1) as f64).collect() };
        let (ss, ts) = (grid(s0, s1, if flat { 1 } else { 73 }), grid(t0, t1, 73));
        let rows: Vec<Vec<f64>> = ts.iter().map(|&t| ss.iter().map(|&s| cost(s, t) - least).collect()).collect();
        // Where a corner outside of the obstacle ends up if it is only contracted: beside the best place, on the same edge.
        let out = (velocity(k.y, c) - velocity(a, k.y)).unit() * -1.0;
        let (near, soon) = ((k.y.q - a.q).len().min((c.q - k.y.q).len()), (t - a.t).min(c.t - t));
        // Not at the very edge of the window, where its mark would be cut off.
        let inside = |v: f64, a: f64, b: f64| flat && a == b || (a + 0.08 * (b - a)..=b - 0.08 * (b - a)).contains(&v);
        let start = [0.5, 0.25, 0.1].iter().flat_map(|d| [0.4, -0.4, 0.2, -0.2, 0.1, -0.1].map(|l| (d * near, l * soon))).find_map(|(d, l)| {
            let chain = r.tight(a, ev(k.y.q + out * d, t + l), c, 0.0);
            let on = chain.len() == 1 && (chain[0].body, chain[0].edge) == (k.body, k.edge);
            on.then(|| (r.along(&chain[0]), chain[0].y.t)).filter(|z| inside(z.0, s0, s1) && inside(z.1, t0, t1) && cost(z.0, z.1) - least > 1e-3 * extra)
        });
        Ok(json!({
            "what": "action",
            "contact": n,
            "contacts": x.len() - 2,
            "obstacle": self.obstacle(&k),
            "edge": k.edge,
            "length": len,
            "s": ss,
            "t": ts,
            // How much more than the least it costs, a row for each time.
            "more": rows,
            "least": least,
            "best": [s, t],
            "start": start.map(|z| [z.0, z.1]),
            "path": self.flat(&events(&x)),
        }))
    }

    fn change(&self, path: &Option<Points>, contact: Option<usize>, by: Option<V3>, from: Option<f64>) -> Result<Value, String> {
        let x = self.moving(path)?;
        let k = x.len() - 2;
        if self.w.bodies.iter().any(|b| b.t0.is_finite() || b.t1.is_finite()) {
            return Err("this experiment needs obstacles that move uniformly".into());
        }
        let moves = |n: usize| self.s.obstacles[self.obstacle(&x[n])].motion.is_some();
        let list = match contact {
            Some(_) => vec![self.chosen(&x, contact)?],
            // From the middle on, so that there is something to see on both sides.
            None => {
                // Where the path touches only what stands still, one of those begins to move.
                let any = (1..=k).any(moves);
                let mut l: Vec<usize> = (1..=k).filter(|&n| moves(n) || !any).collect();
                l.sort_by_key(|n| (2 * n).abs_diff(k + 1));
                l
            }
        };
        if list.is_empty() {
            return Err("the straight way is free, so the path touches nothing".into());
        }
        let whole = self.w.goal.t;
        if from.is_some_and(|f| !(0.0..=whole).contains(&f)) {
            return Err("from must lie between 0 and the duration of the map".into());
        }
        if by.is_some_and(|v| !v.finite() || v.len() > 1e6) {
            return Err("by must be a velocity".into());
        }
        let speed = (self.w.goal.q - self.w.start.q).len() / whole;
        // Without a wish the obstacle comes a little nearer to the path or moves away from it, as much as leaves the order alone.
        for share in if by.is_some() { &[0.0][..] } else { &[0.06, -0.06, 0.03, -0.03, 0.01, -0.01, 0.003, -0.003] } {
            for &m in &list {
                let out = (velocity(x[m].y, x[m + 1].y) - velocity(x[m - 1].y, x[m].y)).unit() * -1.0;
                let short = |x: f64| if x.abs() < 1e-9 { 0.0 } else { round(x.abs()).copysign(x) };
                let v = out * (share * speed);
                let by = by.unwrap_or(v3(short(v.x), short(v.y), short(v.z)));
                let from = from.unwrap_or_else(|| round((x[m].y.t - 3.0 / 14.0 * whole).max(1e-9)));
                if let Some(r) = self.changed(&x, m, self.obstacle(&x[m]), by, from, speed)? {
                    return Ok(r);
                }
            }
        }
        Err("after this change the best path touches the edges in another order; try a smaller one".into())
    }

    /// What one change does, if the order stays the same.
    fn changed(&self, x: &Chain, m: usize, o: usize, by: V3, from: f64, speed: f64) -> Result<Option<Value>, String> {
        let mut s = self.s.clone();
        s.obstacles[o] = turned(&s.obstacles[o], by, from);
        let w = World::new(&s)?;
        let probe = Probe::new(&w);
        let r = Rewirer::new(&probe);
        if w.bodies.len() != self.w.bodies.len() {
            return Ok(None);
        }
        // The contacts move along with their edges, before anything is rewired.
        let old = Rewirer::new(&probe);
        let own = Probe::new(&self.w);
        let was = Rewirer::new(&own);
        let mut z0 = x.clone();
        for (c, b) in z0.iter_mut().zip(x).filter(|c| c.0.touches()) {
            // What stands still has no edges outside of the map, and what moves has: the same edge can have another number then.
            let line = self.w.bodies[b.body].edges[b.edge].e;
            let shift = if self.obstacle(b) == o { by * (b.y.t - from) } else { V3::ZERO };
            let (at, body) = (b.y.q + shift, &w.bodies[b.body]);
            let near = |e: &Edge| {
                let d = at - (e.w + body.u * b.y.t);
                (d - e.e * d.dot(e.e).clamp(0.0, e.len)).len2()
            };
            let same = body.edges.iter().enumerate().filter(|(_, e)| e.e.dot(line) > 1.0 - 1e-9);
            let Some((edge, e)) = same.min_by(|p, q| near(p.1).total_cmp(&near(q.1))) else { return Ok(None) };
            let along = if w.dim == 2 { was.along(b) } else { (at - (e.w + body.u * b.y.t)).dot(e.e) };
            *c = old.at(b.body, edge, along, b.y.t);
        }
        let k = x.len() - 2;
        let all: Vec<usize> = (1..=k).collect();
        let mut z1 = z0.clone();
        Order::new(&w, &z0, &all).settle(&r, &mut z1);
        let p = events(&z1);
        let inner = z1[1..=k].iter().all(|c| w.dim == 2 || (1e-9..=w.bodies[c.body].edges[c.edge].len - 1e-9).contains(&r.along(c)));
        if !inner || !w.path_free(&p, -TOUCH) || !p.windows(2).all(|q| w.reachable(q[0], q[1])) {
            return Ok(None);
        }
        // Place and time in one unit of length.
        let moved: Vec<f64> = (1..=k)
            .map(|n| {
                let ds = if w.dim == 2 { 0.0 } else { r.along(&z1[n]) - r.along(&z0[n]) };
                let dt = (z1[n].y.t - z0[n].y.t) * speed;
                (ds * ds + dt * dt).sqrt()
            })
            .collect();
        let order = Order::new(&w, &z0, &all);
        // The spectrum of the second derivatives at both ends of the change gives the rate at which it dies out.
        let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
        for z in [&z0, &z1] {
            let v = spectrum(order.scaled(z, speed));
            lo = lo.min(v.iter().copied().fold(f64::INFINITY, f64::min));
            hi = hi.max(v.iter().copied().fold(0.0, f64::max));
        }
        let chi = hi / lo;
        let root = chi.sqrt();
        let rho = (root - 1.0) / (root + 1.0);
        let c0 = (1.0 / lo).max((1.0 + root).powi(2) / (2.0 * hi));
        // Slopes of the action at the contacts that nobody has moved yet.
        let g = order.first(&z0);
        let mut slope = vec![0.0f64; k];
        for (v, g) in order.v.iter().zip(&g) {
            let g = if v.time { g / speed } else { *g };
            slope[v.n - 1] = slope[v.n - 1].hypot(g);
        }
        let bound: Vec<f64> = (0..k).map(|n| c0 * (0..k).map(|j| rho.powi(n.abs_diff(j) as i32) * slope[j]).sum::<f64>()).collect();
        let cost = |x: &Chain| w.path_cost(&events(x));
        let (before, after) = (cost(&z0), cost(&z1));
        // Only the contacts of an interval around the change may move.
        let mut part = Vec::new();
        for wide in 0..k {
            let some: Vec<usize> = (1..=k).filter(|n| n.abs_diff(m) <= wide).collect();
            let mut z = z0.clone();
            Order::new(&w, &z0, &some).settle(&r, &mut z);
            part.push(json!({ "contacts": some.len(), "share": 100.0 * (1.0 - (cost(&z) - after) / (before - after)) }));
            if some.len() == k || part.len() == 9 {
                break;
            }
        }
        let list: Vec<Value> = (1..=k).map(|n| json!({ "obstacle": self.obstacle(&x[n]), "moved": moved[n - 1], "bound": bound[n - 1] })).collect();
        Ok(Some(json!({
            "what": "change",
            "contact": m,
            "obstacle": o,
            "by": [by.x, by.y, by.z],
            "from": from,
            "contacts": list,
            "intervals": part,
            "ratio": chi,
            "decay": rho,
            "gain": before - after,
            "cost": after,
            "before": line(&events(x)),
            "after": line(&p),
            "map": s,
        })))
    }

    fn samples(&self, path: &Option<Points>, contact: Option<usize>, most: usize, repeats: usize) -> Result<Value, String> {
        between("most", most, 100, 10_000_000)?;
        between("repeats", repeats, 4, 10_000)?;
        let x = self.moving(path)?;
        let n = self.chosen(&x, contact)?;
        let (a, k, c) = (x[n - 1].y, x[n], x[n + 1].y);
        let parts = &self.w.parts[self.w.bodies[k.body].parts.clone()];
        let blocked = |a: Event, b: Event| parts.iter().any(|p| p.cut(a, b, -1e-9).is_some());
        let least = action(a, k.y) + action(k.y, c);
        let extra = least - action(a, c);
        let span = c.t - a.t;
        let d = self.w.dim as f64;
        // Sizes in steps of about three.
        let sizes: Vec<usize> = (4..).map(|k| if k % 2 == 0 { 10usize.pow(k / 2) } else { 3 * 10usize.pow(k / 2) }).take_while(|&s| s <= most).collect();
        let seeds: Vec<u64> = (0..repeats as u64).map(|k| self.set.seed.wrapping_add(k)).collect();
        let runs = each(&seeds, threads(), |&seed| {
            let mut g = Rng::new(seed ^ 0x5a3b);
            let (mut best, mut done) = (f64::INFINITY, 0);
            let mut out = Vec::new();
            for &size in &sizes {
                while done < size {
                    // Even over the set in which a path of four times the excess can pass: a ball at each time, wide in the middle.
                    let r = g.unit();
                    let wide = 4.0 * r * (1.0 - r);
                    if g.unit() > wide.powf(d / 2.0) {
                        continue;
                    }
                    done += 1;
                    let t = a.t + r * span;
                    let mid = a.q + (c.q - a.q) * r;
                    let y = ev(mid + g.ball(self.w.dim) * (0.5 * wide * span * 4.0 * extra).sqrt(), t);
                    if t <= a.t || t >= c.t {
                        continue;
                    }
                    let cost = action(a, y) + action(y, c);
                    if cost < best && !blocked(a, y) && !blocked(y, c) {
                        best = cost;
                    }
                }
                out.push(best - least);
                if !(self.go)(0, f64::INFINITY) {
                    break;
                }
            }
            out
        });
        let rows: Vec<Value> = sizes
            .iter()
            .enumerate()
            .filter_map(|(k, &size)| {
                let mut v: Vec<f64> = runs.iter().filter_map(|r| r.get(k).copied()).collect();
                v.sort_by(f64::total_cmp);
                let at = |q: f64| v.get(((v.len() - 1) as f64 * q).round() as usize).copied().filter(|x| x.is_finite());
                (v.len() == repeats).then(|| json!({ "samples": size, "low": at(0.25), "middle": at(0.5), "high": at(0.75) }))
            })
            .collect();
        // Points that lose no more than a little fill a region: along the moving edge it is as wide as the root of the loss, and
        // across it as wide as the loss. That gives the rate at which the best of many comes closer.
        let slope = -1.0 / (2.0 + (d - 1.0) / 2.0);
        Ok(
            json!({ "what": "samples", "contact": n, "contacts": x.len() - 2, "obstacle": self.obstacle(&k), "extra": extra, "slope": slope, "rows": rows, "path": self.flat(&events(&x)) }),
        )
    }

    fn steps(&self, path: &Option<Points>, most: usize) -> Result<Value, String> {
        let x = self.moving(path)?;
        let k = x.len() - 2;
        between("most", most, k + 1, 100_000)?;
        let all: Vec<usize> = (1..=k).collect();
        let order = Order::new(&self.w, &x, &all);
        let h = order.second(&x);
        // Second derivatives by the times alone, when the places follow them.
        let times: Vec<usize> = (0..order.v.len()).filter(|&i| order.v[i].time).collect();
        let places: Vec<usize> = (0..order.v.len()).filter(|&i| !order.v[i].time).collect();
        let pick = |a: &[usize], b: &[usize]| -> Vec<Vec<f64>> { a.iter().map(|&i| b.iter().map(|&j| h[i][j]).collect()).collect() };
        let mut st = pick(&times, &times);
        if !places.is_empty() {
            let cross = pick(&places, &times);
            for j in 0..k {
                let col: Vec<f64> = cross.iter().map(|r| r[j]).collect();
                let y = solve(pick(&places, &places), col);
                for (i, row) in st.iter_mut().enumerate() {
                    row[j] -= cross.iter().zip(&y).map(|(c, y)| c[i] * y).sum::<f64>();
                }
            }
        }
        let trace: f64 = (0..k).map(|i| st[i][i]).sum();
        let at: Vec<f64> = x[1..=k].iter().map(|c| c.y.t).collect();
        let least = self.w.path_cost(&events(&x));
        let whole = self.w.goal.t;
        let first = (k + 1).max(24).min(most);
        let mut sizes: Vec<usize> = (0..160).map(|i| (first as f64 * libm::pow(most as f64 / first as f64, i as f64 / 159.0)).round() as usize).collect();
        sizes.dedup();
        let rows = each(&sizes, threads(), |&m| {
            let step = whole / m as f64;
            let form = |z: &[f64]| -> f64 {
                let d: Vec<f64> = z.iter().zip(&at).map(|(z, t)| z * step - t).collect();
                0.5 * d.iter().zip(&st).map(|(a, r)| a * r.iter().zip(&d).map(|(h, b)| h * b).sum::<f64>()).sum::<f64>()
            };
            let mut g = Rng::new(self.set.seed ^ m as u64);
            let mut best: Option<(f64, Vec<f64>)> = None;
            // The best times of the grid for the quadratic form: from the nearest ones on, one to four neighbors move at a time.
            for turn in 0..40 {
                let mut z: Vec<f64> = at.iter().map(|t| (t / step + if turn > 0 { g.unit() - 0.5 } else { 0.0 }).round()).collect();
                let mut v = form(&z);
                let mut on = true;
                while on {
                    on = false;
                    for i in 0..k {
                        for j in i..k.min(i + 4) {
                            for by in [1.0, -1.0] {
                                let mut y = z.clone();
                                y[i..=j].iter_mut().for_each(|y| *y += by);
                                let u = form(&y);
                                if u < v - 1e-15 {
                                    (z, v, on) = (y, u, true);
                                }
                            }
                        }
                    }
                }
                if best.as_ref().is_none_or(|b| v < b.0) {
                    best = Some((v, z));
                }
            }
            // The true action of these times, with the best places for them.
            let probe = Probe::new(&self.w);
            let r = Rewirer::new(&probe);
            let z = best?.1;
            let mut y = x.clone();
            for (n, z) in z.iter().enumerate() {
                let c = &x[n + 1];
                y[n + 1] = r.at(c.body, c.edge, r.along(c), z * step);
            }
            if !(self.go)(0, f64::INFINITY) || y.windows(2).any(|q| q[1].y.t - q[0].y.t < 0.5 * step) {
                return None;
            }
            Order { w: &self.w, v: order.v.iter().filter(|v| !v.time).copied().collect() }.settle(&r, &mut y);
            let p = events(&y);
            Some(json!({ "steps": m, "loss": self.w.path_cost(&p) - least, "bound": step * step / 8.0 * trace, "free": self.w.path_free(&p, -TOUCH) }))
        });
        let rows: Vec<Value> = rows.into_iter().flatten().collect();
        Ok(json!({ "what": "steps", "contacts": k, "cost": least, "trace": trace, "rows": rows, "path": self.flat(&events(&x)) }))
    }

    fn ways(&self, path: &Option<Points>) -> Result<Value, String> {
        // Only its cost counts, wherever its corners are.
        let mut best = self.tight(path)?;
        apex_rrt::level(&self.w, &mut best);
        let probe = Probe::new(&self.w);
        let r = Rewirer::new(&probe);
        let yarn = Yarn::new(&self.w);
        let mut v = Weaver::new(&r, &yarn);
        v.watch = true;
        let price = |x: &Chain| self.w.path_cost(&events(x));
        let mut loom = Loom::new(vec![best[0], best[best.len() - 1]], self.set.seed);
        let least = cost(&best) * (1.0 + 1e-6);
        let mut turns: Vec<Value> = Vec::new();
        let mut tries = 0;
        while loom.best() > least && v.steps < DRAFTS && (self.go)(0, f64::INFINITY) {
            tries += 1;
            if !loom.turn(&mut v, self.set.guess) {
                continue;
            }
            // The drafts from the first one to the new path.
            let rows: Vec<Value> = v
                .descent()
                .iter()
                .map(|(draft, ways, right)| {
                    let one = |(w, s): (&&Node, f64)| json!({ "cost": price(&w.x), "share": s, "sees": w.sees, "path": self.flat(&events(&w.x)) });
                    json!({
                        "draft": self.flat(&events(&draft.x)),
                        "cost": price(&draft.x),
                        "obstacle": draft.body.map(|b| self.w.bodies[b].obstacle),
                        "ways": ways.iter().zip(likely(ways)).map(one).collect::<Vec<_>>(),
                        "right": right,
                    })
                })
                .collect();
            let x = &loom.pool[0].x;
            turns.push(json!({ "tries": tries, "drafts": v.steps, "cost": price(x), "path": self.flat(&events(x)), "rows": rows }));
        }
        if turns.is_empty() {
            return Err("weaving finds no path on this map".into());
        }
        // Weaving alone can come further than the planner did with few samples.
        if loom.best() < cost(&best) {
            best = loom.pool[0].x.clone();
        }
        Ok(
            json!({ "what": "ways", "floor": self.w.floor(), "cost": price(&best), "path": self.flat(&events(&best)), "tries": tries, "drafts": v.steps, "turns": turns }),
        )
    }
}

/// How likely the network finds each of some ways to be the right one.
fn likely(ways: &[&Node]) -> Vec<f64> {
    let sees: Vec<_> = ways.iter().take(MOST).map(|d| d.sees).collect();
    let mut say = vec![0.0; sees.len()];
    sides::weigh(&sees, &mut say);
    let top = say.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let e: Vec<f64> = say.iter().map(|s| libm::exp((s - top) as f64)).collect();
    let sum: f64 = e.iter().sum();
    e.iter().map(|e| e / sum).collect()
}

/// The obstacle with another velocity from a moment on, as a plan sees it that knows only the present course.
fn turned(o: &Obstacle, by: V3, from: f64) -> Obstacle {
    let mut o = o.clone();
    let back = by * -from;
    let shift = |p: &mut [f64; 2]| (p[0], p[1]) = (p[0] + back.x, p[1] + back.y);
    o.outline.iter_mut().for_each(shift);
    o.holes.iter_mut().flatten().for_each(shift);
    if let Some(z) = &mut o.z {
        z.iter_mut().for_each(|z| *z += back.z);
    }
    o.points.iter_mut().for_each(|p| *p += back);
    let v = if let Some(Motion::Velocity(v)) = &o.motion { v.0 } else { V3::ZERO };
    o.motion = Some(Motion::Velocity(Pt(v + by)));
    o
}

/// One number that can change: the place of a contact on its edge, or its time.
#[derive(Clone, Copy)]
struct Var {
    n: usize,
    time: bool,
    /// How the event changes with it.
    q: V3,
    t: f64,
}

/// The action of a chain as a function of some of its contacts, all others and the edges fixed. It is convex.
struct Order<'a> {
    w: &'a World,
    v: Vec<Var>,
}

impl<'a> Order<'a> {
    fn new(w: &'a World, x: &Chain, open: &[usize]) -> Order<'a> {
        let mut v = Vec::new();
        for &n in open {
            let b = &w.bodies[x[n].body];
            // The edges of a flat map stand upright, so only the time is left.
            if w.dim == 3 {
                v.push(Var { n, time: false, q: b.edges[x[n].edge].e, t: 0.0 });
            }
            v.push(Var { n, time: true, q: b.u, t: 1.0 });
        }
        Order { w, v }
    }

    /// First derivatives.
    fn first(&self, x: &Chain) -> Vec<f64> {
        self.v
            .iter()
            .map(|v| {
                let (a, b) = (velocity(x[v.n - 1].y, x[v.n].y), velocity(x[v.n].y, x[v.n + 1].y));
                (a - b).dot(v.q) - 0.5 * (a.len2() - b.len2()) * v.t
            })
            .collect()
    }

    /// Second derivatives. Only neighbors are coupled.
    fn second(&self, x: &Chain) -> Vec<Vec<f64>> {
        let mut h = vec![vec![0.0; self.v.len()]; self.v.len()];
        for k in 0..x.len() - 1 {
            let v = velocity(x[k].y, x[k + 1].y);
            let i = 1.0 / (x[k + 1].y.t - x[k].y.t);
            // How the two ends of this side pull at it.
            let pull: Vec<(usize, V3)> = self
                .v
                .iter()
                .enumerate()
                .filter(|(_, d)| d.n == k || d.n == k + 1)
                .map(|(j, d)| (j, (d.q - v * d.t) * if d.n == k { -1.0 } else { 1.0 }))
                .collect();
            for &(a, p) in &pull {
                for &(b, q) in &pull {
                    h[a][b] += i * p.dot(q);
                }
            }
        }
        h
    }

    /// The same with times measured as lengths.
    fn scaled(&self, x: &Chain, speed: f64) -> Vec<Vec<f64>> {
        let mut h = self.second(x);
        let f: Vec<f64> = self.v.iter().map(|v| if v.time { 1.0 / speed } else { 1.0 }).collect();
        for (r, a) in h.iter_mut().zip(&f) {
            r.iter_mut().zip(&f).for_each(|(h, b)| *h *= a * b);
        }
        h
    }

    /// Moves the open contacts to where the action is least, whatever is in the way.
    fn settle(&self, r: &Rewirer, x: &mut Chain) {
        let cost = |x: &Chain| self.w.path_cost(&events(x));
        for _ in 0..60 {
            let g = self.first(x);
            if g.iter().fold(0.0f64, |m, g| m.max(g.abs())) < 1e-12 {
                return;
            }
            let d = solve(self.second(x), g.iter().map(|g| -g).collect());
            let start = cost(x);
            let step = |f: f64| {
                let mut y = x.clone();
                for (v, d) in self.v.iter().zip(&d) {
                    let c = y[v.n];
                    let len = self.w.bodies[c.body].edges[c.edge].len;
                    let (s, t) = (r.along(&c), c.y.t);
                    y[v.n] = if v.time { r.at(c.body, c.edge, s, t + f * d) } else { r.at(c.body, c.edge, (s + f * d).clamp(0.0, len), t) };
                }
                y
            };
            let mut f = 1.0;
            let next = loop {
                let y = step(f);
                if y.windows(2).all(|q| q[1].y.t > q[0].y.t) && cost(&y) <= start + 1e-13 * start {
                    break Some(y);
                }
                f /= 2.0;
                if f < 1e-9 {
                    break None;
                }
            };
            let Some(y) = next else { return };
            *x = y;
        }
    }
}

/// Solution of a symmetric system by elimination with the largest pivot.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        let p = (i..n).max_by(|&p, &q| a[p][i].abs().total_cmp(&a[q][i].abs())).unwrap_or(i);
        a.swap(i, p);
        b.swap(i, p);
        for j in i + 1..n {
            let f = a[j][i] / a[i][i];
            if f != 0.0 {
                let (up, down) = a.split_at_mut(j);
                down[0][i..].iter_mut().zip(&up[i][i..]).for_each(|(x, y)| *x -= f * y);
                b[j] -= f * b[i];
            }
        }
    }
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * b[j]).sum();
        b[i] = (b[i] - s) / a[i][i];
    }
    b
}

/// Eigenvalues of a symmetric matrix, by rotations that make one pair after the other vanish.
fn spectrum(mut a: Vec<Vec<f64>>) -> Vec<f64> {
    let n = a.len();
    for _ in 0..60 {
        let off: f64 = (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        let all: f64 = (0..n).map(|i| a[i][i] * a[i][i]).sum();
        if off <= 1e-24 * all {
            break;
        }
        for i in 0..n {
            for j in 0..i {
                if a[i][j] == 0.0 {
                    continue;
                }
                let th = (a[j][j] - a[i][i]) / (2.0 * a[i][j]);
                let t = th.signum() / (th.abs() + (th * th + 1.0).sqrt());
                let t = if th == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for r in a.iter_mut() {
                    (r[i], r[j]) = (c * r[i] - s * r[j], s * r[i] + c * r[j]);
                }
                for k in 0..n {
                    (a[i][k], a[j][k]) = (c * a[i][k] - s * a[j][k], s * a[i][k] + c * a[j][k]);
                }
            }
        }
    }
    (0..n).map(|i| a[i][i]).collect()
}
