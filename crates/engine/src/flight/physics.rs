//! The vehicle as a thing with mass: rotors that push, air that resists, wind, and obstacles that hit back.
//!
//! Rigid bodies and their contacts are the work of the physics engine Rapier. What pushes the body is ours: four
//! rotors that follow their command with a delay, the drag of rotors and frame against the moving air, and a
//! geometric tracking controller. The equations are those of RotorPy (Folk, Paulos, Kumar 2023) and of Lee, Leok and
//! McClamroch (2010), and the numbers those of the AscTec Hummingbird. A vehicle of another size is the same
//! aircraft at another scale by the rule of Froude: lengths grow by the factor, masses by its third power, times by
//! its root, while accelerations stay. A large vehicle is therefore slower to answer, as real ones are.
//!
//! On a flat map the vehicle keeps its height. It pushes itself in the plane with the same delay, and the units of
//! the map need not be meters; drag is then a share of what the vehicle can do.

use crate::map::scene::{Obstacle, Scene};
use crate::math::{Rng, V3, v3};
use rapier3d_f64::prelude as rp;
use serde::{Deserialize, Serialize};

/// Step of the simulation in seconds. Rapier divides it by four once more.
pub const DT: f64 = 0.002;
pub const G: f64 = 9.81;

/// Radius over the tips of the rotors, mass and principal moments of inertia of the vehicle that all others are
/// scaled from.
const SIZE: f64 = 0.27;
const MASS: f64 = 0.5;
const INERTIA: [f64; 3] = [3.65e-3, 3.68e-3, 7.03e-3];
/// Distance of a rotor from both axes of the body, and the radius of its disc.
const ARM: f64 = 0.12;
const DISC: f64 = 0.10;
/// Yaw torque per thrust.
const TWIST: f64 = 0.0244;
/// Time in which a rotor follows its command.
const LAG: f64 = 0.025;
/// Drag of the rotors in hover per mass and speed, across the discs and along their axis.
const ROTOR_DRAG: [f64; 2] = [0.45, 0.87];
/// Drag of the frame per mass and squared speed.
const FRAME_DRAG: [f64; 2] = [0.010, 0.020];
/// Share of the power that becomes the ideal power of the discs.
const MERIT: f64 = 0.6;
/// Density of air at the ground.
const AIR: f64 = 1.225;
/// Speed of an impact, at the scale of the reference vehicle, that breaks a rotor. Slower ones only push.
const BREAKS: f64 = 0.7;

/// Mean wind and its gusts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wind {
    /// Mean speed ten meters above the ground; on flat maps everywhere.
    pub speed: f64,
    /// Where it blows to, in degrees counterclockwise from the x axis.
    pub to: f64,
    /// Strength of the gusts, 1 being usual for the speed.
    pub gusts: f64,
    pub seed: u64,
}

impl Wind {
    /// Whether there can be such a wind.
    pub fn check(&self) -> Result<(), String> {
        match (self.speed, self.gusts, self.to) {
            (s, _, _) if !(0.0..=1000.0).contains(&s) => Err("the speed of the wind must be from 0 to 1000".into()),
            (_, g, _) if !(0.0..=100.0).contains(&g) => Err("the strength of the gusts must be from 0 to 100".into()),
            (_, _, to) if !to.is_finite() => Err("the direction of the wind must be a number".into()),
            _ => Ok(()),
        }
    }
}

impl Default for Wind {
    fn default() -> Wind {
        Wind { speed: 0.0, to: 0.0, gusts: 1.0, seed: 1 }
    }
}

/// Where the vehicle should be, and how that changes: up to the change of the acceleration.
#[derive(Clone, Copy, Debug, Default)]
pub struct Aim {
    pub q: V3,
    pub v: V3,
    pub a: V3,
    pub j: V3,
}

#[derive(Clone, Debug, Serialize)]
pub struct Contact {
    pub t: f64,
    pub at: [f64; 3],
    /// The obstacle, or none for the ground.
    pub obstacle: Option<usize>,
    /// Speed at which the two approached each other.
    pub speed: f64,
}

/// What the scale of the vehicle makes of the numbers above.
#[derive(Clone, Copy, Debug)]
struct Craft {
    /// Root of the scale: the factor of all times.
    root: f64,
    mass: f64,
    inertia: V3,
    arm: f64,
    twist: f64,
    disc: f64,
    /// Greatest thrust of one rotor.
    most: f64,
    /// The greatest steady push, as an acceleration, against which the control holds the place.
    hold: f64,
    rotor: [f64; 2],
    frame: [f64; 2],
}

