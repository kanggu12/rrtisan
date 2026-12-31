// What the pages do with what they are given: the language, the first map, typed numbers, keys, held runs, saved charts.
//   URL=http://localhost:8797 node pages.mjs        scripts/browsers.sh runs it in Firefox and WebKit
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);

// A page of its own, with what a visit before has left in it.
async function visit(kept = {}, size = { width: 1440, height: 900 }) {
  const c = await browser.newContext({ viewport: size, locale: "en-US", colorScheme: "dark" });
  const p = await c.newPage();
  p.setDefaultTimeout(process.env.BROWSER ? 20000 : 8000);
  p.setDefaultNavigationTimeout(60000);
  p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
  await p.addInitScript((kept) => {
    if (!sessionStorage.been) for (const [k, v] of Object.entries(kept)) localStorage.setItem(`rrtisan.${k}`, v);
    sessionStorage.been = "1";
    // Files are caught on their way: a browser asks after ten of them.
    const make = URL.createObjectURL.bind(URL);
    URL.createObjectURL = (b) => ((window.file = b), make(b));
    const click = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function () {
      if (this.download) window.named = this.download;
      else click.call(this);
    };
  }, kept);
  await p.goto(url);
  await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
  await p.waitForTimeout(500);
  const go = (n) => p.getByRole("radio", { name: n, exact: true }).click();
  const file = async (press) => {
    await p.evaluate(() => (window.file = null));
    await press();
    await p.waitForFunction(() => window.file);
    return p.evaluate(async () => [window.named, await window.file.text()]);
  };
  const saved = async () => JSON.parse((await file(() => p.keyboard.press("Control+s")))[1]);
  return { p, go, file, saved, end: () => c.close() };
}

// ---- the language
{
  const { p, go, saved, end } = await visit();
  await go("Map");
  await p.getByLabel("Name", { exact: true }).fill("My town");
  await go("Plan");
  const runs = () => p.locator(".pane .row").count();
  const had = await runs();
  await p.getByRole("button", { name: "한국어" }).click();
  await p.getByRole("radio", { name: "경로 계획", exact: true }).waitFor();
  is("the page speaks Korean at once", (await p.evaluate(() => document.documentElement.lang)) === "ko");
  is("the map and its runs stay", (await saved()).name === "My town" && (await runs()) === had, await runs());
  await p.reload();
  await p.getByRole("radio", { name: "경로 계획", exact: true }).waitFor();
  is("and it still does the next time", true);
  await end();
}

// ---- the first map with the planner of the last visit
{
  const { p, end } = await visit({ settings: JSON.stringify({ planner: "visibility-graph", samples: 700 }) });
  const head = await p.locator(".pane h2").allTextContents();
  is("a planner that cannot take the first map gives way", head.includes("ApexRRT*"), head);
  is("the other settings stay", (await p.getByLabel("Samples", { exact: true }).inputValue()) === "700");
  await end();
}

// ---- a planner without limits, what a run was made with, and the lines of sight
{
  const { p, file, end } = await visit();
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: /^Clutter/ }).click();
  await p.waitForFunction(() => document.querySelector("header").textContent.includes("Clutter"));
  await p.waitForTimeout(600);
  const planner = async (name) => {
    await p.getByLabel("Planner", { exact: true }).last().click();
    await p.getByRole("option", { name }).first().click();
  };
  const run = async () => {
    await p.locator(".pane-foot").getByRole("button", { name: "Plan", exact: true }).click();
    await p.waitForTimeout(1500);
  };
  // From its beginning on: ApexRRT* has RRT* in its name.
  await planner(/^RRT\*( |$)/);
  await p.getByRole("switch", { name: "No limit on steps and radius" }).click();
  is("without a limit there is no field for it", (await p.getByLabel("Step length", { exact: true }).count()) === 0);
  await p.getByRole("switch", { name: "Neighbors rewire each other" }).click();
  await p.getByLabel("Samples", { exact: true }).fill("300");
  await p.getByRole("textbox", { name: "Runs" }).fill("5");
  await run();
  const side = (await p.locator(".pane").allTextContents()).join(" ");
  is("the result says what it was made with", side.includes("Settings of this run") && side.includes("Neighbors rewire each otheryes") && side.includes("∞"));
  is("and what all the runs came to", side.includes("All 5 runs") && side.includes("Average"));
  // Without a clipboard the text comes as a file.
  await p.evaluate(() => (navigator.clipboard.writeText = () => Promise.reject(new Error("no"))));
  const [name, text] = await file(() => p.getByRole("button", { name: "Copy the result as text" }).click());
  is(
    "all of it is copied as text",
    /^Clutter.*\.txt$/.test(name) && /Cost|Length/.test(text) && text.includes("Average".toLowerCase()) && text.includes("Samples: 300"),
    text,
  );
  await p.getByRole("switch", { name: "No limit on steps and radius" }).click();
  await planner(/^Visibility Graph/);
  await run();
  const lines = () => p.evaluate(() => [window.stage.sights.visible, window.stage.sights.geometry.instanceCount]);
  const [on, n] = await lines();
  is("the visibility graph shows its lines", on && n > 300, [on, n]);
  await p.getByRole("button", { name: "Layers" }).click();
  await p.getByRole("checkbox", { name: "Lines of sight" }).click();
  is("and they can be hidden", !(await lines())[0]);
  await end();
}

