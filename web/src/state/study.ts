// The experiments behind ApexRRT*: what is asked of the engine, what came out, and what the map shows of it.
import { ask, Gone } from "../engine/client";
import type { Map, P3, P4 } from "../engine/types";
import type { Section } from "../parts/Bends";
import { alike, cell, changing, clock, type Done, kept, map, mode, moment, say, settings, shown } from "./store";

export type What = "contacts" | "rules" | "search" | "action" | "change" | "samples" | "steps" | "ways";

// A corner of a tight path and the edge that it touches there. Speeds are those that the obstacle sees.
export type Touch = {
  obstacle: number;
  edge: number;
  section: Section;
  at: P4;
  line: [P3, P3];
  before: number;
  after: number;
  along: [number, number];
  jump: number;
};
export type Order = { runs: number; cost: number; before: number; contacts: [number, number][]; path: P4[] };
export type Search = { problems: number; done: boolean; open: number[] };
// A draft of a woven path, the obstacle that is in its way, the ways around it with the share that the network gives each of them, and
// which one led to the path.
export type Choice = { draft: P4[]; cost: number; obstacle: number | null; ways: { cost: number; share: number; path: P4[] }[]; right: number };
// A path that was better than all before, after so many tries and drafts.
export type Turn = { tries: number; drafts: number; cost: number; path: P4[]; rows: Choice[] };

// The answers, as crates/engine/src/study.rs gives them. Contacts count from 1 along the path.
export type Answers = {
  contacts: { cost: number; path: P4[]; first: P4[]; first_cost: number; contacts: Touch[] };
  rules: {
    planner: string;
    best: number;
    floor: number;
    lost: number;
    runs: { seed: number; order: number | null; first: number; shortcut: number; contracted: number; tight: number; taut: boolean }[];
    orders: Order[];
  };
  search: {
    floor: number;
    sets: { obstacles: number[]; edges: number; contacts: number; cost: number; path: P4[]; fitting: number[]; ruled: Search; bare: Search | null }[];
  };
  action: {
    contact: number;
    contacts: number;
    obstacle: number;
    edge: number;
    length: number;
    least: number;
    s: number[];
    t: number[];
    more: number[][];
    start: [number, number];
    best: [number, number];
    path: P4[];
  };
  change: {
    contact: number;
    obstacle: number;
    by: number[];
    from: number;
    gain: number;
    cost: number;
    decay: number;
    ratio: number;
    contacts: { obstacle: number; moved: number; bound: number }[];
    intervals: { contacts: number; share: number }[];
    before: P4[];
    after: P4[];
    map: Map;
  };
  samples: {
    contact: number;
    contacts: number;
    obstacle: number;
    extra: number;
    slope: number;
    rows: { samples: number; low: number | null; middle: number | null; high: number | null }[];
    path: P4[];
  };
  steps: { contacts: number; cost: number; trace: number; rows: { steps: number; loss: number; bound: number; free: boolean }[]; path: P4[] };
  ways: { floor: number; cost: number; path: P4[]; tries: number; drafts: number; turns: Turn[] };
};
// Every answer has a number of its own.
export type Found = { [W in What]?: { of: Map; got: Answers[W]; ms: number; n: number } };

export const lab = kept<{ what: What }>("study", { what: "contacts" });
// The settings of all experiments. Where a contact, a course or a time is missing, the engine takes one that shows something.
export const labs = kept<{
  /** The path that is open on the Plan page in place of the best one of a search. */
  mine: boolean;
  samples: number;
  margin?: number;
  seed: number;
  runs: number;
  tries: number;
  bare: boolean;
  most: number;
  contact?: number;
  speed?: number;
  turn?: number;
  up?: number;
  from?: number;
  points: number;
  repeats: number;
  finest: number;
}>(
  "studies",
  { mine: false, samples: 60000, seed: 1, runs: 200, tries: 4000, bare: false, most: 200_000, points: 100_000, repeats: 100, finest: 1000 },
  { numbers: ["margin", "contact", "speed", "turn", "up", "from"] },
);
// These are about the times of the contacts, so something has to move.
export const timed: ReadonlySet<What> = new Set(["action", "change", "samples", "steps"]);
// These take a path that is given, so one from a file too.
export const taking: ReadonlySet<What> = new Set(["contacts", "action", "change", "samples", "steps", "ways"]);
const known: ReadonlySet<string> = new Set<What>(["contacts", "rules", "search", "action", "change", "samples", "steps", "ways"]);
// A browser may still keep the name of a study that is not there any more.
export const labOf = (m: Map): What => ((timed.has(lab.get().what) && !changing(m)) || !known.has(lab.get().what) ? "contacts" : lab.get().what);

