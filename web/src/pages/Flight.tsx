// Flights in which the obstacles change their course: how each way of replanning copes with it.
import { Play, Square, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Map } from "../engine/types";
import { save } from "../state/files";
import { Column, Curves, Figure, useTall, type Curve } from "../parts/Chart";
import { Columns, reveal } from "../parts/Columns";
import { NumberField, Select, Tick } from "../parts/controls";
import { About } from "../parts/paper";
import { Duels, Rows, type Line, type Measure } from "../parts/Rows";
import { quantile } from "../state/stats";
import {
  alike,
  chooseWay,
  clock,
  defaultChange,
  drills,
  dropFlights,
  endFlights,
  flyAll,
  flying,
  gale,
  faceOf,
  map,
  planners,
  seen,
  sharply,
  showFlight,
  sorties,
  sortiesOf,
  state,
  trial,
  trialOf,
  use,
  ways,
  type Sortie,
} from "../state/store";
import { fixed, full, lang, meters, ms, num, per, t, told as fault } from "../words/words";
import { Saves } from "./Compare";
import { Playback } from "./Playback";
import { Halt, Held, Hurdle, Shared, headOf, told, tones, useHurdle } from "./shared";
import { View } from "./View";
import { Trials, WindReport, WindSetup } from "./Wind";

export function useName() {
  const list = use(planners);
  return (id: string) =>
    id === "apex-rrt-star"
      ? "Interval Rewiring"
      : id === "apex-rrt-star:again"
        ? "ApexRRT*"
        : id === "apex-rrt-star:once"
          ? t("Without replanning")
          : (list.find((p) => p.id === id)?.name ?? id);
}
const ideas: Record<string, string> = {
  "apex-rrt-star": "Keeps its paths from cycle to cycle and rewires only the part that a change has reached. New paths compete with them.",
  "apex-rrt-star:again": "Plans from nothing at every cycle.",
  "apex-rrt-star:once": "Flies the first path to the end.",
};

const worst = (s: Sortie) => Math.max(...s.flown.steps.slice(1).map((q) => q.ms), 0);
const measuresOf = (m: Map): Measure<Sortie>[] => [
  {
    id: "over",
    label: () => t("Cost over hindsight"),
    unit: "%",
    of: (s) => (s.flown.verdict.ok && s.flown.hindsight ? (s.flown.cost / s.flown.hindsight - 1) * 100 : null),
    say: (x) => `${fixed(x, 2)} %`,
  },
  { id: "cost", label: () => t("Cost"), of: (s) => (s.flown.verdict.ok ? s.flown.cost : null), say: (x) => full(x, 5) },
  {
    id: "ms",
    label: () => t("Planning time per cycle"),
    unit: "ms",
    of: (s) =>
      quantile(
        s.flown.steps.slice(1).map((q) => q.ms),
        0.5,
      ) || null,
    log: true,
    say: ms,
  },
  { id: "worst", label: () => t("Longest cycle"), unit: "ms", of: (s) => worst(s) || null, log: true, say: ms },
  { id: "near", label: () => t("Clearance"), unit: meters(m), of: (s) => s.flown.verdict.clearance, more: true, say: (x) => fixed(x, 3) },
];

export function FlightPage() {
  const [rows, winds] = [use(sorties), use(gale)];
  const m = use(map);
  use(trial);
  const again = trialOf(m) === "again";
  const has = again ? rows.length > 0 : !!winds;
  // Where one part of the page has room at a time, it begins with what can be asked until there is an answer.
  useEffect(() => void (has || reveal("left")), []);
  return (
    <Columns
      names={[t("Trial"), t("Result")]}
      left={again ? <Setup /> : <WindSetup />}
      right={has && (again ? <Report /> : <WindReport />)}
      width="w-[clamp(400px,40vw,720px)] flex-none"
      cover={1200}
      tools={<View trace={false} />}
      below={<Playback />}
    />
  );
}

