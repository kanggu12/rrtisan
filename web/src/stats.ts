// What the comparison counts. Kept apart from the page, so that it can be tested alone.

export type Seen = { seed: number; cost: number | null };

export function quantile(v: number[], p: number): number {
  const s = v.filter(Number.isFinite).sort((a, b) => a - b);
  if (!s.length) return NaN;
  const i = p * (s.length - 1);
  const k = Math.floor(i);
  return s[k]! + (s[Math.min(k + 1, s.length - 1)]! - s[k]!) * (i - k);
}

// The share of points that `a` takes from `b` over the seeds both have run. A run with a path beats a run without one,
// and a draw gives half a point to each.
export function duel(a: Seen[], b: Seen[], once: { a: boolean; b: boolean } = { a: false, b: false }): number | null {
  const other = new Map(b.map((r) => [r.seed, r.cost]));
  // A planner without a seed has one run, which meets every run of the other.
  const pairs: [number | null, number | null][] = once.a
    ? b.map((r) => [a[0]?.cost ?? null, r.cost])
    : a.filter((r) => once.b || other.has(r.seed)).map((r) => [r.cost, once.b ? (b[0]?.cost ?? null) : other.get(r.seed)!]);
  if (!pairs.length) return null;
  let points = 0;
  for (const [x, y] of pairs) {
    if (x === null || y === null) points += x === y ? 0.5 : y === null ? 1 : 0;
    // Equal up to a millionth is a draw.
    else points += Math.abs(x - y) <= 1e-6 * Math.max(Math.abs(x), Math.abs(y)) ? 0.5 : x < y ? 1 : 0;
  }
  return points / pairs.length;
}

// Round numbers from lo to hi, about n of them and never fewer than two.
export function ticks(lo: number, hi: number, n: number, log = false): number[] {
  if (!(hi > lo)) return [lo];
  if (log) {
    const all: number[] = [];
    const wide = Math.log10(hi / lo) > 2.2;
    for (let e = Math.floor(Math.log10(lo)); 10 ** e <= hi; e++)
      for (const k of wide ? [1] : [1, 2, 5]) if (k * 10 ** e >= lo * 0.999 && k * 10 ** e <= hi * 1.001) all.push(k * 10 ** e);
    // At most as many as there is room for.
    const s = Math.ceil(all.length / n);
    return all.filter((_, i) => i % s === 0);
  }
  for (let raw = (hi - lo) / Math.max(1, n - 1); ; raw /= 2) {
    const k = 10 ** Math.floor(Math.log10(raw));
    const s = [1, 2, 2.5, 5, 10].map((m) => m * k).find((m) => m >= raw * (1 - 1e-12))!;
    const out: number[] = [];
    for (let i = Math.ceil(lo / s - 1e-9); i * s <= hi + s * 1e-9; i++) out.push(+(i * s).toPrecision(12));
    if (out.length > 1) return out;
  }
}