// The path that is open on the Plan page, if it is one of this map.
export const mine = (m: Map): P4[] | null => {
  const d = shown.get();
  return d && d.run.path.length > 1 && alike(d.of, m) ? d.run.path : null;
};

export const found = cell<Found>({});
export const asking = cell<{ since: number } | null>(null);

// What the map shows of an answer: a path, the one before it, others behind them, and the contacts of the path.
export type Scene = { map: Map; path: P4[]; before?: P4[]; many?: P4[][]; touches: Touch[] };
export const scene = cell<Scene | null>(null);
// The contact that is looked at, from 0.
export const near = cell<number | null>(null);

// The map with the margin that the experiments use.
export const ground = (m: Map): Map => {
  const margin = labs.get().margin;
  return margin === undefined || margin === m.vehicle.margin ? m : { ...m, vehicle: { ...m.vehicle, margin } };
};

const own = () => {
  const l = labs.get();
  return {
    ...settings.get(),
    planner: "apex-rrt-star",
    time_ms: undefined,
    samples: l.samples,
    seed: l.seed,
    stop_at_goal: false,
    prove: false,
    turn: false,
    post: "none",
    threads: 0,
  };
};

// The change of a velocity from its strength and direction on the map. Without either the engine chooses one.
function course(m: Map): number[] | undefined {
  const { speed, turn, up } = labs.get();
  if (speed === undefined && turn === undefined && up === undefined) return undefined;
  // Who only says how much it climbs means no change to the side.
  const v = speed ?? (turn === undefined ? 0 : 0.06 * m.vehicle.speed);
  const a = ((turn ?? 0) * Math.PI) / 180;
  return [v * Math.cos(a), v * Math.sin(a), ...(m.dim === 3 ? [up ?? 0] : [])];
}

function request(what: What, m: Map) {
  const l = labs.get();
  const contact = l.contact;
  const path = (l.mine && mine(m)) || undefined;
  switch (what) {
    case "contacts":
      return { what, path };
    case "rules":
      return { what, runs: l.runs, tries: l.tries };
    case "search":
      return { what, bare: l.bare, most: l.most };
    case "action":
      return { what, path, contact };
    case "change":
      return { what, path, contact, by: course(m), from: l.from };
    case "samples":
      return { what, path, contact, most: l.points, repeats: l.repeats };
    case "steps":
      return { what, path, most: l.finest };
    case "ways":
      return { what, path };
  }
}

let answers = 0;
let halt: AbortController | null = null;
export const stopStudy = () => halt?.abort();
export const dropStudy = (what: What) => {
  const { [what]: _, ...rest } = found.get();
  found.set(rest);
  scene.set(null);
  near.set(null);
};

export async function study(what: What) {
  if (asking.get()) return;
  const m = map.get();
  const g = ground(m);
  halt = new AbortController();
  asking.set({ since: performance.now() });
  const began = performance.now();
  try {
    // The first paths of the comparison of rules come from RRT-Connect, as those of the planner itself do.
    const own_ = own();
    const set = what === "rules" ? { ...own_, planner: "rrt-connect", samples: Math.max(own_.samples, 5000), stop_at_goal: true } : own_;
    const r = await ask<{ study: Answers[typeof what] }>({ op: "study", map: g, settings: set, study: request(what, m) }, { signal: halt.signal });
    found.set({ ...found.get(), [what]: { of: m, got: r.study, ms: performance.now() - began, n: ++answers } });
  } catch (e) {
    if (!halt.signal.aborted) say(e instanceof Gone ? e.message : (e as Error).message, true);
  } finally {
    asking.set(null);
  }
}

