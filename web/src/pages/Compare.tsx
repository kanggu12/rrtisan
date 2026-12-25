// Several planners over the same seeds: how good, how fast, how reliable, and who beats whom.
import { Download, Play, Square, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { ask } from "../engine/client";
import type { Run } from "../engine/types";
import { Curves, Figure, Scatter, type Axis, type Curve } from "../parts/Chart";
import { Drop, NumberField, Segments, Select, Switch, Tick } from "../parts/controls";
import { Duels, Rows, spread, type Line, type Measure } from "../parts/Rows";
import { quantile } from "../stats";
import { save } from "../files";
import {
  choose,
  chosen,
  colour,
  compare,
  compared,
  comparing,
  contest,
  early,
  endCompare,
  map,
  order,
  planners,
  race,
  say,
  slots,
  state,
  tables,
  use,
  type Table,
} from "../store";
import { singled, stage } from "../view/Canvas";
import { fixed, int, ms, num, t } from "../words";
import { Race } from "./Race";
import { no } from "./Settings";

const n5 = (x: number) => num(x, 5);
const measures: Measure<Run>[] = [
  { id: "cost", label: () => t("Cost"), of: (r) => r.cost, say: n5 },
  { id: "length", label: () => t("Length"), of: (r) => (r.cost === null ? null : r.verdict.length), say: n5 },
  { id: "arrival", label: () => t("Arrival"), of: (r) => (r.cost === null ? null : r.verdict.duration || null), say: (x) => `${num(x, 4)} s` },
  { id: "time", label: () => t("Planning time"), of: (r) => r.counts.plan_ms + r.counts.post_ms, log: true, say: ms },
  { id: "first", label: () => t("Time to the first path"), of: (r) => r.counts.first_ms, log: true, say: ms },
  { id: "checks", label: () => t("Collision checks"), of: (r) => r.counts.checks, log: true, say: int },
  { id: "nodes", label: () => t("Nodes"), of: (r) => r.counts.nodes || null, log: true, say: int },
  {
    id: "clearance",
    label: () => t("Clearance"),
    of: (r) => (r.cost === null ? null : r.verdict.clearance === null ? null : Math.max(0, r.verdict.clearance)),
    more: true,
    say: (x) => num(x, 3),
  },
];

export function Compare() {
  const s = use(stage);
  const rows = use(tables);
  const [left, right] = [useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null)];
  const racing = use(contest).what === "race";
  const has = rows.length > 0 && !racing;
  useLayoutEffect(() => {
    if (!s) return;
    const fit = () => {
      const [l, r] = [left.current?.offsetWidth ?? 0, has ? (right.current?.offsetWidth ?? 0) : 0];
      s.insets({ l: l + 24, r: r ? r + 24 : 12, t: 60, b: 12 });
      s.show(l + r + 60 < innerWidth);
    };
    const o = new ResizeObserver(fit);
    [left, right].forEach((r) => r.current && o.observe(r.current));
    fit();
    return () => (o.disconnect(), s.show(true));
  }, [s, has]);
  useEffect(() => () => singled.set(null), []);
  return (
    <div className="pointer-events-none fixed inset-x-3 top-[60px] bottom-3 flex justify-between gap-3 *:pointer-events-auto">
      <div ref={left} className="flex w-[292px] flex-none flex-col">
        <Setup />
      </div>
      {racing && <Race />}
      {has && (
        // In a narrow window the result takes all the room: next to it the map would be too small to see anything.
        <div ref={right} className="flex min-w-0 flex-1 flex-col min-[1360px]:w-[clamp(480px,56vw,1080px)] min-[1360px]:flex-none">
          <Report rows={rows} />
        </div>
      )}
    </div>
  );
}

