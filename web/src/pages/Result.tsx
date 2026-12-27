// What came out: the shown run, and all runs of this map.
import { Check, ClipboardCopy, Download, Trash2, TriangleAlert } from "lucide-react";
import { useMemo } from "react";
import { Segments } from "../parts/controls";
import { reveal } from "../parts/Columns";
import { Analysis } from "./Analysis";
import { changing, charts, clear, type Done, edit, map, plan, planners, runs, seal, show, shown, use, usesSeed } from "../state/store";
import type { Flight } from "../engine/types";
import { Strip } from "../parts/Strip";
import { far, fixed, int, meters, ms, num, per, t, told } from "../words/words";
import { copyText, save } from "../state/files";
import { side } from "../view/shape";
import { Row, allOf, apartBy, csv, ended, extremes, madeWith, report, solid, tones, unproven } from "./shared";

// A large number as an instrument shows it: what comes after the point is smaller.
function Figure({ x }: { x: string }) {
  const [whole, part] = x.split(".");
  return (
    <>
      {whole}
      {part && <span className="text-[19px] opacity-75">.{part}</span>}
    </>
  );
}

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
  // Two of one planner with the same seed look alike: what was set in another way tells them from each other.
  const differ = useMemo(() => {
    const said = new Map<number, string>();
    for (const id of new Set(groups.map((g) => g[0]!.run.settings.planner))) {
      const of = groups.filter((g) => g[0]!.run.settings.planner === id && !g[0]!.file);
      const words = apartBy(
        of.map((g) => g[0]!.run),
        list.find((p) => p.id === id)?.uses ?? [],
        m,
      );
      of.forEach((g, i) => said.set(g[0]!.group, words[i]!));
    }
    return said;
  }, [groups, list, m]);
  // One scale for all runs of the map, from the best to the worst.
  const costs = all.flatMap((r) => (r.run.cost === null ? [] : [r.run.cost]));
  const range: [number, number] = [Math.min(...costs), Math.max(...costs)];
  if (!d) return null;
  const group = all.filter((r) => r.group === d.group).map((r) => r.run);
  const uses = list.find((p) => p.id === d.run.settings.planner)?.uses ?? [];
  const table = () =>
    save(
      `${m.name || "runs"}.csv`,
      csv(
        all.map((r) => r.run),
        m,
      ),
      "text/csv",
    );
  return (
    <section className="pane" aria-label={t("Result")}>
      <div className="pane-head">
        <h2 className="flex-1 truncate">{name(d.run.settings.planner)}</h2>
        <button
          type="button"
          className="btn btn-quiet btn-icon"
          aria-label={t("Copy the result as text")}
          data-tip={t("Copy the result as text")}
          onClick={() => void copyText(report(d.run, name(d.run.settings.planner), m, uses, group), m.name || "result")}
        >
          <ClipboardCopy />
        </button>
      </div>
      <div className="pane-body">
        <RunHead d={d} />
        <div className="mt-3">
          <Segments
            label={t("Result")}
            value={deep ? "charts" : "numbers"}
            // With the charts the pane is wider, and in a window of middle width it then takes turns with the map.
            onChange={(v) => (charts.set(v === "charts"), reveal("right"))}
            options={[
              { value: "numbers", label: t("Numbers") },
              { value: "charts", label: t("Charts") },
            ]}
          />
        </div>
        {deep ? <Analysis d={d} group={all.filter((r) => r.group === d.group)} /> : <Numbers d={d} group={group} />}
        <div className="part !px-0 !pb-0">
          <div className="flex items-center pr-2 pl-4">
            <h3 className="flex-1">{t("Runs on this map")}</h3>
            <button
              type="button"
              className="btn btn-quiet btn-icon"
              aria-label={t("Save all runs as CSV")}
              data-tip={t("Save all runs as CSV")}
              onClick={table}
            >
              <Download />
            </button>
            <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Remove all runs")} data-tip={t("Remove all runs")} onClick={clear}>
              <Trash2 />
            </button>
          </div>
          {groups.map((g) => (
            <Group key={g[0]!.group} g={g} on={d} name={name(g[0]!.run.settings.planner)} apart={differ.get(g[0]!.group) ?? ""} range={range} />
          ))}
        </div>
        {!d.file && uses.length > 0 && (
          <div className="part">
            <h3 className="mb-1.5">{t("Settings of this run")}</h3>
            <dl className="grid gap-1">
              {madeWith(d.run, uses, m).map(([k, v]) => (
                <Row key={k} k={k} v={v} />
              ))}
            </dl>
          </div>
        )}
      </div>
    </section>
  );
}

