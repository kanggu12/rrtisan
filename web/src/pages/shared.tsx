// Settings that are made on the Plan page and count for every trial: their names, and what differs from the start.
import { ArrowUpRight, RotateCcw, Square, X } from "lucide-react";
import type { Flight, Map, Obstacle, Run, Settings } from "../engine/types";
import { reveal } from "../parts/Columns";
import type { Cell } from "../state/cell";
import { alike, apart, changing, crowd, fresh, late, MANY, map, mode, moment, plan, planners, repeat, settings, state, use, usual, wind } from "../state/store";
import { far, fixed, int, ms, num, per, t, told as fault } from "../words/words";

// Why no planner can find a path on the map as it is now; empty if nothing is known against one. Asked by every page.
export function useHurdle(): string {
  const [m, st] = [use(map), use(state)];
  if (!st) return "";
  if (!st.ok) return fault(st.fault);
  if (st.is.blocked.includes("start")) return t("The start lies inside an obstacle, or too close to one.");
  if (st.is.blocked.length) return t("The goal lies inside an obstacle, or too close to one.");
  return late(m) ? t("The goal is {0} s away at top speed, and the map gives {1} s.", num(apart(m) / m.vehicle.speed, 3), num(m.duration, 4)) : "";
}
// The same as a line over the button that it takes the use of.
export function Hurdle() {
  const why = useHurdle();
  return why && <p className="text-xs text-bad">{why}</p>;
}

// A cost with its unit or, without one, under its name: it is a length only where nothing moves.
export const costOf = (m: Map, x: number) => (changing(m) ? `${t("action")} ${num(x, 6)}` : m.dim === 3 ? far(m, num(x, 6)) : `${t("length")} ${num(x, 6)}`);

// Ends what is still coming in, from the head of its result: in a narrow window the pane that began it is not there.
export function Halt({ of, stop }: { of: Cell<{ done: number; of: number } | null>; stop: () => void }) {
  const now = use(of);
  if (!now) return null;
  return (
    <button type="button" className="btn" data-tip={t("Stop ({0} of {1})", now.done, now.of)} onClick={stop}>
      <Square />
      <span className="mono">{`${Math.floor((now.done / now.of) * 100)} %`}</span>
      <span className="sr-only">{t("Stop")}</span>
    </button>
  );
}

// The head of a result: that of the map as it is, of an earlier state of it, or of another one, which is named.
export function headOf(was: Map | null, now: Map): string {
  if (alike(was, now)) return t("Result");
  return was?.name && was.name !== now.name ? t("Result for {0}", was.name) : t("Result for an earlier state of the map");
}

// Makes a run of a comparison again on the Plan page, where its search can be played and its path flown: with all the
// settings that it had, and alone, however many the button "Plan" makes otherwise.
export function openRun(s: Settings, w = wind.get()) {
  settings.set({ ...s, prove: false, threads: 0 });
  wind.set(w);
  repeat.set(1);
  mode.set("plan");
  reveal("map");
  moment.set(Infinity);
  void plan();
}

// The run that the map shows, under the rows of a trial. In a narrow window the map has no room beside this pane, and the
// Plan page has it.
export function Held({
  name,
  seed,
  said,
  tone,
  onOpen,
  onClose,
}: {
  name: string;
  seed: number;
  said: string;
  tone?: string;
  onOpen?: () => void;
  onClose: () => void;
}) {
  return (
    <div className="mt-2 flex min-h-[30px] items-center gap-2 text-xs">
      {/* In a narrow window what the run has come to stands under its name. */}
      <span className="flex min-w-0 flex-1 flex-wrap gap-x-1.5">
        <span className="font-semibold">{name}</span>
        <span className="text-ink-3">{`#${seed}`}</span>
        <span className={tone ?? "mono"}>{said}</span>
      </span>
      {onOpen && (
        <button
          type="button"
          className="btn btn-quiet !h-[26px] !px-2"
          aria-label={t("Open on the Plan page")}
          data-tip={t("Open on the Plan page")}
          onClick={onOpen}
        >
          <ArrowUpRight />
          <span className="@max-[440px]:hidden">{t("Open on the Plan page")}</span>
        </button>
      )}
      <button
        type="button"
        className="btn btn-quiet btn-icon !h-[26px] !w-[26px]"
        aria-label={t("Choose nothing")}
        data-tip={t("Choose nothing")}
        onClick={onClose}
      >
        <X className="!size-3.5" />
      </button>
    </div>
  );
}

