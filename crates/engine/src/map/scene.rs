//! The map file (`.rrtmap`, JSON) and the import of older `.jgk` maps.

use crate::geometry::hull;
use crate::geometry::polygon::{P2, Region, untangle};
use crate::math::{V3, v3};
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use std::collections::HashMap;

/// A point in a file: `[x, y]` or `[x, y, z]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt(pub V3);

/// A point as it is written: with as many numbers as the map has dimensions.
struct Short(V3, usize);

impl Serialize for Short {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let p = self.0;
        if self.1 == 2 { [p.x, p.y].serialize(s) } else { [p.x, p.y, p.z].serialize(s) }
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
    /// Distance that a planned path keeps from the obstacles beyond the radius, as room for the arcs in which a real
    /// vehicle turns.
    pub margin: f64,
    /// Greatest speed.
    pub speed: f64,
    /// Greatest acceleration, used by the flight simulation.
    pub accel: f64,
}

impl Default for Vehicle {
    fn default() -> Vehicle {
        Vehicle { radius: 0.0, margin: 0.0, speed: 20.0, accel: 20.0 }
    }
}

/// How an obstacle moves away from the place where it is drawn.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "Way")]
pub enum Motion {
    /// Uniform motion; the obstacle is where it is drawn at time zero.
    Velocity(Pt),
    /// Offsets at given times with uniform motion in between, and rest before the first and after the last.
    Path(Vec<Key>),
}

/// A motion as the file has it, whose mistakes are told in its own words.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Way {
    velocity: Option<Pt>,
    path: Option<Vec<Key>>,
}

impl TryFrom<Way> for Motion {
    type Error = &'static str;
    fn try_from(w: Way) -> Result<Motion, &'static str> {
        match (w.velocity, w.path) {
            (Some(v), None) => Ok(Motion::Velocity(v)),
            (None, Some(p)) => Ok(Motion::Path(p)),
            (Some(_), Some(_)) => Err("a motion has a velocity or a path, and not both"),
            (None, None) => Err("a motion needs a velocity or a path"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub t: f64,
    /// Offset from the drawn place.
    pub by: Pt,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Obstacle {
    pub name: String,
    /// What it stands for (`building`, `drone`, `car`, …). Only the picture depends on it.
    pub kind: String,
    /// Outline seen from above, for flat obstacles and for upright bodies.
    pub outline: Vec<P2>,
    pub holes: Vec<Vec<P2>>,
    /// Lower and upper end of an upright body; without it the body has no end.
    pub z: Option<[f64; 2]>,
    /// Points whose convex hull is the body. Either these or an outline.
    pub points: Vec<V3>,
    pub motion: Option<Motion>,
}

/// A map: where, what is in the way, from where to where, and with what.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
    /// 2 for a flat map, 3 for space.
    pub dim: usize,
    /// Two opposite corners of the box that the path must not leave.
    pub area: [Pt; 2],
    /// Time from start to goal. Needed if anything moves.
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub vehicle: Vehicle,
    pub start: Pt,
    pub goal: Pt,
    #[serde(default)]
    pub obstacles: Vec<Obstacle>,
}

/// An obstacle of a map with a number of dimensions, without what it does not have.
struct Body<'a>(&'a Obstacle, usize);

impl Serialize for Body<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (o, dim) = (self.0, self.1);
        let mut m = s.serialize_map(None)?;
        if !o.name.is_empty() {
            m.serialize_entry("name", &o.name)?;
        }
        if !o.kind.is_empty() {
            m.serialize_entry("kind", &o.kind)?;
        }
        if !o.outline.is_empty() {
            m.serialize_entry("outline", &o.outline)?;
        }
        if !o.holes.is_empty() {
            m.serialize_entry("holes", &o.holes)?;
        }
        if let Some(z) = &o.z {
            m.serialize_entry("z", z)?;
        }
        if !o.points.is_empty() {
            m.serialize_entry("points", &o.points)?;
        }
        match &o.motion {
            Some(Motion::Velocity(v)) => m.serialize_entry("motion", &HashMap::from([("velocity", Short(v.0, dim))]))?,
            Some(Motion::Path(k)) => {
                #[derive(Serialize)]
                struct At {
                    t: f64,
                    by: Short,
                }
                let k: Vec<At> = k.iter().map(|k| At { t: k.t, by: Short(k.by.0, dim) }).collect();
                m.serialize_entry("motion", &HashMap::from([("path", k)]))?;
            }
            None => {}
        }
        m.end()
    }
}

