// What somebody does on the first day: draws a map of his own, plans on it, opens another one, looks closer, takes things
// back, lets obstacles move, and makes many runs.
//   URL=http://localhost:8797 node first.mjs        scripts/browsers.sh runs it in Firefox and WebKit
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);

// A page of its own for every walk, all of them at the same time.
async function visit() {
  const c = await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" });
  const p = await c.newPage();
  p.setDefaultTimeout(process.env.BROWSER ? 25000 : 12000);
  p.setDefaultNavigationTimeout(60000);
  p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
  await p.goto(url);
  await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
  await p.waitForTimeout(500);
  const button = (name) => p.getByRole("button", { name, exact: true });
  const go = (name) => p.getByRole("radio", { name, exact: true }).click();
  const open = async (name) => {
    await button("Maps").click();
    await p.getByRole("button", { name }).click();
  };
  const at = (x, y) => p.evaluate(([x, y]) => window.stage.project([x, y, 0]), [x, y]);
  const drag = async (from, to) => {
    await p.mouse.move(...(await at(...from)));
    await p.mouse.down();
    await p.mouse.move(...(await at(...to)), { steps: 6 });
  };
  // A rectangle on a new flat map, which is 1000 wide and 600 deep.
  const draw = async () => {
    await open("New flat map");
    await p.waitForTimeout(400);
    await button("Rectangle").click();
    await drag([420, 120], [560, 380]);
    await p.mouse.up();
    await p.waitForFunction(() => window.stage.map.obstacles.length === 1);
  };
  const pane = (name) => p.getByRole("region", { name, exact: true });
  const outline = () => p.evaluate(() => window.stage.map.obstacles.map((o) => o.outline));
  return { p, button, go, open, at, drag, draw, pane, outline, end: () => c.close() };
}

