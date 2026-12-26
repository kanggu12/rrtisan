// The map editor by hand: every tool, key and handle, and what the saved file then says.
//   URL=http://localhost:8797 node editor.mjs        scripts/browsers.sh runs it in Firefox and WebKit
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(process.env.BROWSER ? 15000 : 6000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
const near = (a, b, d = 1e-6) => Math.abs(a - b) <= d;
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));

// The map as the file would hold it. A browser asks after ten downloads, so the file is caught on its way.
await p.addInitScript(() => {
  const make = URL.createObjectURL.bind(URL);
  URL.createObjectURL = (b) => ((window.file = b), make(b));
  const click = HTMLAnchorElement.prototype.click;
  HTMLAnchorElement.prototype.click = function () {
    if (!this.download) click.call(this);
  };
});
const saved = async () => {
  await p.evaluate(() => (window.file = null));
  await p.keyboard.press("Control+s");
  await p.waitForFunction(() => window.file);
  return JSON.parse(await p.evaluate(() => window.file.text()));
};
const box = (o) => [0, 1].map((d) => [Math.min(...o.outline.map((q) => q[d])), Math.max(...o.outline.map((q) => q[d]))]);
const size = (o) => box(o).map(([a, b]) => b - a);
// Where a point of the map is on the screen.
const at = (x, y, z = 0) => p.evaluate(([x, y, z]) => window.stage.project([x, y, z]), [x, y, z]);
const press = async (x, y, how = {}) => p.mouse.click(...(await at(x, y)), how);
const drag = async (from, to, keys = []) => {
  const [a, b] = [await at(...from), await at(...to)];
  await p.mouse.move(...a);
  await p.mouse.down();
  for (const k of keys) await p.keyboard.down(k);
  await p.mouse.move((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, { steps: 4 });
  await p.mouse.move(...b, { steps: 4 });
  await p.mouse.up();
  for (const k of keys) await p.keyboard.up(k);
};
const tool = (name) => p.getByRole("toolbar", { name: "Tools" }).getByRole("button", { name, exact: true }).click();
const fresh = async (label) => {
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: label }).click();
  const leave = p.getByRole("button", { name: "Leave it" });
  if (await leave.isVisible({ timeout: 300 }).catch(() => false)) await leave.click();
  await p.waitForTimeout(500);
};

await p.goto(url);
await p.waitForSelector("header");
await p.waitForTimeout(1200);
await fresh("New flat map");
let m = await saved();
const [W, H] = m.area[1];
is("a new flat map is empty", m.dim === 2 && m.obstacles.length === 0);
if ((await p.getByRole("radio", { name: "Map", exact: true }).getAttribute("aria-checked")) !== "true")
  await p.getByRole("radio", { name: "Map", exact: true }).click();
await p.waitForTimeout(400);

// ---- drawing
await tool("Rectangle");
await drag([W * 0.2, H * 0.2], [W * 0.3, H * 0.4]);
m = await saved();
is(
  "a rectangle by dragging",
  m.obstacles.length === 1 && m.obstacles[0].outline.length === 4 && near(size(m.obstacles[0])[0], W * 0.1, W * 0.01),
  m.obstacles[0],
);

await tool("Rectangle");
await drag([W * 0.4, H * 0.2], [W * 0.5, H * 0.25], ["Shift"]);
m = await saved();
is("Shift makes it a square", near(...size(m.obstacles[1]), 1e-3), size(m.obstacles[1]));

await tool("Polygon");
for (const [x, y] of [
  [0.55, 0.6],
  [0.65, 0.6],
  [0.65, 0.75],
])
  await press(W * x, H * y);
await p.keyboard.press("Enter");
m = await saved();
is("a polygon by clicks, closed with Enter", m.obstacles.length === 3 && m.obstacles[2].outline.length === 3);
await tool("Polygon");
for (const [x, y] of [
  [0.7, 0.2],
  [0.8, 0.2],
  [0.8, 0.35],
  [0.7, 0.2],
])
  await press(W * x, H * y);
