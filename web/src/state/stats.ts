// What the comparison counts. Kept apart from the page, so that it can be tested alone.

export type Seen = { seed: number; cost: number | null };

// The least and the greatest of any number of values: `Math.min(...v)` fails with a hundred thousand of them.
export const least = (v: number[]) => v.reduce((a, b) => (b < a ? b : a), Infinity);
export const most = (v: number[]) => v.reduce((a, b) => (b > a ? b : a), -Infinity);

export function quantile(v: number[], p: number): number {
  const s = v.filter(Number.isFinite).sort((a, b) => a - b);
  if (!s.length) return NaN;
  const i = p * (s.length - 1);
  const k = Math.floor(i);
  return s[k]! + (s[Math.min(k + 1, s.length - 1)]! - s[k]!) * (i - k);
}

export const average = (v: number[]) => v.reduce((a, b) => a + b, 0) / v.length;

// The share of points that `a` takes from `b` over the seeds both have run. A run with a path beats a run without one,
// and a draw gives half a point to each. A seed on which neither has a path says nothing about them.
export function duel(a: Seen[], b: Seen[], once: { a: boolean; b: boolean } = { a: false, b: false }): number | null {
  const other = new Map(b.map((r) => [r.seed, r.cost]));
  // A planner without a seed has one run, which meets every run of the other.
  const all: [number | null, number | null][] = once.a
    ? b.map((r) => [a[0]?.cost ?? null, r.cost])
    : a.filter((r) => once.b || other.has(r.seed)).map((r) => [r.cost, once.b ? (b[0]?.cost ?? null) : other.get(r.seed)!]);
  const pairs = all.filter(([x, y]) => x !== null || y !== null);
  if (!pairs.length) return null;
  let points = 0;
  for (const [x, y] of pairs) {
    if (x === null || y === null) points += y === null ? 1 : 0;
    // Equal up to a millionth is a draw.
    else points += Math.abs(x - y) <= 1e-6 * Math.max(Math.abs(x), Math.abs(y)) ? 0.5 : x < y ? 1 : 0;
  }
  return points / pairs.length;
}

// Values that differ by no more than the rounding of a sum are one value: no axis could tell them apart.
export const apart = (lo: number, hi: number) => hi - lo > 1e-9 * Math.max(Math.abs(lo), Math.abs(hi));

// Round numbers from lo to hi, about n of them and never fewer than two.
export function ticks(lo: number, hi: number, n: number, log = false): number[] {
  if (!apart(lo, hi)) return [lo];
  if (log && lo > 0) {
    // The finest steps that have room, each of them even: 1, 2, 5, 10, or 1, 3, 10, or every power of ten, or every so many.
    const room = Math.log10(hi / lo) / n;
    const few = Math.max(1, Math.ceil(room));
    for (const [least, ks, s] of [
      [0.3, [1, 2, 5], 1],
      [0.47, [1, 3], 1],
      [few, [1], few],
      [Infinity, [1, 3], 1],
      [Infinity, [1, 2, 5], 1],
    ] as [number, number[], number][]) {
      if (room > least) continue;
      const all: number[] = [];
      for (let e = Math.ceil(Math.floor(Math.log10(lo)) / s) * s; 10 ** e <= hi * 1.001; e += s)
        for (const k of ks) if (k * 10 ** e >= lo * 0.999 && k * 10 ** e <= hi * 1.001) all.push(+(k * 10 ** e).toPrecision(12));
      if (all.length > 1) return all;
    }
    // Less than a step of such an axis: there it is as good as an even one.
  }
  for (let raw = (hi - lo) / Math.max(1, n - 1); ; raw /= 2) {
    const k = 10 ** Math.floor(Math.log10(raw));
    const s = [1, 2, 2.5, 5, 10].map((m) => m * k).find((m) => m >= raw * (1 - 1e-12))!;
    const out: number[] = [];
    for (let i = Math.ceil(lo / s - 1e-9); i * s <= hi + s * 1e-9; i++) out.push(+(i * s).toPrecision(12));
    if (out.length > 1) return out;
  }
}

