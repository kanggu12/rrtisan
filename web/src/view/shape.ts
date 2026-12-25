// Bodies of a map as meshes, and small sums about outlines.
import * as THREE from "three";
import { ConvexGeometry } from "three/examples/jsm/geometries/ConvexGeometry.js";
import type { Map, Motion, Obstacle, P2 } from "../engine/types";

export const side = (m: Map) => Math.max(m.area[1][0] - m.area[0][0], m.area[1][1] - m.area[0][1]);
export const floor = (m: Map) => (m.dim === 3 ? m.area[0][2]! : 0);
export const moving = (m: Map) => (m.duration ?? 0) > 0;

// From and to which height a body stands. In a flat map it gets a little, so that it has a shadow.
export function span(m: Map, o: Obstacle): P2 {
  if (o.points?.length) {
    const z = o.points.map((p) => p[2]);
    return [Math.min(...z), Math.max(...z)];
  }
  return m.dim === 2 ? [0, side(m) * 0.022] : (o.z ?? [m.area[0][2]!, m.area[1][2]!]);
}

// Where the body has moved to at a time, as Obstacle::offset does.
export function offset(motion: Motion | undefined, t: number): [number, number, number] {
  if (!motion) return [0, 0, 0];
  if ("velocity" in motion) return [motion.velocity[0]! * t, motion.velocity[1]! * t, (motion.velocity[2] ?? 0) * t];
  const k = motion.path;
  const at = (b: number[]): [number, number, number] => [b[0]!, b[1]!, b[2] ?? 0];
  if (t <= k[0]!.t) return at(k[0]!.by);
  for (let i = 1; i < k.length; i++) {
    const [a, b] = [k[i - 1]!, k[i]!];
    if (t <= b.t) {
      const s = (t - a.t) / (b.t - a.t);
      return at([0, 1, 2].map((d) => (a.by[d] ?? 0) + s * ((b.by[d] ?? 0) - (a.by[d] ?? 0))));
    }
  }
  return at(k[k.length - 1]!.by);
}

export function body(m: Map, o: Obstacle): THREE.BufferGeometry | null {
  if (o.points?.length) {
    try {
      return new ConvexGeometry(o.points.map((p) => new THREE.Vector3(...p)));
    } catch {
      return null;
    }
  }
  if (!o.outline || o.outline.length < 3) return null;
  const s = new THREE.Shape(o.outline.map((p) => new THREE.Vector2(...p)));
  s.holes = (o.holes ?? []).map((h) => new THREE.Path(h.map((p) => new THREE.Vector2(...p))));
  const [z0, z1] = span(m, o);
  const g = new THREE.ExtrudeGeometry(s, { depth: z1 - z0, bevelEnabled: false });
  g.translate(0, 0, z0);
  return g;
}

// Where the light comes from, seen from above: a unit vector toward it.
export const LAMP: P2 = [-0.853, 0.522];

// The edges of a body as lines, with how much each of them faces the light, from 0 to 1. For a body with an outline
// they are its rings and the corners between its walls; flat corners of a round wall are none.
export function edges(m: Map, o: Obstacle, g: THREE.BufferGeometry): { ends: Float32Array; life: Float32Array } {
  const ends: number[] = [];
  const life: number[] = [];
  const line = (a: number[], b: number[], face: number) => (ends.push(...a, 0, ...b, 0), life.push(0, 2e9, face));
  if (o.outline) {
    const [z0, z1] = span(m, o);
    [o.outline, ...(o.holes ?? [])].forEach((r, k) => {
      // The normal points away from the body: outward from an outline, inward from a hole.
      const turn = Math.sign(area(r)) * (k ? -1 : 1);
      const n = r.length;
      const faces = r.map((p, i) => {
        const q = r[(i + 1) % n]!;
        const [x, y] = [(q[1] - p[1]) * turn, (p[0] - q[0]) * turn];
        const l = Math.hypot(x, y) || 1;
        return [x / l, y / l] as P2;
      });
      const light = (f: P2) => 0.5 + 0.5 * (f[0] * LAMP[0] + f[1] * LAMP[1]);
      r.forEach((p, i) => {
        const q = r[(i + 1) % n]!;
        const f = faces[i]!;
        const was = faces[(i + n - 1) % n]!;
        line([...p, z1], [...q, z1], light(f));
        if (m.dim === 3 && z0 > floor(m)) line([...p, z0], [...q, z0], 0.2);
        // A turn of more than 24 degrees is a corner.
        if (f[0] * was[0] + f[1] * was[1] < 0.914) line([...p, z0], [...p, z1], 0.6 * Math.max(light(f), light(was)));
      });
    });
  } else {
    const e = new THREE.EdgesGeometry(g, 24);
    const p = e.getAttribute("position");
    const at = (i: number) => [p.getX(i), p.getY(i), p.getZ(i)];
    for (let i = 0; i < p.count; i += 2) line(at(i), at(i + 1), 0.45);
    e.dispose();
  }
  return { ends: new Float32Array(ends), life: new Float32Array(life) };
}

