// Settings that are made on the Plan page and count for every trial: their names, and what differs from the start.
import { RotateCcw } from "lucide-react";
import type { Map, Run, Settings } from "../engine/types";
import { reveal } from "../parts/Columns";
import { alike, apart, changing, fresh, late, map, mode, moment, plan, planners, repeat, settings, state, use } from "../store";
import { far, int, ms, num, per, t, told as fault } from "../words";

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

// The head of a result: that of the map as it is, of an earlier state of it, or of another one, which is named.
export function headOf(was: Map | null, now: Map): string {
  if (alike(was, now)) return t("Result");
  return was?.name && was.name !== now.name ? t("Result for {0}", was.name) : t("Result for an earlier state of the map");
}

// Makes a run of a comparison again on the Plan page, where its search can be played and its path flown: with all the
// settings that it had, and alone, however many the button "Plan" makes otherwise.
export function openRun(r: Run) {
  settings.set({ ...r.settings, prove: false, threads: 0 });
  repeat.set(1);
  mode.set("plan");
  reveal("map");
  moment.set(Infinity);
  void plan();
}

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
export const rankings: { value: Settings["ranking"]; label: string }[] = [
  { value: "cost", label: "Shortest when pulled tight" },
  { value: "network", label: "Transformer" },
  { value: "random", label: "At random" },
];

const percent = (x: unknown) => `${num(+(x as number) * 100, 4)} %`;
const plain = (x: unknown) => num(x as number, 5);
// With the unit that the field on the Plan page has.
const long = (x: unknown, m: Map) => far(m, plain(x));
const word = (list: { value: string; label: string }[]) => (x: unknown) => t(list.find((o) => o.value === x)?.label ?? String(x));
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
  ["batch", "Candidates", plain],
  ["edges", "Samples at edges", percent],
  ["graph", "Work on the graph", percent],
  ["ranking", "Chosen candidate", word(rankings)],
  ["unlimited", "No limit on steps and radius", () => ""],
  ["mutual", "Neighbors rewire each other", () => ""],
  ["skip_blocked", "Skip samples inside obstacles", () => ""],
  ["informed", "Sample only where a shorter path fits", () => ""],
];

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

// Under the settings of a trial: what else is not as it was at first, and the way back.
export function Shared({ ids, improve = true }: { ids: string[]; improve?: boolean }) {
  const s = use(settings);
  const list = use(planners).filter((p) => ids.includes(p.id));
  const m = use(map);
  const moving = changing(m);
  const uses = (k: string) => list.some((p) => p.uses.includes(k)) && (k !== "pace" || moving);
  const post = improve && s.post !== "none" && ids.some((id) => id !== "taut-rrt-star");
  const rows = knobs.filter(([k]) => uses(k) && s[k] !== undefined && s[k] !== fresh[k]);
  if (!rows.length && !post) return null;
  const reset = () => {
    const now: Record<string, unknown> = { ...settings.get() };
    for (const [k] of rows)
      if (fresh[k] === undefined) delete now[k];
      else now[k] = fresh[k];
    if (post) now.post = fresh.post;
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
          <Row key={k} k={t(name)} v={say(s[k], m)} />
        ))}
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
  if (uses.includes("samples")) all.push([t("Samples"), int(s.samples)]);
  if (s.time_ms) all.push([t("Time limit"), ms(s.time_ms)]);
  if (uses.includes("seed")) all.push([t("Seed"), String(s.seed)]);
  if (uses.includes("stop_at_goal") && s.stop_at_goal) all.push([t("Stop at the first path"), t("yes")]);
  for (const [k, name, say] of knobs) {
    if (!uses.includes(k) || (k === "pace" && !moving)) continue;
    if (typeof fresh[k] === "boolean") {
      if (s[k]) all.push([t(name), t("yes")]);
    } else if (free && ["step", "reach", "gamma"].includes(k)) all.push([t(name), "∞"]);
    else all.push([t(name), say(s[k] ?? r.values[k as keyof Run["values"]], m)]);
  }
  if (uses.includes("prove") && s.prove) all.push([t("Prove that no path is better"), t("yes")]);
  if (s.post !== "none" && s.planner !== "taut-rrt-star") {
    all.push([t("Improve the path"), `${word(posts)(s.post)}${s.post === "contact" ? "" : `, ${word(modes)(s.post_mode)}`}`]);
    if (["midpoint", "bisect"].includes(s.post)) all.push(["ε", long(s.epsilon ?? r.values.epsilon, m)]);
  }
  return all;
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

// What the engine does without being told, as Settings::default() in crates/engine/src/planner/mod.rs has it.
const engine: Partial<Settings> & Record<string, unknown> = { ...fresh, stop_at_goal: true, post_mode: "once", mix: 0.1 };
// The settings of a run that differ from that, as the command line takes them with --set.
export function told(x: Settings): string {
  const all = Object.entries(x).filter(([k, v]) => !["planner", "seed", "threads"].includes(k) && v !== undefined && v !== null && v !== engine[k]);
  return all
    .map(([k, v]) => `${k}=${v}`)
    .sort()
    .join(" ");
}

export function csv(runs: Run[]): string {
  const head = "planner,seed,solved,cost,length,clearance,first_ms,plan_ms,post_ms,samples,nodes,checks,hash,settings";
  const rows = runs.map((x) =>
    [
      /[",\n]/.test(x.settings.planner) ? `"${x.settings.planner.replaceAll('"', '""')}"` : x.settings.planner,
      x.settings.seed,
      x.verdict.ok,
      x.cost ?? "",
      x.verdict.length,
      x.verdict.clearance ?? "",
      x.counts.first_ms ?? "",
      x.counts.plan_ms,
      x.counts.post_ms,
      x.counts.samples,
      x.counts.nodes,
      x.counts.checks,
      x.hash,
      told(x.settings),
    ].join(","),
  );
  return [head, ...rows, ""].join("\n");
}
