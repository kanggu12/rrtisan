//! The map file (`.rrtmap`, JSON) and the import of older `.jgk` maps.

use crate::hull;
use crate::math::{V3, v3};
use crate::polygon::{P2, Region};
use serde::{Deserialize, Serialize};

/// A point in a file: `[x, y]` or `[x, y, z]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt(pub V3);

impl Serialize for Pt {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let p = self.0;
        // The height is left out where it is zero: flat maps then read as flat.
        if p.z == 0.0 { [p.x, p.y].serialize(s) } else { [p.x, p.y, p.z].serialize(s) }
    }
}

impl<'de> Deserialize<'de> for Pt {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Pt, D::Error> {
        let v = Vec::<f64>::deserialize(d)?;
        match v[..] {
            [x, y] => Ok(Pt(v3(x, y, 0.0))),
            [x, y, z] => Ok(Pt(v3(x, y, z))),
            _ => Err(serde::de::Error::custom("a point has two or three numbers")),
        }
    }
}

/// What moves through the map.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Vehicle {
    /// Radius of the ball that must stay out of all obstacles.
    pub radius: f64,
    /// Greatest speed.
    pub speed: f64,
    /// Greatest acceleration, used by the flight simulation.
    pub accel: f64,
}

impl Default for Vehicle {
    fn default() -> Vehicle {
        Vehicle { radius: 0.0, speed: 20.0, accel: 20.0 }
    }
}

/// How an obstacle moves away from the place where it is drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// Uniform motion; the obstacle is where it is drawn at time zero.
    Velocity(Pt),
    /// Offsets at given times with uniform motion in between, and rest before the first and after the last.
    Path(Vec<Key>),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub t: f64,
    /// Offset from the drawn place.
    pub by: Pt,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Obstacle {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What it stands for (`building`, `drone`, `car`, …). Only the picture depends on it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// Outline seen from above, for flat obstacles and for upright bodies.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<P2>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<P2>>,
    /// Lower and upper end of an upright body; without it the body has no end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<[f64; 2]>,
    /// Points whose convex hull is the body. Either these or an outline.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<V3>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
}

/// A map: where, what is in the way, from where to where, and with what.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// 2 for a flat map, 3 for space.
    pub dim: usize,
    /// Two opposite corners of the box that the path must not leave.
    pub area: [Pt; 2],
    /// Time from start to goal. Needed if anything moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(default)]
    pub vehicle: Vehicle,
    pub start: Pt,
    pub goal: Pt,
    #[serde(default)]
    pub obstacles: Vec<Obstacle>,
}

/// Limits against files that would only exhaust the memory.
const MAX_OBSTACLES: usize = 20_000;
const MAX_CORNERS: usize = 400_000;

impl Scene {
    pub fn empty(dim: usize, size: V3) -> Scene {
        // A flat map has no height, whatever the size says.
        let size = if dim == 2 { v3(size.x, size.y, 0.0) } else { size };
        Scene {
            format: "rrtmap".into(),
            version: 1,
            name: String::new(),
            note: String::new(),
            dim,
            area: [Pt(V3::ZERO), Pt(size)],
            duration: None,
            vehicle: Vehicle::default(),
            start: Pt(v3(size.x * 0.1, size.y * 0.1, size.z * 0.5)),
            goal: Pt(v3(size.x * 0.9, size.y * 0.9, size.z * 0.5)),
            obstacles: Vec::new(),
        }
    }

    /// Reads a map of either kind.
    pub fn read(text: &str) -> Result<Scene, String> {
        let text = text.trim_start_matches('\u{feff}');
        let s = if text.trim_start().starts_with('{') {
            serde_json::from_str::<Scene>(text).map_err(|e| format!("not a map: {e}"))?
        } else {
            jgk(text)?
        };
        s.check()?;
        Ok(s)
    }

