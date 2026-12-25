//! Flight along a finished path with limited acceleration and a delayed thrust.
//!
//! Planned paths turn at a point, which no vehicle can do. Every corner becomes an arc of constant acceleration,
//! and a simulated vehicle follows the result: a point mass whose acceleration obeys its command with a first-order
//! delay, as that of a multicopter does while it tilts, integrated by the classical Runge-Kutta method. Obstacles
//! stand where they really are at every moment, and the distance to them is measured with the shapes as drawn.

use crate::check::distance_at;
use crate::math::{Event, V3};
use crate::scene::Scene;
use serde::Serialize;

/// Step of the integration in seconds. Halving it changes the results below by less than a millimetre per metre.
const DT: f64 = 0.002;
/// Time in which the thrust follows its command, typical for small multicopters.
const LAG: f64 = 0.06;

#[derive(Clone, Debug, Serialize)]
pub struct Flight {
    /// `t, x, y, z, vx, vy, vz` about fifty times per second.
    pub track: Vec<[f64; 7]>,
    /// Acceleration, and distance to the nearest obstacle, at the moments of the track.
    pub accel: Vec<f64>,
    pub near: Vec<Option<f64>>,
    pub seconds: f64,
    /// Greatest distance from the path: on maps with motion from its place at the same time.
    pub off: f64,
    /// Least distance between the surface of the vehicle and an obstacle, and when that was.
    pub clearance: Option<f64>,
    pub closest_at: f64,
    pub top_speed: f64,
    pub top_accel: f64,
    pub hit: bool,
}

/// A stretch of constant acceleration.
struct Piece {
    t0: f64,
    q: V3,
    v: V3,
    a: V3,
}

/// Flies a path. On maps without motion the times come from the speed and acceleration of the vehicle.
pub fn fly(s: &Scene, path: &[Event]) -> Option<Flight> {
    let mut p: Vec<Event> = path.to_vec();
    p.dedup_by(|b, a| (b.q - a.q).len2() < 1e-18 && (b.t - a.t).abs() < 1e-9);
    if p.len() < 2 {
        return None;
    }
    let acc = s.vehicle.accel;
    let (pieces, end) = if s.moving() { plan_timed(&p, acc) } else { plan_still(s, &p) };
    let at = |t: f64| -> (V3, V3, V3) {
        let i = pieces.partition_point(|k| k.t0 <= t).max(1) - 1;
        let k = &pieces[i];
        let d = t - k.t0;
        (k.q + k.v * d + k.a * (0.5 * d * d), k.v + k.a * d, k.a)
    };
    // The vehicle is on its way already on maps with motion, and starts from rest on the others.
    let (mut q, mut v, mut a) = (p[0].q, at(0.0).1, V3::ZERO);
    // Poles of the closed loop well below the bandwidth of the thrust.
    let w = 4.0;
    let (kp, kd) = (w * w, 2.0 * 0.9 * w);
    let steps = ((end / DT).ceil() as usize).clamp(1, 2_000_000);
    let dt = end / steps as f64;
    let every = ((0.02 / dt) as usize).max(1);
    let mut f = Flight {
        track: Vec::new(),
        accel: Vec::new(),
        near: Vec::new(),
        seconds: end,
        off: 0.0,
        clearance: None,
        closest_at: 0.0,
        top_speed: 0.0,
        top_accel: 0.0,
        hit: false,
    };
    let rate = |t: f64, q: V3, v: V3, a: V3| -> (V3, V3, V3) {
        // The command looks ahead by the delay of the thrust.
        let (rq, rv, _) = at(t);
        let ahead = at((t + LAG).min(end)).2;
        let mut c = ahead + (rq - q) * kp + (rv - v) * kd;
        // Some reserve over the planned acceleration is what makes control possible at all.
        let most = 1.5 * acc;
        if c.len() > most {
            c = c * (most / c.len());
        }
        (v, a, (c - a) / LAG)
    };
    let mut skip = 0usize;
    // The line of the path that the vehicle is on.
    let mut leg = 0usize;
    for k in 0..=steps {
        let t = k as f64 * dt;
        if k % every == 0 || k == steps {
            f.track.push([t, q.x, q.y, q.z, v.x, v.y, v.z]);
            f.accel.push(a.len());
            f.near.push(distance_at(s, Event { q, t }).map(|d| d - s.vehicle.radius));
        }
        f.off = f.off.max(if s.moving() {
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
        });
        f.top_speed = f.top_speed.max(v.len());
        f.top_accel = f.top_accel.max(a.len());
        if skip == 0 {
            if let Some(d) = distance_at(s, Event { q, t }) {
                let d = d - s.vehicle.radius;
                if f.clearance.is_none_or(|c| d < c) {
                    f.clearance = Some(d);
                    f.closest_at = t;
                }
                // Nothing can come close within the time that this distance lasts; no need to look until then.
                let near = f.clearance.unwrap_or(0.0);
                let closing = s.vehicle.speed * 1.5 + fastest(s);
                skip = (((d - near) / (closing * dt)) as usize).min(1000);
            }
        } else {
            skip -= 1;
        }
        if k == steps {
            break;
        }
        let k1 = rate(t, q, v, a);
        let k2 = rate(t + dt / 2.0, q + k1.0 * (dt / 2.0), v + k1.1 * (dt / 2.0), a + k1.2 * (dt / 2.0));
        let k3 = rate(t + dt / 2.0, q + k2.0 * (dt / 2.0), v + k2.1 * (dt / 2.0), a + k2.2 * (dt / 2.0));
        let k4 = rate(t + dt, q + k3.0 * dt, v + k3.1 * dt, a + k3.2 * dt);
        q += (k1.0 + (k2.0 + k3.0) * 2.0 + k4.0) * (dt / 6.0);
        v += (k1.1 + (k2.1 + k3.1) * 2.0 + k4.1) * (dt / 6.0);
        a += (k1.2 + (k2.2 + k3.2) * 2.0 + k4.2) * (dt / 6.0);
    }
    f.hit = f.clearance.is_some_and(|c| c < 0.0);
    Some(f)
}