// ---- the maps of the papers, flat and with height
{
  const { p, saved, end } = await visit({}, { width: 1024, height: 560 });
  const open = async (maps, name) => {
    await p.getByRole("button", { name: maps }).click();
    await p.getByRole("button", { name, exact: true }).click();
    await p.waitForFunction((n) => window.stage.map.name === n && window.stage.path.visible, name.replace(" 2D", ""));
    return p.evaluate(() => window.stage.map.dim);
  };
  is("the last map of the list is within reach on a low window, flat", (await open("Maps", "Round columns 2D")) === 2);
  is("and with drones", (await open("Maps", "Rooms 3D+t")) === 3 && (await p.evaluate(() => window.stage.map.obstacles.some((o) => o.motion))));
  const samples = () => p.evaluate(() => JSON.parse(localStorage.getItem("rrtisan.settings") ?? "{}").samples);
  await open("Maps", "Spiral 3D+t");
  is("the hardest one has a path at once, for there it takes more samples", (await samples()) === 40000, await samples());
  is("and with height", (await open("Maps", "Spiral 3D")) === 3);
  is("where the usual number is enough again", (await samples()) === 5000, await samples());
  // By keys: a letter goes to a name, to the right is the map that was built on it.
  await p.getByRole("button", { name: "Maps" }).click();
  const at = () => p.evaluate(() => document.activeElement.ariaLabel);
  is("the open map is marked in the list", (await p.locator('.drop [aria-current="true"]').getAttribute("aria-label")) === "Spiral 3D");
  is("and that the list goes on is seen at its end", (await p.locator(".drop[data-more]").count()) === 1);
  await p.keyboard.press("b");
  const flat = await at();
  await p.keyboard.press("ArrowRight");
  is("a letter and an arrow find a map of the papers", flat === "Box trap 2D" && (await at()) === "Box trap 3D", [flat, await at()]);
  await p.keyboard.press("ArrowRight");
  is("and one more the map with drones", (await at()) === "Box trap 3D+t", await at());
  await p.keyboard.press("ArrowDown");
  is("down goes to the next line", (await at()) === "Hooked walls 2D", await at());
  await p.getByText("Box trap", { exact: true }).click();
  await p.waitForFunction(() => window.stage.map.name === "Box trap" && window.stage.map.dim === 2);
  is("a press on a name opens its flat map", true);
  await open("Maps", "Spiral 3D");
  await p.getByRole("button", { name: "한국어" }).click();
  await p.waitForFunction(() => window.stage.map.name === "나선 3D");
  is("its name follows the language", (await saved()).name === "나선 3D");
  is("the list is in that language too", (await open("지도 목록", "방 3D")) === 3);
  await p.getByRole("button", { name: "English" }).click();
  await p.waitForFunction(() => window.stage.map.name === "Rooms 3D");
  is("and back", (await saved()).name === "Rooms 3D");
  await end();
}

