// What goes to the engine and comes back, as crates/engine/src/api.rs and scene.rs define it.
export type P2 = [number, number];
export type P3 = [number, number, number];
// x, y, z and the time.
export type P4 = [number, number, number, number];

export type Key = { t: number; by: number[] };
export type Motion = { velocity: number[] } | { path: Key[] };
export type Obstacle = { name?: string; kind?: string; outline?: P2[]; holes?: P2[][]; z?: P2; points?: P3[]; motion?: Motion };
export type Map = {
  format: "rrtmap";
  version: 1;
  name?: string;
  note?: string;
  dim: 2 | 3;
  area: [number[], number[]];
  duration?: number;
  vehicle: { radius: number; margin: number; speed: number; accel: number };
  start: number[];
  goal: number[];
  obstacles: Obstacle[];
};

export type Post = "none" | "shortcut" | "midpoint" | "bisect" | "contact";
export type Settings = {
  planner: string;
  seed: number;
  samples: number;
  time_ms?: number;
  stop_at_goal: boolean;
  step?: number;
  gamma?: number;
  reach?: number;
  depth: number;
  goal_bias: number;
  skip_blocked: boolean;
  unlimited: boolean;
  mutual: boolean;
  informed: boolean;
  post: Post;
  post_mode: "once" | "repeat" | "fine";
  epsilon?: number;
  cell?: number;
  speed?: number;
  // Length that counts as much as one second.
  pace?: number;
  prove: boolean;
  // An arc at every corner that the vehicle can fly: of this radius where nothing moves, and within this acceleration elsewhere.
  turn: boolean;
  turn_radius?: number;
  turn_accel?: number;
  batch: number;
  threads: number;
  per_batch: number;
  // Share of the work that goes into paths woven from contacts alone, and of these tries in which the network has its say.
  weave: number;
  guess: number;
  // Share of restarts that sample beside the edges at which a path can bend.
  edges: number;
  // Share of the work that goes into a graph beside the restarts.
  graph: number;
  gpu: boolean;
};
export type Values = {
  step: number;
  gamma: number;
  reach: number;
  epsilon: number;
  cell: number;
  speed: number;
  pace: number;
  turn_radius: number;
  turn_accel: number;
};
// How sharp a vehicle turns.
export type Turn = { radius: number } | { accel: number };
export type Info = { id: string; name: string; source: string; idea: string; flat: boolean; space: boolean; still: boolean; moving: boolean; uses: string[] };
export type Verdict = {
  ok: boolean;
  fault: string;
  clearance: number | null;
  nearest: number | null;
  at: P4 | null;
  length: number;
  action: number | null;
  duration: number;
  top_speed: number;
};
export type Run = {
  settings: Settings;
  values: Values;
  map: string;
  path: P4[];
  // With it the path has an arc at every corner, and `curve` are points along the way with these arcs.
  turn?: Turn;
  curve?: P4[];
  raw: P4[];
  cost: number | null;
  bound: number;
  gains: { samples: number; ms: number; cost: number }[];
  counts: { samples: number; nodes: number; checks: number; first_samples: number | null; first_ms: number | null; plan_ms: number; post_ms: number };
  verdict: Verdict;
  note: string;
  hash: string;
};
export type Inspect = {
  values: Values;
  blocked: ("start" | "goal")[];
  refused: Record<string, string>;
  moving: boolean;
  bodies: number;
  parts: number;
  edges: number;
  floor: number;
  open: { blocked: number; way: number; share: number };
};
// Mean wind ten meters up, where it blows to in degrees counterclockwise from the x axis, and its gusts.
export type Wind = { speed: number; to: number; gusts: number; seed: number };
export type Contact = { t: number; at: P3; obstacle: number | null; speed: number };
// How a vehicle with mass and rotors flew a path; crates/engine/src/flight/fly.rs tells what each part is.
export type Flight = {
  wind: Wind;
  // t, x, y, z, vx, vy, vz, qx, qy, qz, qw
  track: number[][];
  accel: number[];
  near: (number | null)[];
  apart: number[];
  thrust: [number, number, number, number][];
  air: P3[];
  seconds: number;
  off: number;
  clearance: number | null;
  closest_at: number;
  top_speed: number;
  top_accel: number;
  top_tilt: number | null;
  energy: number | null;
  jerk: number;
  hit: boolean;
  contacts: Contact[];
  broken: number | null;
  arrived: boolean;
};

// A flight in which the obstacles change their course, as crates/engine/src/planner/cycle.rs defines it.
export type Drill = { how: "cycle" | "again" | "once"; every: number; change?: number; share: number; seed: number };
export type Cycle = {
  t: number;
  ms: number;
  mend_ms: number;
  rest: number;
  changed: number[];
  rewired: number;
  corners: number;
  kept: number;
  lost: number;
  from: "kept" | "new" | "old";
  path: P4[];
};
export type Flown = {
  drill: Drill;
  settings: Settings;
  steps: Cycle[];
  path: P4[];
  cost: number;
  hindsight: number | null;
  verdict: Verdict;
  map: Map;
  hash: string;
};

// The record of a run: numbers for the graphics card, in the order of trace.rs.
export type Trace = {
  moments: number;
  ends: Float32Array;
  life: Float32Array;
  samples: Float32Array;
  sampled: Float32Array;
  checks: Float32Array;
  checked: Float32Array;
  rings: Float32Array;
  ringed: Float32Array;
  points: Float32Array;
  // Both ends of every line of the visibility graph, for the planner that searches it.
  sights: Float32Array;
  // Now and then: the moment, the milliseconds and the samples until then.
  clocked: Float32Array;
  // Where each path begins in points, its length, moment, cost and kind (0 best, 1 candidate, 2 step).
  paths: [number, number, number, number, number][];
};
