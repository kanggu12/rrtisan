// Settings that are made on the Plan page and count for every trial: their names, and what differs from the start.
import { RotateCcw } from "lucide-react";
import type { Map, Run, Settings } from "../engine/types";
import { reveal } from "../parts/Columns";
import { alike, fresh, map, mode, moment, plan, planners, repeat, settings, state, use } from "../store";
import { num, t, told as fault } from "../words";

// Why no planner can find a path on the map as it is now; empty if nothing is known against one. Asked by every page.
export function useHurdle(): string {
  const [m, st] = [use(map), use(state)];
  if (!st) return "";
  if (!st.ok) return fault(st.fault);
  if (st.is.blocked.includes("start")) return t("The start lies inside an obstacle.");
  if (st.is.blocked.length) return t("The goal lies inside an obstacle.");
  const [far, time] = [Math.hypot(...m.start.map((x, i) => x - m.goal[i]!)), m.duration ?? 0];
  return time > 0 && far > m.vehicle.speed * time * (1 + 1e-9)
    ? t("The goal is {0} s away at top speed, and the map gives {1} s.", num(far / m.vehicle.speed, 3), num(time, 4))
    : "";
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
const word = (list: { value: string; label: string }[]) => (x: unknown) => t(list.find((o) => o.value === x)?.label ?? String(x));
const knobs: [keyof Settings, string, (x: unknown) => string][] = [
  ["step", "Step length", plain],
  ["reach", "Greatest radius", plain],
  ["gamma", "γ", plain],
  ["depth", "Ancestors", plain],
  ["goal_bias", "Goal bias", percent],
  ["pace", "1 s counts as", plain],
  ["cell", "Cell size", plain],
  ["speed", "Speed", plain],
  ["per_batch", "Samples per batch", plain],
  ["batch", "Candidates", plain],
  ["edges", "Samples at edges", percent],
  ["ranking", "Chosen candidate", word(rankings)],
  ["skip_blocked", "Skip samples inside obstacles", () => ""],
  ["informed", "Sample only where a shorter path fits", () => ""],
];

// Under the settings of a trial: what else is not as it was at first, and the way back.
export function Shared({ ids, improve = true }: { ids: string[]; improve?: boolean }) {
  const s = use(settings);
  const list = use(planners).filter((p) => ids.includes(p.id));
  const moving = (use(map).duration ?? 0) > 0;
  const uses = (k: string) => list.some((p) => p.uses.includes(k)) && (k !== "pace" || moving);
  const post = improve && s.post !== "none" && ids.some((id) => id !== "contact");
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
          <div key={k} className="flex justify-between gap-3">
            <dt className="text-ink-2">{t(name)}</dt>
            <dd className="mono text-right">{say(s[k])}</dd>
          </div>
        ))}
        {post && (
          <div className="flex justify-between gap-3">
            <dt className="text-ink-2">{t("Improve the path")}</dt>
            <dd className="text-right">{`${word(posts)(s.post)}${s.post === "contact" ? "" : `, ${word(modes)(s.post_mode)}`}`}</dd>
          </div>
        )}
      </dl>
    </div>
  );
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
