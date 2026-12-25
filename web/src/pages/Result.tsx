// What came out: the shown run, and all runs of this map.
import { Check, Download, Trash2, TriangleAlert } from "lucide-react";
import { useMemo } from "react";
import { Segments } from "../parts/controls";
import { Analysis } from "./Analysis";
import { charts, clear, edit, map, plan, planners, runs, seal, show, shown, use, type Done } from "../store";
import { Strip } from "../parts/Strip";
import { fixed, int, ms, num, t } from "../words";
import { save } from "../files";

const Row = ({ k, v, tip }: { k: string; v: string; tip?: string }) => (
  <div className="flex justify-between gap-3" data-tip={tip}>
    <dt className="text-ink-3">{k}</dt>
    <dd className="mono text-right">{v}</dd>
  </div>
);

export function Result() {
  const d = use(shown);
  const all = use(runs);
  const list = use(planners);
  const m = use(map);
  const deep = use(charts);
  const name = (id: string) => list.find((p) => p.id === id)?.name ?? id;
  const groups = useMemo(() => {
    const g = new Map<number, Done[]>();
    for (const r of all) g.set(r.group, [...(g.get(r.group) ?? []), r]);
    return [...g.values()].reverse();
  }, [all]);
  // One scale for all runs of the map, from the best to the worst.
  const costs = all.flatMap((r) => (r.run.cost === null ? [] : [r.run.cost]));
  const range: [number, number] = [Math.min(...costs), Math.max(...costs)];
  if (!d) return null;
  const csv = () => {
    const head = "planner,seed,solved,cost,length,clearance,first_ms,plan_ms,post_ms,samples,nodes,checks,hash";
    const rows = all.map(({ run: x }) => [x.settings.planner, x.settings.seed, x.verdict.ok, x.cost ?? "", x.verdict.length, x.verdict.clearance ?? "", x.counts.first_ms ?? "", x.counts.plan_ms, x.counts.post_ms, x.counts.samples, x.counts.nodes, x.counts.checks, x.hash].join(","));
    save(`${m.name || "runs"}.csv`, [head, ...rows].join("\n") + "\n", "text/csv");
  };
  return (
    <section className="pane" aria-label={t("Result")}>
      <div className="pane-head">
        <h2 className="flex-1 truncate">{name(d.run.settings.planner)}</h2>
      </div>
      <div className="pane-body">
        <RunHead d={d} />
        <div className="mt-3">
          <Segments
            label={t("Result")}
            value={deep ? "charts" : "numbers"}
            onChange={(v) => charts.set(v === "charts")}
            options={[
              { value: "numbers", label: t("Numbers") },
              { value: "charts", label: t("Charts") },
            ]}
          />
        </div>
        {deep ? <Analysis d={d} group={all.filter((r) => r.group === d.group)} /> : <Numbers d={d} />}
        <div className="part !px-0 !pb-0">
          <div className="flex items-center pr-2 pl-4">
            <h3 className="flex-1">{t("Runs on this map")}</h3>
            <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Save all runs as CSV")} data-tip={t("Save all runs as CSV")} onClick={csv}>
          <Download />
        </button>
            <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Remove all runs")} data-tip={t("Remove all runs")} onClick={clear}>
              <Trash2 />
            </button>
          </div>
          {groups.map((g) => (
            <Group key={g[0]!.group} g={g} on={d} name={name(g[0]!.run.settings.planner)} range={range} />
          ))}
        </div>
      </div>
    </section>
  );
}

function Group({ g, on, name, range }: { g: Done[]; on: Done; name: string; range: [number, number] }) {
  const here = g.some((r) => r.id === on.id);
  const costs = g.flatMap((r) => (r.run.cost === null ? [] : [r.run.cost])).sort((a, b) => a - b);
  const best = g.reduce((a, b) => ((b.run.cost ?? Infinity) < (a.run.cost ?? Infinity) ? b : a));
  return (
    <div className={here ? "bg-[var(--accent-soft)]" : ""}>
      <button type="button" className="row !min-h-7 !gap-2 !px-4" onClick={() => void show(best)}>
        <span className="min-w-0 flex-1 truncate">{name}</span>
        {g.length > 1 ? (
          <span className="text-xs text-ink-3">{costs.length < g.length ? t("{0} of {1} solved", costs.length, g.length) : `× ${g.length}`}</span>
        ) : (
          <span className="mono text-xs text-ink-3">#{g[0]!.run.settings.seed}</span>
        )}
        <span className="mono w-16 text-right">{num(costs[0], 5)}</span>
      </button>
      {g.length > 1 && costs.length > 1 && (
        <div className="px-4 pb-2">
          <Strip range={range} marks={g.flatMap((r) => (r.run.cost === null ? [] : [{ x: r.run.cost, on: r.id === on.id, tip: `#${r.run.settings.seed}: ${num(r.run.cost, 6)}`, pick: () => void show(r) }]))} />
        </div>
      )}
    </div>
  );
}

