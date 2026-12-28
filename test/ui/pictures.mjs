// The pictures of the README and docs, taken from the running program: `node pictures.mjs <folder> [name ...]`.
// scripts/docs/pictures.py starts the program, runs this and puts the pictures into their frames.
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { chromium } from "playwright";

const url = process.env.URL ?? "http://localhost:8797";
const out = process.argv[2] ?? "shots";
const only = process.argv.slice(3);
mkdirSync(out, { recursive: true });
// GPU=wsl takes the card of a Windows machine under WSL; without it the driver of the system is asked.
const wsl = process.env.GPU === "wsl";
const env = wsl
  ? {
      ...process.env,
      GALLIUM_DRIVER: "d3d12",
      MESA_LOADER_DRIVER_OVERRIDE: "d3d12",
      LD_LIBRARY_PATH: "/usr/lib/wsl/lib",
      MESA_D3D12_DEFAULT_ADAPTER_NAME: "NVIDIA",
    }
  : process.env;
const browser = await chromium.launch({
  channel: "chromium",
  args: ["--use-gl=angle", `--use-angle=${wsl ? "gl-egl" : "gl"}`, "--ignore-gpu-blocklist", "--enable-gpu", "--enable-unsafe-swiftshader"],
  env,
});

const open = async (width, height, deviceScaleFactor = 1, from = browser) => {
  const c = await from.newContext({ viewport: { width, height }, deviceScaleFactor, colorScheme: "dark", locale: "en-US" });
  const p = await c.newPage();
  p.setDefaultTimeout(60000);
  p.on("pageerror", (e) => console.log("page error:", e.message));
  // Time stands still between the pictures of an animation, however long one of them takes.
  await p.clock.install();
  await p.goto(url);
  await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
  await p.clock.pauseAt((await p.evaluate(() => Date.now())) + 500);
  await wait(p, 1500);
  return p;
};
// Lets the page live for a while, in steps in which its animations can follow.
const wait = async (p, ms) => {
  for (let i = 0; i < ms; i += 50) await p.clock.runFor(50);
};
// Work in other threads takes real time, and its result is drawn in the time of the page.
const until = async (p, f, arg) => {
  for (let i = 0; i < 1200; i++) {
    if (await p.evaluate(f, arg)) return wait(p, 1200);
    await p.clock.runFor(50);
    await new Promise((r) => setTimeout(r, 50));
  }
  throw new Error("nothing came");
};
const button = (p, name) => p.getByRole("button", { name, exact: true });
const radio = (p, name) => p.getByRole("radio", { name, exact: true });
const press = async (p, what) => {
  await what.click();
  await wait(p, 300);
};
const map = async (p, name) => {
  await press(p, button(p, "Maps"));
  await press(p, p.getByRole("button", { name: new RegExp(`^${name}`) }));
  await wait(p, 1500);
};
const planner = async (p, name) => {
  await press(
    p,
    button(p, "Planner")
      .or(p.getByRole("combobox", { name: "Planner" }))
      .first(),
  );
  await press(p, p.getByRole("option", { name }).first());
};
// The field may stand on the page or in a window over it.
const field = async (at, name, value) => {
  const p = at.page?.() ?? at;
  await at.getByLabel(name, { exact: true }).last().fill(String(value));
  await p.keyboard.press("Enter");
  await wait(p, 200);
};
const ends = (label) => [([l]) => [...document.querySelectorAll(".pane-foot button")].some((b) => b.textContent.trim() === l), [label]];

