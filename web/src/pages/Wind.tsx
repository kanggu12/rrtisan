// Paths in stronger and stronger wind: how many of the flights arrive, how close they come, and where they end.
import { Play, Square, X } from "lucide-react";
import { useMemo, useState } from "react";
import type { Map, Wind } from "../engine/types";
import { save } from "../state/files";
import { Curves, Figure, Split, type Curve } from "../parts/Chart";
import { reveal } from "../parts/Columns";
import { NumberField, Segments, Select, Tick } from "../parts/controls";
import { About } from "../parts/paper";
import { Rows, type Line, type Measure } from "../parts/Rows";
import { Swatch } from "../parts/Swatch";
import { quantile } from "../state/stats";
import {
  alike,
  blow,
  blowing,
  type Blown,
  changing,
  choose,
  chosen,
  clock,
  dropGale,
  endGale,
  face,
  gale,
  type Gale,
  gust,
  held,
  hold,
  lone,
  map,
  order,
  planners,
  slots,
  state,
  storm,
  strongest,
  trial,
  trialOf,
  use,
} from "../state/store";
import { fixed, full, int, meters, num, t } from "../words/words";
import { Saves } from "./Compare";
import { Halt, Held, Hurdle, Shared, ended, headOf, openRun, solid, told, tones, useHurdle } from "./shared";

// Which of the two trials the page is about; without moving obstacles there is only one.
export function Trials() {
  const m = use(map);
  use(trial);
  return (
    <div className="pane-head pane-tabs">
      {changing(m) ? (
        <div className="flex-1">
          <Segments
            label={t("Trial")}
            value={trialOf(m)}
            onChange={(what) => trial.set({ what })}
            options={[
              { value: "again", label: t("Replanning"), tip: t("Obstacles change their course while the vehicle is on its way.") },
              { value: "wind", label: t("Wind"), tip: t("The planned paths are flown in stronger and stronger wind.") },
            ]}
          />
        </div>
      ) : (
        <h2>{t("Flights in wind")}</h2>
      )}
    </div>
  );
}

export function WindSetup() {
  const c = use(storm);
  const m = use(map);
  const st = use(state);
  const now = use(blowing);
  const list = use(planners);
  const on = use(chosen).list;
  use(slots);
  const hurdle = useHurdle();
  const refused = st?.ok ? st.is.refused : {};
  const set = (x: Partial<typeof c>) => storm.set({ ...storm.get(), ...x });
  const name = (id: string) => list.find((p) => p.id === id)?.name ?? id;
  const can = order.filter((id) => list.some((p) => p.id === id) && !refused[id]);
  const unit = m.dim === 3 ? "m/s" : "/s";
  return (
    <section className="pane" aria-label={t("Flights in wind")}>
      <Trials />
      <div className="pane-body">
        <div className="-mx-4">
          {can.map((id) => (
            <Tick key={id} on={on.includes(id)} look={face(id)} onChange={(x) => choose(id, x)}>
              {name(id)}
            </Tick>
          ))}
        </div>
        <div className="part grid grid-cols-2 gap-3">
          <NumberField
            label={t("Strongest wind")}
            value={c.most}
            auto={strongest(m)}
            onChange={(x) => set({ most: x })}
            min={0}
            max={m.vehicle.speed * 3}
            step={m.dim === 3 ? 1 : m.vehicle.speed / 20}
            unit={unit}
            tip={m.dim === 3 ? t("Mean speed ten meters above the ground. It grows with the height.") : t("Mean speed in units of the map.")}
          />
          <NumberField
            label={t("Speeds")}
            value={c.steps}
            onChange={(x) => set({ steps: x! })}
            min={2}
            max={40}
            whole
            tip={t("From still air to the strongest wind in equal steps.")}
          />
          <NumberField
            label={t("Gusts")}
            value={Math.round(c.gusts * 100)}
            onChange={(x) => set({ gusts: x! / 100 })}
            min={0}
            max={500}
            step={25}
            unit="%"
            tip={t("Strength of the turbulence; 100 % is usual for the speed.")}
          />
          <NumberField label={t("Samples")} value={c.samples} onChange={(x) => set({ samples: x! })} min={1} max={1_000_000} whole step={500} />
          <NumberField
            label={t("Paths")}
            value={c.flights}
            onChange={(x) => set({ flights: x! })}
            min={1}
            max={500}
            whole
            step={8}
            tip={t("Every path has another seed and another direction of the wind, the same ones for every planner.")}
          />
        </div>
        <Shared ids={can.filter((id) => on.includes(id))} />
      </div>
      <div className="pane-foot flex-col">
        {!now && <Hurdle />}
        {now ? (
          <button type="button" className="btn relative w-full overflow-hidden" onClick={endGale}>
            <span className="absolute inset-y-0 left-0 bg-[var(--accent-soft)]" style={{ width: `${(now.done / now.of) * 100}%` }} />
            <Square className="relative" />
            <span className="relative">{t("Stop ({0} of {1})", now.done, now.of)}</span>
          </button>
        ) : (
          <button
            type="button"
            className="btn btn-main w-full"
            disabled={!can.some((id) => on.includes(id)) || !st?.ok || !!hurdle}
            onClick={() => (reveal("right"), void blow())}
          >
            <Play />
            {t("Fly")}
          </button>
        )}
      </div>
    </section>
  );
}

