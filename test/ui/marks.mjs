// The marks on the map: start, goal and path, and the radii with their menu.
//   URL=http://localhost:8797 node marks.mjs
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(15000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
p.on("console", (m) => m.type() === "error" && is(`no error in the console: ${m.text().slice(0, 300)}`, false));

// What the picture holds: number and radius of the circles, the outlines of the region, the room along the path.
const seen = () =>
  p.evaluate(() => {
    const s = window.stage;
    const life = s.rings.geometry.getAttribute("life");
    const n = s.rings.visible ? s.rings.geometry.instanceCount : 0;
    const radius = (search) =>
      Array.from({ length: n }, (_, i) => i)
        .filter((i) => life.getZ(i) === (search ? 1 : 0))
        .map((i) => life.getY(i));
    const u = s.path.material.uniforms;
    return {
      step: radius(false),
      search: radius(true),
      region: s.region.visible ? s.region.geometry.instanceCount : 0,
      room: [u.reach.value, u.margin.value],
      nodes: s.steps.visible,
      searched: s.radii.visible,
      hoops: s.hoops.map((h) => h.visible && h.scale.x > 0),
      light: s.light.geometry.getAttribute("kind").getX(0),
      head: u.head.value,
      bends: s.bends.geometry.instanceCount,
      craft: s.craft.visible,
    };
  });
// The picture once it is as it should be, or as it is after 15 seconds: a slow machine draws a few pictures a second.
const once = async (right) => {
  for (const end = Date.now() + 15000; ; await p.waitForTimeout(100)) {
    const s = await seen();
    if (right(s) || Date.now() > end) return s;
  }
};
const menu = () => p.getByRole("button", { name: "Radii" }).click();
const tick = (name) => p.getByRole("checkbox", { name });

await p.goto(url);
await p.waitForSelector("header");
await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
// The first picture takes seconds where the processor draws it.
await p.waitForFunction(() => window.stage.hoops[0].scale.x !== 1);
const far = (s) => s.hoops[0] && s.hoops[1] && s.light > 0 && !s.craft;
let s = await once(far);
is("from far away the start has its hoop, and no vehicle over it", far(s), s);
await p.evaluate(() => window.stage.setChase(true));
const near = (s) => !s.hoops[0] && s.craft;
s = await once(near);
is("from near the vehicle is seen instead of the hoop", near(s), s);
await p.evaluate(() => window.stage.setChase(false));
s = await once(far);
// What stands beside the picture: scales along the map, the names of the ends, and how large it is.
const words = () => p.evaluate(() => window.scales.words);
// Once they are as they should be: the camera takes its time to come back, and more of it on a slow machine.
const said = async (right) => {
  for (const end = Date.now() + 15000; ; await p.waitForTimeout(100)) {
    const w = await words();
    if (right(w) || Date.now() > end) return w;
  }
};
const all = (w) => ["Start", "Goal", "20", "x", "z", "260 × 160 × 70 m"].every((x) => w.includes(x));
let w = await said(all);
is("scales with numbers, both ends and the size of the map", all(w), w);
await p.getByRole("radio", { name: "Time", exact: true }).click();
await p.getByRole("slider", { name: "Time" }).press("PageUp");
await p.getByRole("slider", { name: "Time" }).press("PageUp");
await p.getByRole("slider", { name: "Time" }).press("PageUp");
// Both are read again until the picture has caught up with the bar.
let [fast, bar] = [undefined, undefined];
for (const end = Date.now() + 15000; ; await p.waitForTimeout(100)) {
  w = await words();
  fast = w.find((x) => /^\d+\.\d m\/s$/.test(x));
  bar = await p
    .getByText(/^\d+\.\d m\/s$/)
    .first()
    .innerText();
  if (fast === bar || Date.now() > end) break;
}
is("the vehicle says how fast it is, and the time bar the same", !!fast && fast === bar, [fast, bar, w]);
await p.getByRole("button", { name: "Go with the vehicle" }).click();
await p.getByRole("toolbar", { name: "View" }).getByRole("button", { name: "Whole map" }).click();
is("the whole map ends going with the vehicle", !(await p.evaluate(() => window.stage.chasing)));
await p.getByRole("button", { name: "To the beginning" }).click();
await p.getByRole("radio", { name: "Search", exact: true }).click();
await p.getByRole("button", { name: "Layers" }).click();
await p.getByRole("checkbox", { name: "Scales and readings" }).click();
w = await said((w) => !w.length);
is("the scales can be left out", !w.length, w);
await p.getByRole("checkbox", { name: "Scales and readings" }).click();
await p.keyboard.press("Escape");
s = await once(far);
is("the room of the vehicle lies along the path", s.room[0] === 0.6 && s.room[1] === 0.8, s.room);
is("one step is drawn around both roots", s.step.length === 2 && s.step.every((r) => Math.abs(r - 13) < 1e-4), s.step);
await menu();
await tick(/better path/).click();
s = await seen();
is("at the ends of the time the region is the body that all its balls fill", s.region === 5 * 96, s.region);
is("a planner without a search radius offers none", await tick(/Search radius/).isDisabled());
await p.keyboard.press("Escape");

// A flat map with a planner that looks for neighbors.
await p.getByRole("button", { name: "Maps" }).click();
await p.getByRole("button", { name: /^Clutter/ }).click();
await p.waitForTimeout(600);
await p.locator("[aria-haspopup=listbox]").first().click();
await p
  .getByRole("option", { name: /^RRT\*/ })
  .first()
  .click();
await p.getByRole("button", { name: "Plan", exact: true }).click();
await p.waitForFunction(() => window.stage.bends.geometry.instanceCount > 10);
await p.waitForFunction(() => window.stage.path.material.uniforms.head.value === 1);
s = await seen();
is("both hoops are seen where no vehicle stands", s.hoops.every(Boolean) && s.light > 0, s.hoops);
is("the light has run to the goal", s.head === 1, s.head);
is("a planner with one tree has one root", s.step.length === 1 && s.step[0] === 50, s.step);
await menu();
await tick(/Search radius/).click();
s = await seen();
is("every node of the path shows where it looked for parents", s.search.length >= s.bends - 1 && s.search.every((r) => r > 0 && r <= 100), [
  s.search.length,
  s.bends,
]);
is("the region is one ellipse", s.region === 96, s.region);
await p.getByRole("radio", { name: "At every node" }).click();
s = await seen();
is("the circles of all nodes", s.nodes && s.searched && !s.search.length && !s.step.length, s);
await p.getByRole("radio", { name: "Along the path" }).click();
await tick(/Vehicle and margin/).click();
s = await seen();
is("the room can be left out", s.room[0] === 0 && s.room[1] === 0, s.room);
await p.keyboard.press("Escape");

// While the search is played the circles belong to the nodes that are being made.
await p.getByRole("button", { name: "To the beginning" }).click();
await p.getByRole("button", { name: "100 steps" }).click();
s = await seen();
is("circles of the step that is played", s.nodes && s.searched && !s.search.length, s);
await p.getByRole("radio", { name: "Map", exact: true }).click();
const whole = (s) => !s.nodes && s.search.length > 0 && s.bends > 10;
s = await once(whole);
is("the map page shows the whole plan", whole(s), s);

// The choice is kept.
await p.reload();
await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
await p.waitForTimeout(800);
await menu();
is(
  "the choice is kept",
  (await tick(/Search radius/).getAttribute("aria-checked")) !== null &&
    (await tick(/better path/).getAttribute("aria-checked")) === "true" &&
    (await tick(/Vehicle and margin/).getAttribute("aria-checked")) === "false",
);

// A setting that stays from another planner does not take the circles from one that does not know it.
await p.evaluate(() => {
  const s = JSON.parse(localStorage.getItem("rrtisan.settings"));
  localStorage.setItem("rrtisan.settings", JSON.stringify({ ...s, planner: "contact", unlimited: true }));
});
await p.reload();
await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
s = await once((x) => x.step.length === 2);
is("Contact Rewiring keeps its steps", s.step.length === 2, s.step);
await browser.close();
console.log(bad ? `${bad} wrong` : "all good");
process.exit(bad ? 1 : 0);