pub struct Sim {
    flat: bool,
    pub t: f64,
    dt: f64,
    craft: Craft,
    /// Greatest acceleration on a flat map.
    push: f64,
    /// Greatest slope of the thrust in space.
    lean: f64,
    /// Speed of each rotor over that in hover; its square is the thrust over the weight that it carries.
    spin: [f64; 4],
    /// Acceleration by the vehicle's own push on a flat map.
    own: V3,
    /// Sum of the errors of the place, against what always pushes the same way.
    sum: V3,
    heading: f64,
    wind: Wind,
    gust: V3,
    rng: Rng,
    floor: f64,
    side: f64,
    /// Energy that the rotors have taken, in joules.
    pub energy: f64,
    pub broken: Option<f64>,
    pub contacts: Vec<Contact>,
    touching: Vec<Option<usize>>,
    body: rp::RigidBodyHandle,
    hull: rp::ColliderHandle,
    /// Obstacles that move, with their bodies.
    movers: Vec<Mover>,
    steps: usize,
    size: f64,
    /// Which obstacle a collider belongs to.
    owner: Vec<(rp::ColliderHandle, Option<usize>)>,
    w: Rapier,
}

/// An obstacle that moves: its body, the box around it as it is drawn, and its greatest speed.
struct Mover {
    obstacle: usize,
    body: rp::RigidBodyHandle,
    lo: V3,
    hi: V3,
    speed: f64,
    /// Whether it is near enough to be part of the physics.
    near: bool,
}

/// After so many steps it is looked again which obstacles are near.
const LOOK: usize = 50;

/// All that Rapier keeps between two steps.
struct Rapier {
    pipeline: rp::PhysicsPipeline,
    params: rp::IntegrationParameters,
    islands: rp::IslandManager,
    broad: rp::DefaultBroadPhase,
    narrow: rp::NarrowPhase,
    bodies: rp::RigidBodySet,
    colliders: rp::ColliderSet,
    joints: rp::ImpulseJointSet,
    multi: rp::MultibodyJointSet,
    soft: rp::SoftBodySet,
    ccd: rp::CCDSolver,
}

fn to(v: V3) -> rp::Vector {
    rp::Vector::new(v.x, v.y, v.z)
}

fn from(v: rp::Vector) -> V3 {
    v3(v.x, v.y, v.z)
}

/// Radius of what flies. A point without size still flies like something: like a small vehicle.
fn size(s: &Scene) -> f64 {
    if s.vehicle.radius > 0.0 { s.vehicle.radius } else { 0.3 }
}

/// How slowly the vehicle of a map answers, compared with the one that all are scaled from.
pub fn pace(s: &Scene) -> f64 {
    if s.dim == 2 { 1.0 } else { (size(s) / SIZE).sqrt() }
}

/// How far the controller lets a vehicle lean, as the tangent of the angle: as far as its own acceleration takes, or 65 degrees.
fn lean(s: &Scene) -> f64 {
    (1.5 * s.vehicle.accel / G).max(2.14)
}

/// The greatest acceleration in a direction that a plan may ask for at a velocity, in still air. The rotors carry the weight
/// and overcome the drag as well, they only push, and the vehicle leans only so far. A part of all that is kept to steer with.
/// On a flat map a quarter of the push covers the drag, and there is no weight.
pub fn spare(s: &Scene, to: V3, v: V3) -> f64 {
    let acc = s.vehicle.accel;
    if s.dim == 2 {
        return acc;
    }
    let k = size(s) / SIZE;
    let top = 0.9 * (1.5 * (G * G + acc * acc).sqrt()).max(2.0 * G);
    let turn = (top / G).sqrt();
    let (rotor, frame, u) = (ROTOR_DRAG.map(|d| d / k.sqrt() * turn), FRAME_DRAG.map(|d| d / k), to.unit());
    let fits = |a: f64| {
        // The drag depends on the attitude and that on it; a few rounds settle it.
        let mut f = u * a + v3(0.0, 0.0, G);
        for _ in 0..8 {
            let z = f.unit();
            let (along, across) = (z * v.dot(z), v - z * v.dot(z));
            f = u * a + v3(0.0, 0.0, G) + across * (rotor[0] + frame[0] * v.len()) + along * (rotor[1] + frame[1] * v.len());
        }
        f.len() <= top && f.z >= 0.4 * G && (f.x * f.x + f.y * f.y).sqrt() <= 0.85 * lean(s) * f.z
    };
    if fits(acc) {
        return acc;
    }
    let (mut lo, mut hi) = (0.1 * acc, acc);
    for _ in 0..20 {
        let m = (lo + hi) / 2.0;
        if fits(m) { lo = m } else { hi = m }
    }
    lo
}

