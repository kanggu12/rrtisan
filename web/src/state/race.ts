// The clock of a race. Kept apart from the page, so that it can be tested alone.
//
// A record of a run slows the run down, so its own clock cannot be used. The run is therefore timed without a record,
// and the record is laid over those times: at every improvement and at the end both runs stand at the same point, and
// between two such points the record tells how the time was spread.
import type { Run, Trace } from "../engine/types";

// A moment of the record, the milliseconds until then and the samples until then.
export type Tick = [moment: number, ms: number, samples: number];
export type By = "ms" | "samples";

export function clocked(t: Pick<Trace, "clocked" | "moments" | "paths">, gains: { ms: number }[], total: number): Tick[] {
  const raw: Tick[] = [[0, 0, 0]];
  for (let i = 0; i + 2 < t.clocked.length; i += 3) raw.push([t.clocked[i]!, t.clocked[i + 1]!, t.clocked[i + 2]!]);
  const last = raw[raw.length - 1]!;
  if (last[0] < t.moments) raw.push([t.moments, last[1], last[2]]);
  const whole = Math.max(total, 0);
  // Where both runs stand at the same point. Without one gain for each best path only the end is known to be one.
  const best = t.paths.filter((p) => p[4] === 0);
  const pins: [number, number][] = [[0, 0]];
  if (best.length === gains.length) best.forEach((p, i) => pins.push([p[2], Math.max(pins[pins.length - 1]![1], gains[i]!.ms)]));
  pins.push([t.moments, Math.max(total, pins[pins.length - 1]![1])]);
  // The last mark at a moment says when the work of that moment was done.
  const own = (m: number) => {
    let k = 0;
    while (k + 1 < raw.length && raw[k + 1]![0] <= m) k++;
    return raw[k]![1];
  };
  const out: Tick[] = [];
  let k = 0;
  for (const [m, ms, s] of raw) {
    while (k + 2 < pins.length && pins[k + 1]![0] < m) k++;
    const [a, b] = [pins[k]!, pins[k + 1]!];
    const [from, to] = [own(a[0]), own(b[0])];
    const part = to > from ? Math.min(1, Math.max(0, (ms - from) / (to - from))) : 1;
    const v = m <= a[0] ? a[1] : a[1] + (b[1] - a[1]) * part;
    // Time does not run backwards, whatever the rounding says.
    out.push([m, Math.max(out[out.length - 1]?.[1] ?? 0, v), s]);
  }
  // A planner that leaves no marks has worked all the same.
  if (out[out.length - 1]![1] < whole) out.push([t.moments, whole, last[2]]);
  return out;
}

// One run out of several with equal settings, with the mean times of those that were neither fast nor slow.
export function middling<R extends Pick<Run, "gains" | "counts">>(all: R[]): R {
  const by = [...all].sort((a, b) => a.counts.plan_ms + a.counts.post_ms - b.counts.plan_ms - b.counts.post_ms);
  const n = by.length;
  const cut = Math.floor(n / 4);
  // A limit of time ends runs at different points; those with other paths than the middle one do not count.
  const one = by[n >> 1]!;
  const like = by.slice(cut, n - cut).filter((r) => r.gains.length === one.gains.length && r.counts.samples === one.counts.samples);
  const mean = (f: (r: R) => number) => like.reduce((s, r) => s + f(r), 0) / like.length;
  const gains = one.gains.map((g, i) => ({ ...g, ms: mean((r) => r.gains[i]!.ms) }));
  return {
    ...one,
    gains,
    counts: { ...one.counts, plan_ms: mean((r) => r.counts.plan_ms), post_ms: mean((r) => r.counts.post_ms), first_ms: gains[0]?.ms ?? null },
  };
}

// The moment that a run has reached by a time or a number of samples; Infinity when it has ended by then.
export function reached(c: Tick[], x: number, by: By): number {
  const d = by === "ms" ? 1 : 2;
  const end = c[c.length - 1]!;
  if (x >= end[d]) return Infinity;
  let [lo, hi] = [0, c.length - 1];
  // The last tick that is not later than x.
  while (lo < hi) {
    const m = (lo + hi + 1) >> 1;
    if (c[m]![d] <= x) lo = m;
    else hi = m - 1;
  }
  const [a, b] = [c[lo]!, c[lo + 1] ?? end];
  const part = b[d] > a[d] ? Math.max(0, (x - a[d]) / (b[d] - a[d])) : 0;
  return Math.floor(a[0] + (b[0] - a[0]) * part);
}

// The path a run had at a moment: its place among the paths of the record. A path that is being pulled tight belongs to
// the picture until it is done.
export function latest(paths: Trace["paths"], at: number): { best: number; shown: number } {
  let [best, shown] = [-1, -1];
  for (let i = 0; i < paths.length && paths[i]![2] <= at; i++) {
    if (paths[i]![4] === 0) best = shown = i;
    else if (paths[i]![4] === 2) shown = i;
  }
  return { best, shown };
}

// The bar of a race is logarithmic: one planner is done before another has begun. This is its span.
export function lapOf(all: { first: number | null; end: number }[]): [number, number] {
  const to = Math.max(1e-3, ...all.map((r) => r.end));
  const from = Math.min(to / 10, ...all.map((r) => (r.first ?? r.end) / 4).filter((x) => x > 0));
  return [Math.max(1e-3, to / 1e6, from), to];
}
export const placed = ([a, b]: [number, number], x: number) => (x <= a ? 0 : Math.min(1, Math.log(x / a) / Math.log(b / a)));
export const timed = ([a, b]: [number, number], p: number) => (p <= 0 ? 0 : p >= 1 ? b : a * (b / a) ** p);

// Columns of equal boxes in which a map of this shape is drawn largest. `lost` is what a box spends on its words.
export function columns(n: number, w: number, h: number, shape: number, gap: number, lost: number): number {
  let [best, most] = [1, -1];
  for (let c = 1; c <= n; c++) {
    const r = Math.ceil(n / c);
    const size = Math.min((w - gap * (c - 1)) / c, ((h - gap * (r - 1)) / r - lost) * shape);
    if (size > most + 1e-9) [best, most] = [c, size];
  }
  return best;
}