// What a map may call its obstacles without giving them names.
const bodies: Record<string, string> = {
  building: "Building {0}",
  drone: "Drone {0}",
  airship: "Airship {0}",
  car: "Car {0}",
  trunk: "Trunk {0}",
  crown: "Crown {0}",
};
export const title = (o: Obstacle, i: number) => o.name || t(bodies[o.kind ?? ""] ?? "Obstacle {0}", i + 1);

// Whether a vehicle has a size that something can touch. A point has none, so nothing is said of touching.
export const solid = (m: Map) => m.vehicle.radius > 0;

// How a flight ended, and how good that is.
export function ended(m: Map, f: Flight): { said: string; tone: "good" | "fair" | "bad" } {
  if (f.broken !== null) {
    // The hardest of the contacts at that moment.
    const c = f.contacts.filter((x) => x.t === f.broken).sort((a, b) => b.speed - a.speed)[0];
    const [when, fast] = [fixed(f.broken, 2), `${num(c?.speed ?? 0, 2)} ${per(m)}`];
    const what = c && c.obstacle !== null ? m.obstacles[c.obstacle] : undefined;
    const said = !c
      ? t("It crashes after {0} s", when)
      : what
        ? t("It hits {0} after {1} s, at {2}", title(what, c.obstacle!), when, fast)
        : t("It hits the ground after {0} s, at {1}", when, fast);
    return { said, tone: "bad" };
  }
  if (!f.arrived) return { said: t("It does not reach the goal in time"), tone: "fair" };
  if (!solid(m)) return { said: t("It arrives"), tone: "good" };
  return f.hit
    ? { said: t("It touches an obstacle after {0} s", fixed(f.closest_at, 2)), tone: "bad" }
    : { said: t("It arrives without a touch"), tone: "good" };
}
export const tones = { good: "text-ok", fair: "text-[var(--warn)]", bad: "text-bad" };

export const posts: { value: Settings["post"]; label: string; hint?: string }[] = [
  { value: "none", label: "Leave it as it is" },
  { value: "shortcut", label: "Shortcut", hint: "PT" },
  { value: "midpoint", label: "Midpoint", hint: "PTM" },
  { value: "bisect", label: "Bisection", hint: "BPTM" },
  { value: "contact", label: "Pull it tight" },
];
export const modes: { value: Settings["post_mode"]; label: string; tip?: string }[] = [
  { value: "once", label: "Once" },
  { value: "repeat", label: "Repeat", tip: "Until nothing gets shorter." },
  { value: "fine", label: "Fine", tip: "Repeats also after every new corner." },
];

const percent = (x: unknown) => `${num(+(x as number) * 100, 4)} %`;
const plain = (x: unknown) => num(x as number, 5);
const word = (list: { value: string; label: string }[]) => (x: unknown) => t(list.find((o) => o.value === x)?.label ?? String(x));
// With the unit that the field on the Plan page has.
const long = (x: unknown, m: Map) => far(m, plain(x));
const knobs: [keyof Settings, string, (x: unknown, m: Map) => string][] = [
  ["step", "Step length", long],
  ["reach", "Greatest radius", long],
  ["gamma", "γ", plain],
  ["depth", "Ancestors", plain],
  ["goal_bias", "Goal bias", percent],
  ["pace", "1 s counts as", long],
  ["cell", "Cell size", long],
  ["speed", "Speed", (x, m) => `${plain(x)} ${per(m)}`],
  ["per_batch", "Samples per batch", plain],
  ["batch", "Restarts per round", plain],
  ["weave", "Work on weaving", percent],
  ["guess", "Network's share", percent],
  ["edges", "Samples at edges", percent],
  ["graph", "Work on the graph", percent],
  ["gpu", "Graphics card", () => ""],
  ["unlimited", "No limit on steps and radius", () => ""],
  ["mutual", "Neighbors rewire each other", () => ""],
  ["skip_blocked", "Skip samples inside obstacles", () => ""],
  ["informed", "Sample only where a shorter path fits", () => ""],
  ["turn", "Arcs at corners", () => ""],
  ["turn_radius", "Turning radius", long],
  ["turn_accel", "Acceleration in turns", (x, m) => `${plain(x)} ${per(m)}²`],
];
// Whether a setting that a planner knows says anything on this map, and beside the others.
const says = (k: string, s: Settings, moving: boolean) =>
  k === "pace" ? moving : k === "gpu" ? crowd(s) && !s.turn : k === "turn_radius" ? s.turn && !moving : k === "turn_accel" ? s.turn && moving : true;