const shots = {
  // A search in progress, with the circles in which a new node looks for neighbors.
  async search(p) {
    await map(p, "Clutter");
    await planner(p, /^RRT\*/);
    await p.getByRole("switch", { name: "Stop at the first path" }).setChecked(false);
    await field(p, "Samples", 1500);
    await press(p, button(p, "Plan"));
    await wait(p, 2500);
    await press(p, button(p, "Radii"));
    await press(p, p.getByRole("checkbox", { name: "Search radius" }));
    await p.keyboard.press("Escape");
    await wait(p, 500);
  },
  // A search that a time ends, on every core and the graphics card, among many obstacles.
  async cores(p) {
    const ask = async (q) => (await fetch(`${url}/api`, { method: "POST", body: JSON.stringify(q) })).json();
    const large = await ask({ op: "random", kind: "clutter", seed: 7, count: 2500 });
    const file = p.waitForEvent("filechooser");
    await press(p, button(p, "Maps"));
    await press(p, p.getByRole("button", { name: /^Open/ }));
    await (await file).setFiles({ name: "large.rrtmap", mimeType: "application/json", buffer: Buffer.from((await ask({ op: "write", map: large.map })).text) });
    await wait(p, 3000);
    await planner(p, /^ApexRRT/);
    await press(p, radio(p, "After a time"));
    await press(p, button(p, "Plan"));
    await until(p, () => document.body.innerText.includes("Searches at once"));
  },
  // One step of a search, with what happened in it.
  async steps(p) {
    await map(p, "Forest 3D");
    await planner(p, /^Quick-RRT\*/);
    await p.getByRole("switch", { name: "Stop at the first path" }).setChecked(false);
    await field(p, "Samples", 1500);
    await press(p, button(p, "Plan"));
    await wait(p, 2500);
    await press(p, button(p, "To the beginning"));
    await press(p, button(p, "Next path"));
    for (let i = 0; i < 6; i++) await press(p, button(p, "Next rewiring"));
    await wait(p, 600);
  },
  // A contact of a tight path, chosen in the charts and on the map.
  async study(p) {
    await map(p, "Low-altitude traffic");
    await press(p, radio(p, "Study"));
    await field(p, "Margin", 0);
    await press(p, button(p, "Run"));
    await until(p, () => document.querySelector("svg[data-chart] g.group"));
    await press(p, p.locator("svg[data-chart] g.group").nth(8));
    await wait(p, 1500);
  },
  // Charts of four experiments on one sheet.
  async figure(p) {
    await map(p, "Low-altitude traffic");
    await press(p, radio(p, "Study"));
    await field(p, "Margin", 0);
    for (const [name, chart] of [
      ["Rules of improvement", 0],
      ["Size of the proof", 0],
      ["Random samples", 0],
      ["Steps of time", 0],
    ]) {
      await press(p, p.getByRole("radio", { name: new RegExp(`^${name}`) }));
      await press(p, button(p, "Run"));
      const result = p.getByRole("region", { name: "Result" });
      await until(p, ([n]) => [...document.querySelectorAll("h2")].some((h) => h.textContent === n) && document.querySelector("svg[data-chart]"), [name]);
      await press(p, result.getByRole("button", { name: "Save this chart" }).nth(chart));
      await press(p, button(p, "Put into a figure"));
      await wait(p, 600);
      if (name !== "Steps of time") await p.keyboard.press("Escape");
    }
    // The sheet has come in whole before it is taken.
    await wait(p, 1500);
  },
  async map(p) {
    await press(p, radio(p, "Map"));
    await press(p, button(p, "Building 1"));
    await wait(p, 800);
  },
  async compare(p) {
    await map(p, "Clutter");
    await press(p, radio(p, "Compare"));
    await press(p, button(p, "Compare"));
    await until(p, ...ends("Compare"));
    await wait(p, 1000);
  },
  async race(p) {
    await map(p, "Forest 3D");
    await press(p, radio(p, "Compare"));
    await press(p, radio(p, "Race"));
    await press(p, button(p, "Race"));
    await until(p, () => document.querySelector('[role="slider"][aria-label="Race"]'));
    // Near the end, when every planner has had its chance.
    await wait(p, 10500);
  },
  async flight(p) {
    await map(p, "Drifting clutter");
    await press(p, radio(p, "Flight"));
    await press(p, button(p, "Fly"));
    await until(p, ...ends("Fly"));
    await p.getByRole("slider").last().click();
    await wait(p, 800);
  },
  async wind(p) {
    await press(p, radio(p, "Flight"));
    await press(p, radio(p, "Wind"));
    await press(p, button(p, "Fly"));
    await until(p, ...ends("Fly"));
    await wait(p, 1000);
  },
};

