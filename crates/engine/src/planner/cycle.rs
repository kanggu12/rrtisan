//! Flights in which the obstacles change their course: at every cycle the vehicle learns the new velocities and plans
//! the rest of its way again, from where it is.
//!
//! Three ways to do that are compared. `cycle` keeps the paths of the last cycle, moves their contacts with the edges
//! that they touch, rewires only the interval that a change has reached, and begins the next search with them. RRT^X keeps its
//! graph instead and repairs that.
//! `again` starts a planner from nothing. `once` flies the first path to the end.

use super::{Clock, Ctx, Go, Settings, Values, apex_rrt, info, post, refuses, rrtx, start};
use crate::check::{Verdict, distance_to, judge};
use crate::map::scene::{Key, Motion, Pt, Scene};
use crate::map::world::{Shapes, TOUCH, World};
use crate::math::{Event, Rng, V3, action, ev};
use crate::rewire::taut::{Chain, Rewirer, chain_of, events};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Drill {
    /// `cycle`, `again` or `once`.
    pub how: String,
    /// Seconds between two cycles.
    pub every: f64,
    /// Greatest change of the velocity of an obstacle at a cycle. Left out, it is six hundredths of the top speed of
    /// the vehicle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<f64>,
    /// Share of the moving obstacles that change at a cycle.
    pub share: f64,
    /// Seed of the changes. Equal seeds give equal changes for every planner.
    pub seed: u64,
}

impl Default for Drill {
    fn default() -> Drill {
        Drill { how: String::new(), every: 1.0, change: None, share: 0.3, seed: 1 }
    }
}

/// One cycle.
#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub t: f64,
    /// Planning time, and the part of it that went into the paths of the last cycle.
    pub ms: f64,
    pub mend_ms: f64,
    /// Cost of the rest of the way.
    pub rest: f64,
    /// Obstacles that have changed their course.
    pub changed: Vec<usize>,
    /// Corners that were rewired, of how many.
    pub rewired: usize,
    pub corners: usize,
    /// Paths that were kept, and paths that a change has blocked for good.
    pub kept: usize,
    pub lost: usize,
    /// Where the path comes from: `kept`, `new`, or `old` if the planner found none.
    pub from: String,
    /// The planned rest of the way.
    #[serde(serialize_with = "super::points")]
    pub path: Vec<Event>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Flown {
    pub drill: Drill,
    pub settings: Settings,
    pub steps: Vec<Step>,
    /// The way as it was flown.
    #[serde(serialize_with = "super::points")]
    pub path: Vec<Event>,
    pub cost: f64,
    /// Cost of the best path that was found with all changes known from the beginning.
    pub hindsight: Option<f64>,
    /// Checks the flown way against the radius alone: a sudden change can take the margin away.
    pub verdict: Verdict,
    /// The map with the courses that the obstacles have really taken.
    pub map: Scene,
    pub hash: String,
}

/// A corner of a kept path in the time of the map, with the obstacle that it touches.
type Kept = Vec<(Event, Option<usize>)>;

/// Whether a planner has something that it can take from one cycle to the next.
pub fn keeps(id: &str) -> bool {
    [apex_rrt::ID, rrtx::ID].contains(&id)
}

/// Paths that are kept from cycle to cycle.
const POOL: usize = 8;

/// Share of a limit of time that goes at most into what is kept.
const MENDING: f64 = 0.5;