    pub fn write(&self) -> String {
        // One obstacle per line keeps the file short and its changes readable.
        let mut head = self.clone();
        head.obstacles.clear();
        let mut out = serde_json::to_string_pretty(&head).unwrap_or_default();
        let rows: Vec<String> = self.obstacles.iter().map(|o| format!("    {}", serde_json::to_string(o).unwrap_or_default())).collect();
        if !rows.is_empty() {
            out = out.replacen("\"obstacles\": []", &format!("\"obstacles\": [\n{}\n  ]", rows.join(",\n")), 1);
        }
        out.push('\n');
        out
    }

    pub fn moving(&self) -> bool {
        self.obstacles.iter().any(|o| o.motion.is_some())
    }

    /// The first thing that is wrong with the map, in words that name the place.
    pub fn check(&self) -> Result<(), String> {
        let bad = |s: String| Err(s);
        if self.format != "rrtmap" {
            return bad(format!("format is \"{}\", expected \"rrtmap\"", self.format));
        }
        if self.version != 1 {
            return bad(format!("version {} of the map format is not known", self.version));
        }
        if self.dim != 2 && self.dim != 3 {
            return bad(format!("dim is {}, expected 2 or 3", self.dim));
        }
        let (lo, hi) = (self.area[0].0, self.area[1].0);
        let limit = 1e7;
        let fits = |p: V3| p.finite() && p.x.abs().max(p.y.abs()).max(p.z.abs()) <= limit;
        if !fits(lo) || !fits(hi) || hi.x - lo.x <= 0.0 || hi.y - lo.y <= 0.0 || (self.dim == 3 && hi.z - lo.z <= 0.0) {
            return bad("area: the second corner must be greater than the first in every direction".into());
        }
        if let Some(t) = self.duration
            && !(t > 0.0 && t <= limit)
        {
            return bad("duration must be a positive number of seconds".into());
        }
        if self.moving() && self.duration.is_none() {
            return bad("the map has moving obstacles but no duration".into());
        }
        let v = self.vehicle;
        if !(v.radius >= 0.0 && v.radius < limit) {
            return bad("vehicle.radius must not be negative".into());
        }
        if !(v.speed > 0.0 && v.speed.is_finite() && v.accel > 0.0 && v.accel.is_finite()) {
            return bad("vehicle.speed and vehicle.accel must be positive".into());
        }
        for (what, p) in [("start", self.start.0), ("goal", self.goal.0)] {
            if !fits(p) || (0..self.dim).any(|k| p[k] < lo[k] || p[k] > hi[k]) {
                return bad(format!("{what} lies outside the area"));
            }
            if self.dim == 2 && p.z != 0.0 {
                return bad(format!("{what} has a height in a flat map"));
            }
        }
        if self.obstacles.len() > MAX_OBSTACLES {
            return bad(format!("{} obstacles are more than the {MAX_OBSTACLES} that are allowed", self.obstacles.len()));
        }
        let corners: usize = self.obstacles.iter().map(|o| o.outline.len() + o.points.len() + o.holes.iter().map(Vec::len).sum::<usize>()).sum();
        if corners > MAX_CORNERS {
            return bad(format!("{corners} corners are more than the {MAX_CORNERS} that are allowed"));
        }
        for (i, o) in self.obstacles.iter().enumerate() {
            let label = if o.name.is_empty() { format!("obstacle {}", i + 1) } else { format!("obstacle {} ({})", i + 1, o.name) };
            o.check(self.dim, limit).map_err(|e| format!("{label}: {e}"))?;
        }
        Ok(())
    }
}