const flew = (b: Blown) => b.flight.arrived;
const measuresOf = (m: Map): Measure<Blown>[] => [
  { id: "near", label: () => t("Closest to an obstacle"), unit: meters(m), of: (b) => b.flight.clearance, more: true, say: (x) => fixed(x, 3) },
  { id: "off", label: () => t("Farthest off the path"), unit: meters(m), of: (b) => (flew(b) ? b.flight.off : null), say: (x) => fixed(x, 3) },
  { id: "tilt", label: () => t("Greatest tilt"), unit: "°", of: (b) => (flew(b) ? b.flight.top_tilt : null), say: (x) => `${full(x, 3)}°` },
  {
    id: "energy",
    label: () => t("Energy of the rotors"),
    unit: "kJ",
    of: (b) => (flew(b) && b.flight.energy !== null ? b.flight.energy / 1000 : null),
    say: (x) => `${full(x, 3)} kJ`,
  },
  { id: "seconds", label: () => t("Flight time"), unit: "s", of: (b) => (flew(b) ? b.flight.seconds : null), say: (x) => `${full(x, 3)} s` },
];

export function WindReport() {
  const g = use(gale)!;
  const m = use(map);
  const list = use(planners);
  const at = use(gust);
  const on = use(lone);
  const one = use(held);
  use(slots);
  const [what, setWhat] = useState("near");
  const flat = g.of.dim === 2;
  // On maps with times every flight takes as long as the path says, and flat vehicles neither lean nor hover.
  const measures = measuresOf(g.of);
  const some = measures.filter(
    (q) => !(flat && (q.id === "tilt" || q.id === "energy")) && !(q.id === "seconds" && (g.of.duration ?? 0) > 0) && (q.id !== "near" || solid(g.of)),
  );
  const by = some.find((q) => q.id === what) ?? some[0]!;
  const name = (id: string) => list.find((p) => p.id === id)?.name ?? id;
  const say = `${num(at, 3)} ${flat ? "/s" : "m/s"}`;
  const pick = (x: number) => {
    const near = g.speeds.reduce((a, b) => (Math.abs(b - x) < Math.abs(a - x) ? b : a));
    gust.set(near);
    const same = one && g.rows.find((r) => r.planner === one.planner)?.runs.find((b) => b.seed === one.seed && b.wind.speed === near);
    if (same) void hold(same);
  };
  const lines: Line<Blown>[] = g.rows.map((r) => ({
    key: r.planner,
    name: name(r.planner),
    ...face(r.planner),
    runs: r.runs.filter((b) => b.wind.speed === at),
    of: r.tried,
  }));
  const keys = g.rows.map((r) => ({ key: r.planner, name: name(r.planner), ...face(r.planner) }));
  // For every planner and speed: a value of its flights at that speed.
  const over = (f: (runs: Blown[], tried: number) => [number, number, number]): Curve[] =>
    g.rows
      .filter((r) => r.tried)
      .map((r) => {
        const p = g.speeds
          .map(
            (x) =>
              [
                x,
                ...f(
                  r.runs.filter((b) => b.wind.speed === x),
                  r.tried,
                ),
              ] as [number, number, number, number],
          )
          .filter((q) => Number.isFinite(q[1]));
        return {
          key: r.planner,
          name: name(r.planner),
          ...face(r.planner),
          dots: true,
          smooth: true,
          p: p.map((q) => [q[0], q[1]] as [number, number]),
          band: p.map((q) => [q[0], q[2], q[3]] as [number, number, number]),
        };
      })
      .filter((c) => c.p.length);
  const middle = (q: Measure<Blown>) =>
    over((b) =>
      ((v) => (v.length ? [quantile(v, 0.5), quantile(v, 0.25), quantile(v, 0.75)] : [NaN, NaN, NaN]))(b.flatMap((x) => (q.of(x) === null ? [] : [q.of(x)!]))),
    );
  const share = useMemo(() => over((b, n) => ((x) => [x, x, x])((b.filter(flew).length / n) * 100)).map((c) => ({ ...c, band: undefined })), [g, list]);
  const near = useMemo(() => middle(measures[0]!), [g, list]);
  const off = useMemo(() => middle(measures[1]!), [g, list]);
  const energy = useMemo(() => (flat ? [] : middle(measures[3]!)), [g, list]);
  const axis = { label: t("wind"), unit: flat ? "/s" : "m/s", from: 0, to: g.speeds.at(-1)!, on: g.speeds };
  const file = `${g.of.name || "flights"}, ${t("Wind").toLowerCase()}`;
  const shut = () => (dropGale(), clock.set(0));
  return (
    <About value={g.of.name || ""}>
      <section className="pane" aria-label={t("Result")}>
        <div className="pane-head">
          <h2 className="flex-1 truncate">{headOf(g.of, m)}</h2>
          <Halt of={blowing} stop={endGale} />
          <Saves
            items={[
              [t("All flights as CSV"), () => save(`${file}.csv`, csv(g), "text/csv")],
              [t("All flights as JSON"), () => save(`${file}.json`, JSON.stringify(g.rows, null, 1), "application/json")],
            ]}
          />
          <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Remove the result")} data-tip={t("Remove the result")} onClick={shut}>
            <X />
          </button>
        </div>
        <div className="pane-body @container">
          <Figure
            title={t("Flights that arrive")}
            note={t(
              "Share of all paths that were asked for. A planner that finds no path, a crash and a goal that is missed all count against it. Press on a speed to look at it below.",
            )}
            keys={keys}
            on={on}
            onKey={(k) => lone.set(k)}
          >
            <Curves
              name={t("Flights that arrive")}
              grow
              height={210}
              curves={share}
              ax={axis}
              ay={{ label: "", unit: "%", from: 0, to: 104 }}
              on={on}
              at={at}
              onPick={pick}
            />
          </Figure>
          <div className="part">
            <h3 className="mb-2">{t("In wind of {0}", say)}</h3>
            <Rows
              rows={lines}
              by={by}
              seed={(b) => b.seed}
              ok={flew}
              on={on ?? one?.planner ?? null}
              onKey={(k) => lone.set(k)}
              pick={(b) => void hold(b)}
              held={one && one.wind.speed === at ? { key: one.planner, seed: one.seed } : null}
              solved={t("arrived")}
              head={
                <Select
                  label={t("Measure")}
                  value={by.id}
                  onChange={setWhat}
                  options={some.map((q) => ({ value: q.id, label: q.label(), hint: q.more ? t("more is better") : undefined }))}
                />
              }
            />
            {one && (
              <Held
                name={name(one.planner)}
                seed={one.seed}
                said={ended(g.of, one.flight).said}
                tone={tones[ended(g.of, one.flight).tone]}
                onOpen={alike(g.of, m) ? () => openRun({ ...g.settings, planner: one.planner, seed: one.seed }, one.wind) : undefined}
                onClose={() => held.set(null)}
              />
            )}
            <div className="mt-5">
              <Ends
                point={!solid(g.of)}
                lines={g.rows.map((r) => ({
                  key: r.planner,
                  name: name(r.planner),
                  ...face(r.planner),
                  tried: r.tried,
                  runs: r.runs.filter((b) => b.wind.speed === at),
                }))}
                on={on}
              />
            </div>
          </div>
          <div className="part grid gap-x-7 gap-y-6 @[640px]:grid-cols-2">
            {solid(g.of) && (
              <Figure
                title={t("Closest to an obstacle")}
                note={t("Median of the flights. The band is the middle half: point at a planner for its own. At zero the vehicle touches.")}
                keys={keys}
                on={on}
                onKey={(k) => lone.set(k)}
              >
                <Curves
                  name={t("Closest to an obstacle")}
                  grow
                  height={190}
                  curves={near}
                  ax={axis}
                  ay={{ label: t("distance"), unit: meters(g.of) }}
                  lines={[{ y: 0, label: t("contact") }]}
                  on={on}
                  at={at}
                  onPick={pick}
                />
              </Figure>
            )}
            <Figure
              title={t("Farthest off the path")}
              note={t("Median of the flights that arrive. The band is the middle half: point at a planner for its own.")}
              keys={keys}
              on={on}
              onKey={(k) => lone.set(k)}
            >
              <Curves
                name={t("Farthest off the path")}
                grow
                height={190}
                curves={off}
                ax={axis}
                ay={{ label: t("distance"), unit: meters(g.of), from: 0 }}
                on={on}
                at={at}
                onPick={pick}
              />
            </Figure>
            {!flat && energy.length > 0 && (
              <Figure
                title={t("Energy of the rotors")}
                note={t("Median of the flights that arrive. The band is the middle half: point at a planner for its own.")}
                keys={keys}
                on={on}
                onKey={(k) => lone.set(k)}
              >
                <Curves
                  name={t("Energy of the rotors")}
                  grow
                  height={190}
                  curves={energy}
                  ax={axis}
                  ay={{ label: "", unit: "kJ" }}
                  on={on}
                  at={at}
                  onPick={pick}
                />
              </Figure>
            )}
          </div>
        </div>
      </section>
    </About>
  );
}

