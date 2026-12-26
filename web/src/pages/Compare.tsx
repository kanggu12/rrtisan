// Several planners over the same seeds: how good, how fast, how reliable, and who beats whom.
import { ArrowUpRight, Download, Play, Square, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { ask } from "../engine/client";
import type { Map, Run } from "../engine/types";
import { Curves, Figure, Scatter, type Axis, type Curve } from "../parts/Chart";
import { Columns, reveal } from "../parts/Columns";
import { Drop, NumberField, Segments, Select, Switch, Tick } from "../parts/controls";
import { About } from "../parts/paper";
import { Duels, Rows, spread, type Line, type Measure } from "../parts/Rows";
import { least, most, quantile } from "../stats";
import { copyText, save } from "../files";
import {
  alike,
  changing,
  choose,
  chosen,
  compare,
  compared,
  comparing,
  contest,
  dropCompare,
  early,
  endCompare,
  face,
  map,
  order,
  pinned,
  planners,
  race,
  say,
  slots,
  state,
  type Table,
  tables,
  use,
  usesSeed,
} from "../store";
import { singled } from "../view/Canvas";
import { fixed, full, int, meters, ms, num, t } from "../words";
import { Race } from "./Race";
import { no } from "./Settings";
import { Hurdle, Shared, csv, headOf, openRun, useHurdle } from "./shared";
import { View } from "./View";

const n5 = (x: number) => full(x, 5);
// What can be read off a run on this map.
const measuresOf = (m: Map): Measure<Run>[] => [
  // On still maps the cost is the length.
  { id: "cost", label: () => t("Cost"), unit: changing(m) ? undefined : meters(m), of: (r) => r.cost, say: n5 },
  { id: "length", label: () => t("Length"), unit: meters(m), of: (r) => (r.cost === null ? null : r.verdict.length), say: n5 },
  { id: "arrival", label: () => t("Arrival"), unit: "s", of: (r) => (r.cost === null ? null : r.verdict.duration || null), say: (x) => `${full(x, 4)} s` },
  { id: "time", label: () => t("Planning time"), unit: "ms", of: (r) => r.counts.plan_ms + r.counts.post_ms, log: true, say: ms },
  { id: "first", label: () => t("Time to the first path"), unit: "ms", of: (r) => r.counts.first_ms, log: true, say: ms },
  { id: "checks", label: () => t("Collision checks"), of: (r) => r.counts.checks, log: true, say: int },
  { id: "nodes", label: () => t("Nodes"), of: (r) => r.counts.nodes || null, log: true, say: int },
  {
    id: "clearance",
    label: () => t("Clearance"),
    unit: meters(m),
    of: (r) => (r.cost === null ? null : r.verdict.clearance === null ? null : Math.max(0, r.verdict.clearance)),
    more: true,
    say: (x) => full(x, 3),
  },
];

export function Compare() {
  const rows = use(tables);
  const racing = use(contest).what === "race";
  useEffect(() => () => singled.set(null), []);
  const setup = <Setup />;
  if (racing) return <Race setup={setup} />;
  return (
    <Columns
      names={[t("Planners"), t("Result")]}
      left={setup}
      right={rows.length > 0 && <Report rows={rows} />}
      // In a narrower window the result takes all the room, or the map does: beside each other both would be too small.
      cover={1360}
      tools={<View trace={false} />}
      width="w-[clamp(480px,56vw,1080px)] flex-none"
    />
  );
}

function Setup() {
  const list = use(planners);
  const c = use(chosen);
  const st = use(state);
  const now = use(comparing);
  const how = use(contest);
  const racing = how.what === "race";
  const hurdle = useHurdle();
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
                look={face(p.id)}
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
        <Shared ids={all.filter((p) => c.list.includes(p.id) && !refused[p.id]).map((p) => p.id)} />
      </div>
      <div className="pane-foot flex-col !gap-2">
        {!now && <Hurdle />}
        {now ? (
          <button type="button" className="btn relative w-full overflow-hidden" onClick={endCompare}>
            <span className="absolute inset-y-0 left-0 bg-[var(--accent-soft)]" style={{ width: `${(now.done / now.of) * 100}%` }} />
            <Square className="relative" />
            <span className="relative">{t("Stop ({0} of {1})", now.done, now.of)}</span>
          </button>
        ) : (
          <button
            type="button"
            className="btn btn-main w-full"
            disabled={!some || !st?.ok || !!hurdle}
            onClick={() => (reveal(racing ? "map" : "right"), void (racing ? race() : compare()))}
          >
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
  const now = use(map);
  const was = use(compared);
  // The map that was compared, which says what the numbers mean. Under another name it is still the same one.
  const stale = !alike(was, now);
  const m = stale && was ? was : now;
  use(slots);
  const [what, setWhat] = useState("cost");
  const [x, setX] = useState<"ms" | "samples">("ms");
  const on = use(singled)?.planner ?? null;
  const held = use(pinned);
  const setOn = (k: string | null) => singled.set(k ? { planner: k, seed: best(rows.find((r) => r.planner === k)?.runs ?? [])?.settings.seed ?? -1 } : null);
  const name = (id: string) => list.find((p) => p.id === id)?.name ?? id;
  const measures = measuresOf(m);
  const by = measures.find((q) => q.id === what && (what !== "arrival" || changing(m))) ?? measures[0]!;
  const cost = changing(m) ? t("action") : t("length");
  const some = rows.filter((r) => r.runs.length);
  const place = (r: Run) => ({ planner: r.settings.planner, seed: r.settings.seed });
  const peek = (r: Run) => singled.set(place(r));
  // The same one once more lets it go.
  const pick = (r: Run) => pinned.set(held && held.planner === r.settings.planner && held.seed === r.settings.seed ? null : place(r));
  const run = held && rows.find((r) => r.planner === held.planner)?.runs.find((r) => r.settings.seed === held.seed);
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
        return { key: r.planner, name: name(r.planner), ...face(r.planner), p, mid: p.length ? ([mid("x"), mid("y")] as [number, number]) : undefined };
      }),
    [rows, list, held],
  );
  const curves = useMemo(() => some.map((r) => progress(r, name(r.planner), x)).filter((c) => c.p.length), [rows, list, x]);
  const share = useMemo(() => some.map((r) => solved(r, name(r.planner), x)), [rows, list, x]);
  const axis: Axis = x === "ms" ? { label: t("planning time"), unit: "ms", log: true } : { label: t("samples"), log: true };
  const keys = some.map((r) => ({ key: r.planner, name: name(r.planner), ...face(r.planner) }));
  const table: Line<Run>[] = rows.map((r) => ({ key: r.planner, name: name(r.planner), ...face(r.planner), runs: r.runs, of: r.of }));
  return (
    <About value={m.name || ""}>
      <section className="pane" aria-label={t("Result")}>
        <div className="pane-head">
          <h2 className="flex-1 truncate">{headOf(was, now)}</h2>
          <Exports rows={some} name={name} file={m.name || "comparison"} />
          <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Remove the result")} data-tip={t("Remove the result")} onClick={dropCompare}>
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
            peek={peek}
            pick={pick}
            held={held && { key: held.planner, seed: held.seed }}
            head={
              <Select
                label={t("Measure")}
                value={by.id}
                onChange={setWhat}
                options={measures
                  .filter((q) => q.id !== "arrival" || changing(m))
                  .map((q) => ({ value: q.id, label: q.label(), hint: q.more ? t("more is better") : undefined }))}
              />
            }
          />
          {/* What the map shows. In a narrow window the map has no room beside this pane, and the Plan page has it. */}
          {run && (
            <div className="mt-2 flex min-h-[30px] items-center gap-2 text-xs">
              {/* In a narrow window the name gives way, and not what the run has come to. */}
              <span className="flex min-w-0 flex-1 gap-1.5 whitespace-nowrap">
                <span className="truncate font-semibold">{name(run.settings.planner)}</span>
                <span className="text-ink-3">{`#${run.settings.seed}`}</span>
                <span className="mono">{run.cost === null ? t("no path") : num(run.cost, 6)}</span>
              </span>
              <button
                type="button"
                className="btn btn-quiet !h-[26px] !px-2"
                aria-label={t("Open on the Plan page")}
                data-tip={t("Open on the Plan page")}
                disabled={stale}
                onClick={() => openRun(run)}
              >
                <ArrowUpRight />
                <span className="@max-[440px]:hidden">{t("Open on the Plan page")}</span>
              </button>
              <button
                type="button"
                className="btn btn-quiet btn-icon !h-[26px] !w-[26px]"
                aria-label={t("Choose nothing")}
                data-tip={t("Choose nothing")}
                onClick={() => pinned.set(null)}
              >
                <X className="!size-3.5" />
              </button>
            </div>
          )}
          <div className="mt-6 grid gap-x-7 gap-y-6 @[640px]:grid-cols-2">
            {/* The dots are named where they are, so this one has no key. Its height is that of the next with its key. */}
            <Figure
              title={t("Cost against planning time")}
              note={t("Every run as a dot, the medians as larger ones. Down and to the left is better.")}
              on={on}
              onKey={setOn}
            >
              <Scatter
                name={t("Cost against planning time")}
                height={Math.max(190, 230 - 20 * Math.ceil((keys.length + 1) / 3)) + 18 * Math.ceil((keys.length + 1) / 3)}
                clouds={clouds}
                ax={{ label: t("planning time"), unit: "ms", log: true }}
                ay={{ label: cost }}
                on={on}
                onKey={(k) => k !== on && setOn(k)}
                held={held && { key: held.planner, say: `#${held.seed}` }}
              />
            </Figure>
            <Figure
              title={x === "ms" ? t("Cost over time") : t("Cost over samples")}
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
                height={Math.max(190, 230 - 20 * Math.ceil((keys.length + 1) / 3))}
                curves={curves}
                ax={axis}
                ay={{ label: cost }}
                on={on}
                lines={line ? [{ y: line, label: "" }] : []}
              />
            </Figure>
            <Figure title={t("Share of runs with a path")} note={t("How likely a planner is to have a path by then.")} keys={keys} on={on} onKey={setOn}>
              <Curves name={t("Share of runs with a path")} height={190} curves={share} ax={axis} ay={{ label: "", unit: "%", from: 0, to: 104 }} on={on} />
            </Figure>
            {some.length > 1 && (
              // Many columns need the whole width.
              <div className={some.length > 8 ? "@[640px]:col-span-2" : ""}>
                <Duels
                  rows={some.map((r) => ({
                    key: r.planner,
                    name: name(r.planner),
                    ...face(r.planner),
                    // Without a seed there is one run, and it stands for all of them.
                    once: !usesSeed(r.planner),
                    seen: r.runs.map((x) => ({ seed: x.settings.seed, cost: x.verdict.ok ? x.cost : null })),
                  }))}
                  on={on}
                />
              </div>
            )}
          </div>
        </div>
      </section>
    </About>
  );
}