impl Sim {
    /// The map with its obstacles, and the vehicle at a place with a velocity.
    pub fn new(s: &Scene, q: V3, v: V3, wind: Wind) -> Sim {
        Sim::with_step(s, q, v, wind, DT)
    }

    /// The same with steps of another length.
    pub fn with_step(s: &Scene, q: V3, v: V3, wind: Wind, dt: f64) -> Sim {
        let flat = s.dim == 2;
        // Where things touch, a point is a small ball.
        let real = s.vehicle.radius > 0.0;
        let size = size(s);
        let k = size / SIZE;
        let root = k.sqrt();
        let mass = MASS * k * k * k;
        let i5 = k * k * k * k * k;
        let craft = Craft {
            root,
            mass,
            inertia: v3(INERTIA[0], INERTIA[1], INERTIA[2]) * i5,
            arm: ARM * k,
            twist: TWIST * k,
            disc: DISC * k,
            // Enough to hold the height and accelerate as the map allows, with half as much again for control.
            most: mass * (1.5 * (G * G + s.vehicle.accel * s.vehicle.accel).sqrt()).max(2.0 * G) / 4.0,
            hold: s.vehicle.accel.max(6.0),
            rotor: ROTOR_DRAG.map(|d| d / root),
            frame: FRAME_DRAG.map(|d| d / k),
        };
        let mut bodies = rp::RigidBodySet::new();
        let mut colliders = rp::ColliderSet::new();
        let mut b = rp::RigidBodyBuilder::dynamic()
            .translation(to(q))
            .linvel(to(v))
            .can_sleep(false)
            .ccd_enabled(true)
            .gyroscopic_forces_enabled(true)
            .additional_mass_properties(rp::MassProperties::new(rp::Vector::ZERO, craft.mass, to(craft.inertia)));
        if flat {
            b = b.enabled_translations(true, true, false).enabled_rotations(false, false, true);
        }
        let body = bodies.insert(b);
        // A flat drum that just fits into the ball that the planners keep free.
        let shape = if !real {
            rp::SharedShape::ball(0.02 * size)
        } else if flat {
            rp::SharedShape::ball(size)
        } else {
            rp::SharedShape::cylinder(0.22 * size, 0.975 * size)
        };
        let mut c = rp::ColliderBuilder::new(shape).density(0.0).restitution(0.2).friction(0.6);
        if real && !flat {
            // Cylinders stand along the second axis in Rapier, ours along the third.
            c = c.rotation(rp::Vector::new(std::f64::consts::FRAC_PI_2, 0.0, 0.0));
        }
        let hull = colliders.insert_with_parent(c, body, &mut bodies);
        let mut movers = Vec::new();
        let mut owner = Vec::new();
        // With neither size nor margin a path lies on the surfaces themselves, and nothing could fly it without
        // touching them. Such a vehicle is a point, and points do not collide.
        let ghost = !real && s.vehicle.margin <= 0.0;
        for (i, o) in s.obstacles.iter().enumerate().filter(|_| !ghost) {
            let parts = pieces(s, o);
            if parts.is_empty() {
                continue;
            }
            let moves = s.moving() && o.motion.is_some();
            let at = to(o.offset(0.0));
            let b = if moves { rp::RigidBodyBuilder::kinematic_position_based() } else { rp::RigidBodyBuilder::fixed() };
            let h = bodies.insert(b.translation(at));
            if moves {
                let (mut lo, mut hi) = (parts[0][0], parts[0][0]);
                for p in parts.iter().flatten() {
                    lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
                    hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
                }
                let speed = o.legs().iter().map(|l| l.3.len()).fold(0.0, f64::max);
                movers.push(Mover { obstacle: i, body: h, lo, hi, speed, near: true });
            }
            for p in parts {
                let p: Vec<rp::Vector> = p.into_iter().map(to).collect();
                if let Some(shape) = rp::SharedShape::convex_hull(&p) {
                    let c = rp::ColliderBuilder::new(shape).restitution(0.2).friction(0.6);
                    owner.push((colliders.insert_with_parent(c, h, &mut bodies), Some(i)));
                }
            }
        }
        // The ground is the lower face of the area, as in the picture.
        let floor = if flat { 0.0 } else { s.area[0].0.z };
        if !flat {
            // The ground, as a slab far larger than the map: the vehicle may be blown out of it.
            let d = s.area[1].0 - s.area[0].0;
            let m = (s.area[0].0 + s.area[1].0) * 0.5;
            let c = rp::ColliderBuilder::cuboid(d.x * 2.0 + 10.0, d.y * 2.0 + 10.0, 5.0).translation(rp::Vector::new(m.x, m.y, floor - 5.0));
            owner.push((colliders.insert(c.restitution(0.2).friction(0.8)), None));
        }
        owner.sort_by_key(|o| o.0.into_raw_parts());
        let mut params = rp::IntegrationParameters { dt, ..Default::default() };
        // Tolerances of contacts are in the unit of the vehicle.
        params.length_unit = size.max(1e-3);
        // No limit of the speed: it would be one of the unit, and maps may use any.
        params.normalized_max_linear_velocity = 1e12;
        let mut sim = Sim {
            flat,
            t: 0.0,
            dt,
            push: 1.5 * s.vehicle.accel,
            lean: lean(s),
            spin: [1.0; 4],
            own: V3::ZERO,
            sum: V3::ZERO,
            heading: if v.len2() > 0.0 { libm::atan2(v.y, v.x) } else { 0.0 },
            wind,
            gust: V3::ZERO,
            rng: Rng::new(wind.seed ^ 0x7769_6e64),
            floor,
            side: (s.area[1].0 - s.area[0].0).len(),
            energy: 0.0,
            broken: None,
            contacts: Vec::new(),
            touching: Vec::new(),
            body,
            hull,
            movers,
            steps: 0,
            size,
            owner,
            w: Rapier {
                pipeline: rp::PhysicsPipeline::new(),
                params,
                islands: rp::IslandManager::new(),
                broad: rp::DefaultBroadPhase::new(),
                narrow: rp::NarrowPhase::new(),
                bodies,
                colliders,
                joints: rp::ImpulseJointSet::new(),
                multi: rp::MultibodyJointSet::new(),
                soft: rp::SoftBodySet::new(),
                ccd: rp::CCDSolver::new(),
            },
            craft,
        };
        if flat {
            // Drag that takes a quarter of the push at the top speed, whatever the units of the map are.
            sim.craft.rotor = [0.25 * s.vehicle.accel / s.vehicle.speed.max(1e-9), 0.0];
            sim.craft.frame = [0.0, 0.0];
            sim.craft.root = 1.0;
        }
        // The gusts blow when the flight begins, not only a while later.
        let (sigma, _) = sim.gusts(q.z);
        sim.gust = v3(sigma.x * sim.normal(), sigma.y * sim.normal(), sigma.z * sim.normal());
        sim.trim(q, v);
        sim
    }