function Setup() {
  const list = use(planners);
  const c = use(chosen);
  const st = use(state);
  const now = use(comparing);
  const how = use(contest);
  const racing = how.what === "race";
  use(slots);
  const refused = st?.ok ? st.is.refused : {};
  const set = (x: Partial<typeof c>) => chosen.set({ ...chosen.get(), ...x });
  const some = list.some((p) => c.list.includes(p.id) && !refused[p.id]);
  const all = order.flatMap((id) => list.filter((p) => p.id === id));
  return (
    <section className="pane" aria-label={t("Comparison")}>
      <div className="pane-head pane-tabs">
        <div className="flex-1">
          <Segments
            label={t("Comparison")}
            value={how.what}
            onChange={(what) => (endCompare(), contest.set({ ...contest.get(), what }))}
            options={[
              { value: "all", label: t("Statistics"), tip: t("Many runs of every planner, and what they have in common.") },
              { value: "race", label: t("Race"), tip: t("One run of every planner, side by side at the same time.") },
            ]}
          />
        </div>
      </div>
      <div className="pane-body">
        <div className="-mx-4">
          {all.map((p) => {
            const why = no(p.id, refused);
            const on = c.list.includes(p.id) && !why;
            return (
              <Tick
                key={p.id}
                on={on}
                disabled={!!why}
                color={colour(p.id)}
                tip={t(p.idea)}
                hint={why ?? (early.has(p.id) ? t("earliest arrival") : undefined)}
                onChange={(v) => choose(p.id, v)}
              >
                {p.name}
              </Tick>
            );
          })}
        </div>
        <div className="part grid grid-cols-2 gap-3">
          {racing ? (
            <NumberField label={t("Seed")} value={c.first} onChange={(x) => set({ first: x! })} min={0} whole />
          ) : (
            <NumberField label={t("Seeds")} value={c.seeds} onChange={(x) => set({ seeds: x! })} min={1} max={1000} whole step={10} />
          )}
          <NumberField label={t("Samples")} value={c.samples} onChange={(x) => set({ samples: x! })} min={1} max={5_000_000} whole step={500} />
        </div>
        <div className="mt-2">
          <Switch label={t("Use all samples")} on={c.all} onChange={(all) => set({ all })} tip={t("Otherwise every planner stops at its first path.")} />
        </div>
      </div>
      <div className="pane-foot">
        {now ? (
          <button type="button" className="btn relative flex-1 overflow-hidden" onClick={endCompare}>
            <span className="absolute inset-y-0 left-0 bg-[var(--accent-soft)]" style={{ width: `${(now.done / now.of) * 100}%` }} />
            <Square className="relative" />
            <span className="relative">{t("Stop ({0} of {1})", now.done, now.of)}</span>
          </button>
        ) : (
          <button type="button" className="btn btn-main flex-1" disabled={!some || !st?.ok} onClick={() => void (racing ? race() : compare())}>
            <Play />
            {racing ? t("Race") : t("Compare")}
          </button>
        )}
      </div>
    </section>
  );
}

// ---- what came out

