// Several planners over the same seeds: how good, how fast, how reliable, and who beats whom.
import { Download, Pin, Play, Square, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { ask } from "../engine/client";
import type { Map, Run } from "../engine/types";
import { Curves, Figure, Scatter, type Axis, type Curve } from "../parts/Chart";
import { Columns, reveal } from "../parts/Columns";
import { Drop, NumberField, Segments, Select, Switch, Tick } from "../parts/controls";
import { About } from "../parts/paper";
import { Duels, Rows, middle, spread, type Line, type Measure } from "../parts/Rows";
import { least, most, quantile } from "../state/stats";
import { copyText, save } from "../state/files";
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
  lookOf,
  map,
  order,
  pinned,
  planners,
  race,
  say,
  settings,
  slots,
  state,
  type Table,
  tables,
  use,
  usesSeed,
} from "../state/store";
import { version } from "../version";
import { singled } from "../view/Canvas";
import { fixed, full, int, meters, ms, num, t } from "../words/words";
import { Race } from "./Race";
import { no } from "./Settings";
import { Halt, Held, Hurdle, Row, Shared, apartBy, csv, headOf, madeAll, openRun, told, useHurdle } from "./shared";
import { View } from "./View";

const n6 = (x: number) => full(x, 6);
// What can be read off a run on this map.
const measuresOf = (m: Map): Measure<Run>[] => [
  // On still maps the cost is the length.
  { id: "cost", label: () => t("Cost"), unit: changing(m) ? undefined : meters(m), of: (r) => r.cost, say: n6 },
  { id: "length", label: () => t("Length"), unit: meters(m), of: (r) => (r.cost === null ? null : r.verdict.length), say: n6 },
  { id: "arrival", label: () => t("Arrival"), unit: "s", of: (r) => (r.cost === null ? null : r.verdict.duration || null), say: (x) => `${full(x, 4)} s` },
  { id: "time", label: () => t("Planning time"), unit: "ms", of: (r) => r.counts.plan_ms + r.counts.post_ms, log: true, say: ms },
  { id: "first", label: () => t("Time to the first path"), unit: "ms", of: (r) => r.counts.first_ms, log: true, say: ms },
  { id: "samples", label: () => t("Samples"), of: (r) => r.counts.samples || null, log: true, say: int },
  { id: "checks", label: () => t("Collision checks"), of: (r) => r.counts.checks, log: true, say: int },
  { id: "nodes", label: () => t("Nodes"), of: (r) => r.counts.nodes || null, log: true, say: int },
  {
    id: "clearance",
    label: () => t("Clearance"),
    unit: meters(m),
    of: (r) => (r.cost === null ? null : r.verdict.clearance === null ? null : Math.max(0, r.verdict.clearance)),
    more: true,
    say: (x) => fixed(x, 3),
  },
];

export function Compare() {
  const rows = use(tables);
  const racing = use(contest).what === "race";
  useEffect(() => () => singled.set(null), []);
  // Where one part of the page has room at a time, it begins with what can be asked until there is an answer.
  useEffect(() => void (tables.get().length || reveal("left")), []);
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
  // The same two as on the Plan page: what is set there counts here, and the other way round.
  const s = use(settings);
  const both = (x: Partial<typeof s>) => settings.set({ ...settings.get(), ...x });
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
          <NumberField label={t("Samples")} value={s.samples} onChange={(x) => both({ samples: x! })} min={1} max={5_000_000} whole step={500} />
        </div>
        <div className="mt-2">
          <Switch label={t("Stop at the first path")} on={s.stop_at_goal} onChange={(x) => both({ stop_at_goal: x })} />
        </div>
        <Shared ids={all.filter((p) => c.list.includes(p.id) && !refused[p.id]).map((p) => p.id)} />
      </div>
      <div className="pane-foot flex-col">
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
            onClick={() => (reveal(racing ? "map" : "right"), void (racing ? race() : compare(alikeMade)))}
          >
            <Play />
            {racing ? t("Race") : t("Compare")}
          </button>
        )}
      </div>
    </section>
  );
}

