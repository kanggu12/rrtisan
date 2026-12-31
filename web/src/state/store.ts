// The state of the page in small cells. A picture of the map changes sixty times a second while something is
// dragged or played; only what reads a cell is drawn again.
import { cell, kept, stored, use, type Cell } from "./cell";
import { Gone, ask, lanes } from "../engine/client";
import type { Drill, Flight, Flown, Info, Inspect, Map, Obstacle, P4, Run, Settings, Trace, Turn, Wind } from "../engine/types";
import type { Look } from "../parts/Swatch";
import type { Layers, Radii } from "../view/stage";
import { clocked, middling, type By, type Tick } from "./race";
import { t, told } from "../words/words";

export { cell, kept, stored, use, type Cell };

export type Mode = "plan" | "map" | "compare" | "flight" | "study";
export const mode = cell<Mode>("plan");

export const theme = cell<"dark" | "light">((document.documentElement.dataset.theme as "dark" | "light") ?? "dark");
theme.on(() => {
  document.documentElement.dataset.theme = theme.get();
  try {
    localStorage.setItem(stored("theme"), theme.get());
  } catch {
    // It lasts as long as the page.
  }
});

// ---- the map

export const empty = (dim: 2 | 3): Map =>
  dim === 2
    ? {
        format: "rrtmap",
        version: 1,
        dim,
        area: [
          [0, 0],
          [1000, 600],
        ],
        // Without any room the vehicle would cut its first corner.
        vehicle: { radius: 0, margin: 4, speed: 200, accel: 400 },
        start: [80, 300],
        goal: [920, 300],
        obstacles: [],
      }
    : {
        format: "rrtmap",
        version: 1,
        dim,
        area: [
          [0, 0, 0],
          [200, 120, 60],
        ],
        vehicle: { margin: 1, radius: 1, speed: 15, accel: 20 },
        start: [12, 60, 10],
        goal: [188, 60, 10],
        obstacles: [],
      };

// Whether time counts for a path: not on a map on which things may move and nothing does.
export const changing = (m: Map) => (m.duration ?? 0) > 0 && m.obstacles.some((o) => o.motion);

export const map = cell<Map>(empty(2));
export const picked = cell<readonly number[]>([]);
export const undo = cell<{ past: Map[]; future: Map[] }>({ past: [], future: [] });
// Changes since the map was last saved or opened.
export const dirty = cell(false);
// The map as it was then. Taking all changes back leads to the very same object.
let clean: Map | null = null;
export function mark(saved: boolean) {
  clean = saved ? map.get() : null;
  dirty.set(!saved);
}
// Another name in place of one that the program gave is no change.
export function rename(name: string) {
  const [old, now] = [map.get(), { ...map.get(), name }];
  if (clean === old) clean = now;
  map.set(now);
}

let step = "";
// What could be redone before the step that goes on, for the case that it is taken back.
let ahead: Map[] = [];
// What was chosen when a map was left: taking a change back chooses it again. By its number alone it would be another
// obstacle, once some have gone or come.
const chose = new WeakMap<Map, readonly number[]>();
function swap(m: Map, on: readonly number[]) {
  // First nothing, so that nobody looks for an obstacle that the new map does not have.
  picked.set([]);
  map.set(m);
  picked.set(on.filter((i) => i < m.obstacles.length));
}
// Changes the map. Changes with the same name in a row are one step of undoing: a drag, or typing in one field. With
// `anew` each of them starts from the map as it was before the first one: what is typed in between leaves no trace.
// `on` tells what is chosen after it, if that is something else than before.
export function edit(f: (m: Map) => Map, name = "", anew = false, on?: readonly number[]) {
  const old = map.get();
  const m = f(anew && name && name === step ? undo.get().past[undo.get().past.length - 1]! : old);
  if (m === old) return;
  if (!name || name !== step) {
    chose.set(old, picked.get());
    ahead = undo.get().future;
    undo.set({ past: [...undo.get().past.slice(-199), old], future: [] });
  }
  step = name;
  dirty.set(true);
  if (on) swap(m, on);
  else map.set(m);
}
// Ends a step, at the end of a drag.
export const seal = () => (step = "");
// Takes back a drag that has not ended yet, as if it had never begun. `old` is the map as it was then.
export function drop(old: Map) {
  if (map.get() === old) return;
  const { past } = undo.get();
  if (past[past.length - 1] === old) undo.set({ past: past.slice(0, -1), future: ahead });
  step = "";
  map.set(old);
  dirty.set(old !== clean);
}

// Counts how often the whole map is to come into view.
export const whole = cell(0);
// Counts the maps that were opened. Another map is looked at as a whole; an edit leaves the view where it is.
export const opened = cell(0);
export function open(m: Map) {
  undo.set({ past: [], future: [] });
  step = "";
  picked.set([]);
  cut.set(undefined);
  map.set(m);
  mark(true);
  opened.set(opened.get() + 1);
}

// A map from outside in the place of the one that is open. Unlike one that is opened it can be taken back.
let resting = false;
export function replace(m: Map, rest = false) {
  seal();
  edit(() => m, "", false, []);
  seal();
  cut.set(undefined);
  // `rest` leaves it at that: a path comes with it, and nothing is planned in its place.
  resting = rest;
  opened.set(opened.get() + 1);
  resting = false;
}

// Do two maps give the same results? What they and their obstacles are called does not matter for that.
const prints = new WeakMap<Map, string>();
const print = (m: Map) => {
  const had = prints.get(m);
  if (had !== undefined) return had;
  const s = JSON.stringify(m, (k, v) => (k === "name" || k === "note" || k === "kind" ? undefined : v));
  prints.set(m, s);
  return s;
};
export const alike = (a: Map | null, b: Map | null) => a === b || (!!a && !!b && print(a) === print(b));
// The same question for a map and what an edit made of it, whose parts are the same objects where nothing changed. It
// is asked on every step of a drag, also on maps with thousands of obstacles.
const bare = (x: object) => Object.entries(x).filter(([k]) => k !== "name" && k !== "note" && k !== "kind" && k !== "obstacles");
const equal = <T extends object>(a: T, b: T) => {
  const [p, q] = [bare(a), bare(b)];
  return p.length === q.length && q.every(([k, v]) => a[k as keyof T] === v);
};
const renamed = (a: Map, b: Map) =>
  a === b ||
  (equal(a, b) &&
    a.obstacles.length === b.obstacles.length &&
    a.obstacles.every((o, i) => {
      const p: Obstacle = b.obstacles[i]!;
      return o === p || equal(o, p);
    }));

