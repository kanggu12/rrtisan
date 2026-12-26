//! Maps by chance: the same kind, seed and number always give the same map.

use crate::geometry::polygon::{P2, Region, union};
use crate::map::scene::{Motion, Obstacle, Pt, Scene, Vehicle};
use crate::map::world::World;
use crate::math::{Rng, v3};

pub const KINDS: &[&str] = &["clutter", "maze", "traffic", "city", "forest"];
/// Those of them in which a share of the obstacles can move. In `traffic` all of them do.
pub const MOVES: &[&str] = &["clutter", "city"];

/// A map with about `count` obstacles, of which the share `moving` moves if the kind is one of `MOVES`. Start and goal
/// are always free; whether a way leads from one to the other is for the planners to find out.
pub fn random(kind: &str, seed: u64, count: usize, moving: f64) -> Result<Scene, String> {
    if !(1..=5000).contains(&count) {
        return Err(format!("{count} obstacles cannot be made; choose a number from 1 to 5000"));
    }
    if !(0.0..=1.0).contains(&moving) {
        return Err("the share of obstacles that move must lie between 0 and 1".into());
    }
    let mut r = Rng::new(seed ^ 0x6d61_7073);
    let mut s = match kind {
        "clutter" => clutter(&mut r, count, moving),
        "maze" => maze(&mut r, count),
        "traffic" => traffic(&mut r, count),
        "city" => city(&mut r, count, moving),
        "forest" => forest(&mut r, count),
        _ => {
            return Err(format!("there is no kind of map \"{kind}\"; choose one of {}", KINDS.join(", ")));
        }
    };
    s.name = format!("{}{} {seed}", kind[..1].to_uppercase(), &kind[1..]);
    // What stands on the start or the goal, or passes there at the wrong moment, goes.
    for _ in 0..200 {
        let w = World::new(&s)?;
        let bad = [w.start, w.goal].iter().find_map(|&e| (0..w.bodies.len()).find(|&b| w.inside_body(b, e)));
        let Some(b) = bad else { return Ok(s) };
        s.obstacles.remove(w.bodies[b].obstacle);
    }
    Err("no free place for start and goal".into())
}