m = await saved();
is("a polygon closed at its first corner", m.obstacles.length === 4 && m.obstacles[3].outline.length === 3, m.obstacles[3]);
await tool("Polygon");
for (const [x, y] of [
  [0.7, 0.8],
  [0.75, 0.8],
  [0.9, 0.9],
])
  await press(W * x, H * y);
await p.keyboard.press("Backspace");
await press(W * 0.75, H * 0.9);
await p.keyboard.press("Enter");
m = await saved();
is("Backspace takes the last corner back", m.obstacles.length === 5 && near(box(m.obstacles[4])[0][1], W * 0.75, W * 0.01), m.obstacles[4]);
await tool("Polygon");
await press(W * 0.1, H * 0.8);
await p.keyboard.press("Escape");
await p.keyboard.press("Escape");
m = await saved();
is("Escape gives a drawing up", m.obstacles.length === 5);

await tool("Regular polygon or ellipse");
await p.getByRole("button", { name: "Next obstacle" }).click();
await p.getByRole("textbox", { name: "Corners" }).fill("6");
await p.keyboard.press("Escape");
if (
  await p
    .getByRole("textbox", { name: "Corners" })
    .isVisible()
    .catch(() => false)
)
  await p.mouse.click(...(await at(W * 0.02, H * 0.02)));
await tool("Regular polygon or ellipse");
await drag([W * 0.35, H * 0.7], [W * 0.45, H * 0.9]);
m = await saved();
is("a regular polygon with six corners", m.obstacles.length === 6 && m.obstacles[5].outline.length === 6, m.obstacles[5]);

// ---- start and goal
await tool("Place the start");
await press(W * 0.1, H * 0.5);
await tool("Place the goal");
await press(W * 0.9, H * 0.5);
m = await saved();
is("start and goal are placed", near(m.start[0], W * 0.1, W * 0.01) && near(m.goal[0], W * 0.9, W * 0.01), [m.start, m.goal]);
await drag([m.start[0], m.start[1]], [W * 0.05, H * 0.6]);
m = await saved();
is("the start can be dragged", near(m.start[0], W * 0.05, W * 0.01) && near(m.start[1], H * 0.6, H * 0.02), m.start);

// ---- keys on what is chosen
await press(W * 0.25, H * 0.3);
const one = async (key, times = 1) => {
  const a = (await saved()).obstacles[0];
  for (let i = 0; i < times; i++) await p.keyboard.press(key);
  const b = (await saved()).obstacles[0];
  return [box(a), box(b), size(a), size(b), a, b];
};
let [a, b, s, z] = await one("d");
const g = b[0][0] - a[0][0];
is("D moves by a step", g > 0 && near(a[1][0], b[1][0]), g);
[a, b] = await one("Shift+D");
is("Shift moves twenty steps", near(b[0][0] - a[0][0], 20 * g, 1e-6), b[0][0] - a[0][0]);
[a, b] = await one("Shift+A");
is("A goes back", near(a[0][0] - b[0][0], 20 * g, 1e-6));
[a, b] = await one("w");
is("W moves up", b[1][0] > a[1][0] && near(a[0][0], b[0][0]));
[a, b] = await one("s");
is("S moves down", b[1][0] < a[1][0]);
[a, b] = await one("ArrowRight");
is("the arrow keys move too", near(b[0][0] - a[0][0], g, 1e-6));
[a, b, s, z] = await one("z");
is("Z makes it wider", z[0] > s[0] && near(z[1], s[1]), [s, z]);
[a, b, s, z] = await one("x");
is("X makes it narrower", z[0] < s[0]);
[a, b, s, z] = await one("r");
is("R makes it higher on the map", z[1] > s[1] && near(z[0], s[0]));
[a, b, s, z] = await one("f");
is("F makes it lower", z[1] < s[1]);
[a, b, s, z] = await one("n");
is("N makes it larger in both", z[0] > s[0] && z[1] > s[1]);
[a, b, s, z] = await one("m");
is("M makes it smaller in both", z[0] < s[0] && z[1] < s[1]);
[a, b, s, z] = await one("Control+d");
m = await saved();
is("Ctrl D makes a copy", m.obstacles.length === 7);
await p.keyboard.press("Delete");
m = await saved();
is("Delete removes it", m.obstacles.length === 6);
await press(W * 0.25, H * 0.3);
const [, , , , before, after] = await one("q", 10);
const len = (o) => Math.hypot(o.outline[1][0] - o.outline[0][0], o.outline[1][1] - o.outline[0][1]);
const angle = Math.atan2(after.outline[1][1] - after.outline[0][1], after.outline[1][0] - after.outline[0][0]) * (180 / Math.PI);
is("Q turns by a degree and keeps the shape", near(angle, 10, 0.02) && near(len(before), len(after), 0.05), [angle, len(before), len(after)]);
await p.keyboard.press("Shift+E");
m = await saved();
const back =
  Math.atan2(m.obstacles[0].outline[1][1] - m.obstacles[0].outline[0][1], m.obstacles[0].outline[1][0] - m.obstacles[0].outline[0][0]) * (180 / Math.PI);