export function back(by: -1 | 1) {
  const { past, future } = undo.get();
  const from = by < 0 ? past : future;
  const m = from[from.length - 1];
  if (!m) return;
  const now = map.get();
  undo.set(by < 0 ? { past: past.slice(0, -1), future: [...future, now] } : { past: [...past, now], future: future.slice(0, -1) });
  step = "";
  chose.set(now, picked.get());
  dirty.set(m !== clean);
  swap(m, chose.get(m) ?? []);
  // A map of another size, such as the one that was there before somebody showed another one, is seen as a whole.
  if (`${m.area}` !== `${now.area}`) whole.set(whole.get() + 1);
}

// ---- the planner

export const planners = cell<Info[]>([]);
// What the engine does without being told.
export const usual = cell<Partial<Settings>>({});
void ask<{ planners: Info[]; settings: Settings }>({ op: "planners" }).then(
  (r) => (usual.set(r.settings), planners.set(r.planners)),
  (e: Error) => say(e.message, true),
);

// The threads of the computer that the engine runs on, and its graphics card or why there is none.
export type Machine = { threads: number; gpu: string | null; why: string | null };
export const machine = cell<Machine | null>(null);
void ask<Machine>({ op: "machine" }).then(machine.set, () => {});

export const fresh: Settings = {
  planner: "apex-rrt-star",
  seed: 1,
  samples: 5000,
  stop_at_goal: false,
  depth: 1,
  goal_bias: 0.05,
  skip_blocked: false,
  unlimited: false,
  mutual: false,
  informed: false,
  post: "none",
  post_mode: "repeat",
  prove: false,
  turn: false,
  batch: 4,
  threads: 0,
  per_batch: 100,
  edges: 0.5,
  graph: 0.1,
  gpu: true,
  weave: 0.8,
  guess: 0.5,
};
export const settings = kept<Settings>("settings", fresh, {
  numbers: ["time_ms", "step", "gamma", "reach", "epsilon", "cell", "speed", "pace", "turn_radius", "turn_accel"],
});
// More samples than any time is enough for: where a time ends the search, the samples do not.
export const MANY = 20_000_000;
// Planners without samples have no such choice, and end by themselves.
const asked = (s: Settings): Settings => (!s.time_ms ? s : takes(s.planner, "samples") ? { ...s, samples: MANY } : { ...s, time_ms: undefined });
// Whether a run is one of many searches at once, on every core and on the graphics card. There is no record of those, and no
// two of them are the same.
export const crowd = (s: Settings) => s.planner === "apex-rrt-star" && !!s.time_ms && !s.stop_at_goal && s.threads !== 1 && machine.get()?.threads !== 1;
// Whether there is no search that could be played. With a time ApexRRT* goes by the clock also where it is alone, so with as many
// samples it would not find the same path again.
export const mute = (d: Done) => {
  const s = d.run.settings;
  return !!d.file || (s.planner === "apex-rrt-star" && !!s.time_ms && !s.stop_at_goal);
};
// Runs with seeds one after the other.
export const repeat = kept("repeat", 1);
export const live = kept("live", true);

// What the engine says about a map, and about which one.
export type State = (({ ok: true; is: Inspect } | { ok: false; fault: string }) & { of: Map }) | null;
export const state = cell<State>(null);
let looking = false;
let stale = false;
// One question at a time: while something is dragged only the latest map matters.
async function look() {
  stale = true;
  if (looking) return;
  looking = true;
  while (stale) {
    stale = false;
    const of = map.get();
    try {
      const { planner, step, gamma, reach, epsilon, cell, speed, pace, turn } = settings.get();
      const set = { planner, step, gamma, reach, epsilon, cell, speed, pace, turn };
      state.set({ ok: true, is: await ask<Inspect>({ op: "inspect", map: of, settings: set }), of });
    } catch (e) {
      state.set({ ok: false, fault: (e as Error).message, of });
      // It may have been started again meanwhile.
      if (e instanceof Gone) setTimeout(() => void look(), 2000);
    }
  }
  looking = false;
}
map.on(() => void look());
settings.on(() => void look());
void look();

// ---- runs

// `file` marks a path that came from outside: it has no search to be shown.
export type Done = { id: number; run: Run; trace?: Trace; flight?: Flight; of: Map; group: number; file?: boolean };
// Results of the map as it is now, the latest last.
export const runs = cell<Done[]>([]);
export const shown = cell<Done | null>(null);
// How far the runs are that somebody waits for; `share` is that of a single one.
export const work = cell<{ share: number; best: number; done: number; of: number } | null>(null);
// The moment of the search that is shown; Infinity is the finished run.
export const moment = cell(Infinity);
// Seconds on the way.
export const clock = cell(0);
export const layers = kept<Layers>("layers", {
  tree: true,
  samples: false,
  checks: false,
  tries: false,
  motion: true,
  sights: true,
  scales: true,
  touches: true,
});
// The height above which the bodies of a map in space are cut off, so that one sees what is under a roof.
export const cut = cell<number | undefined>(undefined);
export const radii = kept<Radii>("radii", { room: true, step: true, search: false, region: false, all: false });

// Charts of the shown run instead of its numbers.
export const charts = kept("charts", false);

let stopper: AbortController | null = null;
let ender: (() => void) | null = null;
let ids = 0;
let groups = 0;
export const stop = () => ender?.();