// The picture at the top moves: a search in the city, the way it finds, and the flight along it.
const film = async () => {
  const p = await open(1280, 800);
  let n = 0;
  const step = 80;
  const frames = async (many, turn = 0) => {
    for (let i = 0; i < many; i++) {
      await p.evaluate((by) => ((window.stage.view.turn += by), window.stage.draw()), turn);
      await p.clock.runFor(step);
      await p.screenshot({ path: `${out}/hero-${String(n++).padStart(3, "0")}.png` });
    }
  };
  await planner(p, /^Quick-RRT\*-Connect/);
  await p.getByRole("switch", { name: "Stop at the first path" }).setChecked(false);
  await field(p, "Samples", 1500);
  await press(p, button(p, "Plan"));
  await wait(p, 2500);
  await press(p, button(p, "Step and speed"));
  await field(p, "Whole search in", 4);
  await p.keyboard.press("Escape");
  await press(p, button(p, "To the beginning"));
  await p.evaluate(() => document.activeElement?.blur());
  await p.mouse.move(640, 1);
  await button(p, "Play").click();
  await p.mouse.move(640, 1);
  await frames(58, 0.0022);
  // The way of the other planner, which found it before.
  await p
    .getByRole("button", { name: /^ApexRRT\*/ })
    .last()
    .click();
  await p.mouse.move(640, 1);
  await frames(12, 0.0022);
  await press(p, radio(p, "Time"));
  await button(p, "Play").click();
  await p.mouse.move(640, 1);
  await p.evaluate(() => document.activeElement?.blur());
  await frames(50, 0.0022);
  await button(p, "Go with the vehicle").click();
  await p.mouse.move(640, 1);
  await p.evaluate(() => document.activeElement?.blur());
  await frames(44);
  await p.context().close();
  console.log("hero", n, "frames");
};
if (!only.length || only.includes("hero")) await film();

// The pages in a browser without WebGL, for docs/install.md: what they say about it is open by itself.
if (!only.length || only.includes("plain")) {
  const without = await chromium.launch({ channel: "chromium", args: ["--disable-gpu", "--disable-3d-apis"] });
  const p = await open(1280, 800, 1, without);
  await p.screenshot({ path: `${out}/plain.png` });
  await without.close();
  console.log("plain ok");
}

// The maps of the papers for docs/maps.md, flat and with height, each with its best path and nothing else.
if (!only.length || only.includes("papers")) {
  const p = await open(1220, 800, 2);
  await press(p, button(p, "Layers"));
  for (const name of ["Tree", "Scales and readings"]) await press(p, p.getByRole("checkbox", { name, exact: true }));
  await p.keyboard.press("Escape");
  await field(p, "Samples", 20000);
  const ids = ["Winding pass", "Box trap", "Hooked walls", "Scattered rocks", "Cobblestones", "Rubble", "Narrow slit", "Spiral", "Rooms", "Round columns"];
  for (const [i, name] of ids.entries())
    for (const d of ["2D", "3D"]) {
      await press(p, button(p, "Maps"));
      await press(p, button(p, `${name} ${d}`));
      await until(p, ([n]) => window.stage.map.name === n && window.stage.path.visible, [d === "3D" ? `${name} 3D` : name]);
      const bare = await p.addStyleTag({ content: "* { visibility: hidden } canvas { visibility: visible } html, body { background: #0d0d0e !important }" });
      // The square around all corners of the map.
      const clip = await p.evaluate((flat) => {
        const [a, b] = window.stage.map.area;
        const at = [a, b].flatMap((x) => [a, b].flatMap((y) => [a, b].map((z) => window.stage.project([x[0], y[1], z[2] ?? 0]))));
        const [x, y] = [0, 1].map((k) => [Math.min(...at.map((q) => q[k])), Math.max(...at.map((q) => q[k]))]);
        const n = Math.max(x[1] - x[0], y[1] - y[0]) * (flat ? 1 : 0.94);
        return { x: (x[0] + x[1] - n) / 2, y: (y[0] + y[1] - n) / 2, width: n, height: n };
      }, d === "2D");
      await p.screenshot({ path: `${out}/paper-${i}-${d}.png`, clip });
      await bare.evaluate((e) => e.remove());
    }
  await p.context().close();
  console.log("papers ok");
}

