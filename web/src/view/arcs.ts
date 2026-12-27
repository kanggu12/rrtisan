// The arcs of a vehicle that needs room to turn, as crates/engine/src/rewire/arcs.rs has them. The record of a search has only the
// corners of its paths, and they are drawn as the vehicle would fly them.
import type { Turn } from "../engine/types";
import type { Way } from "./stage";

const minus = (a: ArrayLike<number>, b: ArrayLike<number>) => [0, 1, 2].map((k) => (a[k] ?? 0) - (b[k] ?? 0));
const size = (a: number[]) => Math.hypot(...a);

// The way along the arcs, and the places in the middle of them, which stand for the corners.
export function rounded(p: Way, turn?: Turn): { way: Way; bends: Way } {
  const bends: Way = p.slice(1, -1);
  if (!turn || p.length < 3) return { way: p, bends };
  // What every side is, and what the arcs at its two ends take of it.
  const side = p.slice(1).map((b, i) => ("radius" in turn ? size(minus(b, p[i]!)) : b[3]! - p[i]![3]!));
  const takes = p.map((b, i) => (i > 0 && i < p.length - 1 ? half(minus(b, p[i - 1]!), minus(p[i + 1]!, b), side[i - 1]!, side[i]!, turn) : 0));
  // A finished path has room for all of its arcs, and they are drawn as they are. Those of one from the middle of the search may need
  // more than there is, and get smaller until they fit.
  const fits = side.map((l, i) => Math.min(1, l / (takes[i]! + takes[i + 1]! || 1)));
  const way: Way = [p[0]!];
  for (let i = 1; i < p.length - 1; i++) {
    const [a, b, c] = [p[i - 1]!, p[i]!, p[i + 1]!];
    const [into, from] = [minus(b, a), minus(c, b)];
    // Without an angle there is nothing to round, and one that turns back on the spot has no arc.
    const off = takes[i]! === Infinity ? 0 : takes[i]! * Math.min(fits[i - 1]!, fits[i]!);
    const arc = off > 1e-9 ? ("radius" in turn ? circle(b, into, from, off) : parabola(b, into, from, side[i - 1]!, side[i]!, off)) : null;
    if (!arc) way.push(b);
    else {
      way.push(...arc);
      bends[i - 1] = arc[arc.length >> 1]!;
    }
  }
  way.push(p[p.length - 1]!);
  return { way, bends };
}

// How much of each side an arc takes: a length, or a time where obstacles move.
function half(into: number[], from: number[], l: number, m: number, turn: Turn): number {
  if (!(l > 0 && m > 0)) return 0;
  const [u, v] = [into.map((x) => x / l), from.map((x) => x / m)];
  if ("accel" in turn) return size(minus(v, u)) / turn.accel / 2;
  const sum = size(u.map((x, k) => x + v[k]!));
  return sum < 1e-6 ? Infinity : (turn.radius * size(minus(v, u))) / sum;
}

// How many pieces an arc has: an even number, so that one of its points is the middle.
const pieces = (angle: number) => 2 * Math.min(24, Math.max(2, Math.ceil(angle / 0.12)));

// Part of a circle that touches both lines, `off` away from the corner.
function circle(b: ArrayLike<number>, into: number[], from: number[], off: number): number[][] | null {
  const [u, v] = [into.map((x) => x / size(into)), from.map((x) => x / size(from))];
  const [jump, sum] = [minus(v, u), u.map((x, k) => x + v[k]!)];
  const half = Math.atan2(size(jump), size(sum));
  if (half < 1e-6) return null;
  const r = off / Math.tan(half);
  // From the middle of the circle to where the arc begins, and across it.
  const side = jump.map((x) => x / size(jump));
  const o = side.map((x, k) => (b[k] ?? 0) + (x * r) / Math.cos(half));
  const along = sum.map((x) => x / size(sum));
  const n = pieces(2 * half);
  return Array.from({ length: n + 1 }, (_, i) => {
    const w = half * ((2 * i) / n - 1);
    return [...o.map((x, k) => x + r * (along[k]! * Math.sin(w) - side[k]! * Math.cos(w))), b[3] ?? 0];
  });
}

// The velocity changes evenly from that of one line to that of the next, from `half` before the corner until as much after it.
function parabola(b: ArrayLike<number>, into: number[], from: number[], r: number, s: number, half: number): number[][] {
  const [u, v] = [into.map((x) => x / r), from.map((x) => x / s)];
  const jump = minus(v, u);
  const n = pieces(Math.atan2(size(jump), Math.max(size(u), size(v))) * 2);
  return Array.from({ length: n + 1 }, (_, i) => {
    const t = half * ((2 * i) / n - 1);
    // Along the first line until the corner and along the second one after it, moved by what the even change is ahead of it.
    const on = t < 0 ? u : v;
    const more = (half - Math.abs(t)) ** 2 / (4 * half);
    return [...on.map((x, k) => (b[k] ?? 0) + x * t + jump[k]! * more), b[3]! + t];
  });
}