is("Shift E turns twenty degrees back", near(back, -10, 0.02), back);
const tilt = async () => ((q) => Math.atan2(q[1][1] - q[0][1], q[1][0] - q[0][0]) * (180 / Math.PI))((await saved()).obstacles[0].outline);
await p.keyboard.press("Control+z");
let w = await tilt();
is("Ctrl Z takes the last key back", near(w, 10, 0.02), w);
await p.keyboard.press("Control+z");
w = await tilt();
is("and then the ten presses of the one before as one", near(w, 0, 1e-6), w);
await p.keyboard.press("Control+Shift+z");
w = await tilt();
is("Ctrl Shift Z does them again", near(w, 10, 0.02), w);
await p.keyboard.press("Control+z");

// Alt and a letter lays it flush against an edge of the map, by the place of the key.
for (const [key, d, side, end] of [
  ["Alt+KeyD", 0, 1, W],
  ["Alt+KeyA", 0, 0, 0],
  ["Alt+KeyW", 1, 1, H],
  ["Alt+KeyS", 1, 0, 0],
]) {
  const [, b, s, z] = await one(key);
  is(`${key} lays it against the edge`, near(b[d][side], end, 1e-3) && near(...[s[d], z[d]], 1e-3), b);
}
for (let i = 0; i < 4; i++) await p.keyboard.press("Control+z");

// ---- the pointer
await p.mouse.move(...(await at(W * 0.53, H * 0.55)));
const told = (await p.evaluate(() => window.scales.words)).map(Number);
is("the place of the pointer is told on the rulers", told.some((v) => near(v, W * 0.53, W * 0.002)) && told.some((v) => near(v, H * 0.55, H * 0.004)), told);
await press(W * 0.25, H * 0.3);
m = await saved();
let c = box(m.obstacles[0]);
await drag([(c[0][0] + c[0][1]) / 2, (c[1][0] + c[1][1]) / 2], [(c[0][0] + c[0][1]) / 2 + W * 0.05, (c[1][0] + c[1][1]) / 2]);
if (process.argv[3]) await p.screenshot({ path: process.argv[3] });
let n = box((await saved()).obstacles[0]);
is("an obstacle is dragged", near(n[0][0] - c[0][0], W * 0.05, W * 0.01), n);
await drag([n[0][1], n[1][1]], [n[0][1] + W * 0.04, n[1][1] + H * 0.05]);
let k = box((await saved()).obstacles[0]);
is("a corner handle stretches it, the other corner stays", near(k[0][0], n[0][0], 1e-3) && k[0][1] > n[0][1] + W * 0.02 && k[1][1] > n[1][1], k);