// A name, a dotted line and a number, whose unit steps back.
export const Row = ({ k, v, tip }: { k: string; v: string; tip?: string }) => {
  const [, value = v, unit = ""] = /^(.*\d)( ?[^\d\s]+)$/.exec(v) ?? [];
  return (
    <div className="reading" data-tip={tip}>
      {/* A long word at the right breaks before the name does. */}
      <dt className={`text-ink-3 ${v.length > 16 ? "whitespace-nowrap" : ""}`}>{k}</dt>
      <dd className="mono text-right">
        {value}
        {unit && <span className="text-ink-3">{unit}</span>}
      </dd>
    </div>
  );
};

// Under the settings of a trial: what else is not as it was at first, and the way back. Trials without arcs say so.
export function Shared({ ids, improve = true, arcs = true }: { ids: string[]; improve?: boolean; arcs?: boolean }) {
  const s = use(settings);
  const list = use(planners).filter((p) => ids.includes(p.id));
  const m = use(map);
  const moving = changing(m);
  // The pages that show this have no limit of time, and so no graphics card.
  const uses = (k: string) => k !== "gpu" && list.some((p) => p.uses.includes(k)) && says(k, s, moving) && (arcs || !k.startsWith("turn"));
  const post = improve && s.post !== "none" && ids.some((id) => id !== "apex-rrt-star");
  const rows = knobs.filter(([k]) => uses(k) && s[k] !== undefined && s[k] !== fresh[k]);
  const sharp = s.turn && !arcs;
  if (!rows.length && !post && !sharp) return null;
  const reset = () => {
    const now: Record<string, unknown> = { ...settings.get() };
    for (const [k] of rows)
      if (fresh[k] === undefined) delete now[k];
      else now[k] = fresh[k];
    if (post) now.post = fresh.post;
    // It stands in the list, so it goes with the others.
    if (sharp) now.turn = fresh.turn;
    settings.set(now as Settings);
  };
  return (
    <div className="part">
      <div className="mb-1.5 flex items-center">
        <h3 className="flex-1" data-tip={t("These are set on the Plan page. All others are as the program proposes them.")}>
          {t("Set on the Plan page")}
        </h3>
        <button
          type="button"
          className="btn btn-quiet btn-icon -my-1.5 -mr-2"
          aria-label={t("Back to the proposals")}
          data-tip={t("Back to the proposals")}
          onClick={reset}
        >
          <RotateCcw />
        </button>
      </div>
      <dl className="grid gap-1">
        {rows.map(([k, name, say]) => (
          <Row key={k} k={t(name)} v={s[k] === true ? t("yes") : say(s[k], m)} />
        ))}
        {sharp && <Row k={t("Arcs at corners")} v={t("not here")} />}
        {post && <Row k={t("Improve the path")} v={`${word(posts)(s.post)}${s.post === "contact" ? "" : `, ${word(modes)(s.post_mode)}`}`} />}
      </dl>
    </div>
  );
}

