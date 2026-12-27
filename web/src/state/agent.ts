// The line to the server on which others see and change what is on this page: agents, scripts and `rrtisan page`. The server
// asks, and the page answers.
import { ask } from "../engine/client";
import type { Map, P4, Settings, Turn } from "../engine/types";
import { bar, scales, stage } from "../view/Canvas";
import { fileOf } from "../view/blob";
import { t } from "../words/words";
import {
  alike,
  changing,
  clock,
  crowd,
  dirty,
  fresh,
  map,
  measured,
  mode,
  plan,
  planners,
  present,
  redone,
  replace,
  running,
  say,
  settings,
  shown,
  state,
  theme,
  work,
  type Mode,
} from "./store";

const PAGES: Mode[] = ["plan", "map", "compare", "flight", "study"];
// Settings that are only there when somebody has set them; all of them are numbers.
const NUMBERS = ["time_ms", "step", "gamma", "reach", "epsilon", "cell", "speed", "pace", "turn_radius", "turn_accel"];
// How wide a picture is: enough to read the map, and not too much for a message.
const WIDE = 1200;
// How long an answer waits for a plan that goes on. The server waits for longer.
const PATIENCE = 25_000;

type Show = {
  map?: object;
  run?: { path: number[][]; by?: string; ms?: number; turn?: Turn | null; settings?: Settings; hash?: string };
  page?: string;
  planner?: string;
  seed?: number;
  settings?: Record<string, unknown>;
  plan?: boolean;
  time?: number;
  view?: string;
};

// Whatever differs from what is usual.
const others = (s: Settings) =>
  Object.fromEntries(Object.entries(s).filter(([k, v]) => v !== undefined && k !== "planner" && k !== "seed" && v !== fresh[k as keyof Settings]));

// The map as it is seen between the panes.
async function picture(): Promise<string | undefined> {
  const s = stage.get();
  if (!s) return;
  const { x, y, w, h } = s.clearing;
  const k = Math.min(2, WIDE / w);
  const all = await createImageBitmap(await s.picture(innerWidth * k, theme.get() === "dark" ? "#0d0d0e" : "#ffffff"));
  const c = Object.assign(document.createElement("canvas"), { width: Math.round(w * k), height: Math.round(h * k) });
  const pen = c.getContext("2d")!;
  pen.drawImage(all, -x * k, -y * k);
  // The names of the start and the goal, and the rulers, lie on a sheet of their own over the map.
  const over = scales.get()?.sheet;
  if (over?.width) pen.drawImage(over, -x * k, -y * k, innerWidth * k, innerHeight * k);
  const b = new Uint8Array(await (await fileOf(c)).arrayBuffer());
  // In parts, for a call takes only so many arguments.
  let text = "";
  for (let i = 0; i < b.length; i += 8192) text += String.fromCharCode(...b.subarray(i, i + 8192));
  return btoa(text);
}

async function see(a: { picture?: boolean }) {
  const s = state.get();
  // While the Map page plans again, the run that is still shown is that of the map before.
  const d = alike(shown.get()?.of ?? null, map.get()) ? shown.get() : null;
  const set = settings.get();
  const cannot = s?.ok && s.is.refused[set.planner];
  return {
    page: mode.get(),
    map: map.get(),
    saved: !dirty.get(),
    planner: set.planner,
    seed: set.seed,
    settings: others(set),
    ...(cannot && { cannot_plan: cannot }),
    planning: !!work.get() || running.get(),
    time: clock.get(),
    view: stage.get()?.free ? "3D" : "2D",
    ...(s && !s.ok && { fault: s.fault }),
    run: d && {
      map: d.of,
      path: d.run.path as P4[],
      by: planners.get().find((p) => p.id === d.run.settings.planner)?.name ?? d.run.settings.planner,
      turn: d.run.turn ?? null,
      ms: d.run.counts.plan_ms,
      // A path from a file was not searched here.
      ...(!d.file && { settings: d.run.settings, hash: d.run.hash, samples: d.run.counts.samples, first_ms: d.run.counts.first_ms }),
    },
    ...(a.picture && { picture: await picture() }),
  };
}

// The settings that were asked for, each of the kind that it has to be. Nothing in place of a value makes it the usual one.
function checked(list: Record<string, unknown>): Partial<Settings> {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(list)) {
    const was = fresh[k as keyof Settings];
    if (k === "planner" || (was === undefined && !NUMBERS.includes(k))) throw new Error(`there is no setting "${k}"`);
    if (v !== null && typeof v !== (NUMBERS.includes(k) ? "number" : typeof was)) throw new Error(`${k} must be a ${typeof (was ?? 0)}`);
    out[k] = v ?? was;
  }
  return out as Partial<Settings>;
}

// Until the engine has looked at the map and nothing is planned any more.
const settled = () =>
  new Promise<void>((done) => {
    const calm = () => !work.get() && !running.get() && state.get()?.of === map.get();
    let off: (() => void)[] = [];
    const end = () => (off.forEach((f) => f()), clearTimeout(timer), done());
    const timer = setTimeout(end, PATIENCE);
    // A plan begins only after the engine has looked, so it is asked once more in the next turn.
    const look = () => calm() && void Promise.resolve().then(() => calm() && end());
    off = [state.on(look), work.on(look), running.on(look)];
    look();
  });