function Report({ rows }: { rows: Table[] }) {
  const list = use(planners);
  const m = use(map);
  const of = use(compared);
  use(slots);
  const [what, setWhat] = useState("cost");
  const [x, setX] = useState<"ms" | "samples">("ms");
  const one = use(singled);
  const on = one?.planner ?? null;
  const setOn = (k: string | null) => singled.set(k ? { planner: k, seed: best(rows.find((r) => r.planner === k)?.runs ?? [])?.settings.seed ?? -1 } : null);
  const name = (id: string) => list.find((p) => p.id === id)?.name ?? id;
  const by = measures.find((q) => q.id === what && (what !== "arrival" || (m.duration ?? 0) > 0)) ?? measures[0]!;
  const cost = (m.duration ?? 0) > 0 ? t("action") : t("length");
  const some = rows.filter((r) => r.runs.length);
  const pick = (r: Run) => singled.set({ planner: r.settings.planner, seed: r.settings.seed });
  const line = (() => {
    const c = spread(
      rows.flatMap((r) => r.runs),
      measures[0]!,
    );
    return c.length ? c[0]! : 0;
  })();

  const clouds = useMemo(
    () =>
      some.map((r) => {
        const p = r.runs
          .filter((q) => q.cost !== null)
          .map((q) => ({ x: Math.max(1e-3, q.counts.plan_ms + q.counts.post_ms), y: q.cost!, say: `#${q.settings.seed}`, pick: () => pick(q) }));
        const mid = (k: "x" | "y") =>
          quantile(
            p.map((q) => q[k]).sort((a, b) => a - b),
            0.5,
          );
        return { key: r.planner, name: name(r.planner), color: colour(r.planner), p, mid: p.length ? ([mid("x"), mid("y")] as [number, number]) : undefined };
      }),
    [rows, list],
  );
  const curves = useMemo(() => some.map((r) => progress(r, name(r.planner), x)).filter((c) => c.p.length), [rows, list, x]);
  const share = useMemo(() => some.map((r) => solved(r, name(r.planner), x)), [rows, list, x]);
  const axis: Axis = x === "ms" ? { label: "ms", log: true } : { label: t("samples"), log: true };
  const keys = some.map((r) => ({ key: r.planner, name: name(r.planner), color: colour(r.planner) }));
  const table: Line<Run>[] = rows.map((r) => ({ key: r.planner, name: name(r.planner), color: colour(r.planner), runs: r.runs, of: r.of }));
  const stale = of !== m;
  return (
    <section className="pane" aria-label={t("Result")}>
      <div className="pane-head">
        <h2 className="flex-1 truncate">{stale ? t("Result for an earlier state of the map") : t("Result")}</h2>
        <Exports rows={some} name={name} file={m.name || "comparison"} />
        <button
          type="button"
          className="btn btn-quiet btn-icon"
          aria-label={t("Remove the result")}
          data-tip={t("Remove the result")}
          onClick={() => (endCompare(), tables.set([]))}
        >
          <X />
        </button>
      </div>
      <div className="pane-body @container">
        <Rows
          rows={table}
          by={by}
          seed={(r) => r.settings.seed}
          ok={(r) => r.verdict.ok}
          on={on}
          onKey={setOn}
          pick={pick}
          head={
            <Select
              label={t("Measure")}
              value={by.id}
              onChange={setWhat}
              options={measures
                .filter((q) => q.id !== "arrival" || (m.duration ?? 0) > 0)
                .map((q) => ({ value: q.id, label: q.label(), hint: q.more ? t("more is better") : undefined }))}
            />
          }
        />
        <div className="mt-6 grid gap-x-7 gap-y-6 @[640px]:grid-cols-2">
          <Figure title={t("What a better path costs")} note={t("Every run as a dot, the medians with their names. Down and to the left is better.")}>
            <Scatter
              name={t("What a better path costs")}
              clouds={clouds}
              ax={{ label: "ms", log: true }}
              ay={{ label: cost }}
              on={on}
              onKey={(k) => k !== on && setOn(k)}
              line={undefined}
            />
          </Figure>
          <Figure
            title={t("Cost over")}
            note={t("Median of all runs, with the middle half as a band. It begins where half of the runs have a path.")}
            keys={[...keys, ...(line ? [{ key: "best", name: t("best of all {0}", n5(line)), color: "var(--ink-2)", dash: true }] : [])]}
            on={on}
            onKey={setOn}
            tools={
              <div className="w-36">
                <Segments
                  label={t("Over")}
                  value={x}
                  onChange={setX}
                  options={[
                    { value: "ms", label: t("Time") },
                    { value: "samples", label: t("Samples") },
                  ]}
                />
              </div>
            }
          >
            <Curves
              name={t("Cost over the search")}
              height={230 - 20 * Math.ceil((keys.length + 1) / 3)}
              curves={curves}
              ax={axis}
              ay={{ label: cost }}
              on={on}
              lines={line ? [{ y: line, label: "" }] : []}
            />
          </Figure>
          <Figure title={t("Share of runs with a path")} note={t("How likely a planner is to have a path by then.")} keys={keys} on={on} onKey={setOn}>
            <Curves
              name={t("Share of runs with a path")}
              height={190}
              curves={share}
              ax={axis}
              ay={{ label: "%", from: 0, to: 104, say: (v) => num(v, 3) }}
              on={on}
            />
          </Figure>
          {some.length > 1 && (
            <Duels
              rows={some.map((r) => ({
                key: r.planner,
                name: name(r.planner),
                color: colour(r.planner),
                once: r.of === 1,
                seen: r.runs.map((x) => ({ seed: x.settings.seed, cost: x.verdict.ok ? x.cost : null })),
              }))}
              on={on}
            />
          )}
        </div>
      </div>
    </section>
  );
}