fn to_line(q: V3, a: V3, b: V3) -> f64 {
    let u = b - a;
    let r = ((q - a).dot(u) / u.len2().max(1e-300)).clamp(0.0, 1.0);
    (a + u * r - q).len()
}

fn fastest(s: &Scene) -> f64 {
    s.obstacles.iter().flat_map(|o| o.legs()).map(|l| l.3.len()).fold(0.0, f64::max)
}

/// Motion along a path without times: as fast as the vehicle can, from rest to rest, but slow enough at corners to
/// turn within a small arc. Returns the pieces and the duration.
fn plan_still(s: &Scene, p: &[Event]) -> (Vec<Piece>, f64) {
    let (vmax, acc) = (s.vehicle.speed, s.vehicle.accel);
    let side = (s.area[1].0 - s.area[0].0).len();
    // How far the arc may cut the corner.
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
    let mut v = vec![0.0; n];
    // Part of the lines before and after a corner that its arc takes, per squared speed.
    let mut share = vec![0.0; n];
    for k in 1..n - 1 {
        // An arc over the jump dv lasts dv / acc and misses the corner by dv^2 / (8 acc).
        let jump = (dir[k] - dir[k - 1]).len();
        v[k] = if jump > 1e-9 { vmax.min((8.0 * acc * cut).sqrt() / jump) } else { vmax };
        share[k] = jump / (2.0 * acc);
        // Two arcs must fit on one line.
        let room = 0.4 * len[k - 1].min(len[k]);
        if share[k] * v[k] * v[k] > room {
            v[k] = (room / share[k]).sqrt();
        }
    }
    let straight = |k: usize, v: &[f64]| (len[k] - share[k] * v[k] * v[k] - share[k + 1] * v[k + 1] * v[k + 1]).max(0.0);
    // Speeds that the vehicle can reach from both sides. The arcs change with them, hence a few rounds.
    for _ in 0..4 {
        for k in 1..n - 1 {
            v[k] = v[k].min((v[k - 1] * v[k - 1] + 2.0 * acc * straight(k - 1, &v)).sqrt());
        }
        for k in (1..n - 1).rev() {
            v[k] = v[k].min((v[k + 1] * v[k + 1] + 2.0 * acc * straight(k, &v)).sqrt());
        }
    }
    let mut out = Vec::new();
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
        let top = vmax.min(((a * a + b * b) / 2.0 + acc * l).sqrt()).max(a).max(b);
        let ramps = (2.0 * top * top - a * a - b * b) / (2.0 * acc);
        add(&mut t, &mut q, u * a, u * acc, (top - a) / acc);
        add(&mut t, &mut q, u * top, V3::ZERO, (l - ramps).max(0.0) / top.max(1e-9));
        add(&mut t, &mut q, u * top, u * -acc, (top - b) / acc);
        if k + 1 < n - 1 {
            let d = 2.0 * share[k + 1] * b;
            add(&mut t, &mut q, u * b, (dir[k + 1] - u) * (b / d.max(1e-12)), d);
        }
    }
    // At rest at the goal.
    out.push(Piece { t0: t, q: p[n - 1].q, v: V3::ZERO, a: V3::ZERO });
    (out, t)
}

