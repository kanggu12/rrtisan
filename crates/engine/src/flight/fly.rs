//! Flight along a finished path by a vehicle with mass, in still air or in wind.
//!
//! Planned paths turn at a point, which no vehicle can do. Every corner becomes an arc of constant acceleration, the
//! arcs are blurred a little so that the acceleration has no jumps, and the simulated vehicle of `physics.rs` follows
//! the result. Obstacles stand where they really are at every moment, and the distance to them is measured with the
//! shapes as drawn. Whether they touch the vehicle, and what that does to it, is up to the physics engine.

use crate::check::Drawn;
use crate::flight::physics::{self, Aim, Contact, DT, Sim, Wind};
use crate::map::scene::Scene;
use crate::math::{Event, V3};
use crate::rewire::arcs::Turn;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Flight {
    pub wind: Wind,
    /// `t, x, y, z, vx, vy, vz` and the attitude `qx, qy, qz, qw`, about fifty times per second.
    pub track: Vec<[f64; 11]>,
    /// At the moments of the track: the acceleration, the distance to the nearest obstacle, that to the path, the
    /// thrust of each rotor over its greatest one, and the wind at the vehicle.
    pub accel: Vec<f64>,
    pub near: Vec<Option<f64>>,
    pub apart: Vec<f64>,
    pub thrust: Vec<[f64; 4]>,
    pub air: Vec<[f64; 3]>,
    pub seconds: f64,
    /// Greatest distance from the path: on maps with motion from its place at the same time.
    pub off: f64,
    /// Least distance between the surface of the vehicle and an obstacle, and when that was.
    pub clearance: Option<f64>,
    pub closest_at: f64,
    pub top_speed: f64,
    pub top_accel: f64,
    /// Greatest tilt in degrees; none on flat maps.
    pub top_tilt: Option<f64>,
    /// Energy of the rotors in joules; none on flat maps, whose vehicles have no weight.
    pub energy: Option<f64>,
    /// Integral of the squared change of the acceleration, the usual measure for how smooth a flight is.
    pub jerk: f64,
    /// The ball of the vehicle has cut into an obstacle.
    pub hit: bool,
    /// Every time that the vehicle itself began to touch something, and when that broke it.
    pub contacts: Vec<Contact>,
    pub broken: Option<f64>,
    /// Unbroken, and within the size of the vehicle and its margin of the goal at the end.
    pub arrived: bool,
}

impl Flight {
    /// Drops what is told for every moment.
    pub fn forget(&mut self) {
        self.track.clear();
        self.accel.clear();
        self.near.clear();
        self.apart.clear();
        self.thrust.clear();
        self.air.clear();
    }
}

/// A stretch of constant acceleration.
struct Piece {
    t0: f64,
    q: V3,
    v: V3,
    a: V3,
}

/// The longest flight, in seconds. It takes two million steps.
const LONGEST: f64 = 4000.0;

