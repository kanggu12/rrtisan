// Several planners over the same seeds: how good, how fast, how reliable, and who beats whom.
import { Download, Play, Square, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Run } from "../engine/types";
import { Curves, Figure, Scatter, ticks, useWidth, type Axis, type Curve } from "../parts/Chart";
import { Drop, NumberField, Segments, Select, Switch } from "../parts/controls";
import { quantile } from "../parts/Strip";
import { save } from "../files";
import { choose, chosen, colour, compare, compared, comparing, endCompare, map, planners, say, slots, state, tables, use, type Table } from "../store";
import { singled, stage } from "../view/Canvas";
import { fixed, int, ms, num, t } from "../words";
import { no, order } from "./Settings";

// What can be read off a run: its name, its value, whether less is better, and whether it spans decades.
type Measure = { id: string; label: () => string; of: (r: Run) => number | null; log?: boolean; more?: boolean; say: (x: number) => string };
const n5 = (x: number) => num(x, 5);
const measures: Measure[] = [
  { id: "cost", label: () => t("Cost"), of: (r) => r.cost, say: n5 },
  { id: "length", label: () => t("Length"), of: (r) => (r.cost === null ? null : r.verdict.length), say: n5 },
  { id: "time", label: () => t("Planning time"), of: (r) => r.counts.plan_ms + r.counts.post_ms, log: true, say: ms },
  { id: "first", label: () => t("Time to the first path"), of: (r) => r.counts.first_ms, log: true, say: ms },
  { id: "checks", label: () => t("Collision checks"), of: (r) => r.counts.checks, log: true, say: int },
  { id: "nodes", label: () => t("Nodes"), of: (r) => r.counts.nodes || null, log: true, say: int },
  { id: "clearance", label: () => t("Clearance"), of: (r) => (r.cost === null ? null : r.verdict.clearance === null ? null : Math.max(0, r.verdict.clearance)), more: true, say: (x) => num(x, 3) },
];

const values = (rows: Run[], m: Measure) => rows.flatMap((r) => (m.of(r) === null ? [] : [m.of(r)!])).sort((a, b) => a - b);