    /// A vehicle that comes from somewhere, or has hovered for a while, leans against the mean wind already: its
    /// rotors carry it, and the correction of what the plan does not know has settled.
    fn trim(&mut self, q: V3, v: V3) {
        let c = self.craft;
        let mean = self.mean(q.z);
        let ki = 0.2 * self.stiff() * self.stiff() * self.stiff();
        if self.flat {
            self.own = (v - mean) * c.rotor[0];
            self.sum = mean * (-c.rotor[0] / ki);
            return;
        }
        // Thrust and drag depend on the attitude and that on them; a few rounds settle it.
        let nose = v3(libm::cos(self.heading), libm::sin(self.heading), 0.0);
        let mut z = v3(0.0, 0.0, 1.0);
        // No rotor turns faster than it can, however strong the wind is.
        let top = (4.0 * c.most / (c.mass * G)).sqrt();
        for _ in 0..12 {
            let y = z.cross(nose).unit();
            let x = y.cross(z);
            let drag = |u: V3| {
                let d = self.drag(v3(u.dot(x), u.dot(y), u.dot(z)));
                x * d.x + y * d.y + z * d.z
            };
            let d = drag(v - mean);
            self.sum = (drag(v) - d) / ki;
            let f = v3(0.0, 0.0, G) - d;
            z = f.unit();
            self.spin = [(f.len() / G).sqrt().min(top); 4];
        }
        let y = z.cross(nose).unit();
        let x = y.cross(z);
        let r = rp::Rotation::from_mat3(&rp::Matrix::from_cols(to(x), to(y), to(z)));
        self.w.bodies[self.body].set_rotation(r, true);
    }

    pub fn place(&self) -> V3 {
        from(self.w.bodies[self.body].translation())
    }

    pub fn velocity(&self) -> V3 {
        from(self.w.bodies[self.body].linvel())
    }