// What a run was made with: every setting that its planner takes, with the value that the program chose where none was
// given.
export function madeWith(r: Run, uses: string[], m: Map): [string, string][] {
  const s = r.settings;
  const moving = changing(m);
  const free = uses.includes("unlimited") && s.unlimited;
  const all: [string, string][] = [];
  if (uses.includes("samples") && !(s.time_ms && s.samples >= MANY)) all.push([t("Samples"), int(s.samples)]);
  if (s.time_ms) all.push([t("Time limit"), ms(s.time_ms)]);
  if (uses.includes("seed")) all.push([t("Seed"), String(s.seed)]);
  if (uses.includes("stop_at_goal") && s.stop_at_goal) all.push([t("Stop at the first path"), t("yes")]);
  for (const [k, name, say] of knobs) {
    if (!uses.includes(k) || !says(k, s, moving)) continue;
    if (typeof fresh[k] === "boolean") {
      // Runs from before a setting had it as it is proposed.
      if ((s[k] ?? fresh[k]) !== fresh[k]) all.push([t(name), t(s[k] ? "yes" : "no")]);
    } else if (free && ["step", "reach", "gamma"].includes(k)) all.push([t(name), "∞"]);
    else all.push([t(name), say(s[k] ?? r.values[k as keyof Run["values"]], m)]);
  }
  if (uses.includes("prove") && s.prove && !s.turn) all.push([t("Prove that no path is better"), t("yes")]);
  if (s.post !== "none" && s.planner !== "apex-rrt-star") {
    all.push([t("Improve the path"), `${word(posts)(s.post)}${s.post === "contact" ? "" : `, ${word(modes)(s.post_mode)}`}`]);
    if (["midpoint", "bisect"].includes(s.post)) all.push(["ε", long(s.epsilon ?? r.values.epsilon, m)]);
  }
  return all;
}

// What the rows of a comparison were made with. A setting that they have in common stands there once; where they differ
// the names say whose it is. A planner that is there more than once has all its values together.
export function madeAll(rows: { name: string; run: Run; uses: string[] }[], m: Map): [string, string][] {
  const by: Record<string, Record<string, string[]>> = {};
  for (const { name, run, uses } of rows)
    // Each row has many seeds.
    for (const [k, v] of madeWith(run, uses, m)) if (k !== t("Seed")) ((by[k] ??= {})[name] ??= []).push(v);
  return Object.entries(by).flatMap(([k, of]) => {
    const all: Record<string, string[]> = {};
    for (const [name, v] of Object.entries(of)) (all[[...new Set(v)].join(" / ")] ??= []).push(name);
    return Object.entries(all).map(([v, names]) => [names.length < Object.keys(of).length ? `${k}, ${names.join(", ")}` : k, v] as [string, string]);
  });
}

// What tells runs of one planner apart: the settings that were set in other ways, as few words for each run. What only
// follows from them, such as a radius from the length of a step, is not among them.
export function apartBy(runs: Run[], uses: string[], m: Map): string[] {
  const set = uses.filter((k) => k !== "seed" && runs.some((r) => r.settings[k as keyof Settings] !== runs[0]!.settings[k as keyof Settings]));
  // How sharp the arcs are says that there are some.
  const arcs = set.some((k) => k === "turn_radius" || k === "turn_accel");
  const of = (r: Run) => (arcs && r.settings.turn ? set.filter((k) => k !== "turn") : set);
  const all = runs.map((r) => madeWith(r, of(r), m).map(([k, v]) => (v === t("yes") ? k : `${k} ${v}`)));
  return all.map((mine) =>
    mine
      .filter((x) => !all.every((o) => o.includes(x)))
      .map((x) => x[0]!.toLowerCase() + x.slice(1))
      .join(", "),
  );
}

// What became of a proof that was asked for and has no result; empty if it has one, or if none was asked for.
export function unproven(r: Run): string {
  const [, how, n] = /the proof (gave up|was not finished)(?: after (\d+) problems)?/.exec(r.note) ?? [];
  if (!how) return "";
  if (how === "gave up") return t("The proof gave up after {0} cases: one was too close to call, or too many were open.", int(+n!));
  return n ? t("The proof was not finished after {0} cases.", int(+n)) : t("The proof was not finished.");
}

// Several runs, and how many of them have found a path if not all did: the costs are those of these alone.
export function allOf(runs: Run[]): string {
  const n = runs.filter((r) => r.cost !== null).length;
  const all = t("All {0} runs", runs.length);
  return n < runs.length ? `${all}, ${t("{0} of {1} solved", n, runs.length)}` : all;
}

// The least, the average and the greatest of what several runs of the same settings came to.
export type Three = [string, string, string, string];
export function extremes(runs: Run[]): Three[] {
  const row = (name: string, v: number[], say: (x: number) => string): Three[] =>
    v.length ? [[name, say(Math.min(...v)), say(v.reduce((a, b) => a + b, 0) / v.length), say(Math.max(...v))]] : [];
  return [
    ...row(
      t("Cost"),
      runs.flatMap((r) => (r.cost === null ? [] : [r.cost])),
      (x) => num(x, 5),
    ),
    ...row(
      t("Samples"),
      runs.map((r) => r.counts.samples),
      (x) => int(Math.round(x)),
    ),
    ...row(
      t("Time"),
      runs.map((r) => r.counts.plan_ms + r.counts.post_ms),
      ms,
    ),
  ];
}

