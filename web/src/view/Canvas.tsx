// The one picture of the map behind every page, and what it shows of the state.
import { useEffect, useRef } from "react";
import {
  cell,
  alike,
  clock,
  compared,
  cut,
  layers,
  map,
  mode,
  moment,
  mute,
  opened,
  whole,
  picked,
  pinned,
  gale,
  held,
  runs,
  seen,
  shown,
  sortiesOf,
  tables,
  theme,
  contest,
  lap,
  raced,
  racers,
  radii,
  planners,
  settings,
  state,
  trial,
  trialOf,
  use,
  gust,
  changing,
  lone,
  type Done,
} from "../state/store";
import { lapOf, latest, reached, timed } from "../state/race";
import { grips, gripped, near, scene } from "../state/study";
import { rounded } from "./arcs";
import { balls, ellipse } from "./region";
import { Scales } from "./scales";
import { room } from "./shots";
import { found, insist, look, lost } from "./means";
import { Stage, type Pose, type Ring, type Way } from "./stage";

export const stage = cell<Stage | null>(null);
// The sheet with the rulers and the names of the places.
export const scales = cell<Scales | null>(null);
// Which of the two time bars is open: the search, or the way.
export const bar = cell<"search" | "flight">("search");
// How many moments one step of the time bar has just gone.
export const stride = cell(1);
// The run of the comparison under the pointer.
export const singled = cell<{ key: string; seed: number } | null>(null);

const END = 1e8;

// Whether steps and radii have no limit: a setting that stays when another planner is chosen, which may not know it.
const boundless = (s: { planner: string; unlimited: boolean }) =>
  s.unlimited &&
  !!planners
    .get()
    .find((p) => p.id === s.planner)
    ?.uses.includes("unlimited");

// What the search knew at a moment: the best path so far, what it was working on in the last steps, and what it had tried.
export function known(d: Done, at: number, by = 1): { path: Way; raw: Way; tries: Way[]; cost: number | null } {
  const { run, trace } = d;
  if (!trace || at >= trace.moments)
    return {
      path: run.path,
      raw: run.raw,
      tries: trace
        ? trace.paths
            .filter((p) => p[4] === 1)
            .slice(-60)
            .map((p) => way(trace.points, p))
        : [],
      cost: run.cost,
    };
  let best = null as (typeof trace.paths)[number] | null;
  let step = null as typeof best;
  const tries: Way[] = [];
  for (const p of trace.paths) {
    if (p[2] > at) continue;
    if (p[4] === 0) best = p;
    else if (p[4] === 1) tries.push(way(trace.points, p));
    else step = p;
  }
  // While a path is pulled tight it is the one to look at, with the best one so far behind it.
  const now = step && step[2] > at - by ? step : best;
  return {
    path: now ? way(trace.points, now) : [],
    raw: now === step && best ? way(trace.points, best) : [],
    tries: tries.slice(-60),
    cost: best ? best[3] : null,
  };
}

function way(points: Float32Array, [from, n]: [number, number, number, number, number]): Way {
  return Array.from({ length: n }, (_, i) => points.subarray((from + i) * 4, (from + i) * 4 + 4));
}

// Asks the browser again for its graphics card, and draws the map anew with what there is.
export const redraw = cell(0);