// Two are chosen with Shift, then joined.
await fresh("New flat map");
for (const x of [0.3, 0.36]) {
  await tool("Rectangle");
  await drag([W * x, H * 0.4], [W * (x + 0.1), H * 0.6]);
}
await press(W * 0.31, H * 0.5);
await p.keyboard.down("Shift");
await press(W * 0.45, H * 0.5);
await p.keyboard.up("Shift");
await p.getByRole("button", { name: "Join", exact: true }).click();
await p.waitForTimeout(300);
m = await saved();
is("two that overlap become one", m.obstacles.length === 1 && near(size(m.obstacles[0])[0], W * 0.16, W * 0.012), m.obstacles);
// One chosen alone takes in what it touches and what that touches, and leaves the others.
await p.keyboard.press("Control+z");
for (const x of [0.44, 0.7]) {
  await tool("Rectangle");
  await drag([W * x, H * 0.45], [W * (x + 0.1), H * 0.55]);
}
await press(W * 0.31, H * 0.5);
await p.keyboard.press("Control+j");
await p.waitForTimeout(400);
m = await saved();
is("Ctrl J joins all that touch", m.obstacles.length === 2 && near(size(m.obstacles[1])[0], W * 0.24, W * 0.012), m.obstacles);
// Copied into another map, and cut out of this one.
await p.keyboard.press("Control+c");
await p.keyboard.press("Control+v");
m = await saved();
is("Ctrl C and Ctrl V put in a copy", m.obstacles.length === 3 && near(...[m.obstacles[1], m.obstacles[2]].map((o) => size(o)[0]), 1e-3));
await p.keyboard.press("Control+x");
m = await saved();
is("Ctrl X takes it out", m.obstacles.length === 2);
await fresh("New flat map");
await p.keyboard.press("Control+v");
m = await saved();
is("Ctrl V puts it into another map", m.obstacles.length === 1 && m.obstacles[0].outline.length > 4, m.obstacles);
// A figure of eight encloses two plain triangles, and a star is one shape with a hole.
await fresh("New flat map");
const drawn = async (points) => {
  await tool("Polygon");
  for (const [x, y] of points) await press(W * x, H * y);
  await p.keyboard.press("Enter");
  await p.waitForTimeout(300);
  return (await saved()).obstacles;
};
let eight = await drawn([
  [0.2, 0.2],
  [0.4, 0.5],
  [0.4, 0.2],
  [0.2, 0.5],
]);
is("a polygon that crosses itself becomes plain ones", eight.length === 2 && eight.every((o) => o.outline.length === 3), eight);
await p.keyboard.press("Control+z");
const star = await drawn([0, 2, 4, 1, 3].map((i) => [0.6 + 0.12 * Math.sin(i * 1.2566), 0.5 + 0.2 * Math.cos(i * 1.2566)]));
is("a star keeps its points and has no middle", star.length === 5 || star[0].holes?.length === 1, star);

// A loop inside its own outline touches it in one point. The engine takes what comes out of it.
await fresh("New flat map");
const looped = await drawn([
  [0.45, 0.2],
  [0.1, 0.2],
  [0.1, 0.9],
  [0.9, 0.9],
  [0.9, 0.2],
  [0.55, 0.2],
  [0.45, 0.6],
  [0.55, 0.6],
]);
const sound = async (map) => {
  const r = await fetch(`${url}/api`, { method: "POST", body: JSON.stringify({ op: "inspect", map, settings: {} }) });
  return r.ok ? "" : await r.text();
};
is("a polygon with a loop is one that can be planned on", looped.length === 1 && !(await sound(await saved())), await sound(await saved()));