// Every flight as a line, for a table elsewhere.
function csv(g: Gale): string {
  const head = "planner,margin,seed,wind,wind_to,gusts,arrived,touched,crashed_at,clearance,off,tilt,energy_j,seconds,settings";
  const set = told(g.settings);
  const line = ({ planner, seed, wind: w, flight: f }: Blown) =>
    [
      planner,
      g.of.vehicle.margin,
      seed,
      w.speed,
      w.to,
      w.gusts,
      f.arrived,
      f.hit,
      f.broken ?? "",
      f.clearance ?? "",
      f.off,
      f.top_tilt ?? "",
      f.energy ?? "",
      f.seconds,
      set,
    ].join(",");
  // Without a path there is no flight, and that is a row as well: it has not arrived.
  const none = (planner: string, w: Wind) => [planner, g.of.vehicle.margin, w.seed, w.speed, w.to, w.gusts, false, "", "", "", "", "", "", "", set].join(",");
  return [head, ...g.rows.flatMap((r) => [...r.runs.map(line), ...r.lost.map((w) => none(r.planner, w))]), ""].join("\n");
}

// How the flights ended, one bar for each planner.
function Ends({
  lines,
  on,
  point,
}: {
  point: boolean;
  lines: { key: string; name: string; color: string; style?: number; tried: number; runs: Blown[] }[];
  on: string | null;
}) {
  // What went well steps back, so that the rest is seen.
  const calm = "color-mix(in oklab, var(--ok-dot) 58%, var(--panel))";
  const kinds: { name: string; color: string; is: (b: Blown) => boolean }[] = [
    ...(point
      ? [{ name: t("arrived"), color: calm, is: flew }]
      : [
          { name: t("arrived without a touch"), color: calm, is: (b: Blown) => flew(b) && !b.flight.hit },
          { name: t("touched and went on"), color: "var(--warn-dot)", is: (b: Blown) => flew(b) && b.flight.hit },
        ]),
    { name: t("missed the goal"), color: "var(--ink-3)", is: (b) => !flew(b) && b.flight.broken === null },
    { name: t("crashed"), color: "var(--bad-dot)", is: (b) => b.flight.broken !== null },
  ];
  return (
    <Figure
      title={t("How the flights ended")}
      keys={[
        ...kinds.map((k) => ({ key: k.name, name: k.name, color: k.color, box: true })),
        { key: "none", name: t("no path"), color: "var(--track)", box: true },
      ]}
    >
      <div className="grid grid-cols-[minmax(130px,190px)_minmax(0,1fr)] items-center gap-x-3 gap-y-1.5">
        {lines.map((r) => (
          <div key={r.key} className="contents" style={{ opacity: on && on !== r.key ? 0.45 : 1 }}>
            <span className="flex min-w-0 items-center gap-2">
              <Swatch color={r.color} style={r.style} />
              <span className="truncate">{r.name}</span>
            </span>
            <Split
              bare
              name={r.name}
              say={int}
              parts={[
                ...kinds.map((k) => ({ name: k.name, color: k.color, value: r.runs.filter(k.is).length })),
                { name: t("no path"), color: "var(--track)", value: Math.max(0, r.tried - r.runs.length) },
              ]}
            />
          </div>
        ))}
      </div>
    </Figure>
  );
}