// ApexRRT* at work, for docs/apex-rrt-star.md: a path as a restart found it, the same one while its corners go and when it is
// tight, and the best path of all with the region in which a better one could still be.
if (!only.length || only.includes("apex")) {
  const p = await open(1360, 900, 2);
  await map(p, "Clutter");
  await p.getByRole("switch", { name: "Stop at the first path" }).setChecked(false);
  await field(p, "Samples", 20000);
  // With this seed the path of the first restart is the one that is pulled tight.
  await field(p, "Seed", 14);
  await press(p, button(p, "Plan"));
  await wait(p, 3000);
  await press(p, button(p, "Layers"));
  await press(p, p.getByRole("checkbox", { name: "Scales and readings", exact: true }));
  await p.keyboard.press("Escape");
  // The command tells the same search step by step: which steps are the ones to look at.
  const told = execFileSync(new URL("../../target/release/rrtisan", import.meta.url).pathname, [
    ..."run clutter -p apex-rrt-star --all-samples --samples 20000 --seed 14 --steps".split(" "),
  ]);
  const rows = String(told)
    .trim()
    .split("\n")
    .map((l) => l.split(","));
  const steps = (name) =>
    rows
      .filter((r) => r[rows[0].indexOf(name)])
      .slice(1)
      .map((r) => +r[0]);
  const pulls = steps("tight");
  const first = pulls.slice(0, pulls.findIndex((k, i) => pulls[i + 1] !== k + 1) + 1);
  const at = [steps("candidate")[0], first[Math.round(first.length * 0.25)], first.at(-1), 0];
  const go = async (k) => {
    if (!k) return press(p, button(p, "To the end"));
    await press(p, button(p, "To the beginning"));
    await press(p, button(p, "Step and speed"));
    await field(p, "Own step", k - 1);
    await p.keyboard.press("Escape");
    await press(p, button(p, `${(k - 1).toLocaleString("en")} steps`));
    // The marks are those of the last press, so that one is a single step.
    await press(p, button(p, "One step"));
    await wait(p, 600);
  };
  for (const [i, k] of at.entries()) {
    await go(k);
    if (i === 3) {
      await press(p, button(p, "Radii"));
      await press(p, p.getByRole("checkbox", { name: "Where a better path can be" }));
      await p.keyboard.press("Escape");
      await wait(p, 600);
    }
    const bare = await p.addStyleTag({ content: "* { visibility: hidden } canvas { visibility: visible } html, body { background: #0d0d0e !important }" });
    const clip = await p.evaluate(() => {
      const [a, b] = window.stage.map.area;
      const [x, y] = [window.stage.project([a[0], b[1], 0]), window.stage.project([b[0], a[1], 0])];
      return { x: x[0], y: x[1], width: y[0] - x[0], height: y[1] - x[1] };
    });
    await p.screenshot({ path: `${out}/apex-${i}.png`, clip });
    await bare.evaluate((e) => e.remove());
  }
  await p.context().close();
  console.log("apex ok");
}

// The best path of a maze with sharp corners and with arcs, for docs/turns.md.
if (!only.length || only.includes("turns")) {
  const p = await open(1360, 900, 2);
  await map(p, "Maze");
  await p.getByRole("switch", { name: "Stop at the first path" }).setChecked(false);
  await field(p, "Samples", 20000);
  await press(p, button(p, "Layers"));
  for (const name of ["Tree", "Scales and readings"]) await press(p, p.getByRole("checkbox", { name, exact: true }));
  await p.keyboard.press("Escape");
  for (const [i, name] of ["On the spot", "In arcs"].entries()) {
    await press(p, radio(p, name));
    await press(p, button(p, "Plan"));
    // The search is done in another thread, in real time.
    await new Promise((r) => setTimeout(r, 1500));
    await wait(p, 4000);
    const bare = await p.addStyleTag({ content: "* { visibility: hidden } canvas { visibility: visible } html, body { background: #0d0d0e !important }" });
    const clip = await p.evaluate(() => {
      const [a, b] = window.stage.map.area;
      const [x, y] = [window.stage.project([a[0], b[1], 0]), window.stage.project([b[0], a[1], 0])];
      return { x: x[0], y: x[1], width: y[0] - x[0], height: y[1] - x[1] };
    });
    await p.screenshot({ path: `${out}/turns-${i}.png`, clip });
    await bare.evaluate((e) => e.remove());
  }
  await p.context().close();
  console.log("turns ok");
}