// The wind in which paths are flown. Another one flies the shown paths again.
export const wind = kept<Wind>("wind", { speed: 0, to: 45, gusts: 1, seed: 1 });
const fly = async (m: Map, path: P4[], turn?: Turn, w = wind.get()) =>
  (await ask<{ flight: Flight | null }>({ op: "fly", map: m, path, turn, wind: w })).flight ?? undefined;
let blown = 0;
wind.on(() => {
  const mine = ++blown;
  runs.set(runs.get().map((r) => ({ ...r, flight: undefined })));
  // While a value is dragged only the last one counts.
  setTimeout(async () => {
    if (mine !== blown) return;
    const [d, s] = [shown.get(), seen.get()];
    try {
      if (d && d.run.path.length > 1) {
        const flight = await fly(d.of, d.run.path, d.run.turn);
        if (mine === blown && shown.get()?.id === d.id) put(d, { flight });
      }
      if (s) {
        const flight = await fly(s.flown.map, s.flown.path);
        if (mine === blown && seen.get()?.flown === s.flown) seen.set({ ...s, flight });
      }
    } catch (e) {
      say((e as Error).message, true);
    }
  }, 60);
});

// What belongs to another map is gone. Under another name it is still the same one, and keeps its results.
let last = map.get();
map.on(() => {
  const [old, now] = [last, map.get()];
  last = now;
  if (renamed(old, now)) {
    const move = <T extends { of: Map }>(d: T) => (d.of === old ? { ...d, of: now } : d);
    const d = shown.get();
    if (runs.get().length) runs.set(runs.get().map(move));
    if (d) shown.set(move(d));
    return;
  }
  stopper?.abort();
  if (!live.get() || mode.get() !== "map") clear();
  else void follow();
});
export function clear() {
  runs.set([]);
  shown.set(null);
}

// Gives back why there is nothing new to see, in case that somebody wants to know.
export async function plan(): Promise<string | undefined> {
  stopper?.abort();
  const mine = (stopper = new AbortController());
  const of = map.get();
  const set = asked(settings.get());
  const group = ++groups;
  const n = usesSeed(set.planner) ? Math.max(1, repeat.get()) : 1;
  let done = 0;
  work.set({ share: 0, best: Infinity, done, of: n });
  const got: Done[] = [];
  const [enough, begun] = [new AbortController(), performance.now()];
  let ended = false;
  // A single run gives what it has found until then.
  ender = () => ((ended = true), n > 1 ? mine.abort() : enough.abort());
  // How much of it is over: of the samples, or of the time if that is what will end it.
  const share = (samples: number) => Math.min(1, Math.max(samples / set.samples, set.time_ms ? (performance.now() - begun) / set.time_ms : 0));
  const one = async (i: number) => {
    // The record of the first run comes with it; of a repetition only the paths are drawn, and the record of one
    // is fetched when it is looked at.
    const r = await ask<{ run: Run }>(
      { op: "run", map: of, settings: { ...set, seed: set.seed + i, threads: n > 1 ? 1 : 0 }, trace: n === 1 && !crowd(set) },
      { signal: mine.signal, enough: enough.signal, progress: (p) => n === 1 && work.set({ share: share(p.samples), best: p.best, done, of: n }) },
    );
    // With as many samples as it had come to, the same run can be had again.
    if (ended && r.run.counts.samples && !set.time_ms) r.run.settings.samples = Math.min(r.run.settings.samples, r.run.counts.samples);
    got.push({ id: ++ids, run: r.run, trace: r.trace, of, group });
    work.set({ share: 0, best: Infinity, done: ++done, of: n });
  };
  let next = 0;
  const lane = async () => {
    while (next < n) await one(next++);
  };
  try {
    await Promise.all(Array.from({ length: Math.min(n, lanes) }, lane)).catch((e: Error) => {
      // Of several runs those that were done stay.
      if (!ended || !got.length || e.name !== "AbortError") throw e;
    });
    if (!renamed(of, map.get())) return undefined;
    got.sort((a, b) => a.run.settings.seed - b.run.settings.seed);
    const best = got.reduce((a, b) => ((b.run.cost ?? Infinity) < (a.run.cost ?? Infinity) ? b : a));
    // The same run once more takes the place of the first one: only its time may differ.
    const id = (d: Done) => (crowd(d.run.settings) ? "" : d.run.hash) + JSON.stringify(d.run.settings);
    const again = new Set(got.map(id));
    runs.set(lighter([...runs.get().filter((d) => !again.has(id(d))), ...got].slice(-600)));
    moment.set(Infinity);
    clock.set(0);
    await show(best);
  } catch (e) {
    if ((e as Error).name !== "AbortError") {
      say((e as Error).message, true);
      return (e as Error).message;
    }
  } finally {
    if (stopper === mine) {
      stopper = ender = null;
      work.set(null);
    }
  }
  return undefined;
}

// How far the goal is, and whether the top speed is too low to be there in time. Where nothing moves there is no time.
export const apart = (m: Map) => Math.hypot(...m.start.map((x, i) => x - m.goal[i]!));
export const late = (m: Map) => changing(m) && apart(m) > m.vehicle.speed * (m.duration ?? 0) * (1 + 1e-9);

// A map that is opened on the Plan page is planned at once, as soon as the engine has looked at it: an empty map says
// nothing. `help` takes a planner that is made for the map if the chosen one is not; otherwise the page says why it is not.
export function begin(help = false) {
  const of = map.get();
  const go = () => {
    const s = state.get();
    if (map.get() !== of || mode.get() !== "plan") return true;
    if (s?.of !== of) return false;
    // The page says already why there is nothing to plan.
    if (!s.ok || s.is.blocked.length || late(of)) return true;
    const set = settings.get();
    if (s.is.refused[set.planner]) {
      if (!help) return true;
      settings.set({ ...set, planner: fresh.planner });
    }
    void plan();
    return true;
  };
  if (go()) return;
  const off = state.on(() => go() && off());
}
opened.on(() => mode.get() === "plan" && !resting && begin(opened.get() === 1));