// The numbers at an axis: as many digits as tell neighbors apart, and thousands as K where nothing is lost by it.
export function labels(v: number[], log = false): string[] {
  const say = (x: number, d: number, all: boolean) => x.toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: all ? d : 0 });
  if (log)
    return v.map((x) => (x >= 10_000 && x % 100 === 0 ? `${say(x / 1000, 1, false)}K` : say(x, Math.max(0, 3 - Math.floor(Math.log10(x) + 1e-9)), false)));
  const step = Math.min(...v.slice(1).map((x, i) => Math.abs(x - v[i]!)), Infinity);
  const k = Math.max(...v.map(Math.abs)) >= 10_000 && step >= 100 ? 1000 : 1;
  const near = Number.isFinite(step) ? step / k / 1000 : Math.abs(v[0] ?? 1) / 1000;
  let d = 0;
  while (d < 12 && v.some((x) => Math.abs(x / k - +(x / k).toFixed(d)) > near)) d++;
  return v.map((x) => (x === 0 ? "0" : say(x / k, d, true) + (k > 1 ? "K" : "")));
}

// A value read off an axis from lo to hi, to about a thousandth of what the axis covers.
export function reading(x: number, lo: number, hi: number, log = false): string {
  const size = log ? Math.abs(x) : hi - lo;
  const d = size > 0 ? Math.min(12, Math.max(0, (log ? 3 : 2) - Math.floor(Math.log10(size)))) : 3;
  // Nothing has no sign.
  return x.toLocaleString("en-US", { maximumFractionDigits: d }).replace(/^-(?=0$)/, "");
}

// More points than pixels: of each column the first, the lowest, the highest and the last, so that no peak is lost.
export function thin(p: [number, number][], wide = 1): [number, number][] {
  const out: [number, number][] = [];
  for (let i = 0; i < p.length;) {
    const col = Math.floor(p[i]![0] / wide);
    let [lo, hi, j] = [i, i, i];
    while (j + 1 < p.length && Math.floor(p[j + 1]![0] / wide) === col) {
      j++;
      if (p[j]![1] < p[lo]![1]) lo = j;
      if (p[j]![1] > p[hi]![1]) hi = j;
    }
    for (const k of new Set([i, Math.min(lo, hi), Math.max(lo, hi), j])) out.push(p[k]!);
    i = j + 1;
  }
  return out;
}

// The rings around everything in a grid that is at least a level: as SVG paths take them, to be filled by the rule "evenodd". `v` has a row
// for each y; the points come in steps of the grid. Outside of the grid everything counts as lower, so every ring is closed.
export function rings(v: number[][], level: number): [number, number][][] {
  const [h, w] = [v.length, v[0]?.length ?? 0];
  const at = (x: number, y: number) => (x < 0 || y < 0 || x >= w || y >= h ? -Infinity : v[y]![x]!);
  // Where the level is crossed between two neighbors. At the border that is the border itself.
  const between = (x0: number, y0: number, x1: number, y1: number): [number, number] => {
    const [a, b] = [at(x0, y0), at(x1, y1)];
    const k = a === -Infinity ? 1 : b === -Infinity ? 0 : (level - a) / (b - a);
    return [x0 + (x1 - x0) * k, y0 + (y1 - y0) * k];
  };
  // Every square of four neighbors has up to two pieces, from one of its sides to another, with the higher part on their left.
  const next = new Map<string, { to: string; p: [number, number] }[]>();
  for (let y = -1; y < h; y++)
    for (let x = -1; x < w; x++) {
      const on = [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)].map((q) => q >= level);
      const n = on.filter(Boolean).length;
      if (n === 0 || n === 4) continue;
      // The sides: below, right, above, left. Each has a name of its own, which the square beside it knows as well.
      const side = [
        { id: `h${x},${y}`, p: () => between(x, y, x + 1, y) },
        { id: `v${x + 1},${y}`, p: () => between(x + 1, y, x + 1, y + 1) },
        { id: `h${x},${y + 1}`, p: () => between(x, y + 1, x + 1, y + 1) },
        { id: `v${x},${y}`, p: () => between(x, y, x, y + 1) },
      ];
      for (let k = 0; k < 4; k++) {
        // A piece begins where, going around the square, the higher part ends.
        if (!on[k] || on[(k + 1) % 4]) continue;
        let j = (k + 1) % 4;
        while (!on[(j + 1) % 4]) j = (j + 1) % 4;
        const a = side[k]!;
        next.set(a.id, [...(next.get(a.id) ?? []), { to: side[j]!.id, p: a.p() }]);
      }
    }
  const out: [number, number][][] = [];
  for (const first of next.keys()) {
    const ring: [number, number][] = [];
    for (let id = first, q = next.get(id)?.pop(); q; q = next.get(id)?.pop()) {
      ring.push(q.p);
      id = q.to;
    }
    if (ring.length > 2) out.push(ring);
  }
  return out;
}

