// The tools of the map editor: what the pointer and the keys do on the map, and the handles over it.
import { useEffect, useRef, useState } from "react";
import type { Map, Motion, Obstacle, P2 } from "../engine/types";
import { cell, clock, drop, edit, kept, map, opened, picked, say, seal, use } from "../state/store";
import { num } from "../words/words";
import { stage } from "./Canvas";
import { join, plainly, swap, tangled } from "./join";
import { clear } from "./scales";
import { box, clean, moving, offset, plan, side, span, tidy, warp } from "./shape";

export type Tool = "select" | "polygon" | "box" | "round" | "start" | "goal";
export const tool = cell<Tool>("select");
export const magnet = kept("magnet", true);
// Corners of the next round body; from 3 to 50, and an ellipse looks round from about 24 on.
export const corners = kept("corners", 24);
// From and to which height the next body of a map with height stands, as shares of the map's height.
export const tall = kept<{ lo: number; hi: number }>("tall", { lo: 0, hi: 0.5 });
// The obstacle whose corners are moved one by one.
export const inside = cell<number | null>(null);

type Draft = { kind: "polygon"; p: P2[]; to: P2 | null } | { kind: "box" | "round"; a: P2; b: P2 } | { kind: "frame"; a: P2; b: P2 };
const draft = cell<Draft | null>(null);
const guides = cell<{ x?: number; y?: number }>({});
// Ends the drag that is going on and takes back what it did.
let cancel: (() => void) | null = null;

// ---- changes of the map

export function add(o: Obstacle) {
  const n = map.get().obstacles.length;
  edit((m) => ({ ...m, obstacles: [...m.obstacles, clean(m, o)] }), "", false, [n]);
}

// With `anew` a change with the same name as the last one takes its place, see edit() in state/store.ts.
export function change(f: (o: Obstacle, i: number) => Obstacle, name = "", anew = false) {
  const on = new Set(picked.get());
  edit((m) => ({ ...m, obstacles: m.obstacles.map((o, i) => (on.has(i) ? f(o, i) : o)) }), name && `${name} ${picked.get().join()}`, anew);
}

export function remove() {
  const on = new Set(picked.get());
  if (!on.size) return;
  inside.set(null);
  edit((m) => ({ ...m, obstacles: m.obstacles.filter((_, i) => !on.has(i)) }), "", false, []);
}

export function copy() {
  const m = map.get();
  const on = picked.get();
  if (!on.length) return;
  const d = side(m) * 0.02;
  const more = on.map((i) =>
    clean(
      m,
      warp({ ...m.obstacles[i]! }, (p) => [p[0] + d, p[1] - d]),
    ),
  );
  edit(
    (n) => ({ ...n, obstacles: [...n.obstacles, ...more] }),
    "",
    false,
    more.map((_, i) => m.obstacles.length + i),
  );
}

// Obstacles that were copied or cut out, and whether their map had heights. They stay while another map is opened, and can
// be put in there.
let board: Obstacle[] = [];
let lofty = false;
// The map in which they were taken or last put in, and how many copies there have been since.
let [where, times] = [0, 0];
// The same way without going up or down.
const flatly = (w: Motion): Motion => ("velocity" in w ? { velocity: w.velocity.slice(0, 2) } : { path: w.path.map((k) => ({ ...k, by: k.by.slice(0, 2) })) });
export function take(cut: boolean) {
  const m = map.get();
  board = picked.get().map((i) => m.obstacles[i]!);
  lofty = m.dim === 3;
  // What was cut out goes back to its place, and a copy lies beside what it was made from.
  [where, times] = [opened.get(), cut ? 0 : 1];
  if (cut) remove();
}
export function paste() {
  const m = map.get();
  // On another map the first one lies where it was: many maps have the same ground plan.
  if (where !== opened.get()) [where, times] = [opened.get(), 0];
  const d = side(m) * 0.02 * times;
  // A flat map has no heights and no bodies from points, and a map without a time has nothing that moves.
  const fit = board.flatMap((o) => {
    const { z, motion, ...rest } = o;
    if (m.dim === 2 && !o.outline) return [];
    const way = motion && moving(m) ? { motion: m.dim === 2 ? flatly(motion) : motion } : {};
    // One without ends goes through the whole height, and one from a flat map gets those of a new body.
    const ends = m.dim === 2 || !o.outline ? {} : z ? { z } : lofty ? {} : heights(m);
    return [clean(m, shift({ ...rest, ...way, ...ends }, d, -d))];
  });
  // The next copy goes a little farther.
  times++;
  if (fit.length) swap([], fit);
  if (fit.length < board.length) say("A flat map takes no bodies made of points.");
  else if (!moving(m) && board.some((o) => o.motion)) say("Without motion: this map has no time.");
}

// Moves what is chosen until it lies against an edge of the map.
function press(x: number, y: number) {
  const m = map.get();
  const b = around(m, picked.get(), 0);
  if (!b) return;
  const by = [x, y].map((k, d) => (k ? m.area[k > 0 ? 1 : 0][d]! - b[k > 0 ? 1 : 0][d]! : 0)) as P2;
  change((o) => clean(m, shift(o, by[0], by[1])));
}