fn round(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn ring(c: P2, n: usize, turn: f64, r: impl Fn(usize) -> f64) -> Vec<P2> {
    (0..n)
        .map(|i| {
            let a = turn + i as f64 * std::f64::consts::TAU / n as f64;
            [round(c[0] + r(i) * libm::cos(a)), round(c[1] + r(i) * libm::sin(a))]
        })
        .collect()
}

fn block(x: f64, y: f64, w: f64, d: f64) -> Vec<P2> {
    vec![[round(x), round(y)], [round(x + w), round(y)], [round(x + w), round(y + d)], [round(x), round(y + d)]]
}

/// Places for circles that keep a distance; the circles shrink when the map gets full.
fn places(r: &mut Rng, n: usize, w: f64, h: f64, share: f64) -> Vec<(P2, f64)> {
    // Between many circles the gaps have to be smaller than between a few.
    let gap = f64::min(0.012 * w, 0.25 * libm::sqrt(w * h / n as f64));
    let mut size = libm::sqrt(share * w * h / (n as f64 * std::f64::consts::PI));
    let mut out: Vec<(P2, f64)> = Vec::new();
    let mut misses = 0;
    while out.len() < n {
        let q = size * r.range(0.6, 1.35);
        let c = [r.range(q, w - q), r.range(q, h - q)];
        let ends = [[0.06 * w, 0.5 * h], [0.94 * w, 0.5 * h]];
        let far = |p: &P2, d: f64| libm::hypot(p[0] - c[0], p[1] - c[1]) > d;
        if ends.iter().all(|e| far(e, q + 0.03 * w)) && out.iter().all(|(p, k)| far(p, q + k + gap)) {
            out.push((c, q));
        } else {
            misses += 1;
            if misses % 400 == 0 {
                size *= 0.95;
            }
        }
    }
    out
}

fn flat(w: f64, h: f64) -> Scene {
    let mut s = Scene::empty(2, v3(w, h, 0.0));
    (s.start, s.goal) = (Pt(v3(0.06 * w, 0.5 * h, 0.0)), Pt(v3(0.94 * w, 0.5 * h, 0.0)));
    (s.vehicle.margin, s.vehicle.speed, s.vehicle.accel) = (3.0, 200.0, 400.0);
    s
}

/// Polygons of all shapes, some with notches.
fn clutter(r: &mut Rng, n: usize, moving: f64) -> Scene {
    let mut s = flat(1000.0, 600.0);
    for (c, q) in places(r, n, 1000.0, 600.0, 0.42) {
        let k = 3 + r.below(6);
        let depth: Vec<f64> = (0..k).map(|_| if r.unit() < 0.22 { r.range(0.4, 0.6) } else { r.range(0.82, 1.0) }).collect();
        let turn = r.range(0.0, std::f64::consts::TAU);
        let mut o = Obstacle { outline: ring(c, k, turn, |i| q * depth[i]), ..Default::default() };
        if r.unit() < moving {
            let a = r.range(0.0, std::f64::consts::TAU);
            let v = r.range(10.0, 40.0);
            o.motion = Some(Motion::Velocity(Pt(v3(round(v * libm::cos(a)), round(v * libm::sin(a)), 0.0))));
        }
        s.obstacles.push(o);
    }
    if s.moving() {
        s.duration = Some(10.0);
    }
    s
}

/// A maze with about as many cells as asked for, and a few walls taken out so that there is more than one way.
fn maze(r: &mut Rng, n: usize) -> Scene {
    let (w, h) = (1000.0, 600.0);
    let rows = (libm::sqrt(n as f64 * h / w).round() as usize).clamp(2, 60);
    let cols = (n / rows).clamp(3, 100);
    let (a, b) = (w / cols as f64, h / rows as f64);
    // Walls to the right of and above every cell.
    let mut right = vec![true; cols * rows];
    let mut above = vec![true; cols * rows];
    let mut seen = vec![false; cols * rows];
    let mut path = vec![(0usize, rows / 2)];
    seen[rows / 2 * cols] = true;
    while let Some(&(x, y)) = path.last() {
        let mut next = Vec::new();
        for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (p, q) = (x as i64 + dx, y as i64 + dy);
            if p >= 0 && q >= 0 && p < cols as i64 && q < rows as i64 && !seen[q as usize * cols + p as usize] {
                next.push((p as usize, q as usize));
            }
        }
        if next.is_empty() {
            path.pop();
            continue;
        }
        let (p, q) = next[r.below(next.len())];
        if p != x {
            right[y * cols + x.min(p)] = false
        } else {
            above[y.min(q) * cols + x] = false
        }
        seen[q * cols + p] = true;
        path.push((p, q));
    }
    for i in 0..cols * rows {
        right[i] &= r.unit() > 0.08;
        above[i] &= r.unit() > 0.08;
    }
    let mut s = flat(w, h);
    let t = a.min(b) * 0.16;
    s.start = Pt(v3(round(a / 2.0), round((rows / 2) as f64 * b + b / 2.0), 0.0));
    s.goal = Pt(v3(round(w - a / 2.0), round((rows / 2) as f64 * b + b / 2.0), 0.0));
    // Both sides of a wall on the line i of the grid; the outermost lines are the border itself.
    let sides = |i: usize, size: f64, n: usize| {
        let c = i as f64 * size;
        [if i == 0 { 0.0 } else { round(c - t / 2.0) }, if i == n { round(c) } else { round(c + t / 2.0) }]
    };
    // Walls in one line become one obstacle.
    for x in 0..cols - 1 {
        let mut y = 0;
        while y < rows {
            let from = y;
            while y < rows && right[y * cols + x] {
                y += 1;
            }
            if y > from {
                let ([l, r], lo, hi) = (sides(x + 1, a, cols), sides(from, b, rows)[0], sides(y, b, rows)[1]);
                s.obstacles.push(Obstacle { outline: vec![[l, lo], [r, lo], [r, hi], [l, hi]], ..Default::default() });
            }
            y += 1;
        }
    }
    for y in 0..rows - 1 {
        let mut x = 0;
        while x < cols {
            let from = x;
            while x < cols && above[y * cols + x] {
                x += 1;
            }
            if x > from {
                let ([l, r], lo, hi) = (sides(y + 1, b, rows), sides(from, a, cols)[0], sides(x, a, cols)[1]);
                s.obstacles.push(Obstacle { outline: vec![[lo, l], [hi, l], [hi, r], [lo, r]], ..Default::default() });
            }
            x += 1;
        }
    }
    // What touches is one obstacle: no lines where walls meet.
    let all: Vec<Region> = s.obstacles.iter().filter_map(|o| Region::new(&o.outline, &[])).collect();
    s.obstacles =
        union(&all).into_iter().map(|g| Obstacle { outline: tidy(g.outer), holes: g.holes.into_iter().map(tidy).collect(), ..Default::default() }).collect();
    s
}