    /// Attitude as a quaternion `x, y, z, w`.
    pub fn attitude(&self) -> [f64; 4] {
        let q = self.w.bodies[self.body].rotation();
        [q.x, q.y, q.z, q.w]
    }

    /// Thrust of each rotor over the greatest one.
    pub fn thrust(&self) -> [f64; 4] {
        if self.flat {
            return [self.own.len() / self.push; 4];
        }
        self.spin.map(|u| u * u * self.craft.mass * G / 4.0 / self.craft.most)
    }

    pub fn air(&self) -> V3 {
        self.mean(self.place().z) + self.gust
    }

    /// Mean wind at a height: the usual power law over open ground.
    fn mean(&self, z: f64) -> V3 {
        let a = self.wind.to.to_radians();
        let k = if self.flat { 1.0 } else { libm::pow(((z - self.floor) / 10.0).clamp(0.1, 100.0), 1.0 / 7.0) };
        v3(libm::cos(a), libm::sin(a), 0.0) * (self.wind.speed * k)
    }

    /// Strength of the gusts in the directions along, across and up, and the lengths over which they change, after
    /// Dryden's model for low heights (MIL-F-8785C).
    fn gusts(&self, z: f64) -> (V3, V3) {
        let w = self.wind.speed * self.wind.gusts;
        if self.flat {
            return (v3(0.19, 0.19, 0.0) * w, v3(1.0, 1.0, 1.0) * (0.05 * self.side));
        }
        let ft = ((z - self.floor) / 0.3048).clamp(10.0, 1000.0);
        let k = 0.177 + 0.000823 * ft;
        // A tenth of the wind at 20 feet, which blows a little less than at ten meters.
        let up = 0.1 * w * libm::pow(0.6096, 1.0 / 7.0);
        let flat = up / libm::pow(k, 0.4);
        let long = ft / libm::pow(k, 1.2) * 0.3048;
        (v3(flat, flat, up), v3(long, long, ft * 0.3048))
    }

    fn normal(&mut self) -> f64 {
        let (a, b) = (1.0 - self.rng.unit(), self.rng.unit());
        (-2.0 * libm::log(a)).sqrt() * libm::cos(std::f64::consts::TAU * b)
    }

    /// Acceleration by the air on a vehicle that moves through it with a velocity, in the frame of the body.
    fn drag(&self, u: V3) -> V3 {
        let c = &self.craft;
        let turn = self.spin.iter().sum::<f64>() / 4.0;
        let s = u.len();
        // In one step the air can stop the vehicle against itself, but not throw it back: one of a tenth of a millimeter is
        // so light that it would get faster with every step.
        let k = |i: usize| (c.rotor[i] * turn + c.frame[i] * s).min(1.0 / self.dt);
        v3(-u.x * k(0), -u.y * k(0), -u.z * k(1))
    }

    /// One step toward an aim, on the map that the simulation was made for.
    pub fn step(&mut self, s: &Scene, aim: &Aim) {
        let (q, v) = (self.place(), self.velocity());
        // The gusts drift past with the speed of the vehicle through the air.
        if self.wind.speed > 0.0 {
            let (sigma, long) = self.gusts(q.z);
            let past = (v - self.mean(q.z)).len().max(self.wind.speed).max(1e-9);
            let mut g = [self.gust.x, self.gust.y, self.gust.z];
            for (i, g) in g.iter_mut().enumerate() {
                let k = libm::exp(-self.dt * past / long[i]);
                *g = *g * k + sigma[i] * (1.0 - k * k).sqrt() * self.normal();
            }
            self.gust = v3(g[0], g[1], g[2]);
        }
        let air = v - self.mean(q.z) - self.gust;
        if self.flat {
            self.push_flat(aim, q, v, air)
        } else {
            self.push_rotors(aim, q, v, air)
        }
        // Obstacles are where the map says at the end of the step; Rapier gives them the velocity that this takes.
        // Those that cannot come near before the next look are left out of it, as hundreds of them would take most of the time.
        if self.steps.is_multiple_of(LOOK) {
            for m in &mut self.movers {
                let by = s.obstacles[m.obstacle].offset(self.t);
                let far = |k: usize| (m.lo[k] + by[k] - q[k]).max(q[k] - m.hi[k] - by[k]).max(0.0);
                // Three times as fast as it is now, and some room beside that.
                let way = (3.0 * v.len().max(s.vehicle.speed) + m.speed) * self.dt * LOOK as f64 + 6.0 * self.size;
                let near = v3(far(0), far(1), far(2)).len() < way;
                if near != m.near {
                    m.near = near;
                    let b = &mut self.w.bodies[m.body];
                    b.set_enabled(near);
                    b.set_translation(to(by), true);
                }
            }
        }
        self.steps += 1;
        for m in self.movers.iter().filter(|m| m.near) {
            self.w.bodies[m.body].set_next_kinematic_translation(to(s.obstacles[m.obstacle].offset(self.t + self.dt)));
        }
        self.advance(v);
    }

