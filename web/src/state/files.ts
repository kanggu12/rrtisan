// Maps and results as files: opening, saving, examples.
import { ask } from "../engine/client";
import type { Map, Obstacle, Turn } from "../engine/types";
import { askUser } from "../parts/controls";
import { adopt, dirty, fresh, map, mark, mode, open, opened, rename, say, settings, stored, type Mode } from "./store";
import { setLang, t, type Lang } from "../words/words";

export function save(name: string, data: string | Blob, type = "application/octet-stream") {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(typeof data === "string" ? new Blob([data], { type }) : data);
  a.download = name.replace(/[\\/:*?"<>|]+/g, "-");
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
}

// Puts text on the clipboard, or into a file where the browser does not let a page do that.
// A text that is still on its way is handed over as such: Safari lets a page write only while the press is fresh.
export async function copyText(s: string | Promise<string>, name: string) {
  try {
    if (typeof s === "string") await navigator.clipboard.writeText(s);
    else await navigator.clipboard.write([new ClipboardItem({ "text/plain": s.then((x) => new Blob([x], { type: "text/plain" })) })]);
    say("Copied");
  } catch {
    await Promise.resolve(s).then(
      (x) => save(`${name}.txt`, x, "text/plain"),
      (e: Error) => say(e.message, true),
    );
  }
}

// The same for a picture that is still being drawn.
export async function copyPicture(b: Promise<Blob>, name: string) {
  try {
    await navigator.clipboard.write([new ClipboardItem({ "image/png": b })]);
    say("Copied");
  } catch {
    await b.then(
      (x) => save(`${name}.png`, x),
      (e: Error) => say(e.message, true),
    );
  }
}

export async function saveMap(): Promise<boolean> {
  try {
    const m = map.get();
    const { text } = await ask<{ text: string }>({ op: "write", map: m });
    save(`${m.name || "map"}.rrtmap`, text, "application/json");
    // It may have been changed while its text was made.
    if (map.get() === m) mark(true);
    return true;
  } catch (e) {
    say((e as Error).message, true);
    return false;
  }
}

// Changes that were not saved are asked about once.
export async function leave(): Promise<boolean> {
  const save = { label: t("Save it"), run: saveMap };
  return !dirty.get() || (await askUser(t("Leave this map?"), t("It has changes that are not saved."), t("Leave without saving"), save));
}

// The map and the page are there again when the window is loaded once more, as far as the browser has room.
const DRAFT = stored("draft");
export function keep() {
  try {
    // The old one goes first: if there is no room for the new one, it is not there either.
    sessionStorage.removeItem(DRAFT);
    // Before the first map there is nothing to keep.
    if (opened.get()) sessionStorage.setItem(DRAFT, JSON.stringify({ map: map.get(), saved: !dirty.get(), page: mode.get() }));
  } catch {
    // Too large, or a window that keeps nothing: then the question of the browser was the last word.
  }
}
export async function draft(): Promise<boolean> {
  try {
    const text = sessionStorage.getItem(DRAFT);
    if (!text) return false;
    const was = JSON.parse(text) as { map: Map; saved: boolean; page: Mode };
    mode.set(was.page);
    await openText(JSON.stringify(was.map));
    mark(was.saved);
    return true;
  } catch {
    return false;
  }
}

export async function openText(text: string, name = "") {
  const { map: m } = await ask<{ map: Map }>({ op: "read", text });
  open(m.name || !name ? m : { ...m, name });
}

export async function openFile(f: File) {
  try {
    if (f.type.startsWith("image/")) return await trace(f);
    const text = await f.text();
    const name = f.name.replace(/\.[^.]+$/, "");
    const way = pathIn(text);
    if (way) {
      // Whoever writes arcs wants them to be heeded: a path without them is another one.
      const how = way.turn && Object.entries(way.turn);
      if (how && !(how.length === 1 && /^(radius|accel)$/.test(how[0]![0]) && typeof how[0]![1] === "number"))
        throw new Error('"turn" must be {"radius": 5}, or {"accel": 9} where obstacles move');
      return await adopt(way.path, way.name ?? name, way.ms, way.turn);
    }
    // What cannot be opened is said before anybody is asked about the map that is there.
    const { map: m } = await ask<{ map: Map }>({ op: "read", text });
    if (!(await leave())) return;
    open(m.name || !name ? m : { ...m, name });
  } catch (e) {
    const why = (e as Error).message;
    // What a parser expected helps the one who writes a map by hand, and nobody who picked the wrong file.
    const other = (why.startsWith("not a map") && !/"format"/.test(await f.text())) || (why.startsWith("the .jgk map") && !/\.jgk$/i.test(f.name));
    say(other ? "This file is neither a map nor a path." : why, true, f.name);
  }
}

export function choose(accept = ".rrtmap,.jgk,.json,.csv,.txt,image/*") {
  const i = document.createElement("input");
  i.type = "file";
  i.accept = accept;
  i.onchange = () => i.files?.[0] && void openFile(i.files[0]);
  i.click();
}

// A path in a file: what a plugged planner prints, a plain list of points, a run that was saved, or lines of numbers.
function pathIn(text: string): { path: number[][]; name?: string; ms?: number; turn?: Turn } | null {
  const points = (x: unknown): x is number[][] =>
    Array.isArray(x) && x.length > 1 && x.every((q) => Array.isArray(q) && q.length >= 2 && q.length <= 4 && q.every((v) => typeof v === "number"));
  try {
    const j = JSON.parse(text);
    if (points(j)) return { path: j };
    const of = j?.run ?? j;
    if (points(of?.path)) return { path: of.path, name: of.name ?? of.settings?.planner, ms: of.ms ?? of.counts?.plan_ms, turn: of.turn ?? undefined };
    return null;
  } catch {
    const rows = text
      .trim()
      .split(/\r?\n/)
      .map((l) =>
        l
          .trim()
          .split(/[\s,;]+/)
          .map(Number),
      );
    // The first line may name the columns.
    if (rows[0]?.some(Number.isNaN)) rows.shift();
    return points(rows) && rows.every((q) => !q.some(Number.isNaN)) ? { path: rows } : null;
  }
}

// The dark areas of a picture as obstacles: over the whole width of a new flat map, or of the one that is open if
// it is empty.
async function trace(f: File) {
  if (!(await leave())) return;
  const b = await createImageBitmap(f);
  // More pixels than this only trace the noise of a photograph.
  const k = Math.min(1, 1600 / Math.max(b.width, b.height));
  const [w, h] = [Math.max(1, Math.round(b.width * k)), Math.max(1, Math.round(b.height * k))];
  const c = Object.assign(document.createElement("canvas"), { width: w, height: h }).getContext("2d", { willReadFrequently: true })!;
  c.fillStyle = "#fff";
  c.fillRect(0, 0, w, h);
  c.drawImage(b, 0, 0, w, h);
  const px = c.getImageData(0, 0, w, h).data;
  const gray = new Uint8Array(w * h);
  for (let i = 0; i < gray.length; i++) gray[i] = (px[i * 4]! * 299 + px[i * 4 + 1]! * 587 + px[i * 4 + 2]! * 114) / 1000;
  const { obstacles } = await ask<{ obstacles: Obstacle[] }>({ op: "picture", width: w, height: h, level: 128, tolerance: 1 }, { bytes: gray });
  const free = (x: number, y: number) => gray[(h - 1 - Math.floor(y)) * w + Math.floor(x)]! >= 128;
  // Start and goal in the middle of the first and the last free place from the left and the right.
  const seek = (from: number, by: number) => {
    for (let x = from; x > 0 && x < w; x += by)
      for (let d = 0; d < h / 2; d += 3) for (const y of [h / 2 + d, h / 2 - d]) if (y > 0 && y < h && free(x, y)) return [Math.round(x), Math.round(y)];
    return [Math.round(from), Math.round(h / 2)];
  };
  open({
    format: "rrtmap",
    version: 1,
    name: f.name.replace(/\.[^.]+$/, ""),
    dim: 2,
    area: [
      [0, 0],
      [w, h],
    ],
    vehicle: { radius: 0, margin: 0, speed: 200, accel: 400 },
    start: seek(w * 0.04, 4),
    goal: seek(w * 0.96, -4),
    obstacles,
  });
  // It is nowhere on disk yet.
  mark(false);
  say(obstacles.length === 1 ? t("One obstacle from the picture") : t("{0} obstacles from the picture", obstacles.length));
}

// In the page itself: they are small, and choosing one works without asking for a file.
const files = import.meta.glob<string>("../../../examples/*.rrtmap", { query: "?raw", import: "default", eager: true });
export const examples = Object.keys(files).map((path) => ({ id: path.replace(/^.*\/|\.rrtmap$/g, ""), text: files[path]! }));
export const dimOf = (id: string) => Number(/"dim":\s*(\d)/.exec(examples.find((e) => e.id === id)?.text ?? "")?.[1]);
// "3D", or "3D+t" where something moves.
export const kindOf = (id: string) => `${dimOf(id)}D${examples.find((e) => e.id === id)?.text.includes('"motion"') ? "+t" : ""}`;
export const titles: Record<string, string> = {
  city: "City crossing",
  "low-altitude-traffic": "Low-altitude traffic",
  forest: "Forest",
  "forest-moving": "Drones in a forest",
  lanes: "Eight lanes",
  "drifting-clutter": "Drifting clutter",
  "air-corridor": "Air corridor",
  clutter: "Clutter",
  maze: "Maze",
};
// The maps of two papers, named in docs/maps.md. Every one is there three times: flat as in the paper, with height, and with
// height among obstacles that move.
export const papers: Record<string, string> = {
  pass: "Winding pass",
  trap: "Box trap",
  hooks: "Hooked walls",
  rocks: "Scattered rocks",
  cobbles: "Cobblestones",
  rubble: "Rubble",
  slit: "Narrow slit",
  spiral: "Spiral",
  rooms: "Rooms",
  columns: "Round columns",
};
// The names that the program gives to maps, in the language of the page. When that changes, they change with it.
const given = [...Object.values(titles), ...Object.values(papers), "City", "Traffic"];
// What follows such a name is the same in every language: that it has height, that something moves
// there, and the number of a random map.
const parts = /^(.*?)((?: 3D(?:\+t)?)?(?: \d+)?)$/;
export const named = (name = "") => name.replace(parts, (_, a: string, b: string) => t(a) + b);
export function speak(l: Lang) {
  const m = map.get();
  const [, head, tail = ""] = parts.exec(m.name ?? "") ?? [];
  const mine = given.find((x) => t(x) === head);
  setLang(l);
  if (mine) rename(t(mine) + tail);
}
// The maps of the papers among drones have ways that are long and narrow, and with the usual number of samples many searches end
// before they are through. Whoever has set a number keeps it.
const LONG = 40_000;
let usual = fresh.samples;
function enough(id: string) {
  const wants = id.endsWith("-moving") ? LONG : fresh.samples;
  if (settings.get().samples === usual) settings.set({ ...settings.get(), samples: wants });
  usual = wants;
}
// Under its name in the language of the page, which is from then on the name of the map.
export async function example(id: string) {
  const e = examples.find((x) => x.id === id);
  if (!e) return;
  try {
    const { map: m } = await ask<{ map: Map }>({ op: "read", text: e.text });
    enough(id);
    open({ ...m, name: named(m.name ?? id) });
  } catch (why) {
    say((why as Error).message, true);
  }
}