/// Corners on two decimals, without those on a straight line.
fn tidy(r: Vec<P2>) -> Vec<P2> {
    let r: Vec<P2> = r.into_iter().map(|p| p.map(round)).collect();
    let n = r.len();
    (0..n).filter(|&i| crate::geometry::polygon::turn(r[(i + n - 1) % n], r[i], r[(i + 1) % n]).abs() > 0.05).map(|i| r[i]).collect()
}

/// Lanes of vehicles that a crossing has to find its way through.
fn traffic(r: &mut Rng, n: usize) -> Scene {
    let (w, h, time) = (240.0, 120.0, 10.0);
    let mut s = flat(w, h);
    s.vehicle = Vehicle { radius: 1.5, margin: 0.4, speed: 45.0, accel: 60.0 };
    s.duration = Some(time);
    let lanes = 8;
    for i in 0..lanes {
        let x = 34.0 + 172.0 * i as f64 / (lanes - 1) as f64;
        let up = if i % 2 == 0 { 1.0 } else { -1.0 };
        let v = up * round(r.range(9.0, 20.0));
        let count = (n / lanes + (i < n % lanes) as usize).max(1);
        // The lane is as long as its traffic drives in the whole time.
        let long = h + v.abs() * time;
        let gap = long / count as f64;
        for k in 0..count {
            let (lw, ld) = (r.range(5.0, 8.0), r.range(9.0, 24.0).min(gap * 0.6));
            let y = k as f64 * gap + r.range(0.0, gap - ld) - if up > 0.0 { v.abs() * time } else { 0.0 };
            s.obstacles.push(Obstacle {
                kind: "car".into(),
                outline: block(x - lw / 2.0, y, lw, ld),
                motion: Some(Motion::Velocity(Pt(v3(0.0, v, 0.0)))),
                ..Default::default()
            });
        }
    }
    s
}

