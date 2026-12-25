// One engine. A run cannot be interrupted from outside; whoever wants to stop it ends the worker. The page has
// compiled the engine already and sends it before the first request.

type Engine = { memory: WebAssembly.Memory; room: (n: number) => number; call: () => number; answer: () => number };

let last = 0;
const host = {
  host: {
    now: () => performance.now(),
    progress: (samples: number, best: number) => {
      // A message per picture is enough.
      const t = performance.now();
      if (t - last > 60) {
        last = t;
        postMessage({ samples, best });
      }
      return 1;
    },
  },
};
let ready: Promise<Engine> | null = null;

onmessage = async (m: MessageEvent<ArrayBuffer | WebAssembly.Module>) => {
  if (m.data instanceof WebAssembly.Module) {
    ready = WebAssembly.instantiate(m.data, host).then((i) => i.exports as unknown as Engine);
    // Whoever asks for something hears about a failure; here it only must not count as one that nobody handles.
    ready.catch(() => {});
    return;
  }
  try {
    const e = (await ready)!;
    last = performance.now();
    const input = new Uint8Array(m.data);
    // Places beyond two gigabytes come as negative numbers.
    const at = e.room(input.length) >>> 0;
    // The memory may have moved: look at it anew after every call.
    new Uint8Array(e.memory.buffer, at, input.length).set(input);
    const n = e.call() >>> 0;
    const from = e.answer() >>> 0;
    const out = e.memory.buffer.slice(from, from + n);
    postMessage(out, { transfer: [out] });
  } catch (x) {
    // What a browser says of a broken module helps nobody: it is nearly always the memory.
    postMessage({ failed: x instanceof WebAssembly.RuntimeError || x instanceof RangeError ? "the engine failed, or its memory ran out" : String(x) });
  }
};