export function Compare() {
  const s = use(stage);
  const rows = use(tables);
  const [left, right] = [useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null)];
  const has = rows.length > 0;
  useLayoutEffect(() => {
    if (!s) return;
    const fit = () => s.insets({ l: (left.current?.offsetWidth ?? 0) + 24, r: has && right.current ? right.current.offsetWidth + 24 : 12, t: 60, b: 12 });
    const o = new ResizeObserver(fit);
    [left, right].forEach((r) => r.current && o.observe(r.current));
    fit();
    return () => o.disconnect();
  }, [s, has]);
  useEffect(() => () => singled.set(null), []);
  return (
    <div className="pointer-events-none fixed inset-x-3 top-[60px] bottom-3 flex justify-between gap-3 *:pointer-events-auto">
      <div ref={left} className="flex w-[292px] flex-none flex-col">
        <Setup />
      </div>
      {has && (
        <div ref={right} className="flex w-[clamp(480px,56vw,1080px)] flex-col">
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
  use(slots);
  const refused = st?.ok ? st.is.refused : {};
  const set = (x: Partial<typeof c>) => chosen.set({ ...chosen.get(), ...x });
  const some = list.some((p) => c.list.includes(p.id) && !refused[p.id]);
  const all = order.flatMap((id) => list.filter((p) => p.id === id));
  return (
    <section className="pane" aria-label={t("Comparison")}>
      <div className="pane-head">
        <h2>{t("Comparison")}</h2>
      </div>
      <div className="pane-body">
        <div className="-mx-4">
          {all.map((p) => {
            const why = no(p.id, refused);
            const on = c.list.includes(p.id) && !why;
            return (
              <button key={p.id} type="button" role="checkbox" aria-checked={on} disabled={!!why} className="row !min-h-7 !px-4" data-tip={t(p.idea)} onClick={() => choose(p.id, !on)}>
                <span className="grid size-4 flex-none place-items-center border" style={on ? { background: colour(p.id), borderColor: colour(p.id) } : { borderColor: "var(--field-line)", background: "var(--field)" }}>
                  {on && (
                    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                      <path d="M1.5 5.2 4 7.7 8.5 2.6" fill="none" stroke="#fff" strokeWidth="2" />
                    </svg>
                  )}
                </span>
                <span className="min-w-0 flex-1 truncate">{p.name}</span>
                {why && <span className="text-xs">{why}</span>}
              </button>
            );
          })}
        </div>
        <div className="part grid grid-cols-2 gap-3">
          <NumberField label={t("Seeds")} value={c.seeds} onChange={(x) => set({ seeds: x! })} min={1} max={1000} whole step={10} />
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
          <button type="button" className="btn btn-main flex-1" disabled={!some || !st?.ok} onClick={() => void compare()}>
            <Play />
            {t("Compare")}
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
  const by = measures.find((q) => q.id === what)!;
  const cost = (m.duration ?? 0) > 0 ? t("action") : t("length");
  const some = rows.filter((r) => r.runs.length);
  const pick = (r: Run) => singled.set({ planner: r.settings.planner, seed: r.settings.seed });
  const line = (() => {
    const c = values(
      rows.flatMap((r) => r.runs),
      measures[0]!,
    );
    return c.length ? c[0]! : 0;
  })();

  const clouds = useMemo(
    () =>
      some.map((r) => {
        const p = r.runs.filter((q) => q.cost !== null).map((q) => ({ x: Math.max(1e-3, q.counts.plan_ms + q.counts.post_ms), y: q.cost!, say: `#${q.settings.seed}`, pick: () => pick(q) }));
        const mid = (k: "x" | "y") => quantile(p.map((q) => q[k]).sort((a, b) => a - b), 0.5);
        return { key: r.planner, name: name(r.planner), color: colour(r.planner), p, mid: p.length ? ([mid("x"), mid("y")] as [number, number]) : undefined };
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [rows, list],
  );
  const curves = useMemo(() => some.map((r) => progress(r, name(r.planner), x)).filter((c) => c.p.length), [rows, list, x]);
  const share = useMemo(() => some.map((r) => solved(r, name(r.planner), x)), [rows, list, x]);
  const axis: Axis = x === "ms" ? { label: "ms", log: true } : { label: t("samples"), log: true };
  const keys = some.map((r) => ({ key: r.planner, name: name(r.planner), color: colour(r.planner) }));
  const stale = of !== m;
  return (
    <section className="pane" aria-label={t("Result")}>
      <div className="pane-head">
        <h2 className="flex-1 truncate">{stale ? t("Result for an earlier state of the map") : t("Result")}</h2>
        <Exports rows={some} name={name} file={m.name || "comparison"} />
        <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Remove the result")} data-tip={t("Remove the result")} onClick={() => (endCompare(), tables.set([]))}>
          <X />
        </button>
      </div>
      <div className="pane-body @container">
        <Rows rows={rows} by={by} name={name} on={on} onKey={setOn} pick={pick} head={<Select label={t("Measure")} value={what} onChange={setWhat} options={measures.map((q) => ({ value: q.id, label: q.label(), hint: q.more ? t("more is better") : undefined }))} />} />
        <div className="mt-6 grid gap-x-7 gap-y-6 @[640px]:grid-cols-2">
          <Figure title={t("What a better path costs")} note={t("Every run as a dot, the medians with their names. Down and to the left is better.")}>
            <Scatter name={t("What a better path costs")} clouds={clouds} ax={{ label: "ms", log: true }} ay={{ label: cost }} on={on} onKey={(k) => k !== on && setOn(k)} line={undefined} />
          </Figure>
          <Figure
            title={t("Cost over the search")}
            note={t("Median of all runs, with the middle half as a band. It begins where half of the runs have a path.")}
            keys={keys}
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
            <Curves name={t("Cost over the search")} height={230 - 20 * Math.ceil(keys.length / 3)} curves={curves} ax={axis} ay={{ label: cost }} on={on} lines={line ? [{ y: line, label: t("best of all {0}", n5(line)) }] : []} />
          </Figure>
          <Figure title={t("Share of runs with a path")} note={t("How likely a planner is to have a path by then.")} keys={keys} on={on} onKey={setOn}>
            <Curves name={t("Share of runs with a path")} height={190} curves={share} ax={axis} ay={{ label: "%", from: 0, to: 104, say: (v) => num(v, 3) }} on={on} />
          </Figure>
          {some.length > 1 && <Duels rows={some} name={name} on={on} />}
        </div>
      </div>
    </section>
  );
}

const best = (r: Run[]) => r.reduce<Run | null>((a, b) => (b.cost !== null && (a === null || b.cost < a.cost!) ? b : a), null);

// Each planner as a line of runs on one axis: where they lie, their middle half and their median.
function Rows({ rows, by, name, on, onKey, pick, head }: { rows: Table[]; by: Measure; name: (id: string) => string; on: string | null; onKey: (k: string | null) => void; pick: (r: Run) => void; head: React.ReactNode }) {
  const [box, w] = useWidth();
  const all = rows.map((r) => ({ r, v: values(r.runs, by) }));
  const flat = all.flatMap((a) => a.v).filter((x) => !by.log || x > 0);
  const [lo, hi] = flat.length ? [Math.min(...flat), Math.max(...flat)] : [0, 1];
  const f = by.log ? (x: number) => Math.log10(Math.max(x, 1e-9)) : (x: number) => x;
  const at = (x: number) => 6 + (hi > lo ? (f(x) - f(lo)) / (f(hi) - f(lo)) : 0.5) * Math.max(1, w - 12);
  const med = all.map((a) => (a.v.length ? quantile(a.v, 0.5) : NaN)).filter(Number.isFinite);
  const top = by.more ? Math.max(...med) : Math.min(...med);
  const cols = "grid grid-cols-[minmax(130px,190px)_minmax(0,1fr)_74px_64px] items-center gap-x-3";
  return (
    <figure>
      <div className={`${cols} mb-1 text-xs text-ink-3`}>
        <div className="text-[13px] text-ink">{head}</div>
        <span />
        <span className="text-right">{t("median")}</span>
        <span className="text-right">{t("solved")}</span>
      </div>
      <div className="relative">
        {all.map(({ r, v }, i) => {
          const [a, m, b] = v.length ? [0.25, 0.5, 0.75].map((p) => quantile(v, p)) : [NaN, NaN, NaN];
          const ok = r.runs.filter((q) => q.verdict.ok).length;
          return (
            <div key={r.planner} className={`${cols} -mx-2 h-[30px] px-2 transition-colors`} style={{ background: on === r.planner ? "var(--accent-soft)" : undefined }} onPointerEnter={() => onKey(r.planner)} onPointerLeave={() => onKey(null)}>
              <span className="flex min-w-0 items-center gap-2">
                <span className="size-2 flex-none" style={{ background: colour(r.planner) }} />
                <span className="truncate">{name(r.planner)}</span>
              </span>
              <div ref={i ? undefined : box} className="h-full min-w-0">
                <svg width={w} height="30" className="block" role="img" aria-label={v.length ? `${name(r.planner)}: ${by.say(m!)}` : name(r.planner)}>
                  <path d={`M0 15.5H${w}`} className="stroke-[var(--line)]" />
                  {v.length > 1 && <rect x={at(a!)} y="10" width={Math.max(1, at(b!) - at(a!))} height="11" fill={colour(r.planner)} opacity="0.3" />}
                  {r.runs.map((q) => {
                    const x = by.of(q);
                    return x === null || (by.log && x <= 0) ? null : (
                      <g key={q.settings.seed} data-tip={`#${q.settings.seed}: ${by.say(x)}`} className="cursor-pointer" onPointerEnter={() => pick(q)}>
                        <rect x={at(x) - 3} y="4" width="6" height="22" fill="transparent" />
                        <path d={`M${at(x).toFixed(1)} 8V23`} stroke={colour(r.planner)} strokeWidth="1.5" opacity={v.length > 60 ? 0.45 : 0.75} />
                      </g>
                    );
                  })}
                  {v.length > 0 && <path d={`M${at(m!)} 5V26`} className="stroke-[var(--ink)]" strokeWidth="2.5" />}
                </svg>
              </div>
              <span className={`mono text-right ${m === top ? "font-semibold" : ""}`}>{v.length ? by.say(m!) : "–"}</span>
              <span className={`mono text-right ${ok < r.runs.length ? "text-[var(--warn)]" : "text-ink-3"}`}>{`${ok}/${r.of}`}</span>
            </div>
          );
        })}
        <div className={cols}>
          <span />
          <svg width={w} height="16" aria-hidden="true">
            {flat.length > 0 &&
              ticks(lo, hi, Math.max(2, Math.floor(w / 70)), by.log).map((x) => (
                <text key={x} x={at(x)} y="12" textAnchor={at(x) < 20 ? "start" : at(x) > w - 20 ? "end" : "middle"} className="fill-[var(--ink-3)] text-[11px] tabular-nums">
                  {num(x, 4)}
                </text>
              ))}
          </svg>
        </div>
      </div>
    </figure>
  );
}

// The best cost of each run at a moment, over all runs: the median, and the middle half.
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
        let c = Infinity;
        for (const [when, cost] of k) if (when <= at * (1 + 1e-9)) c = Math.min(c, cost);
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
  const v = r.runs
    .flatMap((q) => (q.gains[0] ? [Math.max(x === "ms" ? 1e-3 : 1, q.gains[0][x])] : []))
    .sort((a, b) => a - b);
  return { key: r.planner, name, color: colour(r.planner), step: true, p: v.map((a, i) => [a, ((i + 1) / r.runs.length) * 100]) };
}

// On how many of the common seeds the planner of the row has the better path. Blue for more than half, red for less.
function Duels({ rows, name, on }: { rows: Table[]; name: (id: string) => string; on: string | null }) {
  const cell = (a: Table, b: Table) => {
    const other = new Map(b.runs.map((r) => [r.settings.seed, r.cost ?? Infinity]));
    let [win, n] = [0, 0];
    // A planner without a seed has one run, which meets all of the other.
    const pairs = a.of === 1 ? b.runs.map((r) => [a.runs[0]!.cost ?? Infinity, r.cost ?? Infinity]) : a.runs.map((r) => [r.cost ?? Infinity, b.of === 1 ? (b.runs[0]!.cost ?? Infinity) : (other.get(r.settings.seed) ?? NaN)]);
    for (const [x, y] of pairs as [number, number][]) {
      if (Number.isNaN(y)) continue;
      n++;
      // Equal up to a millionth is a draw.
      win += Math.abs(x - y) <= 1e-6 * Math.abs(y) || x === y ? 0.5 : x < y ? 1 : 0;
    }
    return n ? win / n : null;
  };
  return (
    <figure>
      <figcaption className="mb-1 flex min-h-[30px] items-center font-semibold">
        <span data-tip={t("Share of seeds on which the planner of the row finds the better path than the one of the column.")}>{t("Who beats whom")}</span>
      </figcaption>
      <div className="grid gap-[2px] text-xs" style={{ gridTemplateColumns: `minmax(0,132px) repeat(${rows.length}, minmax(0,1fr))` }}>
        <span />
        {rows.map((b) => (
          <span key={b.planner} className="flex h-6 items-end justify-center pb-1" data-tip={name(b.planner)}>
            <span className="size-2.5" style={{ background: colour(b.planner) }} />
          </span>
        ))}
        {rows.map((a) => (
          <div key={a.planner} className="contents">
            <span className="flex h-7 min-w-0 items-center gap-1.5 pr-2" style={{ opacity: on && on !== a.planner ? 0.45 : 1 }}>
              <span className="size-2.5 flex-none" style={{ background: colour(a.planner) }} />
              <span className="truncate">{name(a.planner)}</span>
            </span>
            {rows.map((b) => {
              const v = a === b ? null : cell(a, b);
              // From grey in the middle to full at the ends.
              const k = v === null ? 0 : Math.abs(v - 0.5) * 2;
              return (
                <span
                  key={b.planner}
                  className="grid h-7 place-items-center tabular-nums"
                  style={{ background: v === null ? "transparent" : `color-mix(in oklab, ${v > 0.5 ? "var(--p1)" : "var(--bad-dot)"} ${(k * 78).toFixed(0)}%, var(--track))`, color: k > 0.55 ? "#fff" : "var(--ink)", opacity: on && on !== a.planner ? 0.45 : 1 }}
                  data-tip={v === null ? undefined : t("{0} beats {1} on {2} % of the seeds", name(a.planner), name(b.planner), fixed(v * 100, 0))}
                >
                  {v === null ? "" : fixed(v * 100, 0)}
                </span>
              );
            })}
          </div>
        ))}
      </div>
      <p className="mt-1.5 text-xs text-ink-3">{t("percent of the seeds on which the row is better than the column")}</p>
    </figure>
  );
}

function Exports({ rows, name, file }: { rows: Table[]; name: (id: string) => string; file: string }) {
  const line = (r: Table) => {
    const q = (m: Measure, p: number) => quantile(values(r.runs, m), p);
    const [c, time, checks] = [measures[0]!, measures[2]!, measures[4]!];
    return { name: name(r.planner), solved: `${r.runs.filter((x) => x.verdict.ok).length}/${r.runs.length}`, cost: [q(c, 0.5), q(c, 0.25), q(c, 0.75)], time: q(time, 0.5), checks: q(checks, 0.5) };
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
    return ["\\begin{tabular}{lrrrr}", "\\toprule", "Planner & Solved & Cost, median (quartiles) & Time (ms) & Checks \\\\", "\\midrule", ...all.map((r) => `${r.name.replace(/\*/g, "$^*$")} & ${r.solved} & ${cell(r)} & ${fixed(r.time, 2)} & ${int(r.checks)} \\\\`), "\\bottomrule", "\\end{tabular}", ""].join("\n");
  };
  const markdown = () => ["| Planner | Solved | Cost, median (quartiles) | Time (ms) | Checks |", "|---|--:|--:|--:|--:|", ...rows.map(line).map((r) => `| ${r.name.replace(/\*/g, "\\*")} | ${r.solved} | ${fixed(r.cost[0]!, 2)} (${fixed(r.cost[1]!, 2)}–${fixed(r.cost[2]!, 2)}) | ${fixed(r.time, 2)} | ${int(r.checks)} |`), ""].join("\n");
  const csv = () => ["planner,seed,solved,cost,length,clearance,first_ms,plan_ms,post_ms,samples,nodes,checks,hash", ...rows.flatMap((r) => r.runs.map((x) => [x.settings.planner, x.settings.seed, x.verdict.ok, x.cost ?? "", x.verdict.length, x.verdict.clearance ?? "", x.counts.first_ms ?? "", x.counts.plan_ms, x.counts.post_ms, x.counts.samples, x.counts.nodes, x.counts.checks, x.hash].join(","))), ""].join("\n");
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