/// Blocks of buildings between streets, and aircraft above and between them.
fn city(r: &mut Rng, n: usize, moving: f64) -> Scene {
    let fly = (n as f64 * moving).round() as usize;
    let build = (n - fly).max(1);
    let (w, d, h) = (260.0, 160.0, 70.0);
    let mut s = Scene::empty(3, v3(w, d, h));
    s.vehicle = Vehicle { radius: 0.6, margin: 0.8, speed: 32.0, accel: 30.0 };
    (s.start, s.goal) = (Pt(v3(8.0, 78.0, 8.0)), Pt(v3(252.0, 84.0, 10.0)));
    let rows = (libm::sqrt(build as f64 * d / w).round() as usize).max(1);
    let cols = build.div_ceil(rows);
    let (a, b) = ((w - 40.0) / cols as f64, d / rows as f64);
    for i in 0..build {
        let (x, y) = (20.0 + (i / rows) as f64 * a, (i % rows) as f64 * b);
        let street = 0.24 * a.min(b);
        let (bw, bd) = (a - street, b - street);
        // Higher toward the middle, as cities are.
        let mid = 1.0 - libm::hypot((x + a / 2.0 - w / 2.0) / w, (y + b / 2.0 - d / 2.0) / d) * 1.3;
        let top = round((h * mid * r.range(0.35, 1.05)).clamp(6.0, h * 0.94));
        let (x, y) = (x + street / 2.0, y + street / 2.0);
        let outline = match r.below(4) {
            // An L, a tower with cut corners, a hall, a block.
            0 => {
                let (p, q) = (bw * r.range(0.4, 0.6), bd * r.range(0.4, 0.6));
                [[x, y], [x + bw, y], [x + bw, y + q], [x + p, y + q], [x + p, y + bd], [x, y + bd]].map(|p| p.map(round)).to_vec()
            }
            1 => ring([x + bw / 2.0, y + bd / 2.0], 8, std::f64::consts::FRAC_PI_8, |_| bw.min(bd) * 0.52),
            2 => block(x, y + bd * 0.12, bw, bd * 0.76),
            _ => block(x + bw * 0.08, y, bw * 0.84, bd),
        };
        s.obstacles.push(Obstacle { kind: "building".into(), outline, z: Some([0.0, top]), ..Default::default() });
    }
    let time = 12.0;
    for i in 0..fly {
        s.duration = Some(time);
        let ship = i % 5 == 0;
        let (l, k, t) = if ship { (r.range(12.0, 18.0), 4.0, 4.5) } else { (r.range(3.0, 5.0), r.range(3.0, 5.0), 1.6) };
        let along = r.unit() < 0.5;
        let v = r.range(6.0, 16.0) * if r.unit() < 0.5 { 1.0 } else { -1.0 };
        // It is somewhere over the map in the middle of the time.
        let c = v3(r.range(40.0, w - 40.0), r.range(15.0, d - 15.0), r.range(8.0, h - 8.0));
        let u = if along { v3(v, 0.0, 0.0) } else { v3(0.0, v, 0.0) };
        let from = c - u * (time / 2.0);
        let half = if along { v3(l, k, t) * 0.5 } else { v3(k, l, t) * 0.5 };
        // A body with pointed ends.
        let e = if along { v3(1., 0., 0.) } else { v3(0., 1., 0.) };
        let f = if along { v3(0., 1., 0.) } else { v3(1., 0., 0.) };
        let mut points = Vec::new();
        for (x, y) in [(-1.0, 0.35), (-0.55, 1.0), (0.55, 1.0), (1.0, 0.35)] {
            for (p, q) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                let g = from + e * (x * half.dot(e)) + f * (p * y * half.dot(f)) + v3(0., 0., q * y * half.z);
                points.push(v3(round(g.x), round(g.y), round(g.z)));
            }
        }
        s.obstacles.push(Obstacle {
            kind: if ship { "airship" } else { "drone" }.into(),
            points,
            motion: Some(Motion::Velocity(Pt(u * (round(v.abs()) / v.abs())))),
            ..Default::default()
        });
    }
    s
}

/// Trunks with crowns on uneven ground.
fn forest(r: &mut Rng, n: usize) -> Scene {
    let (w, d, h) = (160.0, 90.0, 40.0);
    let mut s = Scene::empty(3, v3(w, d, h));
    s.vehicle = Vehicle { radius: 0.4, margin: 0.25, speed: 12.0, accel: 15.0 };
    (s.start, s.goal) = (Pt(v3(6.0, 45.0, 5.0)), Pt(v3(154.0, 45.0, 5.0)));
    for (c, q) in places(r, n.div_ceil(2), w, d, 0.66) {
        let top = r.range(16.0, 34.0);
        let from = r.range(0.08, 0.3) * top;
        let turn = r.range(0.0, 1.0);
        s.obstacles.push(Obstacle {
            kind: "trunk".into(),
            outline: ring(c, 6, turn, |_| (q * 0.14).max(0.3)),
            z: Some([0.0, round(from + 1.0)]),
            ..Default::default()
        });
        let mut points = Vec::new();
        for (k, z) in [(0.75, from), (1.0, from + 0.14 * top), (0.5, from + 0.62 * (top - from))] {
            points.extend(ring(c, 7, turn + z, |i| q * k * if i % 2 == 0 { 1.0 } else { 0.86 }).into_iter().map(|p| v3(p[0], p[1], round(z))));
        }
        points.push(v3(round(c[0]), round(c[1]), round(top)));
        s.obstacles.push(Obstacle { kind: "crown".into(), points, ..Default::default() });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_gives_a_sound_map_and_the_same_one_again() {
        for k in KINDS {
            for seed in 1..6 {
                let s = random(k, seed, 40, 0.3).unwrap();
                s.check().unwrap();
                let corners: usize = s.obstacles.iter().map(|o| o.outline.len() + o.points.len()).sum();
                assert!(corners > 40, "{k} {seed}: {corners}");
                assert_eq!(s.write(), random(k, seed, 40, 0.3).unwrap().write());
                let w = World::new(&s).unwrap();
                assert!(w.free_at(w.start, 0.0) && w.free_at(w.goal, 0.0), "{k} {seed}");
            }
        }
        assert!(random("ocean", 1, 10, 0.0).is_err());
    }
}