// ---- opening a map, numbers in the editor
{
  const { p, go, saved, end } = await visit();
  const open = async (n) => {
    await p.getByRole("button", { name: "Maps" }).click();
    await p.getByRole("button", { name: n }).click();
    await p.waitForFunction((n) => document.querySelector("header").textContent.includes(n), n.source?.slice(1) ?? n);
    await p.waitForTimeout(900);
  };
  for (let i = 0; i < 4; i++) await p.getByRole("button", { name: "Closer" }).click();
  await open(/^Forest/);
  const out = await p.evaluate(() => {
    const [a, b] = window.stage.map.area;
    const at = [a, b].flatMap((x) => [a, b].map((y) => window.stage.project([x[0], y[1], a[2] ?? 0])));
    return at.filter(([x, y]) => x < 0 || y < 40 || x > innerWidth || y > innerHeight).length;
  });
  is("a map that is opened is seen whole", out === 0, out);
  await open("City crossing");
  await go("Map");
  await p.getByText("Building 1", { exact: true }).click();
  const first = async () => (await saved()).obstacles[0];
  const was = await first();
  const height = p.getByLabel("Upper end", { exact: true });
  await height.fill("");
  await height.pressSequentially("40", { delay: 60 });
  let o = await first();
  is("a height typed digit by digit leaves the foot where it is", o.z[0] === was.z[0] && o.z[1] === 40, o.z);
  const width = p.getByLabel("Width", { exact: true }).last();
  await width.fill("");
  await width.pressSequentially("20.5", { delay: 60 });
  o = await first();
  const wide = (q) => Math.max(...q.outline.map((x) => x[0])) - Math.min(...q.outline.map((x) => x[0]));
  // The same as in one step from the outline of before.
  const [lo, hi] = [Math.min(...was.outline.map((x) => x[0])), Math.max(...was.outline.map((x) => x[0]))];
  const want = was.outline.map((x) => (lo + hi) / 2 + ((x[0] - (lo + hi) / 2) * 20.5) / (hi - lo));
  is(
    "a width typed digit by digit rounds the corners once",
    Math.abs(wide(o) - 20.5) < 1e-3 && o.outline.every((x, i) => Math.abs(x[0] - want[i]) < 1.1e-3),
    wide(o),
  );
  await p.getByLabel("Lower end", { exact: true }).fill("50");
  o = await first();
  is("a foot above the head takes the body along", o.z[0] === 50 && o.z[1] === 90, o.z);
  await p.locator("h2").first().click();
  for (let i = 0; i < 3; i++) await p.keyboard.press("Control+z");
  is("each of them is one step back", JSON.stringify(await first()) === JSON.stringify(was));
  await end();
}

// ---- how a flight ended
{
  const { p, end } = await visit();
  const flown = p.getByText("Flight in still air").locator("..");
  // The answer of the program with another end: into the first building, and to the ground.
  await p.evaluate(() => {
    const parse = JSON.parse;
    JSON.parse = (...a) => {
      const x = parse(...a);
      if (x?.flight) Object.assign(x.flight, { broken: 1.54, contacts: [{ t: 1.54, at: [9, 9, 9], obstacle: window.into, speed: 2.6 }] });
      return x;
    };
  });
  for (const [into, words] of [
    [0, "It hits Building 1 after 1.54 s, at 2.6 m/s"],
    [null, "It hits the ground after 1.54 s, at 2.6 m/s"],
  ]) {
    await p.evaluate((into) => (window.into = into), into);
    await p.getByRole("button", { name: "Plan", exact: true }).click();
    await flown.getByText(words).waitFor();
    is(`a crash is told with what it was into: ${words}`, true);
  }
  await p.reload();
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: "Hooked walls 2D", exact: true }).click();
  await flown.getByText("It arrives", { exact: true }).waitFor();
  is("nothing is said of touching for a vehicle without a size", !/touch|obstacle/.test(await flown.innerText()), await flown.innerText());
  await p.getByRole("radiogroup", { name: "Page" }).getByRole("radio", { name: "Flight" }).click();
  await p.getByLabel("Samples", { exact: true }).fill("20000");
  await p.getByRole("button", { name: "Fly", exact: true }).click();
  await p.getByRole("button", { name: "Open on the Plan page" }).click();
  await p.getByText("Flight in wind of").waitFor();
  is("a flight in wind opens on the Plan page, in its wind", true);
  await end();
}

