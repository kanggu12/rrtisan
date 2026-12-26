// Small pieces of state that live outside the components: only what reads a cell is drawn again.
import { useSyncExternalStore } from "react";

export type Cell<T> = { get: () => T; set: (v: T) => void; on: (f: () => void) => () => void };
export function cell<T>(v: T): Cell<T> {
  const subs = new Set<() => void>();
  return {
    get: () => v,
    set: (n) => {
      if (Object.is(n, v)) return;
      v = n;
      subs.forEach((f) => f());
    },
    on: (f) => (subs.add(f), () => void subs.delete(f)),
  };
}
export const use = <T>(c: Cell<T>): T => useSyncExternalStore(c.on, c.get);

// Other pages may be served from the same address, so every name says whose it is.
export const stored = (key: string) => `rrtisan.${key}`;

// Is what was kept still of the kind that the page expects? Another version may have written it, or somebody by hand.
function fits(like: unknown, x: unknown): boolean {
  if (Array.isArray(like)) return Array.isArray(x) && x.every((v) => typeof v === "string");
  if (typeof like === "object") return !!x && typeof x === "object" && Object.values(x).every((v) => typeof v === "number");
  return typeof x === typeof like && (typeof x !== "number" || Number.isFinite(x));
}

// Kept over a reload, if the browser lets us. `numbers` names what may be missing and is a number if it is there. With
// `whole` the value is a list of its own, whose names are not known before.
// Until 0.4.0 Taut-RRT* was called "contact". What a browser has kept from then still means it: as the planner of the
// settings, in lists of planners, and as the owner of a color.
function renamed(x: unknown): unknown {
  const name = (s: string) => s.replace(/^contact(?=$|:)/, "taut-rrt-star");
  if (Array.isArray(x)) return x.map((y) => (typeof y === "string" ? name(y) : renamed(y)));
  if (!x || typeof x !== "object") return x;
  return Object.fromEntries(Object.entries(x).map(([k, y]) => [name(k), k === "planner" && typeof y === "string" ? name(y) : renamed(y)]));
}

export function kept<T>(key: string, v: T, { numbers = [], whole = false }: { numbers?: string[]; whole?: boolean } = {}): Cell<T> {
  try {
    const x = renamed(JSON.parse(localStorage.getItem(stored(key)) ?? "null"));
    if (whole || typeof v !== "object") {
      if (fits(v, x)) v = x as T;
    } else if (x && typeof x === "object") {
      const like = v as Record<string, unknown>;
      const good = ([k, y]: [string, unknown]) => (numbers.includes(k) ? fits(0, y) : k in like && fits(like[k], y));
      v = { ...v, ...Object.fromEntries(Object.entries(x).filter(good)) };
    }
  } catch {
    // The value from the program does.
  }
  const c = cell(v);
  c.on(() => {
    try {
      localStorage.setItem(stored(key), JSON.stringify(c.get()));
    } catch {
      // A private window keeps nothing.
    }
  });
  return c;
}