// Between maps with and without heights, from files.
const load = async (map) => {
  const wait = p.waitForEvent("filechooser");
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: /^Open/ }).click();
  await (await wait).setFiles({ name: "map.rrtmap", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(map)) });
  // The page asks first if the map before was changed.
  const leave = p.getByRole("button", { name: "Leave it" });
  await leave.click({ timeout: 1500 }).catch(() => {});
  await p.getByRole("button", { name: "Maps" }).getByText(map.name, { exact: true }).waitFor();
  // Until the map has come to rest in the window.
  await p.waitForTimeout(700);
};
const block = (x, y, w, more = {}) => ({ outline: [[x, y], [x + w, y], [x + w, y + w], [x, y + w]], ...more }); // prettier-ignore
const lofty = (name, obstacles, more = {}) => ({
  format: "rrtmap",
  version: 1,
  name,
  dim: 3,
  area: [
    [0, 0, 0],
    [100, 100, 50],
  ],
  start: [2, 2, 5],
  goal: [98, 98, 5],
  vehicle: { radius: 0.5, margin: 0.5, speed: 10, accel: 10 },
  obstacles,
  ...more,
});
await load(lofty("moves", [block(20, 20, 10, { motion: { velocity: [2, 0, 1] } })], { duration: 10 }));
await p.keyboard.press("Control+a");
await p.keyboard.press("Control+c");
await p.keyboard.press("Control+v");
m = await saved();
is("a copy without an upper end has none either", m.obstacles.length === 2 && !m.obstacles[1].z, m.obstacles[1]);
await load({ ...lofty("flat", [], { duration: 10 }), dim: 2, area: [[0, 0], [100, 100]], start: [2, 2], goal: [98, 98] }); // prettier-ignore
await p.keyboard.press("Control+v");
m = await saved();
is("on a flat map it goes neither up nor down", m.obstacles[0]?.motion?.velocity?.length === 2 && !(await sound(m)), m.obstacles[0]);

// On another map it lies where it was taken, and the next one beside it.
await load(lofty("still", []));
await p.keyboard.press("Control+v");
is("that it lost its motion is said", (await p.getByRole("status").allInnerTexts()).join().includes("Without motion"));
await p.keyboard.press("Control+v");
m = await saved();
is("a copy lies in its old place on another map", String(m.obstacles.map((o) => o.outline[0])) === String([[20, 20], [22, 18]]), m.obstacles); // prettier-ignore

// The size of a chosen body stands where nothing else is written: here the start and its name are right under it.
await load({ ...lofty("words", [block(40, 40, 20)]), dim: 2, area: [[0, 0], [100, 100]], start: [56, 36], goal: [98, 98] }); // prettier-ignore
const bar = await p.getByRole("toolbar", { name: "Tools" }).boundingBox();
is("the last number of the scale is not under the tools", (await at(0, 100))[1] - 7 >= bar.y + bar.height, [await at(0, 100), bar]);
await press(50, 50);
const words = await p.getByText("20 × 20", { exact: true }).boundingBox();
is("the size of a body lies on no other words", words.y + words.height < (await at(50, 60))[1], words);
await p.keyboard.press("Escape");
await load(lofty("still", []));

// The next body gets its heights in the unit of the map, as the pane of a body has them.
await tool("Rectangle");
await p.getByRole("button", { name: "Next obstacle", exact: true }).click();
await p.getByLabel("Lower end", { exact: true }).fill("10");
await p.getByLabel("Upper end", { exact: true }).fill("20");
is("the height of the next body is in meters", (await p.getByRole("button", { name: "Next obstacle", exact: true }).innerText()) === "Height 10–20 m");
await p.getByLabel("Lower end", { exact: true }).fill("0");
await p.getByLabel("Upper end", { exact: true }).fill("25");
await p.keyboard.press("Escape");
await tool("Select and move");

// Where a map comes from stands under its name and goes into its file, on as many lines as it needs.
const said = p.getByLabel("Note", { exact: true });
const line = (await said.boundingBox()).height;
await said.fill("The ground plan is map 8 of Kang et al. 2021, Sensors 21(2), 333, at 0.2 m a pixel.");
is("a note is saved with the map, and all of it is seen", (await saved()).note.startsWith("The ground plan") && (await said.boundingBox()).height > line + 10);

