// The browser and the terminal must give the same runs, bit for bit: every planner on every example, by the hash
// of the run, and the flight of its path in wind by everything that the physics gives. `node test/engine/same.mjs` after both programs are built.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { readFileSync, readdirSync } from "node:fs";

// Not the path in the address, which starts with a slash on Windows.
const root = fileURLToPath(new URL("../..", import.meta.url));
const program = `${root}target/release/rrtisan`;
const wasm = readFileSync(`${root}web/src/engine/rrtisan.wasm`);
const { instance } = await WebAssembly.instantiate(wasm, { host: { now: () => performance.now(), progress: () => 1 } });
const e = instance.exports;

function ask(request) {
  const text = new TextEncoder().encode(JSON.stringify(request));
  const input = new Uint8Array(4 + text.length);
  new DataView(input.buffer).setUint32(0, text.length, true);
  input.set(text, 4);
  // First the room, then the memory: it moves when it grows.
  const at = e.room(input.length);
  new Uint8Array(e.memory.buffer, at, input.length).set(input);
  const n = e.call();
  const from = e.answer();
  const out = e.memory.buffer.slice(from, from + n);
  const answer = JSON.parse(new TextDecoder().decode(new Uint8Array(out, 4, new DataView(out).getUint32(0, true))));
  if (answer.error) throw new Error(answer.error);
  return answer;
}

// Numbers of a flight that would show the smallest difference in any step of it.
const told = (f) =>
  f && [f.seconds, f.off, f.clearance, f.closest_at, f.top_speed, f.top_accel, f.top_tilt, f.energy, f.jerk, f.broken, f.arrived, f.contacts.length].join(" ");
const wind = { speed: 5, to: 137.5, gusts: 1, seed: 3 };

let [same, other, flown, apart] = [0, 0, 0, 0];
for (const file of readdirSync(`${root}examples`).filter((f) => f.endsWith(".rrtmap"))) {
  const { map } = ask({ op: "read", text: readFileSync(`${root}examples/${file}`, "utf8") });
  const { refused } = ask({ op: "inspect", map, settings: {} });
  for (const { id } of ask({ op: "planners" }).planners) {
    if (refused[id]) continue;
    for (const seed of [1, 2]) {
      const settings = { planner: id, seed, samples: 1500, stop_at_goal: seed === 1 };
      const here = ask({ op: "run", map, settings }).run;
      const args = ["run", `${root}examples/${file}`, "-p", id, "--seed", seed, "--samples", 1500, "--json", ...(seed === 1 ? [] : ["--all-samples"])];
      // It ends with 1 when there is no path, which is an answer as well.
      const fly = ["--fly", "--wind", wind.speed, "--wind-to", wind.to, "--gusts", wind.gusts, "--wind-seed", wind.seed];
      const said = JSON.parse(spawnSync(program, [...args, ...fly].map(String), { maxBuffer: 1 << 28 }).stdout);
      const there = said.run;
      if (here.hash === there.hash && here.cost === there.cost) same++;
      else (other++, console.log(`${file} ${id} seed ${seed}: ${here.cost} here, ${there.cost} there`));
      if (here.path.length < 2) continue;
      const [a, b] = [told(ask({ op: "fly", map, path: here.path, wind, brief: true }).flight), told(said.flight)];
      if (a === b) flown++;
      else (apart++, console.log(`${file} ${id} seed ${seed}, flight:\n  ${a}\n  ${b}`));
    }
  }
}
console.log(`${same} runs are the same, ${other} differ; ${flown} flights are the same, ${apart} differ`);
process.exit(other + apart ? 1 : 0);