// ---- the forms of curves

type Point = [number, number];

// A smooth line through all points that goes nowhere beyond them: between two of them it only rises or only falls, so what
// is seen between two measured values is never higher or lower than both. The slopes are those of Steffen (1990).
export function smooth(p: Point[]): string {
  const at = (q: number[]) => q.map((v) => v.toFixed(1)).join(" ");
  if (p.length < 3) return p.map((q, i) => `${i ? "L" : "M"}${at(q)}`).join("");
  const h = p.slice(1).map((q, i) => q[0] - p[i]![0]);
  const s = p.slice(1).map((q, i) => (h[i] ? (q[1] - p[i]![1]) / h[i]! : 0));
  const inner = s.slice(1).map((b, i) => {
    const a = s[i]!;
    const mean = (a * h[i + 1]! + b * h[i]!) / (h[i]! + h[i + 1]! || 1);
    return (Math.sign(a) + Math.sign(b)) * Math.min(Math.abs(a), Math.abs(b), Math.abs(mean) / 2);
  });
  // The first and the last piece end as they come.
  const n = s.length;
  const m = [(3 * s[0]! - inner[0]!) / 2, ...inner, (3 * s[n - 1]! - inner[n - 2]!) / 2];
  // Not further than to where they would turn around.
  for (const [i, k] of [
    [0, 0],
    [n, n - 1],
  ] as const)
    m[i] = m[i]! * s[k]! <= 0 ? 0 : Math.sign(s[k]!) * Math.min(Math.abs(m[i]!), 3 * Math.abs(s[k]!));
  return `M${at(p[0]!)}${s
    .map((_, i) => {
      const [[x0, y0], [x1, y1]] = [p[i]!, p[i + 1]!];
      const d = h[i]! / 3;
      return `C${at([x0 + d, y0 + m[i]! * d, x1 - d, y1 - m[i + 1]! * d, x1, y1])}`;
    })
    .join("")}`;
}

// How densely values lie along a line: places and heights from 0 to 1, every `step` from the first to the last that has any.
// The width of the bell around each value is that of Silverman, but never less than `least_` nor more than `most_`.
export function density(v: number[], [least_, most_]: [number, number], step = 2): Point[] {
  if (!v.length) return [];
  const n = v.length;
  const mean = average(v);
  const sd = Math.sqrt(v.reduce((a, x) => a + (x - mean) ** 2, 0) / Math.max(1, n - 1));
  const iqr = (quantile(v, 0.75) - quantile(v, 0.25)) / 1.34;
  const wide = Math.min(most_, Math.max(least_, 0.9 * (iqr > 0 ? Math.min(sd, iqr) : sd) * n ** -0.2));
  const [from, to] = [least(v) - 3 * wide, most(v) + 3 * wide];
  const count = Math.max(2, Math.ceil((to - from) / step));
  // Thousands of values are counted in the steps first.
  const cells = new Float64Array(count + 1);
  for (const x of v) cells[Math.round(((x - from) / (to - from)) * count)]!++;
  const reach = Math.ceil((3 * wide) / ((to - from) / count));
  const high = Array.from(cells, (_, i) => {
    let sum = 0;
    for (let k = Math.max(0, i - reach); k <= Math.min(count, i + reach); k++)
      if (cells[k]) sum += cells[k]! * Math.exp(-0.5 * (((k - i) * (to - from)) / count / wide) ** 2);
    return sum;
  });
  const top = most(high);
  return high.map((q, i) => [from + ((to - from) * i) / count, q / top]);
}

// Where words stand that belong to heights: in the same order, each as near to its own as the others allow that are `gap` away.
export function spaced(want: number[], gap: number, lo: number, hi: number): number[] {
  // Without the gaps it is the question for the nearest heights that do not fall.
  const all: { sum: number; n: number }[] = [];
  want.forEach((w, i) => {
    all.push({ sum: w - i * gap, n: 1 });
    while (all.length > 1 && all.at(-2)!.sum / all.at(-2)!.n > all.at(-1)!.sum / all.at(-1)!.n) {
      const last = all.pop()!;
      all.at(-1)!.sum += last.sum;
      all.at(-1)!.n += last.n;
    }
  });
  const end = Math.max(lo, hi - (want.length - 1) * gap);
  return all.flatMap((b) => Array<number>(b.n).fill(Math.min(end, Math.max(lo, b.sum / b.n)))).map((y, i) => y + i * gap);
}