// Whether two runs of a planner were told the same.
const alikeMade = (a: Run, b: Run) => told(a.settings) === told(b.settings);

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
  const on = use(singled)?.key ?? null;
  const held = use(pinned);
  const busy = use(comparing) !== null;
  const setOn = (k: string | null) => singled.set(k ? { key: k, seed: best(rows.find((r) => r.key === k)?.runs ?? [])?.settings.seed ?? -1 } : null);
  const uses = (id: string) => list.find((p) => p.id === id)?.uses ?? [];
  // A planner that is there more than once has its settings behind its name.
  const subs = Object.fromEntries(
    [...new Set(rows.map((r) => r.planner))].flatMap((id) => {
      const all = rows.filter((r) => r.planner === id && r.runs.length);
      const words = apartBy(
        all.map((r) => r.runs[0]!),
        uses(id),
        m,
      );
      return all.map((r, i) => [r.key, words[i]!]);
    }),
  );
  const alone = (r: Table) => list.find((p) => p.id === r.planner)?.name ?? r.planner;
  const name = (r: Table) => [alone(r), subs[r.key]].filter(Boolean).join(", ");
  const keep = rows.every((r) => r.kept);
  const measures = measuresOf(m);
  const by = measures.find((q) => q.id === what && (what !== "arrival" || changing(m))) ?? measures[0]!;
  const cost: Axis = changing(m) ? { label: t("action") } : { label: t("length"), unit: meters(m) };
  const some = rows.filter((r) => r.runs.length);
  const place = (r: Run) => ({ key: rows.find((q) => q.runs.includes(r))!.key, seed: r.settings.seed });
  const peek = (r: Run) => singled.set(place(r));
  // The same one once more lets it go.
  const pick = (r: Run) => pinned.set(held && held.key === place(r).key && held.seed === r.settings.seed ? null : place(r));
  const row = held && rows.find((r) => r.key === held.key);
  const run = row && row.runs.find((r) => r.settings.seed === held.seed);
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
        return { key: r.key, name: name(r), ...lookOf(r), p, mid: p.length ? ([mid("x"), mid("y")] as [number, number]) : undefined };
      }),
    [rows, list, held],
  );
  const when = useMemo(() => moments(some, x), [rows, x]);
  const curves = useMemo(() => some.map((r) => progress(r, name(r), x, when)).filter((c) => c.p.length), [rows, list, when]);
  const share = useMemo(() => some.map((r) => solved(r, name(r), x, when)), [rows, list, when]);
  const axis: Axis = x === "ms" ? { label: t("planning time"), unit: "ms", log: true } : { label: t("samples"), log: true };
  const keys = some.map((r) => ({ key: r.key, name: name(r), ...lookOf(r) }));
  // With first paths only nothing falls but the share of runs without one, and that has a chart of its own.
  const better = some.some((r) => r.runs.some((q) => q.gains.length > 1));
  const all = some.every((r) => r.runs.every((q) => q.cost !== null));
  const over = (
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
  );
  const seeds = some.flatMap((r) => (usesSeed(r.planner) ? r.runs.map((q) => q.settings.seed) : []));
  const made: [string, string][] = [
    ...(seeds.length ? [[t("Seed"), least(seeds) < most(seeds) ? `${least(seeds)}–${most(seeds)}` : String(seeds[0])] as [string, string]] : []),
    ...madeAll(
      some.map((r) => ({ name: alone(r), run: r.runs[0]!, uses: uses(r.planner) })),
      m,
    ),
  ];
  const table: Line<Run>[] = rows.map((r) => ({
    key: r.key,
    name: alone(r),
    sub: subs[r.key],
    ...lookOf(r),
    runs: r.runs,
    of: r.of,
    drop: r.kept ? () => tables.set(rows.filter((q) => q !== r)) : undefined,
  }));
  return (
    <About value={m.name || ""}>
      <section className="pane" aria-label={t("Result")}>
        <div className="pane-head">
          <h2 className="flex-1 truncate">{headOf(was, now)}</h2>
          <Halt of={comparing} stop={endCompare} />
          {!stale && !busy && (
            <button
              type="button"
              className="btn"
              aria-pressed={keep}
              data-tip={t("Leaves these rows beside the next comparison")}
              onClick={() => tables.set(rows.map((r) => ({ ...r, kept: !keep })))}
            >
              <Pin />
              {t("Keep")}
            </button>
          )}
          <Exports rows={some} name={name} file={m.name || "comparison"} made={made.map(([k, v]) => `${k}: ${v}`).join("; ")} />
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
            held={held}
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
          {run && (
            <Held
              name={name(row)}
              seed={run.settings.seed}
              said={run.cost === null ? t("no path") : num(run.cost, 6)}
              onOpen={stale ? undefined : () => openRun(run.settings)}
              onClose={() => pinned.set(null)}
            />
          )}
          <div className="mt-6 grid gap-x-7 gap-y-6 @[640px]:grid-cols-2">
            {/* The dots are named where they are, so this one has no key. */}
            <Figure
              title={t("Cost against planning time")}
              note={t("Every run as a dot, the medians as rings. Down and to the left is better.")}
              on={on}
              onKey={setOn}
            >
              <Scatter
                name={t("Cost against planning time")}
                height={210}
                clouds={clouds}
                ax={{ label: t("planning time"), unit: "ms", log: true }}
                ay={cost}
                on={on}
                onKey={(k) => k !== on && setOn(k)}
                held={held && { key: held.key, say: `#${held.seed}` }}
              />
            </Figure>
            {better && (
              <Figure
                title={`${x === "ms" ? t("Cost over time") : t("Cost over samples")}${all ? "" : `, ${t("all runs")}`}`}
                note={t("Median of all runs, from where half of them have a path. The band is the middle half: point at a planner for its own.")}
                keys={[...keys, ...(line ? [{ key: "best", name: t("best of all {0}", n6(line)), color: "var(--ink-2)", dash: true }] : [])]}
                on={on}
                onKey={setOn}
                tools={over}
              >
                <Curves
                  name={t("Cost over the search")}
                  grow
                  height={210}
                  curves={curves}
                  ax={axis}
                  ay={cost}
                  on={on}
                  lines={line ? [{ y: line, label: "", name: t("best of all {0}", n6(line)), key: "best" }] : []}
                />
              </Figure>
            )}
            <Figure
              title={t("Share of runs with a path")}
              note={t("How likely a planner is to have a path by then.")}
              keys={keys}
              on={on}
              onKey={setOn}
              tools={better ? undefined : over}
            >
              <Curves
                name={t("Share of runs with a path")}
                grow
                height={190}
                curves={share}
                ax={axis}
                ay={{ label: "", unit: "%", from: 0, to: 104 }}
                on={on}
              />
            </Figure>
            {some.length > 1 && (
              // Many columns need the whole width.
              <div className={some.length > 8 ? "@[640px]:col-span-2" : ""}>
                <Duels
                  rows={some.map((r) => ({
                    key: r.key,
                    name: name(r),
                    ...lookOf(r),
                    // Without a seed there is one run, and it stands for all of them.
                    once: !usesSeed(r.planner),
                    seen: r.runs.map((x) => ({ seed: x.settings.seed, cost: x.verdict.ok ? x.cost : null })),
                  }))}
                  on={on}
                />
              </div>
            )}
          </div>
          <div className="part">
            <h3 className="mb-1.5">{t("Settings")}</h3>
            <dl className="grid gap-x-7 gap-y-1 @[640px]:grid-cols-2">
              {made.map(([k, v]) => (
                <Row key={k} k={k} v={v} />
              ))}
            </dl>
          </div>
        </div>
      </section>
    </About>
  );
}