// ---- replanning, where two ways of it cost the same
{
  const { p, go, end } = await visit({ drills: JSON.stringify({ list: ["apex-rrt-star", "apex-rrt-star:again"], seeds: 2 }) });
  await go("Flight");
  await p.getByRole("button", { name: "Fly", exact: true }).click();
  const chart = p.getByRole("img", { name: /^Cost of the whole way/ });
  // ApexRRT* is gold, and Interval Rewiring has the first of the six colors.
  await p.waitForFunction(() => ["var(--gold)", "var(--p1)"].every((c) => document.querySelector(`[aria-label^="Cost of the whole way"] path[stroke="${c}"]`)));
  // The flights come one after the other, and the curves lie over each other when all are there.
  await p.getByRole("button", { name: "Fly", exact: true }).waitFor();
  // The one below is drawn once more over the other, in strokes that leave the other to be seen between them.
  const strokes = () => chart.evaluate((c) => c.querySelectorAll('path[stroke="var(--p1)"][stroke-dasharray]').length);
  is(
    "the first flight is the one that is shown",
    (await chart.getAttribute("aria-label")) === "Cost of the whole way, flight 1",
    await chart.getAttribute("aria-label"),
  );
  is("of two curves that lie on each other both are seen", (await strokes()) === 1, await strokes());
  const low = (await chart.boundingBox()).height;
  await p.setViewportSize({ width: 3840, height: 2160 });
  // A browser that draws on a slow processor needs seconds for the first picture of that size.
  const taller = () => chart.boundingBox().then((b) => b.height > 1.7 * low);
  for (let i = 0; i < 100 && !(await taller()); i++) await p.waitForTimeout(100);
  is("a tall window has taller charts", await taller(), (await chart.boundingBox()).height);
  await end();
}

// ---- keys, and messages
{
  const { p, go, end } = await visit();
  await p.locator(".pane").getByRole("button", { name: "Plan", exact: true }).click();
  await p.waitForTimeout(900);
  const step = () => p.getByRole("slider", { name: "Search" }).getAttribute("aria-valuetext");
  const before = await step();
  await p.keyboard.press("Space");
  await p.waitForTimeout(500);
  is("the space bar plays after a press with the mouse", (await step()) !== before, await step());
  const maps = p.getByRole("button", { name: "Maps" });
  await maps.focus();
  await p.keyboard.press("Shift+Tab");
  await p.keyboard.press("Tab");
  await p.keyboard.press("Space");
  is("and presses the button that the keyboard went to", await p.locator(".drop").isVisible());
  // Backwards, as Firefox does not go on from the last entry to the start of the page.
  await p.keyboard.press("Shift+Tab");
  is("a menu closes when the keyboard leaves it", (await p.locator(".drop").count()) === 0);
  await p.evaluate(() => {
    const d = new DataTransfer();
    d.items.add(new File(["shopping list"], "list.txt", { type: "text/plain" }));
    window.dispatchEvent(new DragEvent("drop", { dataTransfer: d, bubbles: true, cancelable: true }));
  });
  const note = p.getByRole("status").first();
  await note.getByText("neither a map nor a path").waitFor();
  is("a file that is no map is named as such", true);
  await note.getByRole("button", { name: "Close" }).click();
  is("the message can be closed", (await note.locator("p").count()) === 0);
  await go("Plan");
  await end();
}