function Group({ g, on, name, apart, range }: { g: Done[]; on: Done; name: string; apart: string; range: [number, number] }) {
  const here = g.some((r) => r.id === on.id);
  const costs = g.flatMap((r) => (r.run.cost === null ? [] : [r.run.cost])).sort((a, b) => a - b);
  const best = g.reduce((a, b) => ((b.run.cost ?? Infinity) < (a.run.cost ?? Infinity) ? b : a));
  // The seeds of a group follow each other, and tell it from another one of the same planner.
  const seeds = g.map((r) => r.run.settings.seed);
  return (
    <div className={here ? "bg-[var(--accent-soft)]" : ""}>
      <button type="button" className="row !min-h-7 !gap-2 !px-4" onClick={() => void show(best)}>
        <span className="min-w-0 flex-1 py-1">
          <span className="block truncate">{name}</span>
          {apart && <span className="line-clamp-2 text-xs text-ink-3">{apart}</span>}
        </span>
        {g.length > 1 ? (
          <span className="mono text-xs text-ink-3">
            {costs.length < g.length ? t("{0} of {1} solved", costs.length, g.length) : `#${Math.min(...seeds)}–${Math.max(...seeds)}`}
          </span>
        ) : (
          <span className="mono text-xs text-ink-3">{g[0]!.file ? t("file") : usesSeed(g[0]!.run.settings.planner) ? `#${g[0]!.run.settings.seed}` : ""}</span>
        )}
        <span className="mono w-18 text-right">{num(costs[0], 6)}</span>
      </button>
      {g.length > 1 && costs.length > 1 && (
        <div className="px-4 pb-2">
          <Strip
            range={range}
            marks={g.flatMap((r) =>
              r.run.cost === null
                ? []
                : [{ x: r.run.cost, on: r.id === on.id, tip: `#${r.run.settings.seed}: ${num(r.run.cost, 6)}`, pick: () => void show(r) }],
            )}
          />
        </div>
      )}
    </div>
  );
}

// How far away the path must be for the flight not to touch, with a fifth to spare, in two digits.
function room(d: Done): number {
  // For a point there is nothing to add a fifth to, so it begins with a small part of the map.
  const x = Math.max((map.get().vehicle.margin + Math.max(0, -(d.flight?.clearance ?? 0))) * 1.2, side(map.get()) * 0.004);
  const k = 10 ** (Math.floor(Math.log10(x)) - 1);
  return +(Math.ceil(x / k) * k).toPrecision(2);
}

// What the note of a run says about the proof: exact for the map as it is drawn, or for outlines that stand in for arcs.
const isExact = (r: Done["run"]) => /\bexact( for the grown outlines)?:/.test(r.note);
const grown = (r: Done["run"]) => r.note.includes("exact for the grown outlines:");

function RunHead({ d }: { d: Done }) {
  const m = use(map);
  const r = d.run;
  const exact = isExact(r);
  return (
    <>
      <div className="flex items-baseline gap-2">
        <span className={`text-[28px] leading-[34px] font-semibold tracking-tight ${r.cost === null ? "" : "text-gold-ink"}`}>
          {r.cost === null ? d.file ? t("Not a valid path") : t("No path") : <Figure x={num(r.cost, 6)} />}
        </span>
        {r.cost !== null && r.verdict.action === null && <span className="text-ink-3">{[meters(m), t("length")].filter(Boolean).join(" ")}</span>}
        {r.cost !== null && r.verdict.action !== null && (
          <span
            className="text-ink-3"
            data-tip={t(
              "Half the squared speed, summed over the time of the way. It is least for a straight way at constant speed, and every detour and every rush adds to it.",
            )}
          >
            {t("action")}
          </span>
        )}
      </div>
      {r.cost === null && r.counts.samples > 0 && <p className="text-xs text-ink-3">{t("{0} samples did not lead to one.", int(r.counts.samples))}</p>}
      {(r.cost !== null || d.file) && (
        <p
          className={`mt-1 flex items-start gap-1.5 text-xs ${r.verdict.ok ? "text-ok" : "text-bad"}`}
          data-tip={
            r.verdict.ok && grown(r)
              ? t(
                  "Among all paths around the outlines that the radius and the margin grow. Their corners are straight pieces in place of arcs, so a path along the true arcs may be a little shorter.",
                )
              : undefined
          }
        >
          {r.verdict.ok ? <Check size={14} className="mt-px flex-none" /> : <TriangleAlert size={14} className="mt-px flex-none" />}
          {r.verdict.ok
            ? exact
              ? t("Checked, and no path is better")
              : t("Checked against the drawn shapes")
            : told(r.note.startsWith("the grid would") ? r.note : r.verdict.fault)}
        </p>
      )}
      {/* Under the words of the check, which are the same as without a proof. */}
      {unproven(r) && <p className="mt-0.5 pl-5 text-xs text-ink-3">{unproven(r)}</p>}
    </>
  );
}