const best = (r: Run[]) => r.reduce<Run | null>((a, b) => (b.cost !== null && (a === null || b.cost < a.cost!) ? b : a), null);

// The cost of the path that each run holds at a moment, over all runs: the median, and the middle half.
function progress(r: Table, name: string, x: "ms" | "samples"): Curve {
  const g = r.runs.map((q) => q.gains.map((k) => [Math.max(x === "ms" ? 1e-3 : 1, k[x]), k.cost] as const));
  const end = Math.max(...r.runs.map((q) => (x === "ms" ? q.counts.plan_ms : q.counts.samples)), 1e-3);
  const from = Math.min(...g.flatMap((k) => (k[0] ? [k[0][0]] : [])));
  const out: Curve = { key: r.planner, name, color: colour(r.planner), p: [], band: [], step: true };
  if (!Number.isFinite(from)) return out;
  const n = 140;
  for (let i = 0; i <= n; i++) {
    const at = from * (Math.max(end, from) / from) ** (i / n);
    const v = g
      .map((k) => {
        // The path it holds then, which is not always the cheapest so far: some planners look for the earliest arrival.
        let c = Infinity;
        for (const [when, cost] of k) if (when <= at * (1 + 1e-9)) c = cost;
        return c;
      })
      .sort((a, b) => a - b);
    // Runs without a path count as infinitely bad, so the median begins when half of them have one.
    const q = (p: number) => v[Math.min(v.length - 1, Math.floor(p * (v.length - 1) + 0.5))]!;
    if (!Number.isFinite(q(0.5))) continue;
    out.p.push([at, q(0.5)]);
    if (Number.isFinite(q(0.75))) out.band!.push([at, q(0.25), q(0.75)]);
  }
  return out;
}

function solved(r: Table, name: string, x: "ms" | "samples"): Curve {
  const v = r.runs.flatMap((q) => (q.gains[0] ? [Math.max(x === "ms" ? 1e-3 : 1, q.gains[0][x])] : [])).sort((a, b) => a - b);
  return { key: r.planner, name, color: colour(r.planner), step: true, p: v.map((a, i) => [a, ((i + 1) / r.runs.length) * 100]) };
}

// The runs as a benchmark log of OMPL, which its own statistics and Planner Arena read.
async function omplLog(rows: Table[], name: (id: string) => string, file: string) {
  const now = new Date();
  const two = (x: number) => String(x).padStart(2, "0");
  const m = compared.get()!;
  const { text } = await ask<{ text: string }>({
    op: "ompl_log",
    name: file,
    date: `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())} ${two(now.getHours())}:${two(now.getMinutes())}:${two(now.getSeconds())}`,
    seed: rows[0]!.runs[0]!.settings.seed,
    samples: rows[0]!.runs[0]!.settings.samples,
    setup: `${m.dim}D, ${m.obstacles.length} obstacles, ${m.obstacles.filter((o) => o.motion).length} moving`,
    planners: rows.map((r) => [
      name(r.planner),
      r.runs.map(({ verdict: v, counts: c, cost, path, gains }) => ({
        ok: v.ok,
        cost,
        length: v.length,
        clearance: v.clearance,
        plan_ms: c.plan_ms,
        post_ms: c.post_ms,
        first_ms: c.first_ms,
        samples: c.samples,
        nodes: c.nodes,
        checks: c.checks,
        segments: Math.max(0, path.length - 1),
        gains,
      })),
    ]),
  });
  save(`${file}.log`, text, "text/plain");
}