// ---- comparing
{
  const { p, go, file, end } = await visit();
  await p.getByLabel("Step length", { exact: true }).fill("9");
  await p.getByLabel("Samples", { exact: true }).fill("2000");
  await p.getByRole("switch", { name: "Stop at the first path" }).click();
  await go("Compare");
  const stops = p.getByRole("switch", { name: "Stop at the first path" });
  is(
    "the number of samples and when to stop come along from the Plan page",
    (await p.getByLabel("Samples", { exact: true }).inputValue()) === "2000" && (await stops.getAttribute("aria-checked")) === "true",
  );
  await stops.click();
  await p.getByLabel("Seeds", { exact: true }).fill("6");
  is("what is set on the Plan page is named", await p.getByText("Set on the Plan page").isVisible());
  await p.getByRole("button", { name: "Compare", exact: true }).click();
  await p.locator('[role="option"]').first().waitFor({ timeout: 60000 });
  await p.waitForFunction(() => document.querySelector(".pane .btn-main"), null, { timeout: 60000 });
  await p.waitForTimeout(500);
  const cost = () => p.evaluate(() => window.stage.path.visible);
  // Of the second planner, whose runs do not all end at the same cost: equal ones lie on each other.
  const list = p.getByRole("listbox").nth(1);
  await list.locator('[role="option"]').nth(3).click();
  is("a run that is pressed is held", (await p.locator('[role="option"][aria-selected="true"]').count()) === 1 && (await cost()));
  await list.focus();
  await p.keyboard.press("End");
  await p.keyboard.press("Home");
  const least = await p.locator('[role="option"][aria-selected="true"]').getAttribute("aria-label");
  is("the keys go through the runs by their value", (await p.locator('[role="option"][aria-selected="true"]').count()) === 1 && /^#\d+: /.test(least), least);
  const [name, svg] = await file(() =>
    p
      .getByRole("button", { name: "Save this chart" })
      .first()
      .click()
      .then(() => p.getByRole("button", { name: "Save as SVG" }).click()),
  );
  is(
    "a chart becomes a file with words in it",
    name === "City crossing, Cost.svg" && svg.includes(">ApexRRT*</text>") && !svg.includes("var(") && !svg.includes("oklab"),
    name,
  );
  await p.getByRole("button", { name: "Save", exact: true }).click();
  const [, table] = await file(() => p.getByRole("button", { name: "All runs as CSV" }).click());
  const [head, row] = table.split("\n");
  is("a table says which settings were not the usual ones", row.includes("step=9") && !row.includes("post_mode"), row);
  is("and names the map", head.startsWith("map,planner,") && row.startsWith('"City crossing",'), row);
  await p.getByRole("button", { name: "Save", exact: true }).click();
  const [, json] = await file(() => p.getByRole("button", { name: "All runs as JSON" }).click());
  const [one] = JSON.parse(json).rows;
  is(
    "the JSON has the names of the command",
    one.runs === one.all.length && one.solved <= one.runs && one.cost.median > 0 && one.map === "City crossing",
    one.name,
  );
  const made = await p.getByRole("heading", { name: "Settings", exact: true }).locator("..").innerText();
  is("the result says what it was made with", /Seed\n+1–6\n+Samples\n+2,000\n+Step length\n+9 m/.test(made), made);
  // Without a clipboard the text comes as a file.
  await p.evaluate(() => (navigator.clipboard.write = () => Promise.reject(new Error("no"))));
  await p.getByRole("button", { name: "Save", exact: true }).click();
  const [, latex] = await file(() => p.getByRole("button", { name: "Copy the table for LaTeX" }).click());
  is("a table for a paper has the best cost in bold", latex.startsWith("\\begin{tabular}") && latex.includes("\\textbf{"), latex);
  await p.getByRole("button", { name: "Save", exact: true }).click();
  const [, mark] = await file(() => p.getByRole("button", { name: "Copy the table for Markdown" }).click());
  is("and under it what it was made with", /\| 6\/6 \|[^]*Seed: 1–6; Samples: 2,000; Step length: 9 m/.test(mark), mark);
  await go("Plan");
  await p.getByLabel("Step length", { exact: true }).fill("30");
  await go("Compare");
  is("and does not change with the Plan page afterwards", (await p.locator('[role="option"]').count()) >= 6);
  await end();
}

// ---- a comparison in which not every run has a path, and one of first paths
{
  const compare = JSON.stringify({ list: ["rrt-connect", "tri-rrt-connect"], seeds: 20, first: 1 });
  const { p, go, end } = await visit({ compare });
  await p.getByLabel("Samples", { exact: true }).fill("1200");
  await go("Compare");
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: "Rooms 3D", exact: true }).click();
  await p.waitForFunction(() => window.stage.map.name === "Rooms 3D");
  const run = async () => {
    await p.getByRole("button", { name: "Compare", exact: true }).click();
    await p.waitForFunction(() => document.querySelector(".pane .btn-main") && document.querySelector('[role="option"]'));
    await p.waitForTimeout(400);
  };
  await run();
  const result = p.getByRole("region", { name: "Result" });
  const has = (words) => result.getByText(words, { exact: true }).isVisible();
  is("two medians of other runs have other names", (await has("median, solved only")) && (await has("Cost over time, all runs")), await result.innerText());
  const mid = () => result.getByRole("listbox").first().getAttribute("aria-label");
  const was = await mid();
  await p.getByRole("radio", { name: "Average", exact: true }).click();
  is("an average is another number under its own name", (await has("average, solved only")) && (await mid()) !== was, [was, await mid()]);
  await p.getByRole("switch", { name: "Stop at the first path" }).click();
  await run();
  is(
    "nothing falls over time with first paths only",
    !(await result.innerText()).includes("Cost over time") &&
      (await has("Share of runs with a path")) &&
      (await p.getByRole("radiogroup", { name: "Over" }).isVisible()),
  );
  await end();
}