pub fn drill(s: &Scene, set: &Settings, d: &Drill, clock: &Clock, go: &Go) -> Result<Flown, String> {
    let p = info(&set.planner).ok_or_else(|| format!("there is no planner \"{}\"", set.planner))?;
    // The vehicle would be on an arc when it hears of a change.
    if set.turn {
        return Err("a flight with changes on the way takes corners as points; turn means nothing there".into());
    }
    // Unless it is said, the planner that can keep its paths does so, and the others start anew.
    let how = match d.how.as_str() {
        "" => if keeps(p.id) { "cycle" } else { "again" }.to_string(),
        "cycle" | "again" | "once" => d.how.clone(),
        other => return Err(format!("there is no way of replanning called \"{other}\"; choose one of cycle, again, once")),
    };
    let d = &Drill { how, ..d.clone() };
    if d.how == "cycle" && !keeps(p.id) {
        return Err("only ApexRRT* keeps its paths, and RRTX its graph; the others start anew".into());
    }
    let first = World::new(s)?;
    if !first.moving {
        return Err("the obstacles of this map do not move".into());
    }
    if let Some(why) = refuses(p, &first) {
        return Err(why);
    }
    set.check(&first)?;
    let set = &Settings { planner: p.id.into(), ..set.clone() };
    let end = first.goal;
    if !(d.every > 0.0 && end.t / d.every <= 1000.0) {
        return Err("every must be positive and give a thousand cycles at most".into());
    }
    let change = d.change.unwrap_or(super::round(0.06 * first.vmax));
    if !((0.0..=1e6).contains(&change) && (0.0..=1.0).contains(&d.share)) {
        return Err("change must lie between 0 and 1000000, and share between 0 and 1".into());
    }
    let room = s.vehicle.radius + s.vehicle.margin;
    let mut rooms = vec![room; s.obstacles.len()];
    let mut shapes = Shapes::new(s, &rooms)?;
    let mut truth = s.clone();
    let mut seeds = Rng::new(set.seed);
    let mut turns = Rng::new(d.seed ^ 0x5eed);
    let mut here = first.start;
    let mut flown = vec![here];
    let mut now: Vec<Event> = Vec::new();
    let mut pool: Vec<Kept> = Vec::new();
    let mut web: Option<rrtx::Web> = None;
    let mut steps: Vec<Step> = Vec::new();
    for k in 0.. {
        let t = k as f64 * d.every;
        if t >= end.t - 1e-6 {
            break;
        }
        let before = truth.clone();
        let changed = if k > 0 { turn(&mut truth, (d.share, change), t, end, &mut turns) } else { Vec::new() };
        let mut touched = vec![false; s.obstacles.len()];
        changed.iter().for_each(|&i| touched[i] = true);
        // An obstacle that has come nearer than the margin leaves what room there is.
        for (i, r) in rooms.iter_mut().enumerate() {
            let gap = if k == 0 { room } else { distance_to(&truth, &truth.obstacles[i], ev(here.q, t)).unwrap_or(room) };
            let want = if gap >= room { room } else { (gap - 1e-4).clamp(0.0, room) };
            // A body without ends has them farther out when it rises or sinks.
            let o = &truth.obstacles[i];
            let taller = s.dim == 3 && o.points.is_empty() && o.z.is_none() && changed.contains(&i);
            if want != *r || taller {
                *r = want;
                touched[i] = true;
                shapes.set(&truth, i, want)?;
            }
        }
        let w = World::from(&truth, &shapes, ev(here.q, t))?;
        let set = Settings { seed: seeds.bits() >> 12, ..set.clone() };
        let val = Values::of(&w, &set)?;
        let mut c = Ctx::new(&w, set, val, 0, false, clock, go);
        c.rng = Rng::new(c.set.seed);
        let mut step = Step {
            t,
            ms: 0.0,
            mend_ms: 0.0,
            rest: 0.0,
            changed: changed.clone(),
            rewired: 0,
            corners: 0,
            kept: 0,
            lost: 0,
            from: "new".into(),
            path: Vec::new(),
        };
        let open = c.probe.free_at(w.start) || w.free_at(w.start, -1e-6);
        if d.how == "cycle" && p.id == rrtx::ID {
            // The first cycle begins the graph, and every later one repairs it before it goes on.
            if web.is_none() {
                web = Some(rrtx::Web::new(&mut c, true));
            } else if let Some(x) = &mut web {
                x.renew(&mut c, t, &touched);
            }
            step.mend_ms = c.clock_ms();
            let old = c.best_cost;
            if let Some(x) = web.as_mut().filter(|_| open) {
                x.search(&mut c);
            }
            if c.best_cost == old {
                step.from = "kept".into();
            }
            smooth(&mut c);
        } else if d.how == "cycle" {
            let mut chains: Vec<(f64, Chain, bool)> = Vec::new();
            // The search has at least half of the time, however long the kept paths take. They come in the order of their costs.
            let left = || c.set.time_ms.is_none_or(|m| c.clock_ms() < MENDING * m) && c.keep_going();
            for x in &pool {
                if !chains.is_empty() && !left() {
                    break;
                }
                let mut r = Rewirer::new(&c.probe);
                r.time = Some(&left);
                let Some(mut y) = carry(&r, x, &before, &truth, here, t) else { continue };
                match r.interval(&mut y, &|q| changed.contains(&w.bodies[q.body].obstacle)) {
                    Some(n) if usable(&w, &events(&y)) => {
                        let e = w.path_cost(&events(&y));
                        if chains.is_empty() || e < chains[0].0 {
                            (step.rewired, step.corners) = (n, y.len() - 2);
                        }
                        chains.push((e, y, true));
                        chains.sort_by(|a, b| a.0.total_cmp(&b.0));
                    }
                    _ => step.lost += 1,
                }
            }
            step.kept = chains.len();
            step.mend_ms = c.clock_ms();
            if let Some(b) = chains.first() {
                c.offer(events(&b.1), b.0);
            }
            if open {
                // The kept paths take part in the search: most of what a change asks for is another way around one obstacle.
                let mut more: Vec<Chain> = chains.iter().map(|x| x.1.clone()).collect();
                apex_rrt::search(&mut c, &mut more);
                chains.extend(more.into_iter().map(|x| (w.path_cost(&events(&x)), x, false)));
            }
            chains.sort_by(|a, b| a.0.total_cmp(&b.0));
            chains.dedup_by(|b, a| (b.0 - a.0).abs() <= 1e-9 * a.0);
            chains.truncate(POOL);
            if chains.first().is_some_and(|b| b.2) && c.best_cost >= chains[0].0 * (1.0 - 1e-9) {
                step.from = "kept".into();
            }
            pool = chains.iter().map(|(_, x, _)| x.iter().map(|q| (ev(q.y.q, q.y.t + t), q.touches().then(|| w.bodies[q.body].obstacle))).collect()).collect();
            // The path of a run that is no chain of contacts, such as the straight way.
            if pool.is_empty() && !c.best.is_empty() {
                pool.push(chain_of(&c.best).iter().map(|q| (ev(q.y.q, q.y.t + t), None)).collect());
            }
        } else if (d.how == "again" || k == 0) && open {
            start(&mut c, p.id);
            smooth(&mut c);
        }
        step.ms = c.clock_ms();
        if c.best.is_empty() {
            // Nothing new: on along the old way, whatever happens.
            step.from = "old".into();
            now = match now.is_empty() {
                true => vec![ev(here.q, t), end],
                false => cut(&now, t),
            };
        } else {
            now = c.best.iter().map(|e| ev(e.q, e.t + t)).collect();
        }
        step.rest = now.windows(2).map(|w| action(w[0], w[1])).sum();
        step.path = now.clone();
        steps.push(step);
        // Fly until the next cycle.
        let next = (t + d.every).min(end.t);
        flown.extend(now.iter().filter(|e| e.t > t + 1e-9 && e.t < next - 1e-9));
        here = at(&now, next);
        flown.push(here);
        // A cycle that its limit of time has ended is no reason to end the flight.
        if !go(c.samples, c.best_cost) {
            return Err("stopped".into());
        }
    }
    // Points in the middle of a straight piece say nothing.
    let mut path: Vec<Event> = Vec::new();
    for e in flown {
        if let [.., a, b] = path[..]
            && (b.q - (a.q + (e.q - a.q) * ((b.t - a.t) / (e.t - a.t)))).len() < 1e-9
        {
            path.pop();
        }
        path.push(e);
    }
    let bare = Scene { vehicle: crate::map::scene::Vehicle { margin: 0.0, ..s.vehicle }, ..truth.clone() };
    let verdict = judge(&bare, &path, None);
    let best = World::new(&truth).ok().filter(|w| w.free_at(w.goal, -1e-6)).and_then(|w| {
        // One search can end in the second best way around; several of them seldom do.
        let cost = |samples: usize, seed: u64| {
            let set = Settings { planner: apex_rrt::ID.into(), stop_at_goal: false, samples, seed, ..Settings::default() };
            let mut c = Ctx::new(&w, set.clone(), Values::of(&w, &set).ok()?, seed, false, clock, go);
            apex_rrt::plan(&mut c);
            Some(c.best_cost)
        };
        let of = |samples: usize| (1..=6).filter_map(|seed| cost(samples, seed)).min_by(f64::total_cmp).filter(|c| c.is_finite());
        // Long and narrow ways, as in a spiral, take more samples than that.
        of(4000).or_else(|| of(40_000))
    });
    let cost: f64 = path.windows(2).map(|w| action(w[0], w[1])).sum();
    // What was flown counts as well, if it kept the margin that the others keep.
    let best = best.map(|b| if judge(&truth, &path, None).ok { b.min(cost) } else { b });
    Ok(Flown {
        cost,
        hash: super::hash(path.iter().flat_map(|e| [e.q.x, e.q.y, e.q.z, e.t].map(f64::to_bits))),
        drill: Drill { change: Some(change), ..d.clone() },
        settings: set.clone(),
        steps,
        path,
        hindsight: best,
        verdict,
        map: truth,
    })
}

