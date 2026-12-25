// The engine, wherever it runs: in the program that serves this page, which has all threads of the machine, or in
// workers of the browser. Both give the same results.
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

// Is there a program behind the page? Asked once.
const native: Promise<boolean> = fetch("./api", { method: "POST", headers: { "Content-Type": "application/json" }, body: '{"op":"planners"}' })
  .then((r) => r.ok && r.headers.get("Content-Type") === "application/json")
  .catch(() => false);

export const cores = navigator.hardwareConcurrency || 4;
// Half of the logical processors: two runs on one core would slow each other down, and the page needs one too.
export const lanes = Math.max(1, Math.min(16, Math.floor(cores / 2)));

const idle: Worker[] = [];
let busy = 0;
const queue: Task[] = [];

function next() {
  while (queue.length && busy < lanes) {
    const task = queue.shift()!;
    if (task.signal?.aborted) {
      task.fail(new DOMException("stopped", "AbortError"));
      continue;
    }
    busy++;
    const w = idle.pop() ?? new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    const end = (keep: boolean) => {
      task.signal?.removeEventListener("abort", stop);
      w.onmessage = w.onerror = null;
      if (keep) idle.push(w);
      else w.terminate();
      busy--;
      next();
    };
    const stop = () => {
      end(false);
      task.fail(new DOMException("stopped", "AbortError"));
    };
    task.signal?.addEventListener("abort", stop);
    w.onmessage = (m) => {
      if (m.data instanceof ArrayBuffer) {
        end(true);
        task.done(m.data);
      } else if (m.data.failed) {
        // After a crash the memory of the engine is not to be trusted.
        end(false);
        task.fail(new Error(m.data.failed));
      } else task.progress?.(m.data);
    };
    w.onerror = (e) => {
      end(false);
      task.fail(new Error(e.message || "the engine did not start"));
    };
    w.postMessage(task.data, [task.data]);
  }
}

let runs = 0;
async function send(data: ArrayBuffer, signal?: AbortSignal, progress?: (p: Progress) => void): Promise<ArrayBuffer> {
  if (!(await native)) return new Promise((done, fail) => (queue.push({ data, done, fail, progress, signal }), next()));
  const id = `${Date.now().toString(36)}-${runs++}`;
  // The program goes on when a request is dropped, unless it is told.
  const stop = () => void fetch(`./api/stop?${id}`, { method: "POST" });
  signal?.addEventListener("abort", stop);
  try {
    const r = await fetch("./api", { method: "POST", headers: { "Content-Type": "application/octet-stream", "X-Run": id }, body: data, signal });
    if (!r.ok) throw new Error(await r.text());
    return await r.arrayBuffer();
  } finally {
    signal?.removeEventListener("abort", stop);
  }
}

export async function ask<T>(request: object, more: { bytes?: Uint8Array; signal?: AbortSignal; progress?: (p: Progress) => void } = {}): Promise<T & { trace?: Trace }> {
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