// ---- one planner with two settings, side by side
{
  const { p, go, file, end } = await visit({ compare: JSON.stringify({ list: ["rrt-star", "rrt-connect"], seeds: 5, first: 1 }) });
  const result = p.getByRole("region", { name: "Result" });
  const lists = () => result.getByRole("listbox").evaluateAll((all) => all.map((x) => x.getAttribute("aria-label").replace(/:.*/, "")));
  const run = async (step) => {
    await go("Plan");
    await p.getByLabel("Step length", { exact: true }).fill(String(step));
    await p.keyboard.press("Tab");
    await go("Compare");
    await p.getByRole("button", { name: "Compare", exact: true }).click();
    await p.waitForFunction(() => [...document.querySelectorAll('[role="listbox"]')].every((x) => x.querySelectorAll('[role="option"]').length === 5));
    await p.getByRole("button", { name: "Compare", exact: true }).waitFor();
  };
  const keep = p.getByRole("button", { name: "Keep", exact: true });
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: "Clutter 2D", exact: true }).click();
  await p.waitForFunction(() => window.stage.map.name === "Clutter");
  await run(10);
  await keep.click();
  await result.getByRole("button", { name: "Remove RRT-Connect" }).click();
  await run(30);
  const two = ["RRT-Connect", "RRT*, step length 10", "RRT*, step length 30"];
  is("a kept row stands beside the next one, each under its setting", String(await lists()) === String(two), await lists());
  const tints = await result.locator(".pane-body").evaluate((x) => [...x.querySelectorAll('[role="option"] path')].map((y) => y.getAttribute("stroke")));
  is("and each has a color of its own", new Set(tints).size === 3, [...new Set(tints)]);
  await p.getByRole("button", { name: "Save", exact: true }).click();
  const [, table] = await file(() => p.getByRole("button", { name: "All runs as CSV" }).click());
  is(
    "a file has the runs of both",
    (table.match(/rrt-star,.*step=10\b/g) ?? []).length === 5 && (table.match(/rrt-star,.*step=30\b/g) ?? []).length === 5,
    table,
  );
  await keep.click();
  await run(30);
  is("the same once more takes the place of its row", String(await lists()) === String(two), await lists());
  await end();
}

// ---- a narrow window
{
  const { p, end } = await visit({}, { width: 390, height: 844 });
  const part = p.getByRole("radiogroup", { name: "Part of the page" });
  const on = () => part.locator('[aria-checked="true"]').textContent();
  await part.getByRole("radio").first().click();
  const see = await p.locator(".pane").getByRole("button", { name: "Plan", exact: true }).isVisible();
  await p.locator(".pane").getByRole("button", { name: "Plan", exact: true }).click();
  await p.waitForTimeout(400);
  is("one part is seen at a time, and planning shows the map", see && (await on()) === "View", await on());
  await end();
}

await browser.close();
console.log(bad ? `${bad} wrong` : "all good");
process.exit(bad ? 1 : 0);