export function box(p: P2[]): [P2, P2] {
  let [a, b, c, d] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const [x, y] of p) [a, b, c, d] = [Math.min(a, x), Math.min(b, y), Math.max(c, x), Math.max(d, y)];
  return [
    [a, b],
    [c, d],
  ];
}

// The points of an obstacle as seen from above.
export const plan = (o: Obstacle): P2[] => o.outline ?? (o.points ?? []).map((p) => [p[0], p[1]] as P2);

export function area(p: P2[]): number {
  let s = 0;
  for (let i = 0, j = p.length - 1; i < p.length; j = i++) s += p[j]![0] * p[i]![1] - p[i]![0] * p[j]![1];
  return s / 2;
}

export function within(p: P2[], q: P2): boolean {
  let r = false;
  for (let i = 0, j = p.length - 1; i < p.length; j = i++) {
    const [a, b] = [p[i]!, p[j]!];
    if (a[1] > q[1] !== b[1] > q[1] && q[0] < ((b[0] - a[0]) * (q[1] - a[1])) / (b[1] - a[1]) + a[0]) r = !r;
  }
  return r;
}

// Applies a change to every point of an obstacle.
export function warp(o: Obstacle, f: (p: P2) => P2): Obstacle {
  const n = { ...o };
  if (o.outline) n.outline = o.outline.map(f);
  if (o.holes) n.holes = o.holes.map((h) => h.map(f));
  if (o.points) n.points = o.points.map((p) => [...f([p[0], p[1]]), p[2]] as [number, number, number]);
  return n;
}

// Corners from as many decimals as the map needs: a millionth of its size.
const decimals = (size: number) => Math.min(12, Math.max(0, 5 - Math.floor(Math.log10(size))));
const rounded = (k: number) => (x: number) => Math.round(x * k) / k;
export const tidy = (m: Map): ((x: number) => number) => rounded(10 ** decimals(side(m)));

// A body that is small for its map needs more of them, or its corners would fall together.
export const clean = (m: Map, o: Obstacle): Obstacle => {
  const [a, b] = box(plan(o));
  const least = Math.min(b[0] - a[0], b[1] - a[1]);
  const r = rounded(10 ** Math.max(decimals(side(m)), least > 0 ? decimals(least) - 1 : 0));
  return warp(o, (p) => [r(p[0]), r(p[1])]);
};

// Where a path is at a time, for paths with times and for the flight record.
export function along(p: number[][], time: number, t: (q: number[]) => number): [number[], number[], number] {
  let [i, j] = [0, p.length - 1];
  while (j - i > 1) {
    const k = (i + j) >> 1;
    if (t(p[k]!) <= time) i = k;
    else j = k;
  }
  const [a, b] = [p[i]!, p[j]!];
  const d = t(b) - t(a);
  return [a, b, d > 0 ? Math.min(1, Math.max(0, (time - t(a)) / d)) : 0];
}

// How fast the vehicle of a flight record (t, place, velocity, ...) is at a time.
export function pace(track: number[][], time: number): number {
  const [a, b, s] = along(track, time, (q) => q[0]!);
  return Math.hypot(...[4, 5, 6].map((d) => a[d]! + s * (b[d]! - a[d]!)));
}
