// Maps and results as files: opening, saving, examples.
import { ask } from "./engine/client";
import type { Map, Obstacle } from "./engine/types";
import { askUser } from "./parts/controls";
import { dirty, map, open, say } from "./store";
import { t } from "./words";

export function save(name: string, data: string | Blob, type = "application/octet-stream") {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(typeof data === "string" ? new Blob([data], { type }) : data);
  a.download = name.replace(/[\\/:*?"<>|]+/g, "-");
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
}

export async function saveMap() {
  try {
    const m = map.get();
    const { text } = await ask<{ text: string }>({ op: "write", map: m });
    save(`${m.name || "map"}.rrtmap`, text, "application/json");
    dirty.set(false);
  } catch (e) {
    say((e as Error).message, true);
  }
}

// Changes that were not saved are asked about once.
export async function leave(): Promise<boolean> {
  return !dirty.get() || (await askUser(t("Leave this map?"), t("It has changes that are not saved."), t("Leave it")));
}

export async function openText(text: string, name = "") {
  const { map: m } = await ask<{ map: Map }>({ op: "read", text });
  open(m.name || !name ? m : { ...m, name });
}

export async function openFile(f: File) {
  try {
    if (f.type.startsWith("image/")) return await trace(f);
    if (!(await leave())) return;
    await openText(await f.text(), f.name.replace(/\.[^.]+$/, ""));
  } catch (e) {
    say((e as Error).message, true);
  }
}

export function choose(accept = ".rrtmap,.jgk,.json,image/*") {
  const i = document.createElement("input");
  i.type = "file";
  i.accept = accept;
  i.onchange = () => i.files?.[0] && void openFile(i.files[0]);
  i.click();
}

// The dark areas of a picture as obstacles: over the whole width of a new flat map, or of the one that is open if
// it is empty.
async function trace(f: File) {
  if (!(await leave())) return;
  const b = await createImageBitmap(f);
  // More pixels than this only trace the noise of a photograph.
  const k = Math.min(1, 1600 / Math.max(b.width, b.height));
  const [w, h] = [Math.max(1, Math.round(b.width * k)), Math.max(1, Math.round(b.height * k))];
  const c = new OffscreenCanvas(w, h).getContext("2d")!;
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
  open({ format: "rrtmap", version: 1, name: f.name.replace(/\.[^.]+$/, ""), dim: 2, area: [[0, 0], [w, h]], vehicle: { radius: 0, margin: 0, speed: 200, accel: 400 }, start: seek(w * 0.04, 4), goal: seek(w * 0.96, -4), obstacles });
  // It is nowhere on disk yet.
  dirty.set(true);
  say(t("{0} obstacles from the picture", obstacles.length));
}

const files = import.meta.glob<string>("../../examples/*.rrtmap", { query: "?raw", import: "default" });
export const examples = Object.keys(files).map((path) => {
  const id = path.replace(/^.*\/|\.rrtmap$/g, "");
  return { id, load: files[path]! };
});
export async function example(id: string) {
  const e = examples.find((x) => x.id === id);
  if (e) await openText(await e.load());
}