impl Obstacle {
    fn check(&self, dim: usize, limit: f64) -> Result<(), String> {
        let ok = |x: f64| x.is_finite() && x.abs() <= limit;
        if self.outline.is_empty() == self.points.is_empty() {
            return Err("needs either an outline or points".into());
        }
        if !self.outline.is_empty() {
            if !self.outline.iter().chain(self.holes.iter().flatten()).all(|p| ok(p[0]) && ok(p[1])) {
                return Err("a corner is not a usable number".into());
            }
            let r = self.region().ok_or("the outline encloses no area")?;
            if r.crosses_itself() {
                return Err("the outline crosses itself".into());
            }
            if let Some([a, b]) = self.z
                && !(ok(a) && ok(b) && a < b)
            {
                return Err("z needs a lower and a greater upper end".into());
            }
        } else {
            if dim == 2 {
                return Err("a body from points belongs in a map with dim 3".into());
            }
            if !self.points.iter().all(|p| ok(p.x) && ok(p.y) && ok(p.z)) {
                return Err("a point is not a usable number".into());
            }
            hull::hull(&self.points).ok_or("the points enclose no volume")?;
        }
        match &self.motion {
            Some(Motion::Velocity(v)) if !(ok(v.0.x) && ok(v.0.y) && ok(v.0.z)) => Err("the velocity is not a usable number".into()),
            Some(Motion::Path(k)) if k.is_empty() || !k.iter().all(|k| ok(k.t) && ok(k.by.0.x) && ok(k.by.0.y) && ok(k.by.0.z)) => {
                Err("the motion has no usable points".into())
            }
            Some(Motion::Path(k)) if k.windows(2).any(|w| w[1].t <= w[0].t) => Err("the times of the motion must increase".into()),
            Some(Motion::Velocity(v)) if dim == 2 && v.0.z != 0.0 => Err("the velocity has a height in a flat map".into()),
            Some(Motion::Path(k)) if dim == 2 && k.iter().any(|k| k.by.0.z != 0.0) => Err("the motion has a height in a flat map".into()),
            _ => Ok(()),
        }
    }

    pub fn region(&self) -> Option<Region> {
        Region::new(&self.outline, &self.holes)
    }

    /// Pieces of uniform motion as start time, end time, offset extrapolated to time zero, and velocity.
    pub fn legs(&self) -> Vec<(f64, f64, V3, V3)> {
        let inf = f64::INFINITY;
        match &self.motion {
            None => vec![(-inf, inf, V3::ZERO, V3::ZERO)],
            Some(Motion::Velocity(v)) => vec![(-inf, inf, V3::ZERO, v.0)],
            Some(Motion::Path(k)) => {
                let mut out = vec![(-inf, k[0].t, k[0].by.0, V3::ZERO)];
                for w in k.windows(2) {
                    let u = (w[1].by.0 - w[0].by.0) / (w[1].t - w[0].t);
                    out.push((w[0].t, w[1].t, w[0].by.0 - u * w[0].t, u));
                }
                let l = k[k.len() - 1];
                out.push((l.t, inf, l.by.0, V3::ZERO));
                out
            }
        }
    }

    /// Offset from the drawn place at time `t`.
    pub fn offset(&self, t: f64) -> V3 {
        let l = self.legs();
        let (_, _, p, u) = *l.iter().find(|l| t <= l.1).unwrap_or(&l[l.len() - 1]);
        if u == V3::ZERO { p } else { p + u * t }
    }
}