/// Flies a path. On maps without motion the times come from the speed and acceleration of the vehicle. With `turn` the path has an arc
/// at every corner, and the vehicle follows those. Without a path there is no flight.
pub fn fly(s: &Scene, path: &[Event], turn: Option<Turn>, wind: Wind) -> Result<Option<Flight>, String> {
    let mut p: Vec<Event> = path.to_vec();
    p.dedup_by(|b, a| (b.q - a.q).len2() < 1e-18 && (b.t - a.t).abs() < 1e-9);
    if p.len() < 2 {
        return Ok(None);
    }
    // Whoever wants no limit writes a large number, and a push of that size throws a vehicle about within one step. From rest to
    // the top speed in a two-hundredth of a second is as good as none.
    let mut s = s.clone();
    s.vehicle.accel = s.vehicle.accel.min(200.0 * s.vehicle.speed);
    let s = &s;
    // The vehicle is on its way already on maps with motion, and starts from rest on the others.
    let blur = BLUR * physics::pace(s);
    // The corners, and from the place that the path passes there to each of them.
    let (corners, cut) = turn.map_or_else(|| (p.clone(), vec![V3::ZERO; p.len()]), |t| t.facets(&p));
    let (plan, end) = Plan::new(s, &corners, &cut, turn, blur);
    // What it is measured against.
    if let Some(t) = turn {
        p = t.curve(&p, 1e-5 * (s.area[1].0 - s.area[0].0).len());
    }
    let mut sim = Sim::new(s, p[0].q, plan.at(0.0).1, wind);
    // The attitude answers late, so the plan is read a little ahead.
    let ahead = if s.dim == 2 { 0.06 } else { AHEAD * physics::pace(s) };
    if end > LONGEST {
        return Err(format!("the flight would take {end:.0} s; {LONGEST} s are the most that is flown"));
    }
    let steps = ((end / DT).round() as usize).max(1);
    // Where nothing moves there is no moment to be at the goal: a vehicle that is late has two more seconds for the rest of its
    // way. One without size and margin has arrived when it is as close as a small one would have to be.
    let late = if s.moving() { 0 } else { (2.0 / DT) as usize };
    let near = (s.vehicle.radius + s.vehicle.margin).max(0.003 * (s.area[1].0 - s.area[0].0).len());
    let every = 10;
    let mut f = Flight {
        wind,
        track: Vec::new(),
        accel: Vec::new(),
        near: Vec::new(),
        apart: Vec::new(),
        thrust: Vec::new(),
        air: Vec::new(),
        seconds: end,
        off: 0.0,
        clearance: None,
        closest_at: 0.0,
        top_speed: 0.0,
        top_accel: 0.0,
        top_tilt: (s.dim == 3).then_some(0.0),
        energy: None,
        jerk: 0.0,
        hit: false,
        contacts: Vec::new(),
        broken: None,
        arrived: false,
    };
    let drawn = Drawn::new(s);
    let others = fastest(s);
    let mut skip = 0usize;
    // The line of the path that the vehicle is on.
    let mut leg = 0usize;
    let mut before: Option<(V3, V3)> = None;
    let mut last = V3::ZERO;
    for k in 0..=steps + late {
        let t = k as f64 * DT;
        let (q, v) = (sim.place(), sim.velocity());
        let apart = if s.moving() {
            while leg + 2 < p.len() && p[leg + 1].t <= t {
                leg += 1;
            }
            let (a, b) = (p[leg], p[leg + 1]);
            (a.q.lerp(b.q, ((t - a.t) / (b.t - a.t).max(1e-9)).clamp(0.0, 1.0)) - q).len()
        } else {
            // The corner that it comes from may still be the nearest one, or the next line already.
            let far = |k: usize| to_line(q, p[k].q, p[k + 1].q);
            while leg + 2 < p.len() && far(leg + 1) <= far(leg) {
                leg += 1;
            }
            far(leg)
        };
        // What a wreck does counts for nothing.
        let whole = sim.broken.is_none();
        let done = k >= steps && (k == steps + late || !whole || (q - s.goal.0).len() <= near);
        if whole {
            f.off = f.off.max(apart);
            f.top_speed = f.top_speed.max(v.len());
        }
        if k % every == 0 || done {
            let r = sim.attitude();
            f.track.push([t, q.x, q.y, q.z, v.x, v.y, v.z, r[0], r[1], r[2], r[3]]);
            // Over a fiftieth of a second: what the vehicle feels, without the trembling of single steps.
            let a = before.map_or(V3::ZERO, |b| (v - b.0) / (DT * every as f64));
            // The first acceleration has nothing before it that it could differ from.
            if let Some(b) = before.filter(|_| whole && f.accel.len() > 1) {
                f.jerk += (a - b.1).len2() / (DT * every as f64);
            }
            // Of the first moment nothing is known yet; the second one tells it.
            if f.accel.len() == 1 {
                f.accel[0] = a.len();
            }
            before = Some((v, a));
            last = q;
            f.accel.push(a.len());
            f.top_accel = if whole { f.top_accel.max(a.len()) } else { f.top_accel };
            f.near.push(drawn.distance(Event { q, t }).map(|d| d - s.vehicle.radius));
            f.apart.push(apart);
            f.thrust.push(sim.thrust());
            let w = sim.air();
            f.air.push([w.x, w.y, w.z]);
            if let Some(m) = f.top_tilt.as_mut().filter(|_| whole) {
                // The third component of the body's own axis.
                let up = 1.0 - 2.0 * (r[0] * r[0] + r[1] * r[1]);
                *m = m.max(libm::acos(up.clamp(-1.0, 1.0)).to_degrees());
            }
        }
        if skip == 0 {
            if let Some(d) = drawn.distance(Event { q, t }) {
                let d = d - s.vehicle.radius;
                if f.clearance.is_none_or(|c| d < c) {
                    f.clearance = Some(d);
                    f.closest_at = t;
                }
                // Nothing can come close within the time that this distance lasts; no need to look until then.
                let near = f.clearance.unwrap_or(0.0);
                let closing = s.vehicle.speed.max(v.len()) * 1.5 + others;
                skip = (((d - near) / (closing * DT)) as usize).min(1000);
            }
        } else {
            skip -= 1;
        }
        if done {
            f.seconds = f.seconds.max(t);
            break;
        }
        sim.step(s, &plan.aim(t + ahead, t, blur));
    }
    f.hit = f.clearance.is_some_and(|c| c < 0.0);
    f.energy = (s.dim == 3).then_some(sim.energy);
    f.broken = sim.broken;
    f.arrived = f.broken.is_none() && (last - s.goal.0).len() <= near;
    f.contacts = std::mem::take(&mut sim.contacts);
    Ok(Some(f))
}