const best = (r: Run[]) => r.reduce<Run | null>((a, b) => (b.cost !== null && (a === null || b.cost < a.cost!) ? b : a), null);

// The moments at which all planners are compared, from the first path of any of them to the end of the last run, equally far
// from each other on a scale of powers. The curves go smoothly through what was measured then.
function moments(rows: Table[], x: "ms" | "samples"): number[] {
  const all = rows.flatMap((r) => r.runs);
  const from = least(all.flatMap((q) => (q.gains[0] ? [Math.max(x === "ms" ? 1e-3 : 1, q.gains[0][x])] : [])));
  if (!Number.isFinite(from)) return [];
  const end = Math.max(most(all.map((q) => (x === "ms" ? q.counts.plan_ms : q.counts.samples))), from);
  const n = 32;
  return end > from ? Array.from({ length: n + 1 }, (_, i) => from * (end / from) ** (i / n)) : [from];
}

// The cost of the path that each run holds at a moment, over all runs: the median, and the middle half.
function progress(r: Table, name: string, x: "ms" | "samples", when: number[]): Curve {
  const g = r.runs.map((q) => q.gains.map((k) => [Math.max(x === "ms" ? 1e-3 : 1, k[x]), k.cost] as const));
  const out: Curve = { key: r.key, name, ...lookOf(r), p: [], band: [], smooth: true };
  // How many of its paths each run has had, and what the last of them costs. Moments only go forward, so nothing is read twice.
  const had = new Uint32Array(g.length);
  const holds = new Float64Array(g.length).fill(Infinity);
  for (const at of when) {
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

function solved(r: Table, name: string, x: "ms" | "samples", when: number[]): Curve {
  const v = r.runs.flatMap((q) => (q.gains[0] ? [Math.max(x === "ms" ? 1e-3 : 1, q.gains[0][x])] : []));
  const p = when.map((at): [number, number] => [at, (v.filter((a) => a <= at * (1 + 1e-9)).length / r.runs.length) * 100]);
  // From the last moment at which it had none.
  const from = p.findIndex((q) => q[1] > 0);
  return { key: r.key, name, ...lookOf(r), smooth: true, p: from < 0 ? [] : p.slice(Math.max(0, from - 1)) };
}

// What the engine counts of the runs, for each planner under its name.
const lines = (rows: Table[], name: (r: Table) => string) =>
  rows.map((r) => [
    name(r),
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
  ]);

// The runs as a benchmark log of OMPL, which its own statistics and Planner Arena read.
async function omplLog(rows: Table[], name: (r: Table) => string, file: string) {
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
    planners: lines(rows, name),
  });
  save(`${file}.log`, text, "text/plain");
}

