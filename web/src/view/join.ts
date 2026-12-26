// Joining obstacles into one, and outlines that cross themselves.
import { ask } from "../engine/client";
import type { Map, Obstacle, P2 } from "../engine/types";
import { edit, map, picked, say } from "../state/store";
import { box, clean, plan, span, within } from "./shape";

// A place inside an outline and outside its holes: the middle of the first stretch in which a line across is inside.
export function core(o: Obstacle): P2 {
  const rings = [o.outline!, ...(o.holes ?? [])];
  const ys = [...new Set(rings.flat().map((p) => p[1]))].sort((a, b) => a - b);
  const y = (ys[0]! + ys[1]!) / 2;
  const xs = rings.flatMap((r) =>
    r.flatMap((a, i) => {
      const b = r[(i + 1) % r.length]!;
      return a[1] > y !== b[1] > y ? [a[0] + ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1])] : [];
    }),
  );
  xs.sort((a, b) => a - b);
  return [(xs[0]! + xs[1]!) / 2, y];
}

// An outline with the name, the motion and the heights that belong to it.
export const dressed = (m: Map, x: Obstacle, like: Obstacle, z: P2): Obstacle => {
  const { outline: _, holes: __, z: ___, ...rest } = like;
  return clean(m, { ...rest, ...x, ...(m.dim === 3 ? { z } : {}) });
};

// Takes obstacles out of the map and puts others in, which are then chosen.
export function swap(gone: number[], fresh: Obstacle[]) {
  const n = map.get().obstacles.length - gone.length;
  const out = new Set(gone);
  edit(
    (m) => ({ ...m, obstacles: [...m.obstacles.filter((_, i) => !out.has(i)), ...fresh] }),
    "",
    false,
    fresh.map((_, i) => n + i),
  );
}

// Whether two sides of an outline that are not neighbors meet.
export function tangled(p: P2[]): boolean {
  const n = p.length;
  const turn = (a: P2, b: P2, c: P2) => Math.sign((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]));
  for (let i = 0; i < n; i++)
    for (let j = i + 2; j < n; j++) {
      if (!i && j === n - 1) continue;
      const [a, b, c, d] = [p[i]!, p[i + 1]!, p[j]!, p[(j + 1) % n]!];
      if (turn(a, b, c) * turn(a, b, d) <= 0 && turn(c, d, a) * turn(c, d, b) <= 0) return true;
    }
  return false;
}

// The same shape from outlines that do not cross themselves. What cannot be asked stays as it was drawn.
export async function plainly(o: Obstacle): Promise<Obstacle[]> {
  if (!o.outline || !tangled(o.outline)) return [o];
  const { obstacles } = await ask<{ obstacles: Obstacle[] }>({ op: "untangle", obstacles: [{ outline: o.outline, holes: o.holes }] });
  return obstacles.map((x) => dressed(map.get(), x, o, o.z ?? [0, 0]));
}

const same = (a: Obstacle, b: Obstacle) => JSON.stringify(a.motion ?? null) === JSON.stringify(b.motion ?? null);

// Everything that one obstacle touches, and what that touches in turn: only bodies that move the same way and, on a map
// with height, reach the same heights. The engine is asked about every two whose boxes meet: they touch if they are one
// shape together.
async function reached(m: Map, first: number): Promise<number[]> {
  const on = [first];
  const boxes = m.obstacles.map((o) => box(plan(o)));
  const heights = m.obstacles.map((o) => (m.dim === 3 ? span(m, o) : ([0, 0] as P2)));
  const meet = (i: number, j: number) =>
    [0, 1].every((d) => boxes[i]![0][d]! <= boxes[j]![1][d]! && boxes[j]![0][d]! <= boxes[i]![1][d]!) &&
    heights[i]![0] <= heights[j]![1] &&
    heights[j]![0] <= heights[i]![1];
  const one = async (i: number, j: number) => {
    const { obstacles } = await ask<{ obstacles: Obstacle[] }>({ op: "union", obstacles: [m.obstacles[i]!, m.obstacles[j]!] });
    return obstacles.length === 1;
  };
  // The list grows while it is gone through.
  for (let k = 0; k < on.length; k++) {
    const i = on[k]!;
    const near = m.obstacles.flatMap((o, j) => (o.outline && !on.includes(j) && same(o, m.obstacles[first]!) && meet(i, j) ? [j] : []));
    const yes = await Promise.all(near.map((j) => one(i, j)));
    on.push(...near.filter((_, n) => yes[n]));
  }
  return on;
}

// Whether a joined shape has come from this obstacle too.
const holds = (x: Obstacle, o: Obstacle) => within(x.outline!, core(o)) && !(x.holes ?? []).some((h) => within(h, core(o)));

// Bodies that meet become one, from the lowest lower end to the highest upper end; of several that are chosen, those
// that meet none stay. One that is chosen alone takes in all that it touches.
export async function join() {
  const m = map.get();
  const alone = picked.get().length === 1;
  const on = alone ? await reached(m, picked.get()[0]!) : picked.get();
  const { obstacles } = await ask<{ obstacles: Obstacle[] }>({ op: "union", obstacles: on.map((i) => m.obstacles[i]!) });
  const [gone, fresh]: [number[], Obstacle[]] = [[], []];
  for (const x of obstacles) {
    const of = on.filter((i) => holds(x, m.obstacles[i]!));
    const parts = of.map((i) => m.obstacles[i]!);
    if (parts.length < 2) continue;
    if (!parts.every((p) => same(p, parts[0]!))) return say("Obstacles that move differently cannot be joined.", true);
    const z = parts.map((p) => span(m, p));
    gone.push(...of);
    fresh.push(dressed(m, x, parts.find((p) => p.name) ?? parts[0]!, [Math.min(...z.map((q) => q[0])), Math.max(...z.map((q) => q[1]))]));
  }
  // The map may have changed while the engine was asked.
  if (map.get() !== m) return;
  if (!gone.length) return alone ? say("This obstacle touches no other one.") : say("These obstacles do not meet, so there is nothing to join.");
  swap(gone, fresh);
}