// Whether a planner has a setting. Until the list of them is there, it has all.
const takes = (id: string, setting: string) =>
  planners
    .get()
    .find((p) => p.id === id)
    ?.uses.includes(setting) ?? true;
export const usesSeed = (id: string) => takes(id, "seed");

// Shows a run with its record and its flight, both of which can be had again from its settings.
function put(d: Done, x: Partial<Done>) {
  const now = { ...(runs.get().find((r) => r.id === d.id) ?? d), ...x };
  runs.set(runs.get().map((r) => (r.id === d.id ? now : r)));
  if (shown.get()?.id === d.id) shown.set(now);
}
// The record of a search can have hundreds of megabytes. The last ones stay at hand, and an older one is made again when
// its run is looked at.
const ROOM = 400e6;
function lighter(list: Done[]): Done[] {
  let sum = 0;
  const kept = list.toReversed().map((d) => {
    if (!d.trace || d.file) return d;
    for (const x of Object.values(d.trace)) if (ArrayBuffer.isView(x)) sum += x.byteLength;
    return sum < ROOM ? d : { ...d, trace: undefined };
  });
  return kept.reverse();
}

export async function show(d: Done) {
  shown.set(d);
  const add = (x: Partial<Done>) => put(d, x);
  try {
    if (!d.trace && !mute(d)) {
      // One that a limit of time has ended is had again with as many samples as it had come to.
      const { settings: s, counts } = d.run;
      const again = s.time_ms ? { ...s, time_ms: undefined, samples: Math.max(1, counts.samples) } : s;
      add({ trace: (await ask<{ run: Run }>({ op: "run", map: d.of, settings: again, trace: true })).trace });
    }
    if (!d.flight && d.run.path.length > 1) add({ flight: await fly(d.of, d.run.path, d.run.turn) });
  } catch (e) {
    say((e as Error).message, true);
  }
}

// What the Map page has planned came without its record and its flight.
mode.on(() => {
  const d = shown.get();
  if (mode.get() === "plan" && d && !d.trace) void show(d);
});

// A path from another program, measured and flown like the others.
export async function adopt(path: number[][], name: string, ms = 0, turn?: Turn) {
  await present(await measured(map.get(), path, name, ms, turn));
}
export async function measured(of: Map, path: number[][], name: string, ms = 0, turn?: Turn): Promise<Done> {
  // One that was saved with arcs is measured with them.
  const how = turn && { turn: true, ...("radius" in turn ? { turn_radius: turn.radius } : { turn_accel: turn.accel }) };
  const { run } = await ask<{ run: Run }>({ op: "adopt", map: of, path, name, ms, settings: how });
  return { id: ++ids, run, of, group: ++groups, file: true };
}

// A run that the same program has made elsewhere, once more and with the record of its search. Nothing if another path came out.
export async function redone(of: Map, set: Settings, hash: string): Promise<Done | null> {
  const { run, trace } = await ask<{ run: Run; trace?: Trace }>({ op: "run", map: of, settings: set, trace: true });
  return run.hash === hash ? { id: ++ids, run, trace, of, group: ++groups } : null;
}

// Shows a run beside the others on the map that is there, in the place of one that is the same.
export async function present(d: Done) {
  const id = (o: Done) => (o.file ? `${o.run.settings.planner} ${JSON.stringify(o.run.turn)} ${o.run.path}` : o.run.hash + JSON.stringify(o.run.settings));
  const others = runs.get().filter((o) => !o.file !== !d.file || id(o) !== id(d));
  runs.set(lighter([...others, d]));
  mode.set("plan");
  moment.set(Infinity);
  clock.set(0);
  await show(d);
}

// Plans again on every change of the map, one run after the other and never two at once.
export const running = cell(false);
export async function follow() {
  if (running.get()) return;
  running.set(true);
  try {
    for (;;) {
      const of = map.get();
      const set = asked(settings.get());
      const s = state.get();
      const no = planners.get().find((p) => p.id === set.planner) && s?.ok && s.is.refused[set.planner];
      let got: Done | null = null;
      if (!no)
        try {
          const r = await ask<{ run: Run }>({ op: "run", map: of, settings: { ...set, prove: false }, trace: false });
          got = { id: ++ids, run: r.run, of, group: ++groups };
        } catch {
          // The map says itself what is wrong with it.
        }
      const here = mode.get();
      // Elsewhere something else may have been planned meanwhile. If not, what is there is of an earlier map.
      if (here === "map" ? !live.get() : runs.get().some((d) => d.of === map.get())) break;
      runs.set(got ? [got] : []);
      shown.set(got);
      if (here === "plan" && got) void show(got);
      if (map.get() === of) break;
    }
  } finally {
    running.set(false);
  }
}

// ---- comparing

// The order in which planners are listed everywhere, by kind.
export const kinds: [string, string[]][] = [
  ["Tight paths", ["apex-rrt-star"]],
  [
    "Trees",
    [
      "rrt",
      "rrt-connect",
      "tri-rrt",
      "tri-rrt-connect",
      "rrt-star",
      "rrt-star-connect",
      "quick-rrt-star",
      "quick-rrt-star-connect",
      "informed-rrt-star",
      "rrtx",
      "bit-star",
    ],
  ],
  ["Trees in space-time", ["st-rrt-star", "si-rrt"]],
  ["Graphs and grids", ["visibility-graph", "a-star", "theta-star", "sipp"]],
];
export const order = kinds.flatMap((g) => g[1]);
// Planners that look for the earliest arrival. Their cost can rise while their arrival improves.
export const early = new Set(["st-rrt-star", "sipp"]);