function Setup() {
  const c = use(drills);
  const m = use(map);
  const st = use(state);
  const now = use(flying);
  const name = useName();
  const hurdle = useHurdle();
  const refused = st?.ok ? sharply(st.is.refused) : {};
  const set = (x: Partial<typeof c>) => drills.set({ ...drills.get(), ...x });
  const some = ways.some((w) => c.list.includes(w.id) && !refused[w.planner]);
  return (
    <section className="pane" aria-label={t("Replanning in flight")}>
      <Trials />
      <div className="pane-body">
        <div className="-mx-4">
          {ways
            .filter((w) => !refused[w.planner])
            .map((w) => (
              <Tick
                key={w.id}
                on={c.list.includes(w.id)}
                look={faceOf(w.id)}
                tip={t(ideas[w.id] ?? "Plans from nothing at every cycle.")}
                onChange={(on) => chooseWay(w.id, on)}
              >
                {name(w.id)}
              </Tick>
            ))}
        </div>
        <div className="part grid grid-cols-2 gap-3">
          <NumberField
            label={t("Cycle")}
            value={c.every}
            onChange={(x) => set({ every: x! })}
            min={0.02}
            max={1000}
            step={0.5}
            unit="s"
            tip={t("Time between two plans. At each one the vehicle learns how the obstacles move now.")}
          />
          <NumberField
            label={t("Obstacles that turn")}
            value={Math.round(c.share * 100)}
            onChange={(x) => set({ share: x! / 100 })}
            min={0}
            max={100}
            step={10}
            unit="%"
            tip={t("Share of the moving obstacles that change their velocity at a cycle.")}
          />
          <NumberField
            label={t("Change of velocity")}
            value={c.change}
            auto={defaultChange(m)}
            onChange={(x) => set({ change: x })}
            min={0}
            step={defaultChange(m) / 2}
            unit={per(m)}
            tip={t("The greatest one at a cycle.")}
          />
          <NumberField label={t("Samples per cycle")} value={c.samples} onChange={(x) => set({ samples: x! })} min={1} max={1_000_000} whole step={500} />
          <NumberField
            label={t("Flights")}
            value={c.seeds}
            onChange={(x) => set({ seeds: x! })}
            min={1}
            max={500}
            whole
            step={5}
            tip={t("Every flight has other changes, the same ones for every planner.")}
          />
          <NumberField label={t("First seed")} value={c.first} onChange={(x) => set({ first: x! })} min={0} whole />
        </div>
        <Shared ids={ways.filter((w) => c.list.includes(w.id) && !refused[w.planner]).map((w) => w.planner)} improve={false} arcs={false} />
      </div>
      <div className="pane-foot flex-col">
        {!now && <Hurdle />}
        {now ? (
          <button type="button" className="btn relative w-full overflow-hidden" onClick={endFlights}>
            <span className="absolute inset-y-0 left-0 bg-[var(--accent-soft)]" style={{ width: `${(now.done / now.of) * 100}%` }} />
            <Square className="relative" />
            <span className="relative">{t("Stop ({0} of {1})", now.done, now.of)}</span>
          </button>
        ) : (
          <button type="button" className="btn btn-main w-full" disabled={!some || !st?.ok || !!hurdle} onClick={() => (reveal("right"), void flyAll())}>
            <Play />
            {t("Fly")}
          </button>
        )}
      </div>
    </section>
  );
}