// The box around the chosen obstacles where they are now.
export function around(m: Map, on: readonly number[], time: number): [P2, P2] | null {
  const p = on.flatMap((i) => {
    const o = m.obstacles[i];
    if (!o) return [];
    const d = moving(m) ? offset(o.motion, time) : [0, 0, 0];
    return plan(o).map((q) => [q[0] + d[0]!, q[1] + d[1]!] as P2);
  });
  return p.length ? box(p) : null;
}

// Gives a body another height: its upper end is moved, never to below the lower one. A body from points has no such
// end, and goes up or down as a whole, by as much as its middle does.
export function raise(m: Map, o: Obstacle, to: (z: number) => number): Obstacle {
  const [a, b] = span(m, o);
  if (o.outline) return { ...o, z: [a, Math.max(a + side(m) * 1e-3, Math.min(m.area[1][2]!, to(b)))] };
  const r = tidy(m);
  const by = to((a + b) / 2) - (a + b) / 2;
  return { ...o, points: o.points!.map((p) => [p[0], p[1], r(p[2] + by)]) };
}

export const shift = (o: Obstacle, dx: number, dy: number) => warp(o, (p) => [p[0] + dx, p[1] + dy]);
const scale = (o: Obstacle, c: P2, sx: number, sy: number) => warp(o, (p) => [c[0] + (p[0] - c[0]) * sx, c[1] + (p[1] - c[1]) * sy]);
const turn = (o: Obstacle, c: P2, a: number) => {
  const [s, k] = [Math.sin(a), Math.cos(a)];
  return warp(o, (p) => [c[0] + (p[0] - c[0]) * k - (p[1] - c[1]) * s, c[1] + (p[0] - c[0]) * s + (p[1] - c[1]) * k]);
};

// ---- snapping: round numbers, and the corners of other bodies

export function grain(m: Map): number {
  const x = side(m) / 200;
  const k = 10 ** Math.floor(Math.log10(x));
  return [1, 2, 5, 10].map((n) => n * k).find((n) => n >= x)!;
}

let lines: { x: number[]; y: number[] } = { x: [], y: [] };
// The lines to which things are drawn while the obstacles in `out` are moved.
function gather(out: Set<number>) {
  const m = map.get();
  lines = { x: [m.start[0]!, m.goal[0]!], y: [m.start[1]!, m.goal[1]!] };
  if (m.obstacles.length > 2000) return;
  m.obstacles.forEach((o, i) => {
    if (out.has(i)) return;
    const [a, b] = box(plan(o));
    lines.x.push(a[0], b[0]);
    lines.y.push(a[1], b[1]);
  });
}

function snapped(p: P2, free: boolean, extra: P2[] = [p]): P2 {
  const s = stage.get();
  if (!s || !magnet.get() || free) return (guides.set({}), p);
  const g = grain(map.get());
  const reach = 7 / s.scale([p[0], p[1], 0]);
  const g2: { x?: number; y?: number } = {};
  const r = [0, 1].map((d) => {
    let best = Infinity;
    let by = 0;
    for (const e of extra)
      for (const l of d ? lines.y : lines.x)
        if (Math.abs(l - e[d]!) < Math.min(reach, Math.abs(best))) {
          best = by = l - e[d]!;
          g2[d ? "y" : "x"] = l;
        }
    return best < Infinity ? p[d]! + by : Math.round(p[d]! / g) * g;
  }) as P2;
  guides.set(g2);
  return r;
}

export const heights = (m: Map): { z?: P2 } => {
  if (m.dim === 2) return {};
  const [lo, hi] = [m.area[0][2]!, m.area[1][2]!];
  const k = tall.get();
  const r = tidy(m);
  return { z: [r(lo + (hi - lo) * k.lo), r(lo + (hi - lo) * k.hi)] };
};