const best = (r: Run[]) => r.reduce<Run | null>((a, b) => (b.cost !== null && (a === null || b.cost < a.cost!) ? b : a), null);

// The cost of the path that each run holds at a moment, over all runs: the median, and the middle half.
function progress(r: Table, name: string, x: "ms" | "samples"): Curve {
  const g = r.runs.map((q) => q.gains.map((k) => [Math.max(x === "ms" ? 1e-3 : 1, k[x]), k.cost] as const));
  const end = Math.max(most(r.runs.map((q) => (x === "ms" ? q.counts.plan_ms : q.counts.samples))), 1e-3);
  const from = least(g.flatMap((k) => (k[0] ? [k[0][0]] : [])));
  const out: Curve = { key: r.planner, name, ...face(r.planner), p: [], band: [], step: true };
  if (!Number.isFinite(from)) return out;
  const n = 140;
  // How many of its paths each run has had, and what the last of them costs. Moments only go forward, so nothing is read twice.
  const had = new Uint32Array(g.length);
  const holds = new Float64Array(g.length).fill(Infinity);
  for (let i = 0; i <= n; i++) {
    const at = from * (Math.max(end, from) / from) ** (i / n);
    // The path it holds then, which is not always the cheapest so far: some planners look for the earliest arrival.
    g.forEach((k, j) => {
      while (had[j]! < k.length && k[had[j]!]![0] <= at * (1 + 1e-9)) holds[j] = k[had[j]++]![1];
    });
    const v = holds.slice().sort();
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
  return { key: r.planner, name, ...face(r.planner), step: true, p: v.map((a, i) => [a, ((i + 1) / r.runs.length) * 100]) };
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
  const measures = measuresOf(use(map));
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
  const copy = (s: string) => copyText(s, file);
  const latex = () => {
    const all = rows.map(line);
    // A planner without a path has no cost, and is not the best one for it.
    const min = Math.min(...all.map((r) => r.cost[0]!).filter(Number.isFinite));
    const cell = (r: (typeof all)[number]) => {
      if (!Number.isFinite(r.cost[0])) return "--";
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
            `| ${r.name.replace(/\*/g, "\\*")} | ${r.solved} | ${Number.isFinite(r.cost[0]) ? `${fixed(r.cost[0]!, 2)} (${fixed(r.cost[1]!, 2)}–${fixed(r.cost[2]!, 2)})` : "–"} | ${fixed(r.time, 2)} | ${int(r.checks)} |`,
        ),
      "",
    ].join("\n");
  return (
    <Saves
      items={[
        [t("All runs as CSV"), () => save(`${file}.csv`, csv(rows.flatMap((r) => r.runs)), "text/csv")],
        [t("All runs as JSON"), () => save(`${file}.json`, JSON.stringify(rows, null, 1), "application/json")],
        [t("Log for OMPL and Planner Arena"), () => void omplLog(rows, name, file).catch((e: Error) => say(e.message, true))],
        [t("Copy the table for LaTeX"), () => void copy(latex())],
        [t("Copy the table for Markdown"), () => void copy(markdown())],
      ]}
    />
  );
}

// What a result can be saved as.
export function Saves({ items }: { items: [string, () => void][] }) {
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
        items.map(([label, f]) => (
          <button key={label} type="button" className="row" onClick={() => (close(), f())}>
            {label}
          </button>
        ))
      }
    </Drop>
  );
}