impl Serialize for Scene {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let p = |p: &Pt| Short(p.0, self.dim);
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("format", &self.format)?;
        m.serialize_entry("version", &self.version)?;
        m.serialize_entry("name", &self.name)?;
        if !self.note.is_empty() {
            m.serialize_entry("note", &self.note)?;
        }
        m.serialize_entry("dim", &self.dim)?;
        m.serialize_entry("area", &[p(&self.area[0]), p(&self.area[1])])?;
        if let Some(t) = self.duration {
            m.serialize_entry("duration", &t)?;
        }
        m.serialize_entry("vehicle", &self.vehicle)?;
        m.serialize_entry("start", &p(&self.start))?;
        m.serialize_entry("goal", &p(&self.goal))?;
        let all: Vec<Body> = self.obstacles.iter().map(|o| Body(o, self.dim)).collect();
        m.serialize_entry("obstacles", &all)?;
        m.end()
    }
}

/// Limits against files that would only exhaust the memory.
pub const MAX_OBSTACLES: usize = 20_000;
const MAX_CORNERS: usize = 400_000;
/// Limit for a single outline: the time to take it apart grows with the square of its corners.
const MAX_OUTLINE: usize = 5_000;

impl Scene {
    /// The least height for the middle of a vehicle that sets out from somewhere: its radius and margin above the lower face of
    /// the area, which is the ground. It may still start or end lower, and then go as low as that anywhere.
    pub fn ground(&self, start: V3) -> f64 {
        let low = self.area[0].0.z;
        if self.dim == 2 { low } else { (low + self.vehicle.radius + self.vehicle.margin).min(start.z).min(self.goal.0.z).max(low) }
    }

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
        if text.trim().is_empty() {
            return Err("there is nothing in it".into());
        }
        let s = if text.trim_start().starts_with('{') { serde_json::from_str::<Scene>(text).map_err(|e| format!("not a map: {e}"))? } else { jgk(text)? };
        s.check()?;
        Ok(s)
    }

    pub fn write(&self) -> String {
        // One obstacle per line keeps the file short and its changes readable.
        let mut head = self.clone();
        head.obstacles.clear();
        let mut out = serde_json::to_string_pretty(&head).unwrap_or_default();
        let rows: Vec<String> = self.obstacles.iter().map(|o| format!("    {}", serde_json::to_string(&Body(o, self.dim)).unwrap_or_default())).collect();
        if !rows.is_empty() {
            out = out.replacen("\"obstacles\": []", &format!("\"obstacles\": [\n{}\n  ]", rows.join(",\n")), 1);
        }
        out.push('\n');
        // Points of the head on one line each.
        let (head, rest) = out.split_at(out.find("\"obstacles\"").unwrap_or(out.len()));
        let mut short = String::new();
        let mut depth = 0;
        for line in head.lines() {
            let t = line.trim();
            if depth == 0 {
                short.push_str(line);
            } else {
                short.push_str(t);
            }
            depth += t.matches('[').count() as i32 - t.matches(']').count() as i32;
            short.push_str(if depth == 0 {
                "\n"
            } else if t.ends_with(',') {
                " "
            } else {
                ""
            });
        }
        short.trim_end().to_string() + if head.ends_with("  ") { "\n  " } else { "" } + rest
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
        if !fits(lo) || !fits(hi) {
            return bad(format!("area: coordinates may be up to {limit} from zero"));
        }
        if hi.x - lo.x <= 0.0 || hi.y - lo.y <= 0.0 || (self.dim == 3 && hi.z - lo.z <= 0.0) {
            return bad("area: the second corner must be greater than the first in every direction".into());
        }
        // The check of a path looks a few hundred-thousandths of a unit aside, which must be nothing beside the map.
        if (hi - lo).len() < 0.1 {
            return bad("area: the map is less than 0.1 across; take a smaller unit, such as millimeters".into());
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
        for (what, x) in [("radius", v.radius), ("margin", v.margin)] {
            if x.is_nan() || x < 0.0 {
                return bad(format!("vehicle.{what} must not be negative"));
            }
            // A vehicle as large as the map fits nowhere.
            if x > (hi - lo).len() {
                return bad(format!("vehicle.{what} is greater than the map"));
            }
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

/// Kinds of obstacles for which there is a picture of their own, or that the maps by chance use.
const KINDS: [&str; 6] = ["building", "drone", "airship", "car", "trunk", "crown"];

impl Scene {
    /// What the map says without any effect. It is no mistake, but likely that something else was meant.
    pub fn idle(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.duration.is_some() && !self.moving() {
            out.push("duration: nothing moves, so the time does not matter".into());
        }
        for (i, o) in self.obstacles.iter().enumerate() {
            let label = if o.name.is_empty() { format!("obstacle {}", i + 1) } else { format!("obstacle {} ({})", i + 1, o.name) };
            if !o.kind.is_empty() && !KINDS.contains(&o.kind.as_str()) {
                out.push(format!("{label}: the kind \"{}\" is none of {}, so it is drawn like any other", o.kind, KINDS.join(", ")));
            }
            for (what, there) in [("z", o.z.is_some()), ("holes", !o.holes.is_empty())] {
                if there && !o.points.is_empty() {
                    out.push(format!("{label}: {what} means nothing for a body from points"));
                }
            }
            if self.dim == 2 && o.z.is_some() {
                out.push(format!("{label}: z means nothing on a flat map"));
            }
        }
        out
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
            let corners = self.outline.len() + self.holes.iter().map(Vec::len).sum::<usize>();
            if corners > MAX_OUTLINE {
                return Err(format!("{corners} corners are more than the {MAX_OUTLINE} that one outline may have"));
            }
            let r = self.region().ok_or("the outline encloses no area")?;
            if r.crosses_itself() {
                return Err("the outline crosses itself".into());
            }
            // No two rings cross, so one corner tells where a whole hole is.
            let inside = |ring: &[P2], p: P2| Region { outer: ring.to_vec(), holes: Vec::new() }.contains(p);
            if r.holes.iter().any(|h| !inside(&r.outer, h[0])) {
                return Err("a hole lies outside the outline".into());
            }
            if r.holes.iter().enumerate().any(|(i, h)| r.holes.iter().enumerate().any(|(j, g)| i != j && inside(g, h[0]))) {
                return Err("a hole lies in another hole".into());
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

    /// How far it rises or sinks at most until `end`. A body without ends has to reach that much beyond the area, or
    /// it would leave a gap there.
    pub fn climb(&self, end: f64) -> f64 {
        match &self.motion {
            None => 0.0,
            Some(Motion::Velocity(v)) => (v.0.z * end).abs(),
            Some(Motion::Path(k)) => k.iter().map(|k| k.by.0.z.abs()).fold(0.0, f64::max),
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
    for o in outlines {
        let o: Vec<P2> = o.into_iter().map(up).collect();
        let plain = Obstacle { outline: o, ..Default::default() };
        // The old editor also took outlines that cross themselves. They mean the same shapes here, each drawn plainly.
        match plain.region() {
            // One with too many corners is refused by the check, which says so; looking for crossings would take long.
            Some(r) if plain.outline.len() <= MAX_OUTLINE && r.crosses_itself() => {
                s.obstacles.extend(untangle(&r).into_iter().map(|r| Obstacle { outline: r.outer, holes: r.holes, ..Default::default() }))
            }
            _ => s.obstacles.push(plain),
        }
    }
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
    fn a_jgk_outline_that_crosses_itself_is_drawn_plainly() {
        // A star in one stroke, as the old editor took it: five points around a middle that is free.
        let text = "R\n600,600\nO\n300,100;418,462;110,238;490,238;182,462\nS\n50,50\nG\n550,500\n";
        let s = Scene::read(text).unwrap();
        s.check().unwrap();
        let r: Vec<_> = s.obstacles.iter().map(|o| o.region().unwrap()).collect();
        let hit = |x: f64, y: f64| r.iter().any(|r| r.contains([x, 600.0 - y]));
        assert!(hit(300.0, 150.0) && !hit(300.0, 300.0));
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
        let o =
            Obstacle { motion: Some(Motion::Path(vec![Key { t: 1.0, by: Pt(v3(0., 0., 0.)) }, Key { t: 3.0, by: Pt(v3(4., 2., 0.)) }])), ..Default::default() };
        assert_eq!((o.offset(0.0), o.offset(2.0), o.offset(9.0)), (V3::ZERO, v3(2., 1., 0.), v3(4., 2., 0.)));
    }
}