async function show(a: Show) {
  // All of it is looked at before any of it is shown.
  if (a.page !== undefined && !PAGES.includes(a.page as Mode)) throw new Error(`there is no page "${a.page}"; those are ${PAGES.join(", ")}`);
  if (a.view !== undefined && !["2D", "3D", "whole"].includes(a.view)) throw new Error("the view is 2D, 3D or whole");
  if (a.planner !== undefined && !planners.get().some((p) => p.id === a.planner)) throw new Error(`there is no planner "${a.planner}"`);
  if (a.time !== undefined && !(typeof a.time === "number" && a.time >= 0)) throw new Error("the time is a number of seconds");
  const set = checked(a.settings ?? {});
  const m = a.map ? (await ask<{ map: Map }>({ op: "read", text: JSON.stringify(a.map) })).map : null;
  if (a.run && !Array.isArray(a.run.path)) throw new Error("a run has a path");
  if (a.run && a.page && a.page !== "plan") throw new Error("a run is shown on the page plan");
  if (a.seed !== undefined && !(Number.isSafeInteger(a.seed) && a.seed >= 0)) throw new Error("the seed is a whole number");
  // The same map stays as it is, with the paths that it has.
  const other = m && !(alike(m, map.get()) && m.name === map.get().name) ? m : null;
  let made: Awaited<ReturnType<typeof redone>> = null;
  if (a.run) {
    const { path, by = t("path"), ms, turn, settings: how, hash } = a.run;
    const of = other ?? map.get();
    // One that this program has planned is made again, so that its search can be watched too.
    if (how && hash && !crowd(how)) made = await redone(of, how, hash).catch(() => null);
    made ??= await measured(of, path, by, ms, turn ?? undefined);
  }
  // One message for all of it.
  const news: string[] = [];

  if (a.page) mode.set(a.page as Mode);
  if (a.planner || a.seed !== undefined || Object.keys(set).length) {
    settings.set({ ...settings.get(), ...set, ...(a.planner && { planner: a.planner }), ...(a.seed !== undefined && { seed: a.seed }) });
    news.push(t("settings"));
  }
  if (other) {
    replace(other, !!made);
    news.unshift(other.name || t("map"));
  }
  if (made) {
    await present({ ...made, of: map.get() });
    news.push(a.run?.by || t("path"));
  }
  if (news.length) say(t("From outside: {0}", news.join(", ")));
  let planned: ReturnType<typeof plan> | undefined;
  if (a.plan) {
    mode.set("plan");
    planned = plan();
  }
  await settled();
  // Why nothing came of it, unless it still goes on.
  const why = work.get() ? undefined : await planned;
  const s = stage.get();
  if (a.view === "whole") s?.fit();
  else if (a.view) s?.setFree(a.view === "3D");
  if (a.time !== undefined) {
    // Not farther than the bar goes: to the end of the flight, or of the time that the map has.
    const end = Math.max(shown.get()?.flight?.seconds ?? 0, changing(map.get()) ? (map.get().duration ?? 0) : 0);
    if (!end) throw new Error("there is neither a flight nor motion on the page, so there is no time to go to");
    bar.set("flight");
    clock.set(Math.min(a.time, end));
  }
  return { ...(await see({})), ...(why && { cannot_plan: why }) };
}

async function answer(a: { do?: string } & Show & { picture?: boolean }) {
  if (a.do === "see") return see(a);
  if (a.do === "show") return show(a);
  throw new Error('a page can do two things: {"do": "see"} and {"do": "show"}');
}

// Keeps the line for as long as the page is there.
export async function listen() {
  // A server that others can reach does not do this unless it was told to.
  const is = await fetch("./api/page").then(
    (r) => (r.ok ? (r.json() as Promise<{ agents?: boolean }>) : null),
    () => null,
  );
  if (!is?.agents) return;
  const url = new URL("./api/page", location.href);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  let line: WebSocket | null = null;
  let wait = 1000;
  let timer = 0;
  const visible = () => document.visibilityState === "visible";
  // The page that was in front last is the one that is meant.
  const front = () => visible() && line?.readyState === WebSocket.OPEN && line.send('{"front":true}');
  const open = () => {
    clearTimeout(timer);
    const l = (line = new WebSocket(url));
    l.onopen = () => ((wait = 1000), front());
    l.onmessage = async (e) => {
      const { id, ask: a } = JSON.parse(e.data as string);
      const out = await answer(a).then(
        (ok) => ({ id, ok }),
        (e: Error) => ({ id, error: e.message }),
      );
      if (l.readyState === WebSocket.OPEN) l.send(JSON.stringify(out));
    };
    // The program has ended, or the computer slept. A page that is not in sight has more time to look again.
    l.onclose = () => {
      line = null;
      timer = window.setTimeout(open, visible() ? wait : 10_000);
      wait = Math.min(30_000, wait * 2);
    };
  };
  const back = () => visible() && (line ? front() : open());
  document.addEventListener("visibilitychange", back);
  addEventListener("focus", back);
  open();
}