    /// Frequency of the control of the place, in radians per second: well below that of the attitude.
    fn stiff(&self) -> f64 {
        if self.flat { 4.0 } else { 4.2 / self.craft.root }
    }

    /// What the vehicle should accelerate with: the plan, and a correction of its errors.
    fn command(&mut self, aim: &Aim, q: V3, v: V3) -> V3 {
        let w = self.stiff();
        let (e, d) = (aim.q - q, aim.v - v);
        self.sum += e * self.dt;
        // A sum that cannot be worked off, as after an impact, would throw the vehicle off its way later.
        let most = self.craft.hold / (0.2 * w * w * w);
        if self.sum.len() > most {
            self.sum = self.sum * (most / self.sum.len());
        }
        aim.a + e * (w * w) + d * (if self.flat { 1.8 } else { 2.2 } * w) + self.sum * (0.2 * w * w * w)
    }

    fn push_flat(&mut self, aim: &Aim, q: V3, v: V3, air: V3) {
        let c = self.command(aim, q, v);
        // The drag of still air is known beforehand.
        let mut c = c + aim.v * self.craft.rotor[0];
        c.z = 0.0;
        if self.broken.is_some() {
            c = V3::ZERO;
        }
        if c.len() > self.push {
            c = c * (self.push / c.len());
        }
        self.own += (c - self.own) * (1.0 - libm::exp(-self.dt / 0.06));
        let a = self.own - v3(air.x, air.y, 0.0) * self.craft.rotor[0];
        let m = self.craft.mass;
        let b = &mut self.w.bodies[self.body];
        b.reset_forces(true);
        b.add_force(to(a * m), true);
        // A broken vehicle grinds to a halt.
        if self.broken.is_some() {
            b.set_linear_damping(4.0);
            b.set_angular_damping(4.0);
        }
    }