// A planner keeps its place for as long as it is chosen, and with it its color and the form of its line.
export const slots = kept<Record<string, number>>(
  "slots",
  {
    "informed-rrt-star": 2,
    "quick-rrt-star-connect": 3,
    "tri-rrt-connect": 4,
    "rrt-connect": 5,
  },
  { whole: true },
);
const COLORS = 6;
// ApexRRT* is what this program is about: it is gold everywhere and takes no place among the others.
const GOLD: Look = { color: "var(--gold)", style: 0 };
const golden = (id: string) => id === "apex-rrt-star";
const looks = (n?: number): Look => (n ? { color: `var(--p${((n - 1) % COLORS) + 1})`, style: Math.floor((n - 1) / COLORS) } : { color: "var(--ink-3)" });
export const face = (id: string) => (golden(id) ? GOLD : looks(slots.get()[id]));
export const tint = (id: string) => face(id).color;
export function choose(id: string, on: boolean) {
  const c = chosen.get();
  const list = on ? [...c.list, id] : c.list.filter((x) => x !== id);
  slots.set(
    tints(
      list.filter((x) => !golden(x)),
      slots.get(),
      tables.get().flatMap((r) => r.slot ?? []),
    ),
  );
  chosen.set({ ...c, list });
}
function free(taken: number[]): number {
  let n = 1;
  while (taken.includes(n)) n++;
  return n;
}
function tints(list: string[], had: Record<string, number>, others: number[] = []): Record<string, number> {
  const s = Object.fromEntries(Object.entries(had).filter(([k]) => list.includes(k)));
  for (const x of list) s[x] ||= free([...others, ...Object.values(s)]);
  return s;
}

// ---- a race: planners on the same map with the same seed, seen at the same time of the clock

export type Racer = { planner: string; run: Run; trace: Trace; clock: Tick[] };
export const contest = kept<{ what: "all" | "race"; by: By; seconds: number }>("contest", { what: "all", by: "ms", seconds: 12 });
export const racers = cell<Racer[]>([]);
// Who takes part, also those that have not run yet.
export const lineup = cell<string[]>([]);
export const raced = cell<Map | null>(null);
// The place on the bar, from 0 to 1.
export const lap = cell(1);

export async function race() {
  halt?.abort();
  const mine = (halt = new AbortController());
  const of = map.get();
  const c = chosen.get();
  const s = state.get();
  const refused = s?.ok ? s.is.refused : {};
  const list = order.filter((id) => c.list.includes(id) && !refused[id] && planners.get().some((p) => p.id === id));
  // As they are now: what is changed on the Plan page while this runs is for the next one. The samples end every run here.
  const shared = { ...settings.get(), time_ms: undefined };
  const got: Racer[] = [];
  raced.set(of);
  racers.set([]);
  lineup.set(list);
  lap.set(1);
  comparing.set({ done: 0, of: list.length });
  try {
    // One after the other: a planner that shares the machine is not timed fairly.
    for (const planner of list) {
      const set = { ...shared, planner, seed: c.first, prove: false, threads: 1 };
      const took = (r: Run) => r.counts.plan_ms + r.counts.post_ms;
      // Short runs are timed many times: the first ones pay for memory and caches, and the clock of a browser moves
      // in steps of a tenth of a millisecond, which only a mean can see between.
      const all: Run[] = [];
      for (let sum = 0; all.length < 24 && sum < 60; sum += took(all[all.length - 1]!))
        all.push((await ask<{ run: Run }>({ op: "run", map: of, settings: set }, { signal: mine.signal })).run);
      const run = middling(all);
      const t = (await ask({ op: "run", map: of, settings: set, trace: true }, { signal: mine.signal })).trace!;
      // Only what a race shows is kept: the checks of ten planners would fill the memory.
      const none = new Float32Array(0);
      const trace: Trace = {
        ...t,
        ends: t.ends.slice(),
        life: t.life.slice(),
        points: t.points.slice(),
        clocked: none,
        samples: none,
        sampled: none,
        checks: none,
        checked: none,
        rings: none,
        ringed: none,
        sights: none,
      };
      got.push({ planner, run, trace, clock: clocked(t, run.gains, took(run)) });
      racers.set([...got]);
      comparing.set({ done: got.length, of: list.length });
    }
    lap.set(0);
  } catch (e) {
    if ((e as Error).name !== "AbortError") say((e as Error).message, true);
  } finally {
    if (halt === mine) {
      halt = null;
      comparing.set(null);
    }
  }
}

// ---- many runs of each planner

// A row that is kept stays there beside the next comparison. From then on it has a key that is no planner, and a place of
// its own among the colors, for that of its planner goes to the new row.
export type Table = { key: string; planner: string; runs: Run[]; of: number; kept?: boolean; slot?: number };
export const lookOf = (r: Table) => (r.slot ? looks(r.slot) : face(r.planner));
export const chosen = kept<{ list: string[]; seeds: number; first: number }>("compare", {
  list: ["rrt-connect", "tri-rrt-connect", "quick-rrt-star-connect", "informed-rrt-star", "apex-rrt-star"],
  seeds: 30,
  first: 1,
});
export const tables = cell<Table[]>([]);
export const compared = cell<Map | null>(null);
// The run that was pressed on: it stays on the map until another one is.
export const pinned = cell<{ key: string; seed: number } | null>(null);
// Draws a table while its runs come in, for no more than a fifth of the time: with thousands of them a picture takes
// long, and the answers wait for it.
function paced(draw: () => void) {
  let [next, busy] = [0, false];
  return () => {
    const from = performance.now();
    if (busy || from < next) return;
    busy = true;
    draw();
    // The panes follow at once, and after that it is known how long they took.
    setTimeout(() => {
      const now = performance.now();
      next = now + Math.max(120, 4 * (now - from));
      busy = false;
    });
  };
}
export const comparing = cell<{ done: number; of: number } | null>(null);
let halt: AbortController | null = null;
export const endCompare = () => halt?.abort();
// Ends it and takes away what there is of it.
export const dropCompare = () => {
  halt?.abort();
  halt = null;
  comparing.set(null);
  tables.set([]);
};