function Report() {
  const rows = use(sorties);
  const now = use(map);
  const was = use(sortiesOf);
  // The map that was flown gives the time that the charts cover.
  const stale = !alike(was, now);
  const m = stale && was ? was : now;
  const one = use(seen);
  const at = use(clock);
  const name = useName();
  // The names of the ways are words of the page.
  const speech = use(lang);
  use(drills);
  const [what, setWhat] = useState("over");
  const [key, setKey] = useState<string | null>(null);
  const on = key ?? null;
  const measures = measuresOf(m);
  const by = measures.find((q) => q.id === what)!;
  const lines: Line<Sortie>[] = rows.map((r) => ({ key: r.way, name: name(r.way), ...faceOf(r.way), runs: r.runs, of: r.of }));
  const some = lines.filter((r) => r.runs.length);
  const keys = some.map((r) => ({ key: r.key, name: r.name, color: r.color, style: r.style }));
  const end = m.duration ?? 0;
  const axis = { label: t("time"), unit: "s", from: 0, to: end };
  // The flights with the changes that the map shows.
  const same = useMemo(() => some.flatMap((r) => r.runs.filter((q) => q.seed === one?.seed).map((q) => ({ r, q }))), [rows, one, speech]);
  const plans: Curve[] = same.map(({ r, q }) => ({
    key: r.key,
    name: r.name,
    color: r.color,
    style: r.style,
    step: true,
    p: q.flown.steps.map((s) => [s.t, spent(q, s.t) + s.rest] as [number, number]),
  }));
  const times: Curve[] = useMemo(
    () =>
      some
        .map((r) => {
          const n = Math.max(...r.runs.map((q) => q.flown.steps.length));
          const p: [number, number][] = [];
          const band: [number, number, number][] = [];
          for (let k = 1; k < n; k++) {
            const v = r.runs.flatMap((q) => (q.flown.steps[k] ? [Math.max(1e-3, q.flown.steps[k]!.ms)] : []));
            const x = r.runs[0]!.flown.steps[k]!.t;
            p.push([x, quantile(v, 0.5)]);
            band.push([x, quantile(v, 0.25), quantile(v, 0.75)]);
          }
          return { key: r.key, name: r.name, color: r.color, style: r.style, p, band, smooth: true };
        })
        .filter((c) => c.p.length && c.key !== "apex-rrt-star:once"),
    [rows, speech],
  );
  const mended = same.find((x) => x.r.key === "apex-rrt-star");
  const least = same[0]?.q.flown.hindsight;
  const file = `${m.name || "flights"}, ${t("Replanning").toLowerCase()}`;
  return (
    <About value={m.name || ""}>
      <section className="pane" aria-label={t("Result")}>
        <div className="pane-head">
          <h2 className="flex-1 truncate">{headOf(was, now)}</h2>
          <Halt of={flying} stop={endFlights} />
          <Saves
            items={[
              [t("All flights as CSV"), () => save(`${file}.csv`, csv(rows.flatMap((r) => r.runs)), "text/csv")],
              [
                t("All flights as JSON"),
                () =>
                  save(
                    `${file}.json`,
                    JSON.stringify(
                      rows.map((r) => ({ ...r, runs: r.runs.map(({ flight: _, ...x }) => x) })),
                      null,
                      1,
                    ),
                    "application/json",
                  ),
              ],
            ]}
          />
          <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Remove the result")} data-tip={t("Remove the result")} onClick={dropFlights}>
            <X />
          </button>
        </div>
        <div className="pane-body @container">
          <Rows
            rows={lines}
            by={by}
            seed={(r) => r.seed}
            ok={(r) => r.flown.verdict.ok}
            on={on ?? one?.way ?? null}
            onKey={setKey}
            pick={(r) => void showFlight(r)}
            held={one && { key: one.way, seed: one.seed }}
            solved={t("arrived")}
            head={
              <Select
                label={t("Measure")}
                value={what}
                onChange={setWhat}
                options={measures.map((q) => ({ value: q.id, label: q.label(), hint: q.more ? t("more is better") : undefined }))}
              />
            }
          />
          {one && (
            <Held
              name={name(one.way)}
              seed={one.seed}
              said={one.flown.verdict.ok ? num(one.flown.cost, 6) : fault(one.flown.verdict.fault)}
              tone={one.flown.verdict.ok ? undefined : tones.bad}
              onClose={() => seen.set(null)}
            />
          )}
          <div className="mt-6 grid gap-x-7 gap-y-6 @[640px]:grid-cols-2">
            {same.length > 0 && (
              <Figure
                title={t("Cost of the whole way, flight {0}", one!.seed)}
                note={t("What has been flown and what is planned from there on. A step up is a change that made the way longer, a step down a better path.")}
                keys={[...plans, ...(least ? [{ key: "least", name: t("in hindsight {0}", num(least, 6)), color: "var(--ink-2)", dash: true }] : [])]}
                on={on}
                onKey={setKey}
              >
                <Curves
                  name={t("Cost of the whole way, flight {0}", one!.seed)}
                  grow
                  height={190}
                  curves={plans}
                  ax={axis}
                  ay={{ label: t("action") }}
                  on={on}
                  at={at}
                  onPick={(x) => clock.set(x)}
                  lines={least ? [{ y: least, label: "", name: t("in hindsight {0}", num(least, 6)), key: "least" }] : []}
                />
              </Figure>
            )}
            <Figure
              title={t("Planning time")}
              note={t("Median of all flights at each cycle. The band is the middle half: point at a planner for its own.")}
              keys={keys.filter((k) => k.key !== "apex-rrt-star:once")}
              on={on}
              onKey={setKey}
            >
              <Curves
                name={t("Planning time")}
                grow
                height={190}
                curves={times}
                ax={axis}
                ay={{ label: t("planning time"), unit: "ms", log: true }}
                on={on}
                at={at}
                onPick={(x) => clock.set(x)}
              />
            </Figure>
            {mended && (
              <Figure
                title={t("Corners that were rewired, flight {0}", one!.seed)}
                note={t("By {0}, of all corners that the rest of the path had at a cycle.", name("apex-rrt-star"))}
                keys={[
                  { key: "r", name: t("rewired"), color: "var(--data)", box: true },
                  { key: "k", name: t("kept"), color: "var(--data-rest)", box: true },
                ]}
              >
                <Bars of={mended.q} end={end} at={at} />
              </Figure>
            )}
            {some.length > 1 && (
              // Many columns need the whole width.
              <div className={some.length > 8 ? "@[640px]:col-span-2" : ""}>
                <Duels
                  rows={some.map((r) => ({
                    key: r.key,
                    name: r.name,
                    color: r.color,
                    style: r.style,
                    once: false,
                    seen: r.runs.map((q) => ({ seed: q.seed, cost: q.flown.verdict.ok ? q.flown.cost : null })),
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

// Every flight as a line, for a table elsewhere.
function csv(all: Sortie[]): string {
  const head = "planner,seed,changes,arrived,cost,hindsight,clearance,cycles,cycle_ms,longest_ms,rewired,corners,settings";
  const line = ({ way, seed, flown: f }: Sortie) => {
    const s = f.steps.slice(1);
    const kept = s.filter((q) => q.kept > 0);
    const sum = (k: "rewired" | "corners") => kept.reduce((a, q) => a + q[k], 0);
    const middle = s.length
      ? quantile(
          s.map((q) => q.ms),
          0.5,
        )
      : "";
    return [
      way,
      seed,
      f.drill.seed,
      f.verdict.ok,
      f.verdict.ok ? f.cost : "",
      f.hindsight ?? "",
      f.verdict.clearance ?? "",
      s.length,
      middle,
      worst({ way, seed, flown: f }),
      sum("rewired"),
      sum("corners"),
      told(f.settings),
    ].join(",");
  };
  return [head, ...all.map(line), ""].join("\n");
}

// What the vehicle has spent until a time.
function spent(s: Sortie, t: number): number {
  let sum = 0;
  const p = s.flown.path;
  for (let i = 1; i < p.length; i++) {
    const [a, b] = [p[i - 1]!, p[i]!];
    if (a[3] >= t) break;
    const d = b[3] - a[3];
    const v2 = ((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2 + (b[2] - a[2]) ** 2) / (d * d);
    sum += 0.5 * v2 * (Math.min(b[3], t) - a[3]);
  }
  return sum;
}

// One bar for every cycle: its corners, and those that had to be touched.
function Bars({ of, end, at }: { of: Sortie; end: number; at: number }) {
  const box = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(0);
  useLayoutEffect(() => {
    const o = new ResizeObserver(([e]) => setW(e!.contentRect.width));
    o.observe(box.current!);
    return () => o.disconnect();
  }, []);
  const steps = of.flown.steps.slice(1);
  const most = Math.max(1, ...steps.map((s) => s.corners));
  const h = useTall(190);
  const [l, b, top] = [46, 32, 20];
  const x = (v: number) => l + (v / end) * (w - l - 1);
  const y = (v: number) => h - b - (v / most) * (h - b - top);
  const each = Math.max(2, Math.min(26, ((w - l) / Math.max(1, of.flown.steps.length)) * 0.7));
  const marks = [...new Set([0, Math.round(most / 2), most])];
  const text = "fill-[var(--ink-3)] text-[11px] tabular-nums";
  return (
    <div ref={box} style={{ height: h }}>
      {w > 60 && (
        <svg data-chart width={w} height={h} role="img" aria-label={t("Corners that were rewired")} className="block">
          {marks.map((v) => (
            <g key={v}>
              <path d={`M${l} ${Math.round(y(v)) + 0.5}H${w - 1}`} className="stroke-[var(--line-2)]" strokeDasharray={v ? "1 5" : undefined} />
              <text x={l - 6} y={y(v) + 4} textAnchor="end" className={text}>
                {v}
              </text>
            </g>
          ))}
          {steps.map((s) => (
            <g
              key={s.t}
              className="cursor-pointer"
              data-tip={`${fixed(s.t, 2)} s: ${t("{0} of {1} corners rewired", s.rewired, s.corners)}, ${ms(s.ms)}`}
              onClick={() => clock.set(s.t)}
            >
              <rect x={x(s.t) - each / 2 - 1} y={top} width={each + 2} height={h - b - top} fill="transparent" />
              {/* All corners as one column, of which the lower part is what was rewired. */}
              {s.corners > 0 && <Column x={x(s.t) - each / 2} y={y(s.corners)} w={each} h={y(0) - y(s.corners)} color="var(--data-rest)" full />}
              {s.rewired > 0 && <Column x={x(s.t) - each / 2} y={y(s.rewired)} w={each} h={y(0) - y(s.rewired)} color="var(--data)" full />}
            </g>
          ))}
          <text x={0} y={9} className={text}>
            {t("corners")}
          </text>
          <path data-live d={`M${x(at)} ${top - 4}V${h - b}`} className="stroke-[var(--ink)]" strokeWidth="1.5" />
          {[0, end / 2, end].map((v) => (
            <text key={v} x={x(v)} y={h - b + 14} textAnchor={v === end ? "end" : "middle"} className={text}>
              {num(v, 3)}
            </text>
          ))}
          <text x={w - 2} y={h - 4} textAnchor="end" className="fill-[var(--ink-3)] text-[11px]">
            {`${t("time")} (s)`}
          </text>
        </svg>
      )}
    </div>
  );
}