const walks = [
  // ---- a map of one's own, and its plan
  async () => {
    const { p, button, go, draw, pane, drag, outline, end } = await visit();
    await draw();
    await go("Plan");
    await pane("Result").getByText("Flight in still air").waitFor();
    is("what was planned while drawing is there with its search and its flight", (await p.getByText("Loading").count()) === 0);
    is(
      "and the first flight on an own map goes well",
      await pane("Result")
        .getByText(/^It arrives/)
        .isVisible(),
    );
    is(
      "one run is one",
      (await p.locator(".pane-foot").first().innerText()).includes("run") && !(await p.locator(".pane-foot").first().innerText()).includes("runs"),
    );
    // Taken back and begun again.
    await go("Map");
    await p.keyboard.press("Control+z");
    await p.waitForFunction(() => window.stage.map.obstacles.length === 0);
    is("a map without any change left counts as unchanged", (await p.getByLabel("not saved").count()) === 0);
    await p.keyboard.press("Control+Shift+z");
    await p.waitForFunction(() => window.stage.map.obstacles.length === 1);
    is("and one that was changed again as changed", (await p.getByLabel("not saved").count()) === 1);
    // Two moves, one of them taken back; then a drag that Escape ends.
    const mid = async () => {
      const o = (await outline())[0];
      return [0, 1].map((d) => (Math.min(...o.map((q) => q[d])) + Math.max(...o.map((q) => q[d]))) / 2);
    };
    let [x, y] = await mid();
    await drag([x, y], [x + 60, y]);
    await p.mouse.up();
    await p.keyboard.press("Control+z");
    await p.waitForTimeout(150);
    [x, y] = await mid();
    await drag([x, y], [x, y + 60]);
    await p.keyboard.press("Escape");
    await p.mouse.up();
    is("Escape takes a drag back", (await mid())[1] === y, await mid());
    is("and leaves what can be done again", await button("Redo").isEnabled());
    await end();
  },
  // ---- obstacles that move
  async () => {
    const { p, go, draw, drag, outline, end } = await visit();
    await draw();
    await p.getByRole("switch", { name: "Obstacles move" }).click();
    await p.waitForTimeout(600);
    is("no vehicle stands on the path while nothing moves", !(await p.evaluate(() => window.stage.craft.visible)));
    await p.mouse.click(...(await p.evaluate(() => window.stage.project([490, 250, 0]))));
    await go("Waypoints");
    await p.waitForTimeout(300);
    // On a busy machine the view may still be on its way to its new place.
    await p.waitForFunction(() => !window.stage.goal);
    const [old] = await outline();
    await drag([490, 250], [550, 310]);
    await p.mouse.up();
    const [now] = await outline();
    const by = await p.evaluate(() => window.stage.map.obstacles[0].motion.path[0].by);
    is("a body with waypoints is dragged by its middle", Math.abs(now[0][0] - old[0][0] - 60) < 6 && Math.abs(now[0][1] - old[0][1] - 60) < 6, [old, now]);
    is(
      "and its first waypoint stays with it",
      by.every((v) => v === 0),
      by,
    );
    await end();
  },
  // ---- a map with a long way round, on which obstacles are let move
  async () => {
    const { p, go, open, end } = await visit();
    await go("Map");
    await open("Spiral 2D");
    await p.waitForFunction(() => window.stage.map.name === "Spiral" && window.stage.path.visible);
    const time = await p.evaluate(() => {
      const w = window.stage.way;
      return w.reduce((sum, q, i) => sum + (i ? Math.hypot(q[0] - w[i - 1][0], q[1] - w[i - 1][1]) : 0), 0) / window.stage.map.vehicle.speed;
    });
    await p.getByRole("switch", { name: "Obstacles move" }).click();
    const given = await p.evaluate(() => window.stage.map.duration);
    is("the time that a map begins with is enough for its path", given > 1.25 * time, [given, time]);
    await end();
  },
  // ---- other maps on the Plan page, and a closer look
  async () => {
    const { p, button, open, pane, end } = await visit();
    await open("Forest");
    await p.waitForFunction(() => document.querySelector("header").textContent.includes("Forest"));
    await pane("Taut-RRT*").or(pane("Result")).first().waitFor();
    await p.waitForFunction(() => window.stage.path.visible);
    is("a map that is opened on the Plan page is planned", await pane("Result").getByText("Runs on this map").isVisible());
    await button("Closer").click();
    await button("Closer").click();
    const far = () => p.evaluate(() => window.stage.view.far);
    const was = await far();
    await p.getByRole("radio", { name: "Charts", exact: true }).click();
    await p.waitForTimeout(500);
    is("a closer look stays when a pane changes its width", Math.abs((await far()) - was) < 1e-9 * was, [was, await far()]);
    await button("Whole map").click();
    await p.waitForTimeout(600);
    await p.waitForFunction(() => !window.stage.goal);
    const whole = await far();
    await p.getByRole("radio", { name: "Numbers", exact: true }).click();
    await p.waitForTimeout(600);
    is("and the whole map takes the room that it gets", (await far()) < whole, [whole, await far()]);
    await end();
  },
  // ---- many runs
  async () => {
    const { p, button, pane, end } = await visit();
    await p.getByRole("textbox", { name: "Runs" }).fill("4");
    await p.locator(".pane-foot").getByRole("button", { name: "Plan", exact: true }).click();
    await pane("Result").getByText("#1–4").waitFor();
    await button("Another seed").click();
    await pane("Result").getByText("#5–8").waitFor();
    is("groups of runs are told apart by their seeds", true);
    is("settings of a run have their units", /Step length\D*13 m/.test((await pane("Result").innerText()).replaceAll("\n", " ")));
    await end();
  },
];
await Promise.all(walks.map((f, i) => f().catch((e) => is(`walk ${i + 1} goes to its end: ${e.message.split("\n").slice(0, 3).join(" ")}`, false))));
await browser.close();
console.log(bad ? `${bad} failed` : "all good");
process.exit(bad ? 1 : 0);