/// Width of the blur over the plan at the scale of the reference vehicle, in seconds, and how far ahead of the time
/// the acceleration is read.
const BLUR: f64 = 0.18;
const AHEAD: f64 = 0.04;

struct Plan {
    pieces: Vec<Piece>,
    /// Rests before its start and after its end.
    still: bool,
}

impl Plan {
    /// Every arc cuts its corner, toward the obstacle that the path bends around. Corners are therefore moved out by
    /// half of what would be cut: the greatest distance from the path is then half as large, and the same on both sides. A path that
    /// has arcs already passes its corners at the distance `out`, and that is where the vehicle shall be.
    fn new(s: &Scene, p: &[Event], out: &[V3], turn: Option<Turn>, blur: f64) -> (Plan, f64) {
        let mut moved = p.to_vec();
        for round in 0.. {
            let (pieces, end, turns) = if s.moving() { plan_timed(s, &moved, turn) } else { plan_still(s, &moved, out) };
            let plan = Plan { pieces, still: !s.moving() };
            if round == 4 {
                return (plan, end);
            }
            for k in 1..p.len() - 1 {
                let cut = p[k].q - out[k] - plan.aim(turns[k], turns[k], blur).q;
                // On an arc there is no other side to share the distance with.
                moved[k].q = if out[k] == V3::ZERO { p[k].q + (moved[k].q - p[k].q + cut) * 0.5 } else { moved[k].q + cut };
            }
        }
        unreachable!()
    }

    fn at(&self, t: f64) -> (V3, V3, V3) {
        if self.still && t < 0.0 {
            return (self.pieces[0].q, V3::ZERO, V3::ZERO);
        }
        let i = self.pieces.partition_point(|k| k.t0 <= t).max(1) - 1;
        let k = &self.pieces[i];
        let d = t - k.t0;
        (k.q + k.v * d + k.a * (0.5 * d * d), k.v + k.a * d, k.a)
    }

