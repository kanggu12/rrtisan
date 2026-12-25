// Where a path that is better than the best one can still go: the informed set of Gammell et al. (2014), and its form
// in space-time for a cost that is the action.
import type { Map } from "../engine/types";

type V = [number, number, number];
const N = 96;

// On still maps the points with a way over them that is no longer than `cost`: an ellipse around start and goal, or in
// space the body that it makes when it turns about its long axis, drawn by its outlines.
export function ellipse(m: Map, cost: number): number[][][] {
  const [a, b] = [[...m.start, 0].slice(0, 3) as V, [...m.goal, 0].slice(0, 3) as V];
  const d = b.map((x, i) => x - a[i]!) as V;
  const f = Math.hypot(...d);
  if (!(cost > f) || !(f > 0)) return [];
  const [long, wide] = [cost / 2, Math.sqrt(cost * cost - f * f) / 2];
  const mid = a.map((x, i) => (x + b[i]!) / 2) as V;
  const u = d.map((x) => x / f) as V;
  // Two directions across: one in the plane, one that rises.
  const h = Math.hypot(u[0], u[1]);
  const v: V = h > 1e-9 ? [-u[1] / h, u[0] / h, 0] : [1, 0, 0];
  const w: V = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
  const loop = (at: (c: number, s: number) => [number, number, number]) =>
    Array.from({ length: N + 1 }, (_, i) => {
      const [x, y, z] = at(Math.cos((i / N) * 2 * Math.PI), Math.sin((i / N) * 2 * Math.PI));
      return [0, 1, 2].map((k) => mid[k]! + u[k]! * x + v[k]! * y + w[k]! * z);
    });
  const flat = loop((c, s) => [long * c, wide * s, 0]);
  if (m.dim === 2) return [flat];
  const across = [-0.7, 0, 0.7].map((x) => loop((c, s) => [long * x, wide * Math.sqrt(1 - x * x) * c, wide * Math.sqrt(1 - x * x) * s]));
  return [flat, loop((c, s) => [long * c, 0, wide * s]), ...across];
}

// Among moving obstacles the ball at a time through which a path of no more action can pass. At both ends it is a point,
// so there all of them are shown together: a path of action A that takes the time T is no longer than sqrt(2 T A), and
// the balls of all times fill just the ellipse of that length.
export function balls(m: Map, cost: number, t: number): number[][][] {
  const T = m.duration!;
  return t > T * 0.01 && t < T * 0.99 ? ball(m, cost, t) : ellipse(m, Math.sqrt(2 * T * cost));
}

function ball(m: Map, cost: number, t: number): number[][][] {
  const T = m.duration!;
  const [a, b] = [[...m.start, 0].slice(0, 3) as V, [...m.goal, 0].slice(0, 3) as V];
  const least = Math.hypot(...a.map((x, i) => b[i]! - x)) ** 2 / (2 * T);
  if (!(cost > least)) return [];
  const s = Math.min(1, Math.max(0, t / T));
  const mid = a.map((x, i) => x + (b[i]! - x) * s) as V;
  const r = Math.sqrt(2 * t * Math.max(0, 1 - s) * (cost - least));
  // A ball by three circles, of which each stands across the other two.
  const loop = (i: number, k: number) =>
    Array.from({ length: N + 1 }, (_, n) => {
      const q = [...mid];
      q[i]! += r * Math.cos((n / N) * 2 * Math.PI);
      q[k]! += r * Math.sin((n / N) * 2 * Math.PI);
      return q;
    });
  return m.dim === 2 ? [loop(0, 1)] : [loop(0, 1), loop(0, 2), loop(1, 2)];
}