function round(a: P2, b: P2, n: number): P2[] {
  const [c, rx, ry] = [[(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], Math.abs(a[0] - b[0]) / 2, Math.abs(a[1] - b[1]) / 2];
  // An odd one stands on a side; an even one too, so that a square is a square.
  const from = -Math.PI / 2 + Math.PI / n;
  return Array.from({ length: n }, (_, i) => [c[0]! + rx * Math.cos(from + (i * 2 * Math.PI) / n), c[1]! + ry * Math.sin(from + (i * 2 * Math.PI) / n)]);
}

const rect = (a: P2, b: P2): P2[] => [
  [Math.min(a[0], b[0]), Math.min(a[1], b[1])],
  [Math.max(a[0], b[0]), Math.min(a[1], b[1])],
  [Math.max(a[0], b[0]), Math.max(a[1], b[1])],
  [Math.min(a[0], b[0]), Math.max(a[1], b[1])],
];

// The engine tells which plain shapes an outline encloses. What is drawn stays until it has answered; if meanwhile a corner
// was added or another map was opened, the answer is about nothing that is there.
let asked: P2[] | null = null;
function untangle(d: Draft & { kind: "polygon" }, o: Obstacle) {
  draft.set(d);
  if (asked === d.p) return;
  asked = d.p;
  const at = opened.get();
  const put = (f: () => void) => {
    const now = draft.get();
    if (asked === d.p) asked = null;
    if (now?.kind !== "polygon" || now.p !== d.p || opened.get() !== at) return;
    draft.set(null);
    tool.set("select");
    f();
  };
  void plainly(o).then(
    (l) => put(() => swap([], l)),
    () => put(() => add(o)),
  );
}

function finish() {
  const d = draft.get();
  const m = map.get();
  draft.set(null);
  guides.set({});
  if (!d || d.kind === "frame") return;
  if (d.kind === "polygon") {
    if (d.p.length < 3) return;
    const o: Obstacle = { outline: d.p, ...heights(m) };
    // One that was drawn across itself is put in as the plain shapes that it encloses.
    if (tangled(d.p)) return untangle(d, o);
    add(o);
  } else {
    // A click without a drag makes nothing.
    if (Math.min(Math.abs(d.a[0] - d.b[0]), Math.abs(d.a[1] - d.b[1])) < side(m) * 1e-3) return;
    add({ outline: d.kind === "box" ? rect(d.a, d.b) : round(d.a, d.b, corners.get()), ...heights(m) });
  }
  tool.set("select");
}

// ---- the pointer and the keys

export function useHands() {
  const s = use(stage);
  const what = use(tool);
  useEffect(() => {
    if (!s) return;
    let drag: {
      from: P2;
      at: [number, number];
      old: Map;
      on: Set<number>;
      moved: boolean;
      end?: "start" | "goal";
      toggle?: number;
      box: [P2, P2] | null;
    } | null = null;
    const square = (a: P2, b: P2): P2 => {
      const r = Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]));
      return [a[0] + Math.sign(b[0] - a[0]) * r, a[1] + Math.sign(b[1] - a[1]) * r];
    };
    // In steps of 45 degrees from the last corner.
    const straight = (a: P2, b: P2): P2 => {
      const k = Math.round(Math.atan2(b[1] - a[1], b[0] - a[0]) / (Math.PI / 4)) * (Math.PI / 4);
      const l = (b[0] - a[0]) * Math.cos(k) + (b[1] - a[1]) * Math.sin(k);
      return [a[0] + l * Math.cos(k), a[1] + l * Math.sin(k)];
    };
    const endAt = (x: number, y: number) =>
      (["start", "goal"] as const).find((e) => {
        const p = s.project(map.get()[e]);
        return Math.hypot(p[0] - x, p[1] - y) < 13;
      });
    // A point is moved at the height at which it is.
    const level = (e: "start" | "goal", x: number, y: number) => s.onGround(x, y, map.get().dim === 3 ? map.get()[e][2] : undefined);
    const put = (e: "start" | "goal", p: P2, name: string) => {
      const [lo, hi] = map.get().area;
      const r = tidy(map.get());
      const q = [0, 1].map((d) => r(Math.min(hi[d]!, Math.max(lo[d]!, p[d]!))));
      edit((m) => ({ ...m, [e]: m.dim === 3 ? [...q, m[e][2]] : q }), name);
    };
    s.hands = {
      cursor: what === "select" ? "default" : "crosshair",
      down: (h) => {
        if (what === "start" || what === "goal") {
          gather(new Set());
          put(what, snapped(level(what, h.x, h.y), h.alt), "");
          tool.set("select");
          return true;
        }
        if (what === "polygon") {
          const d = draft.get();
          gather(new Set());
          const p = d?.kind === "polygon" ? d.p : [];
          let q = snapped(h.ground, h.alt);
          if (h.shift && p.length) q = straight(p[p.length - 1]!, q);
          if (p.length > 2) {
            const a = s.project([...p[0]!, 0]);
            if (Math.hypot(a[0] - h.x, a[1] - h.y) < 12) return (finish(), true);
          }
          const l = p[p.length - 1];
          // The second click of a double click adds no corner.
          if (l && l[0] === q[0] && l[1] === q[1]) return true;
          draft.set({ kind: "polygon", p: [...p, q], to: null });
          return true;
        }
        if (what === "box" || what === "round") {
          gather(new Set());
          const a = snapped(h.ground, h.alt);
          draft.set({ kind: what, a, b: a });
          return true;
        }
        const end = endAt(h.x, h.y);
        const on = new Set(picked.get());
        // What Shift has just added must not be taken away again when the button is released.
        const had = h.body !== null && on.has(h.body);
        if (end) picked.set([]);
        else if (h.body === null) {
          if (!h.shift) picked.set([]);
          inside.set(null);
          draft.set({ kind: "frame", a: [h.x, h.y], b: [h.x, h.y] });
          return true;
        } else if (!on.has(h.body)) {
          if (!h.shift) on.clear();
          on.add(h.body);
          picked.set([...on]);
          if (inside.get() !== h.body) inside.set(null);
        }
        const all = new Set(end ? [] : picked.get());
        gather(all);
        drag = {
          from: end ? level(end, h.x, h.y) : h.ground,
          at: [h.x, h.y],
          old: map.get(),
          on: all,
          moved: false,
          end,
          toggle: h.shift && had && picked.get().length > 1 ? h.body! : undefined,
          box: around(map.get(), [...all], clock.get()),
        };
        const old = map.get();
        cancel = () => ((drag = null), guides.set({}), drop(old));
        return true;
      },
      hover: (h) => {
        const d = draft.get();
        if (d?.kind === "polygon") {
          let q = snapped(h.ground, h.alt);
          if (h.shift) q = straight(d.p[d.p.length - 1]!, q);
          draft.set({ ...d, to: q });
        }
        s.hands.cursor = what !== "select" ? "crosshair" : endAt(h.x, h.y) || h.body !== null ? "move" : "default";
      },
      move: (h) => {
        const d = draft.get();
        if (d?.kind === "frame") return draft.set({ ...d, b: [h.x, h.y] });
        if (d?.kind === "box" || d?.kind === "round") {
          const b = snapped(h.ground, h.alt);
          return draft.set({ ...d, b: h.shift ? square(d.a, b) : b });
        }
        if (!drag) return;
        // A hand that shakes while it clicks moves nothing.
        if (!drag.moved && Math.hypot(h.x - drag.at[0], h.y - drag.at[1]) < 4) return;
        drag.moved = true;
        if (drag.end) return put(drag.end, snapped(level(drag.end, h.x, h.y), h.alt), "end");
        let [dx, dy] = [h.ground[0] - drag.from[0], h.ground[1] - drag.from[1]];
        if (h.shift) Math.abs(dx) > Math.abs(dy) ? (dy = 0) : (dx = 0);
        const b = drag.box!;
        const a: P2 = [b[0][0] + dx, b[0][1] + dy];
        const q = snapped(a, h.alt, [a, [b[1][0] + dx, b[1][1] + dy]]);
        [dx, dy] = [h.shift && !dx ? 0 : q[0] - b[0][0], h.shift && !dy ? 0 : q[1] - b[0][1]];
        const { old, on } = drag;
        edit((m) => ({ ...m, obstacles: old.obstacles.map((o, i) => (on.has(i) ? clean(m, shift(o, dx, dy)) : o)) }), "drag");
      },
      up: () => {
        const d = draft.get();
        if (d?.kind === "frame") {
          draft.set(null);
          const m = map.get();
          const [a, b] = box([d.a, d.b]);
          if (b[0] - a[0] > 4 || b[1] - a[1] > 4) {
            const hit = m.obstacles.flatMap((o, i) => {
              const f = moving(m) ? offset(o.motion, clock.get()) : [0, 0, 0];
              const z = span(m, o);
              const seen = plan(o).some((p) =>
                z.some((h) => {
                  const q = s.project([p[0] + f[0]!, p[1] + f[1]!, m.dim === 3 ? h + f[2]! : 0]);
                  return q[0] >= a[0] && q[0] <= b[0] && q[1] >= a[1] && q[1] <= b[1];
                }),
              );
              return seen ? [i] : [];
            });
            picked.set([...new Set([...picked.get(), ...hit])]);
          }
        } else if (d?.kind === "box" || d?.kind === "round") finish();
        else if (drag && !drag.moved && drag.toggle !== undefined) picked.set(picked.get().filter((i) => i !== drag!.toggle));
        drag = cancel = null;
        guides.set({});
        seal();
      },
      twice: (h) => {
        if (what === "polygon") return finish();
        if (h.body !== null && map.get().obstacles[h.body]?.outline) {
          picked.set([h.body]);
          inside.set(h.body);
        }
      },
    };
    if (what !== "select") {
      inside.set(null);
      picked.set([]);
    }
    return () => {
      s.hands = {};
      draft.set(null);
      guides.set({});
    };
  }, [s, what]);

  // While corners snap, the ground shows to what.
  const snaps = use(magnet);
  const unit = grain(use(map));
  useEffect(() => {
    s?.setRaster(snaps ? unit : 0);
    return () => s?.setRaster(0);
  }, [s, snaps, unit]);

  useEffect(() => {
    let last = "";
    let when = 0;
    const key = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest("input, textarea, [role=dialog], [role=listbox]")) return;
      const k = e.key.toLowerCase();
      const cmd = e.ctrlKey || e.metaKey;
      const m = map.get();
      const on = picked.get();
      const d = draft.get();
      const done = () => e.preventDefault();
      // The keys with which a switch or a slider is worked are its own.
      if (k.startsWith("arrow") && (e.target as HTMLElement).closest("[role=radiogroup], [role=slider], [role=menu], [role=separator]")) return;
      if (k === "escape")
        return void (cancel
          ? (cancel(), (cancel = null))
          : d
            ? draft.set(null)
            : inside.get() !== null
              ? inside.set(null)
              : tool.get() !== "select"
                ? tool.set("select")
                : picked.set([]));
      if (d?.kind === "polygon") {
        if (k === "enter") return (done(), finish());
        if (k === "backspace") return (done(), draft.set(d.p.length > 1 ? { ...d, p: d.p.slice(0, -1) } : null));
      }
      if (cmd && k === "a") return (done(), picked.set(m.obstacles.map((_, i) => i)));
      if (cmd && k === "d") return (done(), copy());
      if (cmd && k === "v") return (done(), paste());
      // Without anything chosen it does nothing, and never what the browser has for it.
      if (cmd && k === "j") return (done(), void (on.length && join().catch((e: Error) => say(e.message, true))));
      const n = ["select", "polygon", "box", "round", "start", "goal"][+k - 1];
      if (n && !cmd) return tool.set(n as Tool);
      if (!on.length) return;
      if (k === "delete" || k === "backspace") return (done(), remove());
      // Words that are marked on the page are what Ctrl C is for.
      if (cmd && (k === "c" || k === "x") && !getSelection()?.toString()) return (done(), take(k === "x"));
      // With Alt a letter can be another one, so here the key itself is asked for.
      const edge = !cmd && e.altKey && { KeyW: [0, 1], KeyA: [-1, 0], KeyS: [0, -1], KeyD: [1, 0] }[e.code];
      if (edge) return (done(), press(edge[0]!, edge[1]!));
      // The keys that shape what is chosen: one step, and with Shift twenty.
      const f = e.shiftKey ? 20 : 1;
      const by = grain(m) * f;
      const c = around(m, on, 0)!;
      const mid: P2 = [(c[0][0] + c[1][0]) / 2, (c[0][1] + c[1][1]) / 2];
      const [w, h] = [c[1][0] - c[0][0], c[1][1] - c[0][1]];
      const move = { w: [0, 1], a: [-1, 0], s: [0, -1], d: [1, 0], arrowup: [0, 1], arrowleft: [-1, 0], arrowdown: [0, -1], arrowright: [1, 0] }[k];
      // Growing by a length, and never to nothing.
      const grow = (x: number, y: number) =>
        change((o) => clean(m, scale(o, mid, Math.max(0.01, (w + x) / (w || 1)), Math.max(0.01, (h + y) / (h || 1)))), "grow");
      // With Ctrl the letters belong to the browser and to the file: saving must not change what is saved.
      if (cmd) return;
      // One key pressed several times in a row is one step of undoing; another key or a pause begins the next.
      if (k !== last || e.timeStamp - when > 800) seal();
      [last, when] = [k, e.timeStamp];
      if (move) change((o) => clean(m, shift(o, move[0]! * by, move[1]! * by)), "move");
      else if (k === "q" || k === "e") change((o) => clean(m, turn(o, mid, ((k === "q" ? 1 : -1) * Math.PI * f) / 180)), "turn");
      else if (k === "z" || k === "x") grow(k === "z" ? by : -by, 0);
      else if (k === "r" || k === "f") grow(0, k === "r" ? by : -by);
      else if (k === "n" || k === "m") {
        const q = ((k === "n" ? 1 : -1) * by) / Math.max(w, h);
        change((o) => clean(m, scale(o, mid, Math.max(0.01, 1 + q), Math.max(0.01, 1 + q))), "grow");
      } else return;
      done();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
}