    fn push_rotors(&mut self, aim: &Aim, q: V3, v: V3, air: V3) {
        let c = self.craft;
        let r = *self.w.bodies[self.body].rotation();
        let axis = |x: f64, y: f64, z: f64| from(r * rp::Vector::new(x, y, z));
        let (bx, by, bz) = (axis(1.0, 0.0, 0.0), axis(0.0, 1.0, 0.0), axis(0.0, 0.0, 1.0));
        let turn = from(self.w.bodies[self.body].angvel());
        let om = v3(turn.dot(bx), turn.dot(by), turn.dot(bz));

        // ---- the controller
        let mut want = [0.0; 4];
        if self.broken.is_none() {
            let a = self.command(aim, q, v);
            // Against the drag that the planned velocity will meet in still air, as the vehicle leans now.
            let d = self.drag(v3(aim.v.dot(bx), aim.v.dot(by), aim.v.dot(bz)));
            let mut f = a - (bx * d.x + by * d.y + bz * d.z) + v3(0.0, 0.0, G);
            // Never upside down, and tilted by no more than the vehicle's own acceleration takes, or 65 degrees.
            // Where the plan asks for more than that, following its changes would only tumble the vehicle.
            let mut jerk = aim.j;
            if f.z < 0.25 * G {
                f.z = 0.25 * G;
                jerk = V3::ZERO;
            }
            let flat = (f.x * f.x + f.y * f.y).sqrt();
            let most = self.lean * f.z;
            if flat > most {
                (f.x, f.y) = (f.x * most / flat, f.y * most / flat);
                jerk = V3::ZERO;
            }
            // The nose turns slowly into the direction of the flight.
            if aim.v.x * aim.v.x + aim.v.y * aim.v.y > 0.04 {
                let to = libm::atan2(aim.v.y, aim.v.x) - self.heading;
                let to = to - std::f64::consts::TAU * (to / std::f64::consts::TAU).round();
                let rate = 1.5 / c.root;
                self.heading += (to * 3.0 / c.root).clamp(-rate, rate) * self.dt;
            }
            let z = f.unit();
            let nose = v3(libm::cos(self.heading), libm::sin(self.heading), 0.0);
            let y = z.cross(nose).unit();
            let x = y.cross(z);
            // Error of the attitude: half of what is not symmetric in the product of both rotations.
            let e = v3((z.dot(by) - y.dot(bz)) * 0.5, (x.dot(bz) - z.dot(bx)) * 0.5, (y.dot(bx) - x.dot(by)) * 0.5);
            // That is the sine of the angle between them, which falls again beyond a right angle. Twice the sine of
            // half the angle does not, so that a vehicle that has to turn far does not hesitate.
            let turned = (x.dot(bx) + y.dot(by) + z.dot(bz) - 1.0) * 0.5;
            let e = e * (2.0 / (1.0 + turned).max(0.02)).sqrt();
            // Turning that the plan itself asks for: the thrust has to follow the change of the acceleration.
            let h = (jerk - z * z.dot(jerk)) / f.len();
            let rate = y * h.dot(x) - x * h.dot(y);
            let w = 16.0 / c.root;
            let (kr, kw) = (w * w, 1.7 * w);
            let need = v3(
                c.inertia.x * (-kr * e.x - kw * (om.x - rate.dot(bx))),
                c.inertia.y * (-kr * e.y - kw * (om.y - rate.dot(by))),
                // Yaw needs torque of the drag of the rotors, which is small: it has time.
                c.inertia.z * (-0.1 * kr * e.z - 0.3 * kw * (om.z - rate.dot(bz))),
            ) + om.cross(v3(c.inertia.x * om.x, c.inertia.y * om.y, c.inertia.z * om.z));
            let lift = (c.mass * f.dot(bz)).clamp(0.0, 4.0 * c.most);
            want = mix(&c, lift, need);
        }

        // ---- the rotors
        let hover = c.mass * G / 4.0;
        let k = 1.0 - libm::exp(-self.dt / (LAG * c.root));
        let mut push = [0.0; 4];
        // How fast the rotors move through the air along their axis and across it.
        let through = air.dot(bz);
        let across = (air.len2() - through * through).max(0.0).sqrt();
        for i in 0..4 {
            let to = (want[i].max(0.0) / hover).sqrt();
            self.spin[i] += (to - self.spin[i]) * k;
            push[i] = self.spin[i] * self.spin[i] * hover;
            self.energy += power(push[i], through, across, c.disc) * self.dt;
        }
        let torque = v3(
            c.arm * (push[0] - push[1] - push[2] + push[3]),
            c.arm * (-push[0] - push[1] + push[2] + push[3]),
            c.twist * (push[0] - push[1] + push[2] - push[3]),
        );
        let u = v3(air.dot(bx), air.dot(by), air.dot(bz));
        let d = self.drag(u) * c.mass;
        let force = bx * d.x + by * d.y + bz * (d.z + push.iter().sum::<f64>()) + v3(0.0, 0.0, -G * c.mass);
        // Turning in air is damped as well; without it a falling wreck would spin forever.
        let damp = v3(c.inertia.x * om.x, c.inertia.y * om.y, c.inertia.z * om.z) * (0.5 / c.root);
        let torque = torque - damp;
        let b = &mut self.w.bodies[self.body];
        b.reset_forces(true);
        b.reset_torques(true);
        b.add_force(to(force), true);
        b.add_torque(to(bx * torque.x + by * torque.y + bz * torque.z), true);
    }

    fn advance(&mut self, before: V3) {
        let w = &mut self.w;
        w.pipeline.step(
            rp::Vector::ZERO,
            &w.params,
            &mut w.islands,
            &mut w.broad,
            &mut w.narrow,
            &mut w.bodies,
            &mut w.colliders,
            &mut w.joints,
            &mut w.multi,
            &mut w.soft,
            &mut w.ccd,
            &(),
            &(),
        );
        self.t += self.dt;
        let mut now = Vec::new();
        for pair in self.w.narrow.contact_pairs_with(self.hull) {
            if !pair.has_any_active_contact() {
                continue;
            }
            let other = if pair.collider1 == self.hull { pair.collider2 } else { pair.collider1 };
            let Ok(k) = self.owner.binary_search_by_key(&other.into_raw_parts(), |o| o.0.into_raw_parts()) else { continue };
            let who = self.owner[k].1;
            // Several pieces of one obstacle are one contact.
            if now.contains(&who) {
                continue;
            }
            now.push(who);
            if self.touching.contains(&who) {
                continue;
            }
            // Along the normal of the contact, and against the obstacle if that moves.
            let Some((m, _)) = pair.find_deepest_contact() else { continue };
            let n = from(m.data.normal);
            let body = self.w.colliders[other].parent();
            let theirs = body.map_or(V3::ZERO, |h| from(self.w.bodies[h].linvel()));
            let speed = (before - theirs).dot(n).abs();
            let at = from(self.w.bodies[self.body].translation());
            if self.contacts.len() < 100 {
                self.contacts.push(Contact { t: self.t, at: [at.x, at.y, at.z], obstacle: who, speed });
            }
            // On a flat map the size says nothing about the strength; there a tenth of the push of a second does.
            let limit = if self.flat { 0.1 * self.push } else { BREAKS * self.craft.root };
            if speed > limit && self.broken.is_none() {
                self.broken = Some(self.t);
            }
        }
        self.touching = now;
    }
}

