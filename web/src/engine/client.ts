// The engine, wherever it runs: in the program that serves this page, which has all threads of the machine, or in
// workers of the browser. Both give the same results.
import { stored } from "../cell";
import wasm from "./rrtisan.wasm?url";
import type { Trace } from "./types";

export type Progress = { samples: number; best: number };
type Task = { data: ArrayBuffer; done: (b: ArrayBuffer) => void; fail: (e: Error) => void; progress?: (p: Progress) => void; signal?: AbortSignal };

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

// Is there a program behind the page? Asked once, and once more if the question got lost on its way.
const knock = () =>
  fetch("./api", { method: "POST", headers: { "Content-Type": "application/json" }, body: '{"op":"planners"}' }).then(
    (r) => r.ok && r.headers.get("Content-Type") === "application/json",
  );
const wait = (ms: number) => new Promise((f) => setTimeout(f, ms));
const native: Promise<boolean> = knock()
  .catch(() => wait(300).then(knock))
  .catch(() => false);

// Without the program the page asks for a finer clock (see public/sw.js). It is loaded once more for that, before
// anything has been done in it, and never twice.
void native.then(async (is) => {
  if (is || crossOriginIsolated || !navigator.serviceWorker) return;
  try {
    if (sessionStorage.getItem(stored("clock"))) return;
    sessionStorage.setItem(stored("clock"), "1");
    const r = await navigator.serviceWorker.register("./sw.js");
    const w = r.installing ?? r.waiting;
    if (w) await new Promise<void>((f) => w.addEventListener("statechange", () => w.state === "activated" && f()));
    location.reload();
  } catch {
    // A browser that forbids it, such as in a private window, keeps its coarse clock.
  }
});

export const cores = navigator.hardwareConcurrency || 4;
// Half of the logical processors: two runs on one core would slow each other down, and the page needs one too.
export const lanes = Math.max(1, Math.min(16, Math.floor(cores / 2)));

// Compiled once for all workers, and only where no program is behind the page.
let engine: Promise<WebAssembly.Module> | null = null;
const compiled = () =>
  (engine ??= (async () => {
    const r = await fetch(wasm);
    if (!r.ok) throw new Error(`the engine could not be loaded (${r.status})`);
    // Some web servers do not know the type of the file; then it is compiled after it has come.
    return r.headers.get("Content-Type")?.startsWith("application/wasm") ? WebAssembly.compileStreaming(r) : WebAssembly.compile(await r.arrayBuffer());
  })());

const idle: Worker[] = [];
let busy = 0;
const queue: Task[] = [];

function next(m: WebAssembly.Module) {
  while (queue.length && busy < lanes) {
    const task = queue.shift()!;
    if (task.signal?.aborted) {
      task.fail(new DOMException("stopped", "AbortError"));
      continue;
    }
    busy++;
    let w = idle.pop();
    if (!w) {
      w = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
      w.postMessage(m);
    }
    const one = w;
    const end = (keep: boolean) => {
      task.signal?.removeEventListener("abort", stop);
      one.onmessage = one.onerror = null;
      if (keep) idle.push(one);
      else one.terminate();
      busy--;
      next(m);
    };
    const stop = () => {
      end(false);
      task.fail(new DOMException("stopped", "AbortError"));
    };
    task.signal?.addEventListener("abort", stop);
    one.onmessage = ({ data }) => {
      if (data instanceof ArrayBuffer) {
        end(true);
        task.done(data);
      } else if (data.failed) {
        // After a crash the memory of the engine is not to be trusted.
        end(false);
        task.fail(new Error(data.failed));
      } else task.progress?.(data);
    };
    one.onerror = (e) => {
      end(false);
      task.fail(new Error(e.message || "the engine did not start; load the page again"));
    };
    one.postMessage(task.data, [task.data]);
  }
}

let runs = 0;
// The program behind the page has ended, or cannot be reached.
export class Gone extends Error {}

async function send(data: ArrayBuffer, signal?: AbortSignal, progress?: (p: Progress) => void): Promise<ArrayBuffer> {
  if (!(await native)) {
    const m = await compiled().catch((e) => {
      // The next request tries again: the network may be back.
      engine = null;
      throw e;
    });
    return new Promise((done, fail) => (queue.push({ data, done, fail, progress, signal }), next(m)));
  }
  const id = `${Date.now().toString(36)}-${runs++}`;
  // The program goes on when a request is dropped, unless it is told.
  const stop = () => void fetch(`./api/stop?${id}`, { method: "POST" });
  signal?.addEventListener("abort", stop);
  const post = () => fetch("./api", { method: "POST", headers: { "Content-Type": "application/octet-stream", "X-Run": id }, body: data, signal });
  // Without an answer it is asked once more: equal requests have equal answers, so nothing happens twice.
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

export async function ask<T>(
  request: object,
  more: { bytes?: Uint8Array; signal?: AbortSignal; progress?: (p: Progress) => void } = {},
): Promise<T & { trace?: Trace }> {
  const b = await send(pack(request, more.bytes), more.signal, more.progress);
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
