// One engine. A run cannot be interrupted from outside; whoever wants to stop it ends the worker.
import url from "./rrtisan.wasm?url";

type Engine = { memory: WebAssembly.Memory; room: (n: number) => number; call: () => number; answer: () => number };

let last = 0;
const ready = WebAssembly.instantiateStreaming(fetch(url), {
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
}).then((m) => m.instance.exports as unknown as Engine);

onmessage = async (m: MessageEvent<ArrayBuffer>) => {
  try {
    const e = await ready;
    last = performance.now();
    const input = new Uint8Array(m.data);
    const at = e.room(input.length);
    // The memory may have moved: look at it anew after every call.
    new Uint8Array(e.memory.buffer, at, input.length).set(input);
    const n = e.call();
    const out = e.memory.buffer.slice(e.answer(), e.answer() + n);
    postMessage(out, { transfer: [out] });
  } catch (x) {
    postMessage({ failed: String(x) });
  }
};
