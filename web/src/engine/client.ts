// The engine, which is in the program that serves this page.
import type { Trace } from "./types";

export type Progress = { samples: number; best: number };

const text = new TextEncoder();
const words = new TextDecoder();

function pack(ask: object, bytes?: Uint8Array): ArrayBuffer {
  const json = text.encode(JSON.stringify(ask));
  const b = new Uint8Array(4 + json.length + (bytes?.length ?? 0));
  new DataView(b.buffer).setUint32(0, json.length, true);
  b.set(json, 4);
  if (bytes) b.set(bytes, 4 + json.length);
  return b.buffer;
}

const wait = (ms: number) => new Promise((f) => setTimeout(f, ms));

const cores = navigator.hardwareConcurrency || 4;
// Half of the logical processors: two runs on one core would slow each other down, and the page needs one too.
export const lanes = Math.max(1, Math.min(16, Math.floor(cores / 2)));

let runs = 0;
// `signal` gives a request up. `enough` ends the run too, but its answer still comes: the best path until then.
type More = { signal?: AbortSignal; enough?: AbortSignal; progress?: (p: Progress) => void };
// The program behind the page has ended, or cannot be reached.
export class Gone extends Error {}

async function send(data: ArrayBuffer, { signal, enough, progress }: More): Promise<ArrayBuffer> {
  const id = `${Date.now().toString(36)}-${runs++}`;
  // The program goes on when a request is dropped, unless it is told.
  const stop = () => void fetch(`./api/stop?${id}`, { method: "POST" }).catch(() => {});
  signal?.addEventListener("abort", stop);
  enough?.addEventListener("abort", stop);
  const post = () => fetch("./api", { method: "POST", headers: { "Content-Type": "application/octet-stream", "X-Run": id }, body: data, signal });
  // Without an answer it is asked once more. The program keeps nothing between requests, so it does no harm if it had heard the first.
  const again = async (e: Error) => {
    if (signal?.aborted) throw e;
    await wait(300);
    return post().catch((e) => {
      throw signal?.aborted ? e : new Gone("The program does not answer. Is it still running?");
    });
  };
  let over = false;
  if (progress) void follow(id, progress, () => over);
  try {
    const r = await post().catch(again);
    if (!r.ok) throw new Error(await why(r));
    return await r.arrayBuffer();
  } finally {
    over = true;
    signal?.removeEventListener("abort", stop);
    enough?.removeEventListener("abort", stop);
  }
}

// Asks how far a run is, until it is done. Most are done before the first question.
async function follow(id: string, tell: (p: Progress) => void, over: () => boolean) {
  for (;;) {
    await wait(250);
    if (over()) return;
    const p = await fetch(`./api/progress?${id}`).then(
      (r) => (r.status === 200 ? (r.json() as Promise<Progress>) : null),
      () => null,
    );
    if (!over() && p?.samples) tell({ samples: p.samples, best: p.best ?? Infinity });
  }
}

// An answer that is not one: the program says why in a JSON object or in plain words.
async function why(r: Response): Promise<string> {
  const text = await r.text();
  try {
    return JSON.parse(text).error ?? text;
  } catch {
    return text || `the program answered with ${r.status}`;
  }
}

export async function ask<T>(request: object, more: More & { bytes?: Uint8Array } = {}): Promise<T & { trace?: Trace }> {
  const b = await send(pack(request, more.bytes), more);
  const v = new DataView(b);
  const n = v.getUint32(0, true);
  const json = JSON.parse(words.decode(new Uint8Array(b, 4, n)));
  if (json.error) throw new Error(json.error);
  if (json.arrays) {
    const t: Record<string, unknown> = { moments: json.moments, paths: json.paths };
    let at = 4 + n;
    for (const name of json.arrays as string[]) {
      const len = v.getUint32(at, true);
      t[name] = new Float32Array(b, at + 4, len);
      at += 4 + len * 4;
    }
    json.trace = t;
  }
  return json;
}