// The rows that were kept, with keys and colors that the next ones of these planners do not have.
function rest(): Table[] {
  const old: Table[] = [];
  for (const r of tables.get().filter((r) => r.kept)) {
    const had = r.slot ?? slots.get()[r.planner];
    const taken = [...chosen.get().list.map((id) => slots.get()[id]!), ...old.map((q) => q.slot!)];
    let n = 1;
    while ([...tables.get(), ...old].some((q) => q.key === `${r.planner}#${n}`)) n++;
    old.push({ ...r, key: r.slot ? r.key : `${r.planner}#${n}`, slot: had && !taken.includes(had) ? had : free(taken) });
  }
  return old;
}

// `same` tells whether two runs were made with the same settings: then the new row takes the place of the one that was kept.
export async function compare(same: (a: Run, b: Run) => boolean) {
  halt?.abort();
  const mine = (halt = new AbortController());
  const of = map.get();
  const old = alike(compared.get(), of) ? rest() : [];
  const c = chosen.get();
  const s = state.get();
  const refused = s?.ok ? s.is.refused : {};
  const list = order.flatMap((id) => planners.get().filter((p) => p.id === id && c.list.includes(id) && !refused[id]));
  const rows = list.map((p) => ({ key: p.id, planner: p.id, runs: [] as Run[], of: p.uses.includes("seed") ? c.seeds : 1 }));
  // Those of one planner stand together, the kept ones first.
  const beside = (now: Table[]) =>
    [...old.filter((r) => !now.some((q) => q.planner === r.planner && q.runs[0] && same(q.runs[0], r.runs[0]!))), ...now].sort(
      (a, b) => order.indexOf(a.planner) - order.indexOf(b.planner),
    );
  const jobs = rows.flatMap((r) => Array.from({ length: r.of }, (_, i) => ({ r, seed: c.first + i })));
  // Seeds first, then planners: the picture of all of them grows at the same time.
  jobs.sort((a, b) => a.seed - b.seed);
  // Of the list as it is now: the jobs are taken out of it.
  const total = jobs.length;
  const shared = { ...settings.get(), time_ms: undefined };
  let done = 0;
  compared.set(of);
  pinned.set(null);
  tables.set(beside(rows.map((r) => ({ ...r }))));
  comparing.set({ done, of: total });
  const draw = () => {
    // Removed, or another comparison has begun.
    if (halt !== mine) return;
    // Until all of them are there, a row counts the runs that it has.
    tables.set(beside(rows.map((r) => ({ ...r, of: r.runs.length || r.of, runs: [...r.runs].sort((a, b) => a.settings.seed - b.settings.seed) }))));
    comparing.set({ done, of: total });
  };
  const soon = paced(draw);
  const lane = async () => {
    for (let j = jobs.shift(); j; j = jobs.shift()) {
      const { run } = await ask<{ run: Run }>(
        {
          op: "run",
          map: of,
          settings: { ...shared, planner: j.r.planner, seed: j.seed, prove: false, threads: 1 },
        },
        { signal: mine.signal },
      );
      j.r.runs.push(run);
      done++;
      soon();
    }
  };
  try {
    await Promise.all(Array.from({ length: lanes }, lane));
  } catch (e) {
    jobs.length = 0;
    // What was stopped counts the runs that were made. Of none at all there is nothing to show.
    rows.forEach((r) => (r.of = r.runs.length));
    if (!done) rows.length = 0;
    if ((e as Error).name !== "AbortError") say((e as Error).message, true);
  } finally {
    draw();
    if (halt === mine) {
      halt = null;
      comparing.set(null);
    }
  }
}

// ---- flights with changes of course

// ApexRRT* flies in three ways, and RRTX repairs its graph; every other planner starts again at every cycle.
export const ways: { id: string; planner: string; how: Drill["how"] }[] = [
  { id: "apex-rrt-star", planner: "apex-rrt-star", how: "cycle" },
  { id: "apex-rrt-star:again", planner: "apex-rrt-star", how: "again" },
  { id: "apex-rrt-star:once", planner: "apex-rrt-star", how: "once" },
  ...order.filter((id) => id !== "apex-rrt-star").map((id) => ({ id, planner: id, how: id === "rrtx" ? ("cycle" as const) : ("again" as const) })),
];
// Those that cannot fly it. In these flights every corner is a sharp one, so that nobody is left out for the sake of the arcs.
export const sharply = (refused: Record<string, string>) => Object.fromEntries(Object.entries(refused).filter(([, why]) => !why.endsWith("room to turn")));
export const drills = kept<{
  list: string[];
  every: number;
  change?: number;
  share: number;
  seeds: number;
  samples: number;
  first: number;
  slots: Record<string, number>;
}>(
  "drills",
  {
    list: ["apex-rrt-star", "apex-rrt-star:again", "quick-rrt-star-connect", "rrt-connect"],
    every: 1,
    share: 0.3,
    seeds: 20,
    samples: 1000,
    first: 1,
    slots: { "apex-rrt-star": 1, "quick-rrt-star-connect": 3, "rrt-connect": 5 },
  },
  { numbers: ["change"] },
);
// Planned from nothing it is the ApexRRT* of the other pages, and has its color.
const ANEW = "apex-rrt-star:again";
export const faceOf = (way: string) => (way === ANEW ? GOLD : looks(drills.get().slots[way]));
export function chooseWay(id: string, on: boolean) {
  const c = drills.get();
  const list = on ? [...c.list, id] : c.list.filter((x) => x !== id);
  drills.set({
    ...c,
    list,
    slots: tints(
      list.filter((x) => x !== ANEW),
      c.slots,
    ),
  });
}
export type Sortie = { way: string; seed: number; flown: Flown; flight?: Flight };
export const sorties = cell<{ way: string; runs: Sortie[]; of: number }[]>([]);
export const sortiesOf = cell<Map | null>(null);
export const flying = cell<{ done: number; of: number } | null>(null);
// The flight that the map shows.
export const seen = cell<Sortie | null>(null);
let land: AbortController | null = null;
export const endFlights = () => land?.abort();
export const dropFlights = () => {
  land?.abort();
  land = null;
  flying.set(null);
  sorties.set([]);
  seen.set(null);
};
export const defaultChange = (m: Map) => +(0.06 * m.vehicle.speed).toPrecision(3);