function Exports({ rows, name, file, made }: { rows: Table[]; name: (r: Table) => string; file: string; made: string }) {
  const of = use(compared)!;
  // What the runs have in common, and a table of it, as `rrtisan bench` counts and writes them.
  type Counted = { text: string; maps: { rows: object[]; duels: (number | null)[][] }[] };
  const mean = use(middle) === "average";
  const table = (form: "latex" | "markdown") => ask<Counted>({ op: "table", form, mean, maps: [[of.name ?? "", lines(rows, name)]] });
  const copy = (form: "latex" | "markdown") =>
    copyText(
      // Under the table, what it was made with.
      table(form).then((r) => `${r.text.trimEnd()}\n${form === "latex" ? `% ${made}` : `\n${made.replace(/\*/g, "\\*")}`}\n`),
      file,
    );
  // In the form of `rrtisan bench --json`.
  const json = async () => {
    const [m] = (await table("markdown")).maps;
    const all = rows.map((r, i) => ({ ...m!.rows[i], map: of.name ?? "", planner: r.planner, name: name(r), all: r.runs }));
    const duels = [{ map: of.name ?? "", names: rows.map(name), share: m!.duels }];
    save(`${file}.json`, JSON.stringify({ version, rows: all, duels }, null, 1), "application/json");
  };
  return (
    <Saves
      items={[
        [
          t("All runs as CSV"),
          () =>
            save(
              `${file}.csv`,
              csv(
                rows.flatMap((r) => r.runs),
                of,
              ),
              "text/csv",
            ),
        ],
        [t("All runs as JSON"), () => void json().catch((e: Error) => say(e.message, true))],
        [t("Log for OMPL and Planner Arena"), () => void omplLog(rows, name, file).catch((e: Error) => say(e.message, true))],
        [t("Copy the table for LaTeX"), () => void copy("latex")],
        [t("Copy the table for Markdown"), () => void copy("markdown")],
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
