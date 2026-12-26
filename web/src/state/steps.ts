// What each step of a search did, read from its record: the same as `rrtisan run --steps` tells.
import type { Trace } from "../engine/types";

export type Step = {
  // The first of the points that were drawn, and how many there were.
  sample: Float32Array | null;
  samples: number;
  tested: number;
  blocked: number;
  // Branches to new nodes, those that a node got in place of another one, and those that went for good.
  grown: number;
  rewired: number;
  gone: number;
  // Costs of a new best path, of a path to choose from, and of one that is being pulled tight; none is null.
  best: number | null;
  candidate: number | null;
  tight: number | null;
};
// The steps at which something of a kind happened.
export type Events = { paths: number[]; rewired: number[]; again: number[] };

const GRAPH = 2;

// The first place in a rising list whose value is not below x.
function from(v: ArrayLike<number>, x: number, wide = 1): number {
  let [lo, hi] = [0, v.length / wide];
  while (lo < hi) {
    const k = (lo + hi) >> 1;
    if (v[k * wide]! < x) lo = k + 1;
    else hi = k;
  }
  return lo;
}

export class Steps {
  readonly events: Events = { paths: [], rewired: [], again: [] };
  // The branches in the order in which they went, and where each step begins among them.
  private order: Uint32Array;
  private start: Uint32Array;
  private t: Trace;

  constructor(t: Trace) {
    this.t = t;
    const n = t.moments + 1;
    const [links, life] = [t.life.length / 3, t.life];
    const at = (i: number) => life[i * 3 + 1]!;
    this.start = new Uint32Array(n + 1);
    // How many branches there are that a new beginning would take away, as they come and go.
    const [born, died] = [new Int32Array(n), new Int32Array(n)];
    for (let i = 0; i < links; i++) {
      const own = life[i * 3 + 2] !== GRAPH;
      if (own && life[i * 3]! < n) born[life[i * 3]!]!++;
      if (at(i) >= n) continue;
      this.start[at(i) + 1]!++;
      if (own) died[at(i)]!++;
    }
    for (let k = 0; k < n; k++) this.start[k + 1]! += this.start[k]!;
    this.order = new Uint32Array(this.start[n]!);
    const next = this.start.slice();
    for (let i = 0; i < links; i++) if (at(i) < n) this.order[next[at(i)]!++] = i;
    let alive = 0;
    for (let k = 0; k < n; k++) {
      const [a, b] = this.born(k);
      const went = this.start[k + 1]! - this.start[k]!;
      if (went) {
        const [rewired, gone] = this.fate(k, a, b);
        if (rewired) this.events.rewired.push(k);
        if (died[k]! > 0 && died[k] === alive && gone) this.events.again.push(k);
      }
      alive += born[k]! - died[k]!;
    }
    for (const p of t.paths) if (p[4] === 0) this.events.paths.push(p[2]);
  }

  // The branches that appeared in a step: they lie in the record as they came.
  private born(k: number): [number, number] {
    return [from(this.t.life, k, 3), from(this.t.life, k + 1, 3)];
  }

  // Of the branches that went in a step: how many nodes hang from another one now, and how many are gone.
  private fate(k: number, a: number, b: number): [number, number] {
    const [i, j] = [this.start[k]!, this.start[k + 1]!];
    if (a === b || i === j) return [0, j - i];
    const e = this.t.ends;
    const node = (l: number) => `${e[l * 8 + 4]},${e[l * 8 + 5]},${e[l * 8 + 6]},${e[l * 8 + 7]}`;
    const now = new Set<string>();
    for (let l = a; l < b; l++) now.add(node(l));
    let rewired = 0;
    for (let l = i; l < j; l++) if (now.has(node(this.order[l]!))) rewired++;
    return [rewired, j - i - rewired];
  }

  at(k: number): Step {
    const t = this.t;
    const [a, b] = this.born(k);
    const [rewired, gone] = this.fate(k, a, b);
    const [s, e] = [from(t.sampled, k), from(t.sampled, k + 1)];
    const [c, d] = [from(t.checked, k, 2), from(t.checked, k + 1, 2)];
    let blocked = 0;
    for (let i = c; i < d; i++) if (!t.checked[i * 2 + 1]) blocked++;
    const cost = (kind: number) => t.paths.findLast((p) => p[2] === k && p[4] === kind)?.[3] ?? null;
    return {
      sample: e > s ? t.samples.subarray(s * 4, s * 4 + 4) : null,
      samples: e - s,
      tested: d - c,
      blocked,
      grown: b - a - rewired,
      rewired,
      gone,
      best: cost(0),
      candidate: cost(1),
      tight: cost(2),
    };
  }

  // The next step of a kind behind this one, or null.
  next(kind: keyof Events, k: number): number | null {
    const v = this.events[kind];
    return v[from(v, k + 1)] ?? null;
  }

  // How often the planner has started over until a step.
  begun(k: number): number {
    return from(this.events.again, k + 1);
  }
}

// Reading a long record takes a moment, and it stays the same.
const read = new WeakMap<Trace, Steps>();
export function stepsOf(t: Trace): Steps {
  if (!read.has(t)) read.set(t, new Steps(t));
  return read.get(t)!;
}