export async function flyAll() {
  land?.abort();
  const mine = (land = new AbortController());
  const of = map.get();
  const c = drills.get();
  const s = state.get();
  const refused = s?.ok ? sharply(s.is.refused) : {};
  const rows = ways.filter((w) => c.list.includes(w.id) && !refused[w.planner]).map((w) => ({ w, way: w.id, runs: [] as Sortie[], of: c.seeds }));
  const jobs = Array.from({ length: c.seeds }, (_, i) => rows.map((r) => ({ r, seed: c.first + i }))).flat();
  const total = jobs.length;
  const shared = { ...settings.get(), time_ms: undefined };
  let done = 0;
  const draw = () => {
    if (land !== mine) return;
    sorties.set(rows.map((r) => ({ way: r.way, of: r.runs.length || r.of, runs: [...r.runs].sort((a, b) => a.seed - b.seed) })));
    flying.set({ done, of: total });
  };
  const soon = paced(draw);
  sortiesOf.set(of);
  seen.set(null);
  draw();
  const lane = async () => {
    for (let j = jobs.shift(); j; j = jobs.shift()) {
      const { flown } = await ask<{ flown: Flown }>(
        {
          op: "drill",
          map: of,
          settings: {
            ...shared,
            planner: j.r.w.planner,
            seed: j.seed,
            samples: c.samples,
            stop_at_goal: true,
            post: "none",
            prove: false,
            turn: false,
            threads: 1,
          },
          drill: { how: j.r.w.how, every: c.every, change: c.change, share: c.share, seed: j.seed },
        },
        { signal: mine.signal },
      );
      const one = { way: j.r.way, seed: j.seed, flown };
      j.r.runs.push(one);
      done++;
      // The first flight of the first way is the one to look at. Another one may be done before it: it waits, so that the same
      // press shows the same flight each time.
      if (land === mine && !seen.get() && j.r === rows[0] && j.seed === c.first) void showFlight(one);
      soon();
    }
  };
  try {
    await Promise.all(Array.from({ length: lanes }, lane));
  } catch (e) {
    jobs.length = 0;
    // What was stopped counts the flights that took place. Of none at all there is nothing to show.
    rows.forEach((r) => (r.of = r.runs.length));
    if (!done) rows.length = 0;
    if ((e as Error).name !== "AbortError") say((e as Error).message, true);
  } finally {
    draw();
    if (land === mine) {
      // One that was stopped before that shows the first of those that took place.
      const any = lowest(rows.find((r) => r.runs.length)?.runs);
      if (!seen.get() && any) void showFlight(any);
      land = null;
      flying.set(null);
    }
  }
}

// Of runs that came in any order the one with the first seed.
const lowest = <T extends { seed: number }>(runs: T[] = []): T | undefined => runs.reduce<T | undefined>((a, b) => (a && a.seed <= b.seed ? a : b), undefined);

// Shows a flight, and how the vehicle rounds its corners.
export async function showFlight(s: Sortie) {
  if (seen.get()?.flown === s.flown) return;
  seen.set(s);
  if (s.flight) return;
  try {
    s.flight = await fly(s.flown.map, s.flown.path);
    if (seen.get()?.flown === s.flown) seen.set({ ...s });
  } catch {
    // The path is drawn without the vehicle.
  }
}

// ---- paths in stronger and stronger wind

export const trial = kept<{ what: "again" | "wind" }>("trial", { what: "again" });
// Without moving obstacles there is nothing to plan again for, and only the wind is left.
export const trialOf = (m: Map) => (changing(m) ? trial.get().what : "wind");
export const storm = kept<{ most?: number; steps: number; flights: number; gusts: number; samples: number }>(
  "storm",
  { steps: 7, flights: 16, gusts: 1, samples: 2000 },
  { numbers: ["most"] },
);
export type Blown = { planner: string; seed: number; wind: Wind; path: P4[]; turn?: Turn; flight: Flight };
// In `lost` are the winds of the flights that did not take place, as there was no path. The seed of a wind is that of its path.
export type Gale = {
  of: Map;
  settings: Settings;
  speeds: number[];
  rows: { planner: string; tried: number; paths: number; runs: Blown[]; lost: Wind[] }[];
  each: number;
};
// The strongest wind: a fresh breeze over ground, and a part of the top speed on maps without a height.
export const strongest = (m: Map) => (m.dim === 3 ? 12 : +(0.6 * m.vehicle.speed).toPrecision(2));
export const gale = cell<Gale | null>(null);
export const blowing = cell<{ done: number; of: number } | null>(null);
// The flight that the map shows, with its course.
export const held = cell<Blown | null>(null);
// The speed whose flights are looked at more closely, and the planner that is pointed at.
export const gust = cell(0);
export const lone = cell<string | null>(null);
let calm: AbortController | null = null;
export const endGale = () => calm?.abort();
export const dropGale = () => {
  calm?.abort();
  calm = null;
  blowing.set(null);
  gale.set(null);
  held.set(null);
};
// Directions that cover the circle evenly for any number of flights: steps of the golden angle.
const around = (seed: number) => (seed * 137.50776405003785) % 360;
export const speedsOf = (most: number, steps: number) => Array.from({ length: steps }, (_, i) => +((most * i) / Math.max(1, steps - 1)).toPrecision(4));

