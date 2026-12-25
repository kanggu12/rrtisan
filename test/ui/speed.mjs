// How long one picture of the map takes on a real graphics card. The first line names the card: on a renderer that
// runs on the processor the times say nothing about the machines of the users.
//   URL=http://localhost:8797 node speed.mjs
import { chromium } from "playwright";

const url = process.env.URL ?? "http://localhost:8797";
// Under WSL the card is reached through Direct3D 12.
const env = {
  ...process.env,
  GALLIUM_DRIVER: "d3d12",
  MESA_LOADER_DRIVER_OVERRIDE: "d3d12",
  LD_LIBRARY_PATH: "/usr/lib/wsl/lib",
  MESA_D3D12_DEFAULT_ADAPTER_NAME: "NVIDIA",
};
const b = await chromium.launch({ channel: "chromium", args: ["--use-gl=angle", "--use-angle=gl-egl", "--ignore-gpu-blocklist", "--enable-gpu"], env });
const scale = Number(process.env.SCALE ?? 2);
const p = await (await b.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: scale, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultNavigationTimeout(60000);
p.on("pageerror", (e) => console.log("ERR", e.message));
await p.goto(url);
await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
const card = await p.evaluate(() => {
  const g = window.stage.renderer.getContext();
  return g.getParameter(g.getExtension("WEBGL_debug_renderer_info").UNMASKED_RENDERER_WEBGL);
});
console.log(card, `${1920 * scale} x ${1080 * scale}`);
if (/swiftshader|llvmpipe/i.test(card)) console.log("This is the processor, not a card.");

// Turns or moves the picture a little for each frame and waits until the card has drawn it.
const time = (name) =>
  p
    .evaluate(() => {
      const s = window.stage;
      const g = s.renderer.getContext();
      const px = new Uint8Array(4);
      const wait = () => g.readPixels(0, 0, 1, 1, g.RGBA, g.UNSIGNED_BYTE, px);
      const all = [];
      for (let i = 0; i < 70; i++) {
        s.view.turn += 0.004;
        const t = performance.now();
        s.shoot();
        const drawn = performance.now();
        wait();
        all.push([performance.now() - t, drawn - t]);
      }
      const sorted = (k) =>
        all
          .slice(10)
          .map((x) => x[k])
          .sort((x, y) => x - y);
      const [a, c] = [sorted(0), sorted(1)];
      return { ms: a[30], slow: a[57], page: c[30], lines: s.tree.geometry.instanceCount + s.twin.geometry.instanceCount };
    })
    .then((r) =>
      console.log(
        `${name.padEnd(44)} ${r.ms.toFixed(2).padStart(7)} ms   95 %: ${r.slow.toFixed(2).padStart(7)}   page alone: ${r.page.toFixed(2).padStart(6)}   ${r.lines} lines`,
      ),
    );
const map = async (name) => {
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name }).first().click();
  await p.waitForTimeout(700);
};
const plan = async (planner, samples) => {
  await p.locator("[aria-haspopup=listbox]").first().click();
  await p.getByRole("option", { name: planner }).first().click();
  const f = p
    .getByRole("textbox", { name: "Samples" })
    .or(p.getByRole("spinbutton", { name: "Samples" }))
    .first();
  await f.fill(String(samples));
  await f.press("Tab");
  const id = await p.evaluate(() => window.stage.tree.geometry.getAttribute("a")?.version + window.stage.tree.geometry.uuid);
  const t = Date.now();
  await p.getByRole("button", { name: "Plan", exact: true }).click();
  await p.waitForFunction((n) => window.stage.tree.geometry.instanceCount + window.stage.twin.geometry.instanceCount > n, samples * 0.15, { timeout: 60000 });
  await p.waitForTimeout(1000);
  return [id, t];
};

await time("city, contact rewiring");
await plan(/^RRT\*/, 5000);
await time("city, RRT* with 5,000 samples");
await plan(/^RRT\*/, 100000);
await time("city, RRT* with 100,000 samples");
await map(/^Clutter/);
await plan(/^RRT\*/, 5000);
await time("clutter, RRT* with 5,000 samples");
await plan(/^RRT\*/, 100000);
await time("clutter, RRT* with 100,000 samples");
await p.getByRole("button", { name: "Radii" }).click();
await p.getByRole("checkbox", { name: /Search radius/ }).click();
await p.getByRole("radio", { name: "At every node" }).click();
await p.waitForTimeout(500);
await time("the same with every radius");

// Playing the search: what the page itself does between two pictures, in the frames as they really come.
await p.getByRole("radio", { name: "Along the path" }).click();
await p.keyboard.press("Escape");
await p.getByRole("button", { name: "To the beginning" }).click();
await p.getByRole("button", { name: "Play", exact: true }).click();
const played = await p.evaluate(
  () =>
    new Promise((done) => {
      const all = [];
      let last = performance.now();
      const step = (t) => {
        all.push(t - last);
        last = t;
        if (all.length < 200) requestAnimationFrame(step);
        else done(all.slice(20).sort((a, b) => a - b));
      };
      requestAnimationFrame(step);
    }),
);
const at = (k) => played[Math.floor(played.length * k)].toFixed(1);
console.log(`playing 100,000 samples: a frame every ${at(0.5)} ms, 95 %: ${at(0.95)}, slowest ${played.at(-1).toFixed(1)}`);
await b.close();