// The figures of docs/studies.md: each experiment as the program itself saves it. All are of the same path as the numbers there.
if (!only.length || only.includes("studies")) {
  const p = await open(1440, 900);
  await map(p, "Low-altitude traffic");
  await press(p, radio(p, "Study"));
  await field(p, "Margin", 0);
  const sheet = p.getByRole("dialog", { name: "Figure" });
  const panels = sheet.locator("[data-sheet] > *");
  const run = async (name, set = {}) => {
    await press(p, p.getByRole("radio", { name: new RegExp(`^${name}`) }));
    for (const [k, v] of Object.entries(set)) await field(p, k, v);
    await press(p, button(p, "Run"));
    await until(p, ([n]) => [...document.querySelectorAll("h2")].some((h) => h.textContent === n) && document.querySelector("svg[data-chart]"), [name]);
    // The charts are there while it still goes on, and are drawn again with each part of the result.
    await until(p, ...ends("Run"));
  };
  // Puts charts of the result side by side, each with the columns that it takes and its height in millimeters, and saves them.
  const keep = async (file, charts, columns = charts.length) => {
    for (const [k, [chart]] of charts.entries()) {
      await press(p, p.getByRole("region", { name: "Result" }).getByRole("button", { name: "Save this chart" }).nth(chart));
      await press(p, button(p, "Put into a figure"));
      if (k + 1 < charts.length) await press(p, sheet.getByRole("button", { name: "Close" }));
    }
    // They stand in a document beside pictures of the dark pages.
    await press(p, sheet.getByRole("radio", { name: "Dark", exact: true }));
    for (const [k, [, span, tall]] of charts.entries()) {
      await press(p, panels.nth(k));
      // One alone has the whole width, and there is nothing to choose.
      if (span > 1) await field(sheet, "Columns", span);
      if (tall) await field(sheet, "Height", tall);
    }
    if (charts.length > 1) await press(p, sheet.getByRole("radio", { name: String(columns), exact: true }));
    await save(file);
  };
  const save = async (file) => {
    await field(sheet, "Dots per inch of a picture", 240);
    let d = null;
    p.waitForEvent("download").then((x) => (d = x));
    await sheet.getByRole("button", { name: "PNG", exact: true }).click();
    while (!d) (await p.clock.runFor(50), await new Promise((r) => setTimeout(r, 50)));
    await d.saveAs(`${out}/study-${file}.png`);
    for (let n = await panels.count(); n; n--) {
      if ((await panels.first().getAttribute("aria-pressed")) !== "true") await press(p, panels.first());
      await press(p, sheet.getByRole("button", { name: "Take out" }));
    }
  };
  await run("Contacts");
  await press(p, button(p, "Picture with close-ups"));
  await until(p, () => document.querySelectorAll("[data-sheet] > *").length === 5);
  await press(p, sheet.getByRole("radio", { name: "Dark", exact: true }));
  await save("contacts");
  await keep("bends", [[1, 1]]);
  await run("Rules of improvement", { "First paths": 783 });
  await keep("rules", [[0, 1, 56]]);
  await press(p, p.getByRole("radio", { name: /^Size of the proof/ }));
  await p.getByRole("switch", { name: "Search without the rule as well" }).setChecked(true);
  await run("Size of the proof");
  await press(p, p.getByRole("region", { name: "Result" }).locator("tbody tr").nth(4));
  await keep("search", [[0, 1, 56]]);
  await run("Cost of a contact", { Contact: 9 });
  await keep("action", [[0, 1, 62]]);
  await run("Change of course", { Contact: "" });
  await keep(
    "change",
    [
      [0, 2, 54],
      [1, 1, 54],
    ],
    3,
  );
  await run("Random samples", { Contact: 9, "Most samples": 1000000 });
  await keep("samples", [[0, 1, 56]]);
  await run("Steps of time");
  await keep("steps", [[0, 1, 56]]);
  await run("How a path is woven");
  await keep("ways", [
    [0, 1, 62],
    [1, 1],
  ]);
  await p.context().close();
  console.log("studies ok");
}

// The drawings, for pages in both themes: scripts/docs/figures has them, each with its height.
for (const [name, height] of [
  ["how-it-works", 652],
  ["architecture", 862],
  ["request", 648],
])
  for (const theme of !only.length || only.includes(name) ? ["dark", "light"] : []) {
    const c = await browser.newContext({ viewport: { width: 1240, height }, deviceScaleFactor: 2 });
    const p = await c.newPage();
    // Without its fonts or its background it would be a picture of something else.
    p.on("requestfailed", (r) => (console.log(name, "failed:", r.url()), (process.exitCode = 1)));
    await p.goto(new URL(`../../scripts/docs/figures/${name}.html`, import.meta.url).href);
    await p.evaluate((dark) => (document.documentElement.classList.toggle("dark", dark), document.fonts.ready), theme === "dark");
    await p.waitForTimeout(400);
    await p.screenshot({ path: `${out}/${name}-${theme}.png` });
    await c.close();
  }

for (const [name, f] of Object.entries(shots)) {
  if (only.length && !only.includes(name)) continue;
  const p = await open(1220, 800);
  try {
    await f(p);
    console.log(name, "ok");
  } catch (e) {
    console.log(name, "failed:", e.message.split("\n")[0]);
    process.exitCode = 1;
  }
  await p.mouse.move(610, 1);
  await p.evaluate(() => document.activeElement?.blur());
  await wait(p, 300);
  await p.screenshot({ path: `${out}/${name}.png` });
  await p.context().close();
}
await browser.close();