export function Canvas() {
  const host = useRef<HTMLDivElement>(null);
  // From where the map was seen, for the stage that comes after this one.
  const pose = useRef<Pose | null>(null);
  // How often the device has gone.
  const lapses = useRef(0);
  const round = use(redraw);
  const program = use(insist);
  useEffect(() => {
    // A device that has just gone would be gone again: until the next round the pen draws.
    let { gl, ...is } = lost.get() ? { by: "pen" as const, name: "", why: "lost" as const, gl: null } : look();
    let s: Stage;
    try {
      s = new Stage(host.current!, is.by, gl);
    } catch {
      // It has a device and still cannot draw with it.
      is = { ...is, by: "pen", why: "none" };
      s = new Stage(host.current!, "pen");
    }
    found.set(is);
    // The computer slept, the driver was changed or the graphics of the browser have ended: the map stays on the page.
    let timer = 0;
    s.onlost = () => {
      lost.set(true);
      redraw.set(redraw.get() + 1);
    };
    if (lost.get()) {
      // Longer from time to time, for a driver may take a while and a browser may have closed it for this page.
      const wait = Math.min(60_000, 1500 * 3 ** Math.min(4, lapses.current++));
      timer = window.setTimeout(() => {
        lost.set(false);
        redraw.set(redraw.get() + 1);
      }, wait);
    }
    stage.set(s);
    // The flight that is looked at, on the map as it is.
    const sortie = () => (mode.get() === "flight" && trialOf(map.get()) === "again" && alike(sortiesOf.get(), map.get()) ? seen.get() : null);
    const ruled = new Scales(host.current!, s, () => sortie()?.flown.map ?? map.get());
    scales.set(ruled);
    Object.assign(window, { stage: s, scales: ruled });
    const blown = () => (mode.get() === "flight" && trialOf(map.get()) === "wind" && alike(gale.get()?.of ?? null, map.get()) ? held.get() : null);
    let cycle = -1;
    // The way flown so far and the plan of the cycle; behind it what the cycle before had planned.
    const drawCycle = (again: boolean) => {
      const f = sortie()?.flown;
      if (!f) return;
      const k = Math.max(
        0,
        f.steps.findLastIndex((q) => q.t <= clock.get() + 1e-9),
      );
      if (k === cycle && !again) return;
      cycle = k;
      const now = f.steps[k]!;
      s.setPath([...f.path.filter((e) => e[3] < now.t - 1e-6), ...now.path], k ? f.steps[k - 1]!.path : []);
    };
    // Where the flights at the chosen wind ended, of all planners or of the one that is pointed at.
    const drawWrecks = () => {
      const g = mode.get() === "flight" && trialOf(map.get()) === "wind" && alike(gale.get()?.of ?? null, map.get()) ? gale.get() : null;
      const of =
        g?.rows
          .filter((r) => !lone.get() || r.planner === lone.get())
          .flatMap((r) => r.runs.filter((b) => b.wind.speed === gust.get() && b.flight.broken !== null)) ?? [];
      s.setWrecks(of.flatMap((b) => b.flight.contacts.filter((c) => c.t === b.flight.broken).map((c) => c.at)));
    };
    // The radii around the places that matter: what a step can reach from the roots, and where the nodes of the path
    // looked for better parents.
    const drawRadii = () => {
      const [m, r, page] = [map.get(), radii.get(), mode.get()];
      const d = page === "plan" || page === "map" ? shown.get() : null;
      const playing = page === "plan" && !!d?.trace && Number.isFinite(moment.get());
      const rings: Ring[] = [];
      const id = page === "plan" && d ? d.run.settings.planner : settings.get().planner;
      const st = state.get();
      const step = page === "plan" && d ? d.run.values.step : st?.ok ? st.is.values.step : 0;
      const search = page === "plan" || page === "map";
      // Without a limit the circles would lie outside of the map.
      const free = boundless(page === "plan" && d ? d.run.settings : settings.get());
      if (
        r.step &&
        search &&
        !playing &&
        !r.all &&
        !free &&
        step > 0 &&
        planners
          .get()
          .find((p) => p.id === id)
          ?.uses.includes("step")
      ) {
        rings.push({ at: m.start, r: step });
        if (/connect|apex|st-rrt/.test(id)) rings.push({ at: m.goal, r: step });
      }
      if (r.search && d?.trace && !free && !playing && !r.all) {
        const t = d.trace;
        const last = t.paths.findLast((p) => p[4] === 0);
        const nodes = [...(d.run.raw.length ? d.run.raw : last ? way(t.points, last) : [])];
        const near = (a: ArrayLike<number>, i: number) => [0, 1, 2, 3].every((k) => Math.abs(a[k]! - t.rings[i * 4 + k]!) < 1e-3 * (1 + Math.abs(a[k]!)));
        for (let i = 0; i < t.ringed.length / 2; i++)
          if (nodes.some((q) => near(q, i))) rings.push({ at: t.rings.slice(i * 4, i * 4 + 3), r: t.ringed[i * 2 + 1]!, search: true });
      }
      const cost = d ? (playing ? known(d, moment.get()).cost : d.run.cost) : null;
      const still = !changing(m);
      s.setRadii(r, playing, rings, r.region && cost !== null ? (still ? ellipse(m, cost) : balls(m, cost, clock.get())) : []);
    };
    // What the path touches, and the contact that is looked at.
    const drawContacts = () => s.setContacts(layers.get().touches ? (gripped()?.touches ?? []) : [], near.get());
    // Goes to a contact: as close as its obstacle, or the lines beside it, need. And back to the whole path.
    const goNear = () => {
      drawContacts();
      const of = gripped();
      if (!of) return;
      const k = near.get();
      const c = k === null ? undefined : of.touches[k];
      if (!c) return mode.get() === "study" ? s.around(scene.get()!.path) : s.fit();
      s.visit(c.at, room(of.map, c));
    };
    // The race: one box for each planner, all at the same place on the bar.
    let tiled: unknown = null;
    const drawTiles = () => {
      const list = mode.get() === "compare" && contest.get().what === "race" && alike(raced.get(), map.get()) ? racers.get() : [];
      if (list !== tiled && (list.length || tiled)) {
        s.setTiles(list.map((r) => r.trace));
        tiled = list.length ? list : null;
      }
      if (!list.length) return false;
      const by = contest.get().by;
      const ends = list.map((r) => r.clock[r.clock.length - 1]!);
      const span = lapOf(list.map((r, i) => ({ first: r.run.gains[0]?.[by] ?? null, end: ends[i]![by === "ms" ? 1 : 2] })));
      const x = timed(span, lap.get());
      list.forEach((r, i) => {
        const at = reached(r.clock, x, by);
        const k = latest(r.trace.paths, at).shown;
        const p = at === Infinity ? r.run.path : k < 0 ? [] : way(r.trace.points, r.trace.paths[k]!);
        s.setTile(i, at === Infinity ? END : at, rounded(p, r.run.turn).way);
      });
      return true;
    };
    const drawRun = () => {
      if (mode.get() === "flight") {
        drawContacts();
        drawTiles();
        const [f, b] = [sortie(), blown()];
        drawWrecks();
        s.setMap(f?.flown.map ?? map.get());
        s.setTrace(null);
        s.setMany([]);
        const p = rounded(b?.path ?? [], b?.turn);
        s.setPath(p.way, [], [], p.bends);
        s.setLayers(layers.get());
        drawCycle(true);
        // A flight that has only been summed up has no course yet.
        s.setFlight((f ?? b)?.flight ?? null);
        return;
      }
      if (mode.get() === "study") {
        drawTiles();
        drawWrecks();
        const of = scene.get();
        s.setMap(of?.map ?? map.get());
        s.setTrace(null);
        s.setFlight(null);
        s.setMany(of?.many ?? []);
        s.setPath(of?.path ?? [], of?.before ?? []);
        s.setLayers(layers.get());
        drawContacts();
        return;
      }
      drawContacts();
      s.setMap(map.get());
      drawWrecks();
      if (drawTiles() || (mode.get() === "compare" && contest.get().what === "race")) {
        s.setTrace(null);
        s.setMany([]);
        s.setPath([]);
        s.setFlight(null);
        s.setLayers(layers.get());
        return;
      }
      const compare = mode.get() === "compare";
      const d = compare ? null : shown.get();
      const same = d ? runs.get().filter((r) => r.group === d.group) : [];
      if (compare) {
        const [over, one] = [singled.get(), singled.get() ?? pinned.get()];
        const rows = alike(compared.get(), map.get()) ? tables.get() : [];
        // The planner that is pointed at is alone on the map; a run that is held lies on the paths of all.
        const of = over ? rows.filter((r) => r.key === over.key) : rows;
        const list = of.flatMap((r) => r.runs).filter((r) => r.path.length);
        const best = one
          ? rows.find((r) => r.key === one.key)?.runs.find((r) => r.settings.seed === one.seed)
          : list.reduce<(typeof list)[number] | null>((a, b) => (!a || b.cost! < a.cost! ? b : a), null);
        s.setTrace(null);
        s.setMany(list.map((r) => rounded(r.path, r.turn).way));
        const p = rounded(best?.path ?? [], best?.turn);
        s.setPath(p.way, [], [], p.bends);
      } else {
        const tree = !d || boundless(d.run.settings) ? 0 : d.run.values.step;
        s.setTrace(d?.trace ?? null, tree);
        s.setMany(same.length > 1 ? same.map((r) => rounded(r.run.path, r.run.turn).way) : []);
      }
      s.setLayers(layers.get());
      drawMoment();
    };
    const drawMoment = () => {
      const d = shown.get();
      // The map page shows the whole plan, wherever the playback of the other page stands.
      const at = mode.get() === "map" ? Infinity : moment.get();
      s.setMoment(Number.isFinite(at) ? at : END, Number.isFinite(at) ? Math.max(1, stride.get()) : 2 * END);
      if (mode.get() !== "plan" && mode.get() !== "map") return;
      const k = d ? known(d, at, stride.get()) : { path: [], raw: [], tries: [] };
      const of = d?.run.turn;
      const p = rounded(k.path, of);
      s.setPath(
        p.way,
        rounded(k.raw, of).way,
        k.tries.map((q) => rounded(q, of).way),
        p.bends,
      );
      s.setLayers(layers.get());
      drawFlight();
    };
    const drawFlight = () => {
      const d = shown.get();
      s.setFlight((bar.get() === "flight" || (d && mute(d))) && mode.get() === "plan" ? (d?.flight ?? null) : null);
    };
    s.theme(theme.get());
    s.setCut(cut.get());
    ruled.show(layers.get().scales);
    drawRun();
    if (pose.current) s.pose = pose.current;
    drawRadii();
    // The light runs when a plan was asked for, not at every change of a map that is being drawn.
    let last = shown.get()?.id;
    const off = [
      map.on(drawRun),
      theme.on(() => (s.theme(theme.get()), ruled.theme())),
      layers.on(() => (s.setLayers(layers.get()), ruled.show(layers.get().scales), drawContacts())),
      shown.on(drawRun),
      runs.on(() => mode.get() === "plan" && drawRun()),
      mode.on(drawRun),
      tables.on(() => mode.get() === "compare" && drawRun()),
      ...[radii, map, mode, shown, moment, state, settings, planners, racers].map((c) => c.on(drawRadii)),
      clock.on(() => radii.get().region && drawRadii()),
      shown.on(() => {
        const d = shown.get();
        if (d && d.id !== last && mode.get() === "plan" && moment.get() === Infinity) s.run();
        last = d?.id;
      }),
      ...[racers, contest].map((c) => c.on(() => mode.get() === "compare" && drawRun())),
      scene.on(() => {
        if (mode.get() !== "study") return;
        drawRun();
        // A path of its own is seen as a whole, until one of its contacts is asked for.
        if (scene.get() && near.get() === null) s.around(scene.get()!.path);
      }),
      near.on(goNear),
      grips.on(drawContacts),
      lap.on(drawTiles),
      ...[singled, pinned].map((c) => c.on(() => mode.get() === "compare" && drawRun())),
      // Another map is seen as a whole, whatever part of the last one was looked at.
      ...[opened, whole].map((c) => c.on(() => s.fit(false))),
      ...[seen, held, trial].map((c) => c.on(() => mode.get() === "flight" && drawRun())),
      ...[gale, gust, lone].map((c) => c.on(() => mode.get() === "flight" && drawWrecks())),
      moment.on(() => (drawMoment(), drawContacts())),
      bar.on(drawFlight),
      clock.on(() => (s.setClock(clock.get()), drawCycle(false))),
      cut.on(() => s.setCut(cut.get())),
      picked.on(() => s.pick(mode.get() === "map" ? picked.get() : [])),
      mode.on(() => s.pick(mode.get() === "map" ? picked.get() : [])),
    ];
    return () => {
      clearTimeout(timer);
      off.forEach((f) => f());
      pose.current = s.pose;
      stage.set(null);
      ruled.end();
      s.end();
    };
  }, [round, program]);
  return <div ref={host} className="absolute inset-0 overflow-hidden" />;
}