function Numbers({ d, group }: { d: Done; group: Done["run"][] }) {
  const r = d.run;
  const c = r.counts;
  const exact = isExact(r);
  // How many searches there were at once, and whether the graphics card was beside them.
  const at = /the best of (\d+) searches( and the graphics card)?/.exec(r.note);
  const m = use(map);
  const over = r.cost && r.bound > 0 ? (r.cost / r.bound - 1) * 100 : 0;
  return (
    <>
      <dl className="mt-3 grid gap-1">
        {r.verdict.ok && !exact && (
          <Row k={t("Above the bound")} v={`${fixed(over, 1)} %`} tip={t("No path of this map can cost less than {0}.", num(r.bound, 6))} />
        )}
        {r.verdict.action !== null && <Row k={t("Length")} v={far(m, num(r.verdict.length, 5))} />}
        {r.verdict.clearance !== null && r.cost !== null && (
          <Row k={t("Clearance")} v={far(m, num(Math.max(0, r.verdict.clearance), 3))} tip={t("The least distance between the vehicle and an obstacle.")} />
        )}
        {(!d.file || c.plan_ms > 0) && <Row k={t("Planning time")} v={ms(c.plan_ms + c.post_ms)} />}
        {c.first_ms !== null && !d.file && <Row k={t("First path after")} v={ms(c.first_ms)} />}
        {at && <Row k={t("Searches at once")} v={at[2] ? t("{0} and graphics card", at[1]!) : at[1]!} />}
        {c.samples > 0 && <Row k={t("Samples")} v={int(c.samples)} />}
        {!d.file && <Row k={t("Nodes")} v={int(c.nodes)} />}
        {!d.file && <Row k={t("Collision checks")} v={int(c.checks)} />}
      </dl>
      {group.length > 1 && <Extremes runs={group} />}
      {d.flight && r.verdict.ok && <Flown d={d} f={d.flight} />}
    </>
  );
}

// What the runs with several seeds have come to, at the least, on average and at the most.
function Extremes({ runs }: { runs: Done["run"][] }) {
  return (
    <div className="part">
      <h3 className="mb-1.5">{allOf(runs)}</h3>
      <table className="w-full">
        <thead>
          <tr className="text-xs text-ink-3">
            <th />
            {["Least", "Average", "Greatest"].map((h) => (
              <th key={h} className="pb-1 pl-2 text-right font-normal">
                {t(h)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {extremes(runs).map(([k, ...v]) => (
            <tr key={k}>
              <th className="py-0.5 text-left font-normal text-ink-3">{k}</th>
              {v.map((x, i) => (
                <td key={i} className="mono pl-2 text-right">
                  {x}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

// What became of the path when the vehicle flew it.
function Flown({ d, f }: { d: Done; f: Flight }) {
  const m = use(map);
  const { said, tone } = ended(m, f);
  return (
    <div className="part">
      <h3>{f.wind.speed > 0 ? t("Flight in wind of {0}", `${num(f.wind.speed, 3)} ${per(m)}`) : t("Flight in still air")}</h3>
      <p className={`mt-1 flex items-start gap-1.5 text-xs ${tones[tone]}`}>
        {tone === "good" ? <Check size={14} className="mt-px flex-none" /> : <TriangleAlert size={14} className="mt-px flex-none" />}
        {said}
      </p>
      <dl className="mt-2 grid gap-1">
        {f.arrived && f.broken === null && <Row k={t("Flight time")} v={`${fixed(f.seconds, 2)} s`} />}
        {f.clearance !== null && solid(m) && (
          <Row k={t("Closest to an obstacle")} v={far(m, num(f.clearance, 3))} tip={t("From the surface of the vehicle; negative inside.")} />
        )}
        <Row
          k={changing(m) ? t("Farthest from its place") : t("Farthest off the path")}
          v={far(m, num(f.off, 3))}
          tip={changing(m) ? t("From the place on the path at the same time.") : t("The vehicle cannot turn on the spot, and the air pushes it.")}
        />
        {f.top_tilt !== null && <Row k={t("Greatest tilt")} v={`${fixed(f.top_tilt, 0)}°`} />}
        {f.energy !== null && <Row k={t("Energy of the rotors")} v={`${num(f.energy / 1000, 3)} kJ`} />}
      </dl>
      {tone === "bad" && (
        <button
          type="button"
          className="btn mt-2 w-full"
          onClick={() => (edit((n) => ({ ...n, vehicle: { ...n.vehicle, margin: room(d) } })), seal(), void plan())}
        >
          {t("Plan with a margin of {0}", far(m, String(room(d))))}
        </button>
      )}
    </div>
  );
}