// ---- what lies over the map

const at = (p: P2[]) => p.map((q) => q.join()).join(" ");

export function Handles() {
  const s = use(stage);
  const m = use(map);
  const on = use(picked);
  const d = use(draft);
  const g = use(guides);
  const time = use(clock);
  const deep = use(inside);
  const what = use(tool);
  const [, redraw] = useState(0);
  const grab = useRef<((e: PointerEvent) => void) | null>(null);
  useEffect(() => {
    if (!s) return;
    const f = () => redraw((n) => n + 1);
    s.drawn.add(f);
    return () => void s.drawn.delete(f);
  }, [s]);
  if (!s) return null;

  // A handle gets the pointer until it is released; what it does is told where the pointer is.
  const hold = (f: (e: PointerEvent, x: number, y: number) => void) => (e: React.PointerEvent) => {
    // The other buttons turn and move the view.
    if (e.button) return s.pass(e.nativeEvent);
    e.stopPropagation();
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    grab.current = (n) => f(n, n.clientX, n.clientY);
    const move = (n: Event) => grab.current?.(n as PointerEvent);
    const old = map.get();
    const up = () => {
      el.removeEventListener("pointermove", move);
      cancel = null;
      guides.set({});
      seal();
    };
    cancel = () => (el.removeEventListener("pointermove", move), guides.set({}), drop(old));
    el.addEventListener("pointermove", move);
    el.addEventListener("lostpointercapture", up, { once: true });
  };
  const first = on.length === 1 ? m.obstacles[on[0]!] : undefined;
  const b = what === "select" && deep === null ? around(m, on, time) : null;
  // The lowest and the highest place of what is chosen, where it is now.
  const tops = on.flatMap((i) => {
    const o = m.obstacles[i];
    return o ? [span(m, o).map((z) => z + (moving(m) ? offset(o.motion, time)[2] : 0))] : [];
  });
  const [foot, top] = m.dim === 3 && tops.length ? [Math.min(...tops.map((z) => z[0]!)), Math.max(...tops.map((z) => z[1]!))] : [0, 0];
  const see = (p: P2, z = top): P2 => s.project([p[0], p[1], m.dim === 3 ? z : 0]);
  const ground = (x: number, y: number) => s.onGround(x, y, m.dim === 3 ? top : undefined);

  const stretch = (i: number, j: number) =>
    hold(
      (() => {
        const old = map.get();
        const c = around(old, on, 0)!;
        const now = around(old, on, time)!;
        gather(new Set(on));
        // The opposite side stays.
        const from: P2 = [i > 0 ? c[0][0] : c[1][0], j > 0 ? c[0][1] : c[1][1]];
        const far: P2 = [now[0][0] - c[0][0], now[0][1] - c[0][1]];
        const [w, h] = [c[1][0] - c[0][0], c[1][1] - c[0][1]];
        return (e: PointerEvent, x: number, y: number) => {
          const q = snapped(ground(x, y), e.altKey);
          const least = side(old) * 1e-3;
          let sx = i ? Math.max(least, i * (q[0] - far[0] - from[0])) / (w || 1) : 1;
          let sy = j ? Math.max(least, j * (q[1] - far[1] - from[1])) / (h || 1) : 1;
          if (e.shiftKey && i && j) sx = sy = Math.max(sx, sy);
          edit((n) => ({ ...n, obstacles: old.obstacles.map((o, k) => (on.includes(k) ? clean(n, scale(o, from, sx, sy)) : o)) }), "stretch");
        };
      })(),
    );
  const rotate = hold(
    (() => {
      const old = map.get();
      const c = around(old, on, 0) ?? [
        [0, 0],
        [0, 0],
      ];
      const now = around(old, on, time) ?? c;
      const mid: P2 = [(c[0][0] + c[1][0]) / 2, (c[0][1] + c[1][1]) / 2];
      const here: P2 = [(now[0][0] + now[1][0]) / 2, (now[0][1] + now[1][1]) / 2];
      return (e: PointerEvent, x: number, y: number) => {
        const q = ground(x, y);
        let a = Math.atan2(q[1] - here[1], q[0] - here[0]) - Math.PI / 2;
        const step = Math.PI / (e.shiftKey ? 12 : 180);
        if (!e.altKey) a = Math.round(a / step) * step;
        edit((n) => ({ ...n, obstacles: old.obstacles.map((o, k) => (on.includes(k) ? clean(n, turn(o, mid, a)) : o)) }), "turn");
      };
    })(),
  );
  // Up and down from where the pointer has begun. A body with an outline gets another upper end, one made of points
  // moves as it is.
  const lift = (e: React.PointerEvent) => {
    const from = e.clientY;
    const old = map.get();
    const p: P2 = b ? [(b[0][0] + b[1][0]) / 2, (b[0][1] + b[1][1]) / 2] : [0, 0];
    const [lo, hi] = [old.area[0][2]!, old.area[1][2]!];
    const [low, high] = [s.project([...p, lo])[1], s.project([...p, hi])[1]];
    hold((n, _, y) => {
      const by = ((y - from) / (high - low || -1)) * (hi - lo);
      const r = magnet.get() && !n.altKey ? (x: number) => Math.round(x / grain(old)) * grain(old) : tidy(old);
      edit((m) => ({ ...m, obstacles: old.obstacles.map((o, k) => (on.includes(k) ? raise(old, o, (z) => r(z + by)) : o)) }), "lift");
    })(e);
  };

  const ring = deep !== null ? m.obstacles[deep] : undefined;
  const rings = ring ? [ring.outline ?? [], ...(ring.holes ?? [])] : [];
  const deepOff = ring && moving(m) ? offset(ring.motion, time) : [0, 0, 0];
  const setRing = (r: number, f: (p: P2[]) => P2[], name: string) =>
    edit(
      (n) => ({
        ...n,
        obstacles: n.obstacles.map((o, i) =>
          i !== deep ? o : r === 0 ? { ...o, outline: f(o.outline!) } : { ...o, holes: o.holes!.map((h, k) => (k === r - 1 ? f(h) : h)) },
        ),
      }),
      name,
    );
  const corner = (r: number, i: number, fresh?: boolean) =>
    hold(
      (() => {
        let made = !fresh;
        return (e: PointerEvent, x: number, y: number) => {
          gather(new Set());
          const q = snapped(ground(x, y), e.altKey);
          const v: P2 = [tidy(m)(q[0] - deepOff[0]!), tidy(m)(q[1] - deepOff[1]!)];
          setRing(r, (p) => (made ? p.map((c, k) => (k === i ? v : c)) : [...p.slice(0, i), v, ...p.slice(i)]), "corner");
          made = true;
        };
      })(),
    );

  // The way of a moving obstacle: one handle where a straight motion ends, or one for every waypoint.
  const mo: Motion | undefined = moving(m) && first ? first.motion : undefined;
  const c0 = first && box(plan(first));
  const mid: P2 = c0 ? [(c0[0][0] + c0[1][0]) / 2, (c0[0][1] + c0[1][1]) / 2] : [0, 0];
  const zmid = first && m.dim === 3 ? (span(m, first)[0] + span(m, first)[1]) / 2 : 0;
  const keys = !mo ? [] : "velocity" in mo ? [{ t: m.duration!, by: offset(mo, m.duration!) }] : mo.path;
  const way = (i: number) =>
    hold((_, x, y) => {
      const k = keys[i]!;
      const z = zmid + (k.by[2] ?? 0);
      const q = s.onGround(x, y, m.dim === 3 ? z : undefined);
      const r = magnet.get() ? (v: number) => Math.round(v / grain(m)) * grain(m) : tidy(m);
      const by = [r(q[0] - mid[0]), r(q[1] - mid[1])];
      const fix = (v: number) => +v.toPrecision(9);
      change((o) => {
        if (!o.motion) return o;
        const more = m.dim === 3 ? [k.by[2] ?? 0] : [];
        if ("velocity" in o.motion) return { ...o, motion: { velocity: [...by, ...more].map((v) => fix(v / m.duration!)) } };
        return { ...o, motion: { path: o.motion.path.map((w, j) => (j === i ? { ...w, by: [...by, ...more] } : w)) } };
      }, "way");
    });

  const size = b && [b[1][0] - b[0][0], b[1][1] - b[0][1]];
  // How long the two sides of the box are on the screen.
  const apart = (p: P2, q: P2) => Math.hypot(p[0] - q[0], p[1] - q[1]);
  const [wide, deepness] = b ? [apart(see(b[0]), see([b[1][0], b[0][1]])), apart(see(b[0]), see([b[0][0], b[1][1]]))] : [0, 0];
  // The size is written under the lowest corner that is seen, where no handle is.
  const under = b && [...rect(b[0], b[1]).map((p) => see(p)), ...rect(b[0], b[1]).map((p) => see(p, foot))];
  const low = under && Math.max(...under.map((p) => p[1]));
  const lows = under && under.filter((p) => p[1] > low! - 1);
  const line = "fill-none stroke-[var(--accent)]";
  // React listens for wheels without the right to stop the page from scrolling.
  const wheel = (el: SVGSVGElement | null) => {
    const f = (e: WheelEvent) => s.pass(e);
    el?.addEventListener("wheel", f, { passive: false });
    return () => el?.removeEventListener("wheel", f);
  };
  const knob = "pointer-events-auto fill-[var(--panel)] stroke-[var(--accent)] stroke-[1.5]";
  return (
    <svg ref={wheel} className="pointer-events-none absolute inset-0 h-full w-full" data-over-map aria-hidden="true" onContextMenu={(e) => e.preventDefault()}>
      {g.x !== undefined && <polyline className={line} strokeDasharray="4 4" points={at([see([g.x, m.area[0][1]!], 0), see([g.x, m.area[1][1]!], 0)])} />}
      {g.y !== undefined && <polyline className={line} strokeDasharray="4 4" points={at([see([m.area[0][0]!, g.y], 0), see([m.area[1][0]!, g.y], 0)])} />}

      {b && (
        <>
          <polygon className={line} strokeWidth="1" strokeDasharray="3 3" points={at(rect(b[0], b[1]).map((p) => see(p)))} />
          {[-1, 0, 1].flatMap((i) =>
            [-1, 0, 1].map((j) => {
              if (!i && !j) return null;
              const p = see([b[i < 0 ? 0 : 1][0] * (i ? 1 : 0.5) + (i ? 0 : b[0][0] * 0.5), b[j < 0 ? 0 : 1][1] * (j ? 1 : 0.5) + (j ? 0 : b[0][1] * 0.5)]);
              // Handles that would lie over each other are not shown: those in the middle of a short side, and all of them
              // on a body that is small in this view. There they would take every press, and it could not be moved.
              if ((!i && wide < 36) || (!j && deepness < 36) || Math.min(wide, deepness) < 9 || Math.max(wide, deepness) < 24) return null;
              const cur = !i ? "ns-resize" : !j ? "ew-resize" : i * j > 0 ? "nesw-resize" : "nwse-resize";
              return (
                <rect key={`${i}${j}`} className={knob} style={{ cursor: cur }} x={p[0] - 4} y={p[1] - 4} width="8" height="8" onPointerDown={stretch(i, j)} />
              );
            }),
          )}
          {(() => {
            const q = see([(b[0][0] + b[1][0]) / 2, b[1][1]]);
            const c = see([(b[0][0] + b[1][0]) / 2, (b[0][1] + b[1][1]) / 2]);
            return (
              <>
                {!s.free && <path className={line} d={`M${q[0]} ${q[1] - 5}V${q[1] - 20}`} />}
                <circle className={knob} style={{ cursor: "grab" }} cx={q[0]} cy={q[1] - 25} r="5" onPointerDown={rotate} />
                {s.free && m.dim === 3 && (
                  <g
                    style={{ cursor: "ns-resize" }}
                    className="pointer-events-auto"
                    // On a small body it stands beside the round handle.
                    transform={`translate(${c[0] + (apart(q, c) < 34 ? 26 : 0)} ${c[1]})`}
                    onPointerDown={lift}
                  >
                    <path className={`${line} pointer-events-none`} d="M0 0V-20" strokeWidth="1.5" />
                    <path className="fill-[var(--accent)]" d="M-6 -20h12l-6 -9z" />
                    {/* Only the head is taken: what lies under the shaft is the body, which can be moved there. */}
                    <rect className="fill-transparent" x="-11" y="-34" width="22" height="20" />
                  </g>
                )}
                {size &&
                  (() => {
                    const words = `${num(size[0], 4)} × ${num(size[1], 4)}`;
                    // Below the body, or over its round handle where the name of an end or a number of the scale stands there.
                    const half = words.length * 3.4 + 2;
                    const spots: P2[] = [
                      [lows!.reduce((sum, p) => sum + p[0], 0) / lows!.length, low! + 20],
                      [q[0], q[1] - 40],
                    ];
                    const [x, y] = spots.find(([x, y]) => clear([x - half, y - 11, x + half, y + 3])) ?? spots[0]!;
                    return (
                      <text
                        className="fill-[var(--ink)] font-mono text-[11px]"
                        x={x}
                        y={y}
                        textAnchor="middle"
                        paintOrder="stroke"
                        stroke="var(--desk)"
                        strokeWidth="5"
                        strokeLinejoin="round"
                      >
                        {words}
                      </text>
                    );
                  })()}
              </>
            );
          })()}
        </>
      )}

      {rings.map((r, k) =>
        r.map((p, i) => {
          const q = r[(i + 1) % r.length]!;
          const go = (v: P2): P2 => see([v[0] + deepOff[0]!, v[1] + deepOff[1]!], ring ? span(m, ring)[1] : 0);
          const [a, c] = [go(p), go([(p[0] + q[0]) / 2, (p[1] + q[1]) / 2])];
          return (
            <g key={`${k} ${i}`}>
              <circle
                className="pointer-events-auto fill-[var(--accent)] opacity-55 hover:opacity-100"
                cx={c[0]}
                cy={c[1]}
                r="3"
                onPointerDown={corner(k, i + 1, true)}
              />
              <rect
                className={knob}
                style={{ cursor: "move" }}
                x={a[0] - 4.5}
                y={a[1] - 4.5}
                width="9"
                height="9"
                onPointerDown={(e) => (e.altKey && r.length > 3 ? (e.stopPropagation(), setRing(k, (x) => x.filter((_, j) => j !== i), "")) : corner(k, i)(e))}
              />
            </g>
          );
        }),
      )}

      {what === "select" &&
        keys.map((k, i) => {
          // Where the body itself is, a press is for the body.
          if (!k.t && !k.by.some((v) => v)) return null;
          const p = s.project([mid[0] + k.by[0]!, mid[1] + k.by[1]!, m.dim === 3 ? zmid + (k.by[2] ?? 0) : 0]);
          return (
            <g key={i} style={{ cursor: "move" }} className="pointer-events-auto" onPointerDown={way(i)}>
              <path d={`M${p[0]} ${p[1] - 7}l7 7-7 7-7-7z`} className="fill-[var(--blue)] stroke-[var(--panel)] stroke-[1.5]" />
              <text
                x={p[0] + 11}
                y={p[1] + 4}
                className="fill-[var(--ink)] font-mono text-[11px]"
                paintOrder="stroke"
                stroke="var(--desk)"
                strokeWidth="5"
                strokeLinejoin="round"
              >{`${num(k.t, 3)} s`}</text>
            </g>
          );
        })}

      {d?.kind === "frame" && (
        <rect
          className="fill-[var(--accent-soft)] stroke-[var(--accent)]"
          x={Math.min(d.a[0], d.b[0])}
          y={Math.min(d.a[1], d.b[1])}
          width={Math.abs(d.a[0] - d.b[0])}
          height={Math.abs(d.a[1] - d.b[1])}
        />
      )}
      {(d?.kind === "box" || d?.kind === "round") && (
        <>
          <polygon
            className="fill-[var(--accent-soft)] stroke-[var(--accent)] stroke-[1.5]"
            points={at((d.kind === "box" ? rect(d.a, d.b) : round(d.a, d.b, corners.get())).map((p) => see(p, 0)))}
          />
          <Tag p={see(d.b, 0)} text={`${num(Math.abs(d.a[0] - d.b[0]), 4)} × ${num(Math.abs(d.a[1] - d.b[1]), 4)}`} />
        </>
      )}
      {d?.kind === "polygon" && (
        <>
          <polyline
            className="fill-[var(--accent-soft)] stroke-[var(--accent)] stroke-[1.5]"
            points={at([...d.p, ...(d.to ? [d.to] : [])].map((p) => see(p, 0)))}
          />
          {d.p.map((p, i) => {
            const q = see(p, 0);
            // They only show where the corners are: a click on the first one is for the map, which closes the outline.
            return <circle key={i} className="fill-[var(--panel)] stroke-[var(--accent)] stroke-[1.5]" cx={q[0]} cy={q[1]} r={i ? 3 : 5} />;
          })}
          {d.to &&
            (() => {
              // Beside the middle of the side, where it lies on no corner; a short side has no room for it.
              const l = d.p[d.p.length - 1]!;
              const [a, b] = [see(l, 0), see(d.to, 0)];
              const [w, h] = [b[0] - a[0], b[1] - a[1]];
              const k = Math.hypot(w, h);
              if (k < 48) return null;
              // Above the side, or at its right if it is steep.
              const up = w < 0 || (w === 0 && h > 0) ? -1 : 1;
              const steep = Math.abs(h) > Math.abs(w);
              const p: P2 = [(a[0] + b[0]) / 2 + ((up * h) / k) * 10 - 14, (a[1] + b[1]) / 2 - ((up * w) / k) * 10 - 20 + (steep ? 4 : 0)];
              return <Tag p={p} middle={!steep} text={num(Math.hypot(d.to[0] - l[0], d.to[1] - l[1]), 4)} />;
            })()}
        </>
      )}
    </svg>
  );
}

const Tag = ({ p, text, middle }: { p: P2; text: string; middle?: boolean }) => (
  <text
    x={p[0] + 14}
    y={p[1] + 20}
    textAnchor={middle ? "middle" : "start"}
    className="fill-[var(--ink)] font-mono text-[11px]"
    paintOrder="stroke"
    stroke="var(--desk)"
    strokeWidth="5"
    strokeLinejoin="round"
  >
    {text}
  </text>
);