/// Map of the JGK RRT Simulator: `R` size, `O` obstacles with one outline per line, `S` start, `G` goal. The
/// height of the screen ran downwards there and runs upwards here.
fn jgk(text: &str) -> Result<Scene, String> {
    let point = |s: &str| -> Result<P2, String> {
        let mut n = s.split(',').map(|x| x.trim().parse::<f64>());
        match (n.next(), n.next(), n.next()) {
            (Some(Ok(x)), Some(Ok(y)), None) => Ok([x, y]),
            _ => Err(format!("\"{}\" is not a point", s.trim())),
        }
    };
    let (mut size, mut start, mut goal, mut outlines) = (None, None, None, Vec::new());
    let mut part = ' ';
    // `lines` takes both kinds of line ends, also mixed in one file.
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        let at = |e: String| format!("line {}: {e}", i + 1);
        match line {
            "" => {}
            "R" | "O" | "S" | "G" => part = line.chars().next().unwrap_or(' '),
            _ => match part {
                'R' => size = Some(point(line).map_err(at)?),
                'S' => start = Some(point(line).map_err(at)?),
                'G' => goal = Some(point(line).map_err(at)?),
                'O' => outlines.push(line.split(';').filter(|s| !s.trim().is_empty()).map(point).collect::<Result<Vec<P2>, _>>().map_err(at)?),
                _ => return Err("not a map: neither JSON nor a .jgk file".into()),
            },
        }
    }
    let size = size.ok_or("the .jgk map has no size (R)")?;
    let up = |p: P2| [p[0], size[1] - p[1]];
    let mut s = Scene::empty(2, v3(size[0], size[1], 0.0));
    let place = |p: Option<P2>, what: &str| p.map(up).map(|p| Pt(v3(p[0], p[1], 0.0))).ok_or(format!("the .jgk map has no {what}"));
    s.start = place(start, "start (S)")?;
    s.goal = place(goal, "goal (G)")?;
    // The old maps are in pixels; a speed that crosses the map in a few seconds.
    s.vehicle.speed = size[0].max(size[1]) / 5.0;
    s.vehicle.accel = s.vehicle.speed;
    s.obstacles = outlines.into_iter().map(|o| Obstacle { outline: o.into_iter().map(up).collect(), ..Default::default() }).collect();
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_survives_writing_and_reading() {
        let mut s = Scene::empty(3, v3(100.0, 80.0, 30.0));
        s.duration = Some(8.0);
        s.obstacles.push(Obstacle { name: "hall".into(), outline: vec![[1., 1.], [5., 1.], [5., 6.]], z: Some([0.0, 9.0]), ..Default::default() });
        s.obstacles.push(Obstacle {
            points: vec![v3(0., 0., 0.), v3(1., 0., 0.), v3(0., 1., 0.), v3(0., 0., 1.)],
            motion: Some(Motion::Path(vec![Key { t: 0.0, by: Pt(V3::ZERO) }, Key { t: 2.0, by: Pt(v3(3.0, 0.0, 1.0)) }])),
            ..Default::default()
        });
        let text = s.write();
        assert_eq!(Scene::read(&text).unwrap(), s);
        assert_eq!(text.lines().filter(|l| l.contains("outline") || l.contains("points")).count(), 2);
    }

    #[test]
    fn jgk_maps_load_with_any_line_ends() {
        let text = "R\n600,600\nO\n100,100;200,100;200,200;100,200;\n300,300;400,300;350,380\nS\n50,50\nG\n550,500\n";
        for t in [text.to_string(), text.replace('\n', "\r\n"), text.replacen('\n', "\r\n", 3)] {
            let s = Scene::read(&t).unwrap();
            assert_eq!((s.obstacles.len(), s.start.0, s.goal.0), (2, v3(50., 550., 0.), v3(550., 100., 0.)));
        }
    }

    #[test]
    fn mistakes_are_named() {
        let mut s = Scene::empty(2, v3(10.0, 10.0, 0.0));
        s.obstacles.push(Obstacle { name: "tie".into(), outline: vec![[0., 0.], [4., 4.], [4., 0.], [0., 3.]], ..Default::default() });
        assert_eq!(s.check().unwrap_err(), "obstacle 1 (tie): the outline crosses itself");
        s.obstacles[0].outline = vec![[0., 0.], [4., 0.], [4., 4.]];
        s.obstacles[0].motion = Some(Motion::Velocity(Pt(v3(1.0, 0.0, 0.0))));
        assert!(s.check().unwrap_err().contains("no duration"));
        assert!(Scene::read("hello").is_err() && Scene::read("{\"format\":1}").is_err() && Scene::read("").is_err());
    }

    #[test]
    fn legs_follow_the_motion() {
        let o = Obstacle {
            motion: Some(Motion::Path(vec![Key { t: 1.0, by: Pt(v3(0., 0., 0.)) }, Key { t: 3.0, by: Pt(v3(4., 2., 0.)) }])),
            ..Default::default()
        };
        assert_eq!((o.offset(0.0), o.offset(2.0), o.offset(9.0)), (V3::ZERO, v3(2., 1., 0.), v3(4., 2., 0.)));
    }
}