/// Improves the path of a cycle as that of a single run. The paths that ApexRRT* keeps are tight already.
fn smooth(c: &mut Ctx) {
    if c.set.post != "none" && c.best.len() > 1 {
        let first = c.best.clone();
        let q = post::improve(c, &first);
        let cost = c.w.path_cost(&q);
        if cost < c.best_cost {
            c.offer(q, cost);
        }
    }
}

fn usable(w: &World, p: &[Event]) -> bool {
    w.path_free(p, -TOUCH) && p.windows(2).all(|s| w.reachable(s[0], s[1]))
}

/// A kept path in the new world: what was flown is cut off, and every contact has moved with its obstacle.
fn carry(r: &Rewirer, x: &Kept, old: &Scene, new: &Scene, here: Event, t: f64) -> Option<Chain> {
    let last = x.len() - 1;
    let mut y = chain_of(&[ev(here.q, 0.0)]);
    for (k, &(e, o)) in x.iter().enumerate() {
        if k == last {
            y.extend(chain_of(&[ev(e.q, e.t - t)]));
        } else if e.t > t + 1e-7 {
            let e = |by: V3| ev(e.q + by, e.t - t);
            y.push(match o {
                Some(i) => {
                    let by = new.obstacles[i].offset(x[k].0.t) - old.obstacles[i].offset(x[k].0.t);
                    r.touch(i, e(by), 1e-2)
                }
                None => chain_of(&[e(V3::ZERO)])[0],
            });
        }
    }
    y.windows(2).all(|w| w[1].y.t > w[0].y.t).then_some(y)
}

