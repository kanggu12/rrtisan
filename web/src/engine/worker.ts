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
