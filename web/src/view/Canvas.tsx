// The one picture of the map behind every page, and what it shows of the state.
import { useEffect, useRef, useState } from "react";
import { cell, clock, compared, layers, map, mode, moment, picked, runs, seen, shown, sortiesOf, tables, theme, type Done } from "../store";
import { Stage, type Way } from "./stage";
import { t } from "../words";

export const stage = cell<Stage | null>(null);
// Which of the two time bars is open: the search, or the way.
export const bar = cell<"search" | "flight">("search");
// How many moments one step of the time bar has just gone.
export const stride = cell(1);
// A run of the comparison whose path stands out.
export const singled = cell<{ planner: string; seed: number } | null>(null);

const END = 1e8;

// What the search knew at a moment: the best path so far, what it was working on, and what it had tried.
export function known(d: Done, at: number): { path: Way; raw: Way; tries: Way[]; cost: number | null } {
  const { run, trace } = d;
  if (!trace || at >= trace.moments) return { path: run.path, raw: run.raw, tries: trace ? trace.paths.filter((p) => p[4] === 1).slice(-60).map((p) => way(trace.points, p)) : [], cost: run.cost };
  let best = null as (typeof trace.paths)[number] | null;
  let step = null as typeof best;
  const tries: Way[] = [];
  for (const p of trace.paths) {
    if (p[2] > at) continue;
    if (p[4] === 0) best = p;
    else if (p[4] === 1) tries.push(way(trace.points, p));
    else step = p;
  }
  // A step belongs to the picture until its path is done.
  const now = step && step[2] >= (best?.[2] ?? -1) ? step : best;
  return { path: now ? way(trace.points, now) : [], raw: [], tries: tries.slice(-60), cost: now ? now[3] : null };
}

function way(points: Float32Array, [from, n]: [number, number, number, number, number]): Way {
  return Array.from({ length: n }, (_, i) => points.subarray((from + i) * 4, (from + i) * 4 + 4));
}

export function Canvas() {
  const host = useRef<HTMLDivElement>(null);
  const [fault, setFault] = useState("");
  useEffect(() => {
    let s: Stage;
    try {
      s = new Stage(host.current!);
    } catch {
      setFault(t("This browser cannot draw in 3D. WebGL 2 is switched off or missing."));
      return;
    }
    stage.set(s);
    (window as { stage?: Stage }).stage = s;
    // The flight that is looked at, on the map as it is.
    const sortie = () => (mode.get() === "flight" && sortiesOf.get() === map.get() ? seen.get() : null);
    let cycle = -1;
    // The way flown so far and the plan of the cycle; behind it what the cycle before had planned.
    const drawCycle = (again: boolean) => {
      const f = sortie()?.flown;
      if (!f) return;
      const k = Math.max(0, f.steps.findLastIndex((q) => q.t <= clock.get() + 1e-9));
      if (k === cycle && !again) return;
      cycle = k;
      const now = f.steps[k]!;
      s.setPath([...f.path.filter((e) => e[3] < now.t - 1e-6), ...now.path], k ? f.steps[k - 1]!.path : []);
    };
    const drawRun = () => {
      if (mode.get() === "flight") {
        const f = sortie();
        s.setMap(f?.flown.map ?? map.get());
        s.setTrace(null);
        s.setMany([]);
        s.setPath([]);
        s.setLayers(layers.get());
        drawCycle(true);
        s.setTrack(f?.flight?.track ?? null);
        return;
      }
      s.setMap(map.get());
      const compare = mode.get() === "compare";
      const d = compare ? null : shown.get();
      const same = d ? runs.get().filter((r) => r.group === d.group) : [];
      if (compare) {
        const one = singled.get();
        const rows = compared.get() === map.get() ? tables.get() : [];
        const of = one ? rows.filter((r) => r.planner === one.planner) : rows;
        const list = of.flatMap((r) => r.runs).filter((r) => r.path.length);
        const best = one ? list.find((r) => r.settings.seed === one.seed) : list.reduce<(typeof list)[number] | null>((a, b) => (!a || b.cost! < a.cost! ? b : a), null);
        s.setTrace(null);
        s.setMany(list.map((r) => r.path));
        s.setPath(best?.path ?? []);
      } else {
        const tree = d?.run.settings.step ?? d?.run.values.step ?? 0;
        s.setTrace(d?.trace ?? null, tree);
        s.setMany(same.length > 1 ? same.map((r) => r.run.path) : []);
      }
      s.setLayers(layers.get());
      drawMoment();
    };
    const drawMoment = () => {
      const d = shown.get();
      const at = moment.get();
      s.setMoment(Number.isFinite(at) ? at : END, Number.isFinite(at) ? Math.max(1, stride.get()) : 2 * END);
      if (mode.get() === "compare" || mode.get() === "flight") return;
      const k = d ? known(d, at) : { path: [], raw: [], tries: [] };
      s.setPath(k.path, k.raw, k.tries);
      s.setLayers(layers.get());
      drawFlight();
    };
    const drawFlight = () => {
      const d = shown.get();
      s.setTrack(bar.get() === "flight" && mode.get() === "plan" ? (d?.flight?.track ?? null) : null);
    };
    s.theme(theme.get());
    drawRun();
    const off = [
      map.on(drawRun),
      theme.on(() => s.theme(theme.get())),
      layers.on(() => s.setLayers(layers.get())),
      shown.on(drawRun),
      runs.on(() => mode.get() === "plan" && drawRun()),
      mode.on(drawRun),
      tables.on(() => mode.get() === "compare" && drawRun()),
      singled.on(() => mode.get() === "compare" && drawRun()),
      seen.on(() => mode.get() === "flight" && drawRun()),
      moment.on(drawMoment),
      bar.on(drawFlight),
      clock.on(() => (s.setClock(clock.get()), drawCycle(false))),
      picked.on(() => s.pick(mode.get() === "map" ? picked.get() : [])),
      mode.on(() => s.pick(mode.get() === "map" ? picked.get() : [])),
    ];
    return () => {
      off.forEach((f) => f());
      stage.set(null);
      s.end();
    };
  }, []);
  return (
    <div ref={host} className="absolute inset-0 overflow-hidden">
      {fault && <p className="sheet absolute top-1/2 left-1/2 max-w-80 -translate-1/2 p-4">{fault}</p>}
    </div>
  );
}