/// Gives some of the moving obstacles another velocity from `t` on.
fn turn(s: &mut Scene, (share, change): (f64, f64), t: f64, end: Event, g: &mut Rng) -> Vec<usize> {
    let mut out = Vec::new();
    let room = s.vehicle.radius + s.vehicle.margin;
    for i in 0..s.obstacles.len() {
        let o = &s.obstacles[i];
        if o.motion.is_none() || g.unit() >= share {
            continue;
        }
        let at = o.offset(t);
        let v = o.legs().iter().find(|l| t < l.1).map_or(V3::ZERO, |l| l.3);
        // What has been flown stays, whatever kind of motion it was.
        let mut keys: Vec<Key> = match &o.motion {
            Some(Motion::Path(k)) => k.iter().filter(|k| k.t < t - 1e-9).copied().collect(),
            _ => vec![Key { t: 0.0, by: Pt(o.offset(0.0)) }],
        };
        keys.push(Key { t, by: Pt(at) });
        for _ in 0..16 {
            // Up and down less than to the sides.
            let mut u = g.ball(s.dim) * change;
            u.z *= 0.3;
            let mut k = keys.clone();
            k.push(Key { t: end.t, by: Pt(at + (v + u) * (end.t - t)) });
            let mut o = s.obstacles[i].clone();
            o.motion = Some(Motion::Path(k));
            // The goal has to stay free, or nobody could arrive.
            if distance_to(s, &o, end).is_none_or(|x| x > room * 1.01 + 1e-3) {
                s.obstacles[i] = o;
                out.push(i);
                break;
            }
        }
    }
    out
}

/// Where a path is at a time.
fn at(p: &[Event], t: f64) -> Event {
    // Whoever has arrived early stays.
    if p.len() < 2 || t >= p[p.len() - 1].t {
        return ev(p[p.len() - 1].q, t);
    }
    let k = p.iter().position(|e| e.t >= t).unwrap_or(p.len() - 1).max(1);
    let (a, b) = (p[k - 1], p[k]);
    ev(a.q + (b.q - a.q) * ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0), t)
}

/// The rest of a path from a time on.
fn cut(p: &[Event], t: f64) -> Vec<Event> {
    let mut out = vec![at(p, t)];
    out.extend(p.iter().filter(|e| e.t > t + 1e-9));
    out
}