/// A path with times as stretches of constant speed, and arcs in place of the corners.
fn plan_timed(p: &[Event], acc: f64) -> (Vec<Piece>, f64) {
    let n = p.len();
    let v: Vec<V3> = p.windows(2).map(|w| (w[1].q - w[0].q) / (w[1].t - w[0].t).max(1e-9)).collect();
    let mut out = Vec::new();
    let (mut t, mut q) = (0.0, p[0].q);
    for k in 1..n - 1 {
        let dv = v[k] - v[k - 1];
        let room = (p[k].t - p[k - 1].t).min(p[k + 1].t - p[k].t);
        // If the corners are too close for the vehicle, the arc is as long as it can be and too sharp.
        let half = (dv.len() / acc / 2.0).min(0.48 * room);
        if half < 1e-9 {
            continue;
        }
        let t0 = (p[k].t - half).max(t);
        out.push(Piece { t0: t, q, v: v[k - 1], a: V3::ZERO });
        q += v[k - 1] * (t0 - t);
        let a = dv / (2.0 * half);
        out.push(Piece { t0, q, v: v[k - 1], a });
        t = p[k].t + half;
        let d = t - t0;
        q += v[k - 1] * d + a * (0.5 * d * d);
    }
    let last = p[n - 1];
    // The rest leads exactly to the last point.
    out.push(Piece { t0: t, q, v: (last.q - q) / (last.t - t).max(1e-9), a: V3::ZERO });
    (out, last.t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{ev, v3};
    use crate::scene::{Obstacle, Pt};

    #[test]
    fn a_vehicle_follows_a_gentle_path_closely() {
        let mut s = Scene::empty(2, v3(100.0, 100.0, 0.0));
        (s.vehicle.radius, s.vehicle.speed, s.vehicle.accel) = (0.5, 12.0, 15.0);
        s.obstacles.push(Obstacle { outline: vec![[40., 0.], [60., 0.], [60., 50.], [40., 50.]], ..Default::default() });
        (s.start, s.goal) = (Pt(v3(5., 10., 0.)), Pt(v3(95., 10., 0.)));
        let p: Vec<Event> = [[5., 10.], [39.4, 50.7], [60.6, 50.7], [95., 10.]].iter().map(|q| ev(v3(q[0], q[1], 0.0), 0.0)).collect();
        let f = fly(&s, &p).unwrap();
        let last = f.track[f.track.len() - 1];
        assert!((v3(last[1], last[2], 0.0) - s.goal.0).len() < 0.3 && v3(last[4], last[5], 0.0).len() < 0.8, "{last:?}");
        assert!(f.off < 0.4 && !f.hit && f.top_speed < 13.5, "{} {:?} {}", f.off, f.clearance, f.top_speed);
        assert!(f.seconds > 131.0 / 12.0 && f.seconds < 18.0, "{}", f.seconds);
    }
}