export async function blow() {
  calm?.abort();
  const mine = (calm = new AbortController());
  const of = map.get();
  const c = storm.get();
  const s = state.get();
  const refused = s?.ok ? s.is.refused : {};
  const speeds = speedsOf(c.most ?? strongest(of), c.steps);
  gust.set(speeds[Math.floor(speeds.length / 2)]!);
  const list = order.filter((id) => chosen.get().list.includes(id) && !refused[id] && planners.get().some((p) => p.id === id));
  const rows = list.map((planner) => ({ planner, tried: 0, paths: 0, runs: [] as Blown[], lost: [] as Wind[] }));
  const total = list.length * c.flights * speeds.length;
  const set: Settings = { ...settings.get(), time_ms: undefined, samples: c.samples, stop_at_goal: false, prove: false, threads: 1 };
  let done = 0;
  const draw = () => {
    if (calm !== mine) return;
    gale.set({ of, settings: set, speeds, each: c.flights, rows: rows.map((r) => ({ ...r, runs: [...r.runs].sort((a, b) => a.seed - b.seed) })) });
    blowing.set({ done, of: total });
  };
  const soon = paced(draw);
  held.set(null);
  draw();
  const jobs = Array.from({ length: c.flights }, (_, i) => rows.map((r) => ({ r, seed: i + 1 }))).flat();
  const lane = async () => {
    for (let j = jobs.shift(); j; j = jobs.shift()) {
      const { r, seed } = j;
      const { run } = await ask<{ run: Run }>(
        // The best path that the samples give: a first path that is improved no further says little about its planner.
        { op: "run", map: of, settings: { ...set, planner: r.planner, seed } },
        { signal: mine.signal },
      );
      // All flights of a path come into the table at once: with some of them its shares would be over the whole.
      const got: Blown[] = [];
      for (const speed of speeds) {
        const w = { speed, to: around(seed), gusts: c.gusts, seed };
        if (run.path.length > 1) {
          const said = await ask<{ flight: Flight | null }>(
            { op: "fly", map: of, path: run.path, turn: run.turn, wind: w, brief: true },
            { signal: mine.signal },
          );
          if (said.flight) got.push({ planner: r.planner, seed, wind: w, path: run.path, turn: run.turn, flight: said.flight });
        } else r.lost.push(w);
        done++;
      }
      r.runs.push(...got);
      if (run.path.length > 1) r.paths++;
      r.tried++;
      // The first path of the first planner, whichever is done first, in the wind that is looked at.
      if (calm === mine && !held.get() && r === rows[0] && seed === 1 && got.length) void hold(got.find((b) => b.wind.speed === gust.get()) ?? got[0]!);
      soon();
    }
  };
  try {
    await Promise.all(Array.from({ length: lanes }, lane));
  } catch (e) {
    jobs.length = 0;
    if ((e as Error).name !== "AbortError") say((e as Error).message, true);
  } finally {
    draw();
    // Without a single flight there is nothing to show.
    if (!done && calm === mine) gale.set(null);
    if (calm === mine) {
      // That one may have no path, and the first planner none at all.
      const runs = rows.find((r) => r.runs.length)?.runs;
      const any = lowest(runs?.filter((b) => b.wind.speed === gust.get())) ?? lowest(runs);
      if (!held.get() && any) void hold(any);
      calm = null;
      blowing.set(null);
    }
  }
}

// Shows one of them, flown again with its whole course.
export async function hold(b: Blown) {
  if (held.get()?.path === b.path && held.get()?.wind.speed === b.wind.speed) return;
  held.set(b);
  const flight = await fly(gale.get()!.of, b.path, b.turn, b.wind).catch(() => undefined);
  if (flight && held.get() === b) held.set({ ...b, flight });
}

// How the path of a run stands the wind: flights from all sides at each speed. They stay with the run.
export type Stood = { speeds: number[]; all: Flight[][] };
const stood = new WeakMap<Done, Stood>();
export const stoodOf = (d: Done) => stood.get(d);
export const standing = cell<{ d: Done; done: number; of: number } | null>(null);
let gusty: AbortController | null = null;
export const endStand = () => gusty?.abort();

export async function stand(d: Done, flights: number) {
  gusty?.abort();
  const mine = (gusty = new AbortController());
  const m = d.of;
  const speeds = speedsOf(m.dim === 3 ? 14 : m.vehicle.speed * 0.6, 8);
  const gusts = wind.get().gusts || 1;
  const all: Flight[][] = speeds.map(() => []);
  const jobs = speeds.flatMap((speed, k) => Array.from({ length: flights }, (_, i) => ({ k, i, speed })));
  const of = jobs.length;
  let done = 0;
  standing.set({ d, done, of });
  // As many at a time as elsewhere, so that a plan that is asked for meanwhile does not wait behind all of them.
  const lane = async () => {
    for (let j = jobs.shift(); j; j = jobs.shift()) {
      const w = { speed: j.speed, to: around(j.i + 1), gusts, seed: j.i + 1 };
      const { flight } = await ask<{ flight: Flight | null }>(
        { op: "fly", map: m, path: d.run.path, turn: d.run.turn, wind: w, brief: true },
        { signal: mine.signal },
      );
      all[j.k]![j.i] = flight!;
      if (++done % 8 === 0 && gusty === mine) standing.set({ d, done, of });
    }
  };
  try {
    await Promise.all(Array.from({ length: lanes }, lane));
    stood.set(d, { speeds, all });
  } catch (e) {
    jobs.length = 0;
    if ((e as Error).name !== "AbortError") say((e as Error).message, true);
  }
  if (gusty === mine) {
    gusty = null;
    standing.set(null);
  }
}

// ---- short messages

export type Note = { id: number; text: string; bad: boolean; at: number };
export const notes = cell<Note[]>([]);
// On another page they say nothing any more, apart from what was said on the way there.
mode.on(() => notes.set(notes.get().filter((n) => performance.now() - n.at < 500)));
export const forget = (id: number) => notes.set(notes.get().filter((n) => n.id !== id));
// `of` is what it is about, such as the name of a file.
export function say(what: string, bad = false, of = "") {
  const id = ++ids;
  const text = `${of && `${of}: `}${bad ? told(what) : t(what)}`;
  // The same thing twice is one message.
  const others = notes.get().filter((n) => n.text !== text);
  notes.set([...others.slice(-2), { id, text, bad, at: performance.now() }]);
  setTimeout(() => forget(id), bad ? 9000 : 3500);
}
