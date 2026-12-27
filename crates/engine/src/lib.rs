//! Scenes, exact collision checks and path planners in the plane, in space, and among moving obstacles.

pub mod api;
pub mod check;
pub mod math;
pub mod planner;
pub mod study;

/// Shapes on their own: outlines, hulls, and the nearest of many points.
pub mod geometry {
    pub mod hull;
    pub mod kd;
    pub mod polygon;
}

/// The map: its file, where one comes from, and what it is for a planner.
pub mod map {
    pub mod examples;
    pub mod image;
    pub mod open;
    pub mod random;
    pub mod scene;
    pub mod world;
}

/// Contact rewiring: a path pulled tight or woven from contacts alone, and the proof that none is better.
pub mod rewire {
    pub mod arcs;
    pub mod corridor;
    pub mod exact;
    pub mod loom;
    pub mod rails;
    pub mod sides;
    pub mod swing;
    pub mod taut;
    pub mod weave;
}

/// A finished path flown by a vehicle with mass.
pub mod flight {
    pub mod fly;
    pub mod physics;
}

/// What is kept of runs: how one went, many of them in a table, and a log for other programs.
pub mod record {
    pub mod log;
    pub mod table;
    pub mod trace;
}
