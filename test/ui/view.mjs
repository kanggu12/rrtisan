// From where the map is seen: the buttons of the mouse, the wheel, the keys and the views from the sides.
//   URL=http://localhost:8797 node view.mjs
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(process.env.BROWSER ? 25000 : 12000);
p.setDefaultNavigationTimeout(60000);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));

await p.goto(url);
await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
await p.waitForTimeout(500);
const go = (name) => p.getByRole("radio", { name, exact: true }).click();
const button = (name) => p.getByRole("button", { name, exact: true });
// The view once the camera has come to rest.
const view = async () => (await p.waitForFunction(() => !window.stage.goal), p.evaluate(() => ({ ...window.stage.view })));
const near = (a, b, by = 1e-6) => Math.abs(a - b) <= by;

// ---- what the buttons of the mouse do: "turn", "move" or nothing
const does = async (which, shift = false) => {
  const was = await view();
  if (shift) await p.keyboard.down("Shift");
  await p.mouse.move(700, 480);
  await p.mouse.down({ button: which });
  await p.mouse.move(760, 500, { steps: 3 });
  await p.mouse.up({ button: which });
  if (shift) await p.keyboard.up("Shift");
  const now = await view();
  return !near(now.turn, was.turn) ? "turn" : !near(now.x, was.x) || !near(now.y, was.y) ? "move" : "";
};
const plan = [await does("left"), await does("right"), await does("right", true), await does("middle")].join();
is("on Plan the left button turns and the right one moves", plan === "turn,move,turn,move", plan);
await go("Map");
const map = [await does("right"), await does("right", true), await does("middle")].join();
is("on Map, where the left one is a tool, the right one turns, and moves with Shift", map === "turn,move,move", map);

// ---- a closer look at a wall, along the ground
await button("Seen from").click();
await button("From the front").click();
await view();
// The wall that is seen in the middle of a building in front, which one, and what of it lies there after ten steps.
const [x, y, body] = await p.evaluate(() => {
  const s = window.stage;
  const front = (o) => Math.min(...o.outline.map((q) => q[1]));
  const o = s.map.obstacles.filter((o) => o.kind === "building").sort((a, b) => front(a) - front(b))[0];
  const [x, y] = s.project([o.outline.reduce((sum, q) => sum + q[0], 0) / o.outline.length, front(o), o.z[1] / 2]).map(Math.round);
  return [x, y, s.bodyAt(x, y)];
});
await p.mouse.move(x, y);
for (let i = 0; i < 10; i++) await p.mouse.wheel(0, -240);
await view();
const then = await p.evaluate(([x, y]) => window.stage.bodyAt(x, y), [x, y]);
is("the wheel comes closer to a wall, and never flies through it", body !== null && then === body, [body, then]);

// ---- the keys, and the sides of the map
await go("Plan");
await p.mouse.move(700, 480);
const far = (await view()).far;
await p.keyboard.press("0");
const whole = await view();
is("0 shows the whole map again", whole.far > far * 1.5, [far, whole.far]);
await p.keyboard.press("+");
await p.keyboard.press("ArrowRight");
const closer = await view();
is("+ comes closer, and an arrow turns", closer.far < whole.far && closer.turn > whole.turn, [whole, closer]);
for (const [side, turn] of [
  ["From the front", 0],
  ["From the side", Math.PI / 2],
]) {
  await button("Seen from").click();
  await button(side).click();
  const v = await view();
  is(`${side}, from the height of the ground`, near(v.turn, turn, 1e-3) && v.tilt > 1.4, v);
}
await p.mouse.move(700, 480);
await p.mouse.down();
await p.mouse.move(500, 380, { steps: 4 });
await p.mouse.up();
const mid = await p.evaluate(() => {
  const [lo, hi] = window.stage.map.area;
  return window.stage.project(lo.map((v, i) => (v + hi[i]) / 2));
});
is("turned from there, the map stays in the window", Math.hypot(mid[0] - 700, mid[1] - 480) < 150, mid);
await button("Seen from").click();
await button("From above").click();
is("from above", !(await view()).free);

// ---- a map that is cut open under its roof
const open = async (name) => {
  await button("Maps").click();
  await button(name).click();
  // The camera follows the view only as a frame is drawn, which takes long without a graphics card.
  await p.waitForFunction((name) => {
    const { map, path, goal, asked } = window.stage;
    return map.name === name && path.visible && !goal && !asked;
  }, name);
};
await go("Map");
await open("Spiral 3D");
// Obstacle 2 is a wall, and the bars of the roof stand before this place in it.
const met = () => p.evaluate(() => window.stage.bodyAt(...window.stage.project([75, 43, 8])));
const bar = await met();
await button("Layers").click();
await p.getByRole("slider", { name: "Cut at" }).press("Home");
await p.getByRole("textbox", { name: "Cut at" }).fill("8");
await p.keyboard.press("Escape");
is("under a roof that is cut off a body can be pressed", bar > 3 && (await met()) === 1, [bar, await met()]);
await p.getByText("Obstacle 2", { exact: true }).click();
is("what is chosen is also drawn where others hide it", await p.evaluate(() => window.stage.solids[1].children[1]?.visible === true));
await open("Box trap 3D");
is("another map comes whole", await p.evaluate(() => window.stage.lid[0].constant === Infinity));

await browser.close();
console.log(bad ? `${bad} wrong` : "all good");
process.exit(bad ? 1 : 0);