function Exports({ rows, name, file }: { rows: Table[]; name: (id: string) => string; file: string }) {
  const line = (r: Table) => {
    const q = (m: Measure<Run>, p: number) => quantile(spread(r.runs, m), p);
    const [c, time, checks] = ["cost", "time", "checks"].map((k) => measures.find((q) => q.id === k)!) as [Measure<Run>, Measure<Run>, Measure<Run>];
    return {
      name: name(r.planner),
      solved: `${r.runs.filter((x) => x.verdict.ok).length}/${r.runs.length}`,
      cost: [q(c, 0.5), q(c, 0.25), q(c, 0.75)],
      time: q(time, 0.5),
      checks: q(checks, 0.5),
    };
  };
  const copy = async (s: string) => {
    try {
      await navigator.clipboard.writeText(s);
      say("Copied");
    } catch {
      save(`${file}.txt`, s, "text/plain");
    }
  };
  const latex = () => {
    const all = rows.map(line);
    const min = Math.min(...all.map((r) => r.cost[0]!));
    const cell = (r: (typeof all)[number]) => {
      const c = `${fixed(r.cost[0]!, 2)} (${fixed(r.cost[1]!, 2)}--${fixed(r.cost[2]!, 2)})`;
      return r.cost[0] === min ? `\\textbf{${c}}` : c;
    };
    return [
      "\\begin{tabular}{lrrrr}",
      "\\toprule",
      "Planner & Solved & Cost, median (quartiles) & Time (ms) & Checks \\\\",
      "\\midrule",
      ...all.map((r) => `${r.name.replace(/\*/g, "$^*$")} & ${r.solved} & ${cell(r)} & ${fixed(r.time, 2)} & ${int(r.checks)} \\\\`),
      "\\bottomrule",
      "\\end{tabular}",
      "",
    ].join("\n");
  };
  const markdown = () =>
    [
      "| Planner | Solved | Cost, median (quartiles) | Time (ms) | Checks |",
      "|---|--:|--:|--:|--:|",
      ...rows
        .map(line)
        .map(
          (r) =>
            `| ${r.name.replace(/\*/g, "\\*")} | ${r.solved} | ${fixed(r.cost[0]!, 2)} (${fixed(r.cost[1]!, 2)}–${fixed(r.cost[2]!, 2)}) | ${fixed(r.time, 2)} | ${int(r.checks)} |`,
        ),
      "",
    ].join("\n");
  const csv = () =>
    [
      "planner,seed,solved,cost,length,clearance,first_ms,plan_ms,post_ms,samples,nodes,checks,hash",
      ...rows.flatMap((r) =>
        r.runs.map((x) =>
          [
            x.settings.planner,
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
          ].join(","),
        ),
      ),
      "",
    ].join("\n");
  return (
    <Drop
      end
      label={t("Save")}
      className="btn"
      button={
        <>
          <Download />
          {t("Save")}
        </>
      }
    >
      {(close) =>
        (
          [
            [t("All runs as CSV"), () => save(`${file}.csv`, csv(), "text/csv")],
            [t("All runs as JSON"), () => save(`${file}.json`, JSON.stringify(rows, null, 1), "application/json")],
            [t("Log for OMPL and Planner Arena"), () => void omplLog(rows, name, file).catch((e: Error) => say(e.message, true))],
            [t("Copy the table for LaTeX"), () => void copy(latex())],
            [t("Copy the table for Markdown"), () => void copy(markdown())],
          ] as [string, () => void][]
        ).map(([label, f]) => (
          <button key={label} type="button" className="row" onClick={() => (close(), f())}>
            {label}
          </button>
        ))
      }
    </Drop>
  );
}