    /// The plan averaged over `w` seconds to both sides with weights that fall off linearly: its acceleration is
    /// continuous and changes at a limited rate. Place and velocity belong to `t`, what the attitude has to prepare
    /// to `lead`.
    fn aim(&self, lead: f64, t: f64, w: f64) -> Aim {
        let sum = |t: f64| {
            let (mut q, mut v, mut all) = (V3::ZERO, V3::ZERO, 0.0);
            // Simpson's rule on each side of the peak.
            for i in -4i32..=4 {
                let r = f64::from(i) / 4.0;
                let k = (1.0 - r.abs()) * if i % 2 != 0 { 4.0 } else { 2.0 };
                let x = self.at(t + r * w);
                q += x.0 * k;
                v += x.1 * k;
                all += k;
            }
            (q / all, v / all)
        };
        let (q, v) = sum(t);
        // Second differences of place and velocity are exactly the averages of acceleration and jerk.
        let (a, b, c) = (self.at(lead - w), self.at(lead), self.at(lead + w));
        let k = 1.0 / (w * w);
        Aim { q, v, a: (c.0 - b.0 * 2.0 + a.0) * k, j: (c.1 - b.1 * 2.0 + a.1) * k }
    }
}

fn to_line(q: V3, a: V3, b: V3) -> f64 {
    let u = b - a;
    let r = ((q - a).dot(u) / u.len2().max(1e-300)).clamp(0.0, 1.0);
    (a + u * r - q).len()
}

fn fastest(s: &Scene) -> f64 {
    s.obstacles.iter().flat_map(|o| o.legs()).map(|l| l.3.len()).fold(0.0, f64::max)
}

/// How fast a vehicle speeds up along one line: less and less, since the drag grows with the speed and the rotors have to
/// overcome it as well.
struct Boost {
    /// Upper end of each band of speeds, and the acceleration in it.
    bands: Vec<(f64, f64)>,
}

impl Boost {
    fn new(s: &Scene, to: V3) -> Boost {
        let vmax = s.vehicle.speed;
        // A vehicle that leans far at first and less and less later is hard to keep on the line, so it never speeds up much
        // more than it can at the top speed. A quarter more still arrived on every map, twice as much did not.
        let most = 1.25 * physics::spare(s, to, to * vmax);
        // On a flat map the push does not know the drag, so one band is enough.
        let n = if s.dim == 3 { 8 } else { 1 };
        // What is left at the upper end of a band holds for all of it.
        Boost { bands: (1..=n).map(|k| vmax * k as f64 / n as f64).map(|v| (v, most.min(physics::spare(s, to, to * v)))).collect() }
    }

    /// The bands between two speeds: from, to, and the acceleration.
    fn between(&self, a: f64, b: f64) -> impl Iterator<Item = (f64, f64, f64)> {
        let mut low = 0.0;
        self.bands.iter().filter_map(move |&(high, acc)| {
            let (x, y) = (a.max(low), b.min(high));
            low = high;
            (y > x).then_some((x, y, acc))
        })
    }

    fn distance(&self, a: f64, b: f64) -> f64 {
        self.between(a, b).map(|(x, y, acc)| (y * y - x * x) / (2.0 * acc)).sum()
    }

    /// The speed after a distance.
    fn after(&self, v: f64, mut way: f64) -> f64 {
        for (x, y, acc) in self.between(v, f64::INFINITY) {
            let d = (y * y - x * x) / (2.0 * acc);
            if d >= way {
                return (x * x + 2.0 * acc * way).sqrt();
            }
            way -= d;
        }
        self.bands.last().map_or(v, |b| b.0.max(v))
    }
}