// A result as text, to be put into a mail or a notebook: the numbers of one run, those of its group, and the settings.
export function report(r: Run, name: string, m: Map, uses: string[], group: Run[]): string {
  const c = r.counts;
  // A path from a file has no search behind it, and no settings.
  const found = uses.length > 0;
  const lines: [string, string][] = [
    [t("Map"), m.name || t("Map without a name")],
    [t("Planner"), name],
    [r.verdict.action !== null ? t("Cost") : t("Length"), r.cost === null ? t("No path") : num(r.cost, 9)],
    ...(r.verdict.action !== null ? [[t("Length"), num(r.verdict.length, 9)] as [string, string]] : []),
    ...(r.verdict.clearance !== null ? [[t("Clearance"), num(Math.max(0, r.verdict.clearance), 5)] as [string, string]] : []),
    ...(r.verdict.fault || r.cost !== null ? [[t("Collision check"), r.verdict.ok ? t("passed") : fault(r.verdict.fault)] as [string, string]] : []),
    ...(unproven(r) ? [[t("Proof"), unproven(r)] as [string, string]] : []),
    ...(found || c.plan_ms > 0 ? [[t("Planning time"), ms(c.plan_ms + c.post_ms)] as [string, string]] : []),
    ...(c.first_ms !== null ? [[t("First path after"), ms(c.first_ms)] as [string, string]] : []),
    ...(found
      ? ([
          [t("Samples"), int(c.samples)],
          [t("Nodes"), int(c.nodes)],
          [t("Collision checks"), int(c.checks)],
        ] as [string, string][])
      : []),
  ];
  const put = (l: [string, string][]) => l.map(([k, v]) => `${k}: ${v}`);
  const many =
    group.length > 1 ? ["", `${allOf(group)}: ${t("least, average, greatest")}`, ...extremes(group).map(([k, ...v]) => `${k}: ${v.join(" / ")}`)] : [];
  return [...put(lines), ...many, ...(found ? ["", t("Settings of this run"), ...put(madeWith(r, uses, m))] : []), ""].join("\n");
}

// ---- runs as a table for other programs

// The settings of a run that are not the usual ones, as the command line takes them with --set. What its planner does not
// look at is left out, by the rule of Settings::idle() in crates/engine/src/planner/mod.rs.
export function told(x: Settings, moving = true): string {
  const uses = planners.get().find((p) => p.id === x.planner)?.uses ?? [];
  const was: Record<string, unknown> = usual.get();
  const counts = (k: string) =>
    k === "post_mode"
      ? x.post !== "none"
      : k === "epsilon"
        ? ["midpoint", "bisect"].includes(x.post)
        : ["time_ms", "post"].includes(k) || (uses.includes(k) && k !== "seed" && (k !== "guess" || x.weave > 0) && says(k, x, moving));
  return Object.entries(x)
    .filter(([k, v]) => counts(k) && v !== undefined && v !== null && v !== was[k])
    .map(([k, v]) => `${k}=${v}`)
    .sort()
    .join(" ");
}

// With the columns that `rrtisan bench --csv` has.
export function csv(runs: Run[], of: Map): string {
  const head = "map,planner,seed,solved,cost,length,clearance,first_ms,plan_ms,post_ms,samples,nodes,checks,hash,settings";
  const word = (s: string) => `"${s.replaceAll('"', '""')}"`;
  const rows = runs.map((x) =>
    [
      word(of.name ?? ""),
      /[",\n]/.test(x.settings.planner) ? word(x.settings.planner) : x.settings.planner,
      x.settings.seed,
      x.verdict.ok,
      x.cost ?? "",
      // No path has no length, which is not one of 0.
      x.path.length ? x.verdict.length : "",
      x.verdict.clearance ?? "",
      x.counts.first_ms ?? "",
      x.counts.plan_ms,
      x.counts.post_ms,
      x.counts.samples,
      x.counts.nodes,
      x.counts.checks,
      x.hash,
      told(x.settings, changing(of)),
    ].join(","),
  );
  return [head, ...rows, ""].join("\n");
}