/// Power of a rotor that pushes while it moves through the air. The momentum theory of an ideal disc gives the speed
/// that it adds to the air. The part of the power that this takes is raised by the losses of a real rotor. What a
/// descent could give back is not counted.
fn power(push: f64, through: f64, across: f64, disc: f64) -> f64 {
    let up = through.max(0.0);
    let half = push / (2.0 * AIR * std::f64::consts::PI * disc * disc);
    let mut v = half.sqrt();
    // The root of v sqrt(across^2 + (up + v)^2) = half. The left side is convex and the hovering speed lies above the
    // root, so that the steps of Newton come down to it without passing it.
    for _ in 0..8 {
        let s = (across * across + (up + v) * (up + v)).sqrt().max(1e-9);
        v -= (v * s - half) / (s + v * (up + v) / s);
    }
    push * (up + v / MERIT)
}

/// Thrust of each rotor for a lift and a torque. Where the rotors cannot do all of it, yaw gives way first and then
/// the lift: a vehicle that keeps its attitude can still be steered.
fn mix(c: &Craft, lift: f64, t: V3) -> [f64; 4] {
    let (p, r, y) = (t.x / (4.0 * c.arm), t.y / (4.0 * c.arm), t.z / (4.0 * c.twist));
    let tilt = [p - r, -p - r, -p + r, p + r];
    let far = tilt.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    let k = if far > c.most / 2.0 { c.most / 2.0 / far } else { 1.0 };
    let tilt = tilt.map(|x| x * k);
    // Where both ends are the same but for rounding, `clamp` would refuse them.
    let base = (lift / 4.0).max(far * k).min(c.most - far * k);
    let room = (base - far * k).min(c.most - base - far * k).max(0.0);
    let y = y.clamp(-room, room);
    [base + tilt[0] + y, base + tilt[1] - y, base + tilt[2] + y, base + tilt[3] - y]
}

/// An obstacle as convex pieces, by their corners.
fn pieces(s: &Scene, o: &Obstacle) -> Vec<Vec<V3>> {
    if !o.points.is_empty() {
        return vec![o.points.clone()];
    }
    let Some(g) = o.region() else { return Vec::new() };
    // Bodies without an end reach beyond everything that flies here.
    let [z0, z1] = match (s.dim, o.z) {
        (3, Some(z)) => z,
        (3, None) => {
            let (lo, hi) = (s.area[0].0.z, s.area[1].0.z);
            let far = o.climb(s.duration.unwrap_or(0.0));
            [lo - 1.0 - far, hi + (hi - lo) + 10.0 + far]
        }
        _ => [-0.5, 0.5].map(|x| x * (s.area[1].0 - s.area[0].0).len()),
    };
    g.parts().iter().map(|(_, c)| c.iter().flat_map(|p| [v3(p[0], p[1], z0), v3(p[0], p[1], z1)]).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rotor_takes_the_power_of_the_momentum_theory() {
        let (push, disc) = (1.2, 0.1);
        let half = push / (2.0 * AIR * std::f64::consts::PI * disc * disc);
        let near = |x: f64, y: f64| assert!((x / y - 1.0).abs() < 1e-6, "{x} {y}");
        near(power(push, 0.0, 0.0, disc), push * half.sqrt() / MERIT);
        // Climbing, the added speed has a closed form.
        for up in [1.0f64, 4.0, 15.0] {
            let v = -up / 2.0 + (up * up / 4.0 + half).sqrt();
            near(power(push, up, 0.0, disc), push * (up + v / MERIT));
        }
        // Fast forward flight needs little more than what overcomes the drag, and a descent gives nothing back.
        near(power(push, 0.0, 200.0, disc), push * half / 200.0 / MERIT);
        near(power(push, -3.0, 0.0, disc), power(push, 0.0, 0.0, disc));
    }
}