/// Motion along a path without times: as fast as the vehicle can, from rest to rest, but slow enough at corners to
/// turn within a small arc, or within that of the path. Returns the pieces, the duration, and when it is at each corner.
fn plan_still(s: &Scene, p: &[Event], out: &[V3]) -> (Vec<Piece>, f64, Vec<f64>) {
    let (vmax, acc) = (s.vehicle.speed, s.vehicle.accel);
    let side = (s.area[1].0 - s.area[0].0).len();
    // How far the arc may cut the corner. Half of that is left when the corner is moved, and the rest of the margin
    // is for the errors of the flight.
    let cut = if s.vehicle.margin > 0.0 {
        0.8 * s.vehicle.margin
    } else if s.vehicle.radius > 0.0 {
        0.2 * s.vehicle.radius
    } else {
        0.002 * side
    };
    let n = p.len();
    let dir: Vec<V3> = p.windows(2).map(|w| (w[1].q - w[0].q).unit()).collect();
    let len: Vec<f64> = p.windows(2).map(|w| (w[1].q - w[0].q).len()).collect();
    // What the vehicle can do on each line and at each corner: speeding up, slowing down, turning.
    let up: Vec<Boost> = dir.iter().map(|&u| Boost::new(s, u)).collect();
    let down: Vec<f64> = dir.iter().map(|&u| physics::spare(s, u * -1.0, V3::ZERO)).collect();
    let mut v = vec![0.0; n];
    // Part of the lines before and after a corner that its arc takes, per squared speed.
    let mut share = vec![0.0; n];
    for k in 1..n - 1 {
        // An arc over the jump dv lasts dv / acc and misses the corner by dv^2 / (8 acc).
        let jump = (dir[k] - dir[k - 1]).len();
        let turn = if jump > 1e-9 { physics::spare(s, dir[k] - dir[k - 1], V3::ZERO) } else { acc };
        let cut = if out[k] == V3::ZERO { cut } else { out[k].len() };
        v[k] = if jump > 1e-9 { vmax.min((8.0 * turn * cut).sqrt() / jump) } else { vmax };
        share[k] = jump / (2.0 * turn);
        // Two arcs must fit on one line.
        let room = if out[k] == V3::ZERO { 0.4 } else { 0.5 } * len[k - 1].min(len[k]);
        if share[k] * v[k] * v[k] > room {
            v[k] = (room / share[k]).sqrt();
        }
    }
    let straight = |k: usize, v: &[f64]| (len[k] - share[k] * v[k] * v[k] - share[k + 1] * v[k + 1] * v[k + 1]).max(0.0);
    // Speeds that the vehicle can reach from both sides. The arcs change with them, hence a few rounds.
    for _ in 0..4 {
        for k in 1..n - 1 {
            v[k] = v[k].min(up[k - 1].after(v[k - 1], straight(k - 1, &v)));
        }
        for k in (1..n - 1).rev() {
            v[k] = v[k].min((v[k + 1] * v[k + 1] + 2.0 * down[k] * straight(k, &v)).sqrt());
        }
    }
    let mut out = Vec::new();
    let mut turns = vec![0.0; n];
    let (mut t, mut q) = (0.0, p[0].q);
    let mut add = |t: &mut f64, q: &mut V3, v: V3, a: V3, d: f64| {
        if d > 1e-12 {
            out.push(Piece { t0: *t, q: *q, v, a });
            *q += v * d + a * (0.5 * d * d);
            *t += d;
        }
    };
    for k in 0..n - 1 {
        let l = straight(k, &v);
        let (a, b, u) = (v[k], v[k + 1], dir[k]);
        // Up to the top speed of this line, along, and down to that of the next corner.
        let need = |top: f64| up[k].distance(a, top) + (top * top - b * b) / (2.0 * down[k]);
        let (mut top, mut high) = (a.max(b), vmax.max(a).max(b));
        if need(high) <= l {
            top = high;
        } else {
            for _ in 0..50 {
                let m = (top + high) / 2.0;
                if need(m) <= l { top = m } else { high = m }
            }
        }
        let ramps = need(top);
        for (x, y, acc) in up[k].between(a, top) {
            add(&mut t, &mut q, u * x, u * acc, (y - x) / acc);
        }
        add(&mut t, &mut q, u * top, V3::ZERO, (l - ramps).max(0.0) / top.max(1e-9));
        add(&mut t, &mut q, u * top, u * -down[k], (top - b) / down[k]);
        if k + 1 < n - 1 {
            let d = 2.0 * share[k + 1] * b;
            turns[k + 1] = t + d / 2.0;
            add(&mut t, &mut q, u * b, (dir[k + 1] - u) * (b / d.max(1e-12)), d);
        }
    }
    // At rest at the goal.
    out.push(Piece { t0: t, q: p[n - 1].q, v: V3::ZERO, a: V3::ZERO });
    (out, t, turns)
}