// With height a window: what is beside it stays whole, there is something under and over it, and a beam high above is left alone.
const gap = { outline: [[16, 30], [24, 30], [24, 70], [16, 70]], z: [8, 16] }; // prettier-ignore
await load(lofty("window", [block(10, 40, 20, { z: [0, 30], name: "Wall" }), block(10, 40, 20, { z: [40, 50] }), gap]));
await p.keyboard.press("Control+a");
await p.getByRole("button", { name: "Cut out", exact: true }).click();
await p.waitForTimeout(500);
m = await saved();
const ends = m.obstacles.map((o) => `${o.name ?? ""} ${o.z}`).sort();
is("a cut with height makes a window", String(ends) === String([" 40,50", "Wall 0,30", "Wall 0,30", "Wall 0,8", "Wall 16,30"]), ends);

// One that is in the way of the box of another, over what is joined, and touches neither.
const bay = { outline: [[20, 20], [60, 20], [60, 30], [30, 30], [30, 60], [20, 60]], z: [0, 50] }; // prettier-ignore
await load(lofty("heights", [block(10, 40, 12, { z: [0, 10] }), bay, block(40, 40, 10, { z: [20, 30] })]));
await p.getByRole("button", { name: "Obstacle 1", exact: true }).click();
await p.keyboard.press("Control+j");
await p.waitForTimeout(500);
m = await saved();
is("Ctrl J leaves what only the box reaches", m.obstacles.length === 2, m.obstacles.length);

// Two presses in a row cut once.
await load({ ...lofty("cuts", [block(10, 10, 30), block(70, 70, 10), block(15, 15, 10), block(70, 10, 10)].map(({ outline }) => ({ outline }))), dim: 2, area: [[0, 0], [100, 100]], start: [2, 2], goal: [98, 98] }); // prettier-ignore
await press(35, 35);
await p.keyboard.down("Shift");
await press(20, 20);
await p.keyboard.up("Shift");
is("a small one within a large one can be chosen", await p.getByRole("button", { name: "Cut out", exact: true }).isEnabled());
await p.getByRole("button", { name: "Cut out", exact: true }).evaluate((b) => (b.click(), b.click()));
await p.waitForTimeout(500);
m = await saved();
is("a double click cuts once", m.obstacles.length === 3 && m.obstacles.filter((o) => o.holes?.length).length === 1, m.obstacles);

// The rulers read the same as the numbers beside the tools, over a handle too.
await press(75, 75);
const [hx, hy] = await at(70, 70);
await p.mouse.move(hx + 1, hy);
const reads = await p.evaluate(() => window.scales.words);
is("the rulers mark where the pointer is", reads.filter((w) => /^70\.?\d*$/.test(w)).length >= 2, reads);

// Two again, for the hole.
await fresh("New flat map");
await tool("Rectangle");
await drag([W * 0.3, H * 0.4], [W * 0.46, H * 0.6]);
// A hole cut into the middle.
await tool("Rectangle");
await drag([W * 0.35, H * 0.45], [W * 0.4, H * 0.55]);
await p.keyboard.press("Control+a");
await p.getByRole("button", { name: "Cut out", exact: true }).click();
await p.waitForTimeout(300);
m = await saved();
is("one is cut out of the other as a hole", m.obstacles.length === 1 && m.obstacles[0].holes?.length === 1, m.obstacles);
// Single corners.
const f = m.obstacles[0].outline[0];
await press(W * 0.32, H * 0.5);
await p.mouse.dblclick(...(await at(W * 0.32, H * 0.5)));
await drag(f, [f[0] - W * 0.03, f[1] - H * 0.05]);
m = await saved();
is(
  "a single corner is moved",
  m.obstacles[0].outline.some((q) => near(q[0], f[0] - W * 0.03, W * 0.01)),
  m.obstacles[0].outline,
);
await p.keyboard.press("Escape");
await p.keyboard.press("Escape");