// Where a tight path touches, for the map.
async function touching(m: Map, path: P4[]): Promise<Touch[]> {
  if (path.length < 3) return [];
  try {
    return (await ask<{ study: Answers["contacts"] }>({ op: "study", map: m, settings: own(), study: { what: "contacts", path } })).study.contacts;
  } catch {
    // A path that is not tight has none, and is shown without them.
    return [];
  }
}

let turn = 0;
// Puts a path on the map, with its contacts as soon as they are known.
export async function put(m: Map, path: P4[], more: { before?: P4[]; many?: P4[][]; touches?: Touch[]; chosen?: number } = {}) {
  const me = ++turn;
  near.set(null);
  scene.set({ map: m, path, before: more.before, many: more.many, touches: more.touches ?? [] });
  const touches = more.touches ?? (await touching(m, path));
  if (me !== turn) return;
  scene.set({ map: m, path, before: more.before, many: more.many, touches });
  if (more.chosen !== undefined && touches[more.chosen]) visit(more.chosen);
}

// The largest set of obstacles whose proof came to its end.
export const provenOf = (r: Answers["search"]) =>
  Math.max(
    0,
    r.sets.findLastIndex((q) => q.ruled.done),
  );

// What the map shows first of an answer.
export async function stage_(what: What) {
  const f = found.get();
  const m = f[what] && ground(f[what].of);
  if (!m || !alike(f[what]!.of, map.get())) return void (scene.set(null), near.set(null));
  if (what === "contacts") return put(m, f.contacts!.got.path, { before: f.contacts!.got.first, touches: f.contacts!.got.contacts });
  if (what === "rules") return put(m, f.rules!.got.orders[0]?.path ?? [], { many: f.rules!.got.orders.slice(0, 60).map((o) => o.path) });
  if (what === "search") return put(m, f.search!.got.sets[provenOf(f.search!.got)]?.path ?? []);
  if (what === "change") {
    const g = f.change!.got;
    return put(g.map, g.after, { before: g.before, chosen: g.contact - 1 });
  }
  if (what === "ways") {
    // The last path, and those that came before it.
    const g = f.ways!.got;
    return put(m, g.turns.at(-1)?.path ?? g.path, { many: g.turns.slice(0, -1).map((q) => q.path) });
  }
  const g = f[what]!.got;
  return put(m, g.path, { chosen: "contact" in g ? g.contact - 1 : undefined });
}

// ---- the run on the Plan page

// Where its path touches, if it is a tight one.
export const grips = cell<{ of: Done; touches: Touch[] } | null>(null);
shown.on(async () => {
  const d = shown.get();
  if (grips.get()?.of === d) return;
  if (mode.get() !== "study") near.set(null);
  grips.set(null);
  const s = d?.run.settings;
  // Arcs keep a path away from the edges, and its corners touch nothing.
  if (!d || !s || d.run.turn || (s.planner !== "apex-rrt-star" && s.post !== "contact")) return;
  const touches = await touching(d.of, d.run.path);
  if (shown.get() === d && touches.length) grips.set({ of: d, touches });
});

// What the map shows on the page that is open: the path of a study, or that of the run once its search is over.
export function gripped(): { map: Map; touches: Touch[] } | null {
  if (mode.get() === "study") return scene.get();
  const g = grips.get();
  return mode.get() === "plan" && g && g.of === shown.get() && moment.get() === Infinity && alike(g.of.of, map.get())
    ? { map: g.of.of, touches: g.touches }
    : null;
}
mode.on(() => near.set(null));
moment.on(() => mode.get() === "plan" && near.set(null));

// Shows a contact from close by, at the moment at which the path is there.
export function visit(k: number | null) {
  near.set(k);
  const s = gripped();
  const c = k === null ? undefined : s?.touches[k];
  if (c && s && changing(s.map)) clock.set(c.at[3]);
}