/// A path with times as stretches of constant speed, and arcs in place of the corners: those that the path has, or such as the vehicle
/// can fly.
fn plan_timed(s: &Scene, p: &[Event], turn: Option<Turn>) -> (Vec<Piece>, f64, Vec<f64>) {
    let n = p.len();
    let v: Vec<V3> = p.windows(2).map(|w| (w[1].q - w[0].q) / (w[1].t - w[0].t).max(1e-9)).collect();
    let mut out = Vec::new();
    let (mut t, mut q) = (0.0, p[0].q);
    for k in 1..n - 1 {
        let dv = v[k] - v[k - 1];
        let room = (p[k].t - p[k - 1].t).min(p[k + 1].t - p[k].t);
        let half = match turn {
            // One arc may take most of a side and leave the rest to the next.
            Some(Turn::Accel(a)) => (dv.len() / a / 2.0).min(room),
            // If the corners are too close for the vehicle, the arc is as long as it can be and too sharp.
            _ => (dv.len() / physics::spare(s, dv, (v[k - 1] + v[k]) * 0.5) / 2.0).min(0.48 * room),
        };
        if half < 1e-9 {
            continue;
        }
        let t0 = (p[k].t - half).max(t);
        out.push(Piece { t0: t, q, v: v[k - 1], a: V3::ZERO });
        q += v[k - 1] * (t0 - t);
        t = p[k].t + half;
        let d = t - t0;
        // It ends with the speed of the next stretch, also where the arc before has left it a little less time. That happens only to
        // the arcs of a path.
        let a = dv / if turn.is_some() { d } else { 2.0 * half };
        out.push(Piece { t0, q, v: v[k - 1], a });
        q += v[k - 1] * d + a * (0.5 * d * d);
    }
    let last = p[n - 1];
    // The rest leads exactly to the last point.
    out.push(Piece { t0: t, q, v: (last.q - q) / (last.t - t).max(1e-9), a: V3::ZERO });
    (out, last.t, p.iter().map(|e| e.t).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::scene::{Obstacle, Pt};
    use crate::math::{ev, v3};

    #[test]
    fn a_vehicle_follows_a_gentle_path_closely() {
        let mut s = Scene::empty(2, v3(100.0, 100.0, 0.0));
        (s.vehicle.radius, s.vehicle.speed, s.vehicle.accel) = (0.5, 12.0, 15.0);
        s.obstacles.push(Obstacle { outline: vec![[40., 0.], [60., 0.], [60., 50.], [40., 50.]], ..Default::default() });
        (s.start, s.goal) = (Pt(v3(5., 10., 0.)), Pt(v3(95., 10., 0.)));
        let p: Vec<Event> = [[5., 10.], [39.4, 50.7], [60.6, 50.7], [95., 10.]].iter().map(|q| ev(v3(q[0], q[1], 0.0), 0.0)).collect();
        let f = fly(&s, &p, None, Wind::default()).unwrap().unwrap();
        let last = f.track[f.track.len() - 1];
        assert!((v3(last[1], last[2], 0.0) - s.goal.0).len() < 0.3 && v3(last[4], last[5], 0.0).len() < 0.8, "{last:?}");
        assert!(f.off < 0.4 && !f.hit && f.top_speed < 13.5, "{} {:?} {}", f.off, f.clearance, f.top_speed);
        assert!(f.seconds > 131.0 / 12.0 && f.seconds < 18.0, "{}", f.seconds);
    }
}