// A frame around everything.
await drag([W * 0.2, H * 0.2], [W * 0.6, H * 0.8]);
is("a frame chooses what it touches", await p.getByRole("button", { name: "Remove", exact: true }).isVisible());

// ---- motion
await p.getByRole("switch", { name: "Obstacles move" }).click();
await p.getByRole("radio", { name: "Straight" }).click();
m = await saved();
is("an obstacle gets a velocity", m.duration === 10 && Array.isArray(m.obstacles[0].motion?.velocity), m.obstacles[0].motion);
await p.getByRole("radio", { name: "Waypoints" }).click();
await p.getByRole("button", { name: "Waypoint", exact: true }).click();
m = await saved();
is("and waypoints", m.obstacles[0].motion?.path?.length === 3, m.obstacles[0].motion);
const was = JSON.stringify(m.obstacles[0].motion);
await p.getByRole("switch", { name: "Obstacles move" }).click();
m = await saved();
is("without motion nothing keeps a way", m.duration === undefined && m.obstacles.every((o) => !o.motion), m.obstacles[0].motion);
await p.getByRole("switch", { name: "Obstacles move" }).click();
m = await saved();
is("and with it again the old ways are back", m.duration === 10 && JSON.stringify(m.obstacles[0].motion) === was, m.obstacles[0].motion);

// ---- a map with height
await fresh("New map with height");
m = await saved();
is("a new map with height", m.dim === 3 && m.area[1].length === 3);
const [X, Y, Z] = m.area[1];
await tool("Rectangle");
await drag([X * 0.4, Y * 0.4], [X * 0.6, Y * 0.6]);
m = await saved();
is("a body stands on the floor and has a height", m.obstacles.length === 1 && m.obstacles[0].z[0] === 0 && m.obstacles[0].z[1] > 0, m.obstacles[0]);
await p.getByRole("textbox", { name: "Upper end" }).fill(String(Z * 0.8));
await p.keyboard.press("Enter");
m = await saved();
is("its upper end by a number", near(m.obstacles[0].z[1], Z * 0.8, 1e-6), m.obstacles[0].z);
await p.waitForTimeout(500);
is("it is planned while the map is made", /Contact|RRT|no path/.test(await p.locator("section.pane").first().innerText()));

// ---- what is not saved is not lost
await tool("Rectangle");
await drag([X * 0.1, Y * 0.1], [X * 0.2, Y * 0.2]);
await p.waitForTimeout(300);
await p.reload();
await p.waitForSelector("header");
await p.waitForTimeout(1200);
m = await saved();
is("a map that was not saved is there after a reload", m.dim === 3 && m.obstacles.length === 2, m.obstacles.length);
await p.getByRole("radio", { name: "Map", exact: true }).click();
await tool("Rectangle");
await drag([X * 0.7, Y * 0.1], [X * 0.8, Y * 0.2]);
await p.getByRole("button", { name: "Maps" }).click();
await p.getByRole("button", { name: "New flat map" }).click();
is("leaving it asks first", await p.getByRole("button", { name: "Save it" }).isVisible());
await p.evaluate(() => (window.file = null));
await p.getByRole("button", { name: "Save it" }).click();
await p.waitForFunction(() => window.file);
is("and saves it on the way", JSON.parse(await p.evaluate(() => window.file.text())).obstacles.length === 3);
await p.waitForTimeout(500);
m = await saved();
is("then the new map is open", m.dim === 2 && m.obstacles.length === 0, m.obstacles.length);

console.log(bad ? `${bad} failed` : "all good");
if (process.argv[2]) await p.screenshot({ path: process.argv[2] });
await browser.close();
process.exit(bad ? 1 : 0);