// How much farther away the path must be for the flight not to touch, with a fifth to spare, in two digits.
function room(d: Done): number {
  const x = (map.get().vehicle.margin + Math.max(0, -(d.flight?.clearance ?? 0))) * 1.2;
  const k = 10 ** (Math.floor(Math.log10(x)) - 1);
  return +(Math.ceil(x / k) * k).toPrecision(2);
}

const isExact = (r: Done["run"]) => r.note.includes("exact:");

function RunHead({ d }: { d: Done }) {
  const r = d.run;
  const exact = isExact(r);
  return (
    <>
        <div className="flex items-baseline gap-2">
          <span className={`text-[28px] leading-[34px] font-semibold tracking-tight ${r.cost === null ? "" : "text-gold-ink"}`}>{r.cost === null ? t("No path") : num(r.cost, 6)}</span>
          {r.cost !== null && <span className="text-ink-3">{r.verdict.action !== null ? t("action") : t("length")}</span>}
        </div>
        {r.cost === null && r.counts.samples > 0 && <p className="text-xs text-ink-3">{t("{0} samples did not lead to one.", int(r.counts.samples))}</p>}
        {r.cost !== null && (
          <p className={`mt-1 flex items-start gap-1.5 text-xs ${r.verdict.ok ? "text-ok" : "text-bad"}`}>
            {r.verdict.ok ? <Check size={14} className="mt-px flex-none" /> : <TriangleAlert size={14} className="mt-px flex-none" />}
            {r.verdict.ok ? (exact ? t("Checked, and no path is better") : t("Checked against the drawn shapes")) : t(r.verdict.fault)}
          </p>
        )}
    </>
  );
}

function Numbers({ d }: { d: Done }) {
  const r = d.run;
  const c = r.counts;
  const exact = isExact(r);
  const over = r.cost && r.bound > 0 ? (r.cost / r.bound - 1) * 100 : 0;
  return (
    <>
        <dl className="mt-3 grid gap-1">
          {r.cost !== null && !exact && <Row k={t("Above the bound")} v={`${fixed(over, 1)} %`} tip={t("No path of this map can cost less than {0}.", num(r.bound, 6))} />}
          {r.verdict.action !== null && <Row k={t("Length")} v={num(r.verdict.length, 5)} />}
          {r.verdict.clearance !== null && r.cost !== null && <Row k={t("Clearance")} v={num(Math.max(0, r.verdict.clearance), 3)} tip={t("The least distance between the vehicle and an obstacle.")} />}
          <Row k={t("Planning time")} v={ms(c.plan_ms + c.post_ms)} />
          {c.first_ms !== null && <Row k={t("First path after")} v={ms(c.first_ms)} />}
          {c.samples > 0 && <Row k={t("Samples")} v={int(c.samples)} />}
          <Row k={t("Nodes")} v={int(c.nodes)} />
          <Row k={t("Collision checks")} v={int(c.checks)} />
          {d.flight && <Row k={t("Flight time")} v={`${fixed(d.flight.seconds, 2)} s`} tip={t("With the speed and acceleration of the vehicle; up to {0} off the path.", num(d.flight.off, 2))} />}
        </dl>
        {d.flight?.hit && r.verdict.ok && (
          <>
          <p className="mt-2 flex items-start gap-1.5 text-xs text-bad">
            <TriangleAlert size={14} className="mt-px flex-none" />
            {t("In flight the vehicle touches an obstacle after {0} s, because it cannot turn on the spot.", fixed(d.flight.closest_at, 2))}
          </p>
          <button type="button" className="btn mt-2 w-full" onClick={() => (edit((n) => ({ ...n, vehicle: { ...n.vehicle, margin: room(d) } })), seal(), void plan())}>
            {t("Plan with a margin of {0}", room(d))}
          </button>
          </>
        )}
    </>
  );
}
