// Long runs and many of them: how far one is, what is left of it after Stop, and a comparison with hundreds of seeds.
//   URL=http://localhost:8797 node runs.mjs
import { launch, name } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(8000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));

const page = (n) => p.getByRole("radio", { name: n, exact: true }).click();
const result = p.getByRole("region", { name: "Result" });
const field = (n) => p.getByRole("textbox", { name: n, exact: true });
// A row of the result, as the text beside its name.
const row = async (k) => (await result.innerText()).split("\n").reduce((had, l, i, all) => (had === null && l === k ? all[i + 1] : had), null);
const number = (s) => Number((s ?? "").replaceAll(",", ""));

await p.goto(url);
await p.getByRole("button", { name: "Maps" }).click();
await p.getByRole("button", { name: /^Clutter/ }).click();
await result.getByText("Checked").waitFor();

// A number is typed and Enter pressed: the page takes it and plans.
await field("Samples").fill("2500");
await field("Samples").press("Enter");
await p.waitForFunction(() => document.body.innerText.includes("2,500"));
is("Enter in a field plans with its number", (await row("Samples")) === "2,500", await row("Samples"));
// What a reader of the screen is told when it is done.
const heard = p.getByRole("status").last();
await heard.filter({ hasText: /./ }).waitFor({ state: "attached" });
is("the end of a run is told, with its cost", /^ApexRRT\*, length 8\d\d\.\d+$/.test(await heard.innerText()), await heard.innerText());

// RRT* has a step length.
await p.getByRole("button", { name: "Planner" }).click();
await p
  .getByRole("option", { name: /^RRT\* / })
  .or(p.getByRole("option", { name: "RRT*", exact: true }))
  .first()
  .click();
// A comma that is no sign for thousands is not swallowed.
await field("Step length").fill("0,5");
is("a decimal comma is a mistake that is shown", (await field("Step length").getAttribute("aria-invalid")) === "true");
await field("Step length").press("Escape");

// A run that takes long says how far it is, and Stop keeps what it has found.
// Of ApexRRT*, whose tree is small enough to be drawn quickly without a graphics card.
await p.getByRole("button", { name: "Planner" }).click();
await p.getByRole("option", { name: "ApexRRT*", exact: true }).first().click();
await field("Samples").fill("5000000");
await field("Samples").press("Enter");
const stop = p.getByRole("button", { name: /^Stop \(\d+ %, best / });
await stop.waitFor();
is("a long run says how far it is and what it has", /^Stop \(\d+ %, best \d+\.\d+/.test(await stop.innerText()), await stop.innerText());
// On a slow machine the first path is told before the better ones, so this waits until one of them is there.
const better = p.getByRole("button", { name: /^Stop \(\d+ %, best 8\d\d/ });
is(
  "and tells a better path when it has one",
  await better.waitFor().then(
    () => true,
    () => false,
  ),
  await stop.innerText(),
);
// Whoever changes a number meanwhile does not have to stop it first.
await field("Samples").fill("3500");
await field("Samples").press("Enter");
await p.waitForFunction(() => document.body.innerText.includes("3,500"));
is("Enter while a run goes on plans with the new number", (await row("Samples")) === "3,500", await row("Samples"));
await field("Samples").fill("5000000");
await field("Samples").press("Enter");
await stop.waitFor();
await stop.click();
// The run ends at once. A quick machine has millions of samples by then, and drawing them without a graphics card takes seconds.
await p.getByRole("button", { name: "Plan", exact: true }).waitFor({ timeout: 60000 });
await result.getByText("Checked").waitFor();
const [made, cost] = [number(await row("Samples")), (await result.innerText()).match(/8\d\d\.\d+/)?.[0]];
is("Stop keeps the path that was found", made > 0 && made < 5e6 && !!cost, [made, cost]);

// Changes of the map are taken back where the map is changed, and nowhere else.
await page("Map");
// Without a graphics card each picture of the tree that was just made takes seconds.
await p.waitForFunction(() => window.stage && !window.stage.goal, null, { timeout: 30000 });
const count = () => p.evaluate(() => window.stage.map.obstacles.length);
const all = await count();
await p.keyboard.press("Control+a");
await p.keyboard.press("Delete");
is("all obstacles are gone", (await count()) === 0, await count());
await page("Plan");
await p.keyboard.press("Control+z");
is("Ctrl Z on Plan changes no map", (await count()) === 0, await count());
await page("Map");
await p.keyboard.press("Control+z");
await p.waitForFunction((n) => window.stage.map.obstacles.length === n, all);
is("Ctrl Z on Map does", (await count()) === all);

// The page and its map are there again when the window is loaded once more.
await page("Compare");
await p.reload();
await p.waitForFunction(() => window.stage?.map?.name === "Clutter");
is("the page is there again after a reload", (await p.getByRole("radio", { name: "Compare", exact: true }).getAttribute("aria-checked")) === "true");

// Hundreds of seeds: the page keeps up with the runs, and every run can still be chosen.
await page("Compare");
const seeds = name === "chromium" ? 400 : 200;
await field("Seeds").fill(String(seeds));
await field("Samples").fill("300");
const from = Date.now();
await p.getByRole("button", { name: "Compare", exact: true }).click();
await p.getByRole("button", { name: "Compare", exact: true }).waitFor({ timeout: 90000 });
const took = (Date.now() - from) / 1000;
const done = await result.innerText();
// With so few samples a planner may miss a seed or two.
is(`${seeds} seeds are all there`, new RegExp(`\\d/${seeds}\\b`).test(done), done.slice(0, 200));
is("the end of a comparison is told", (await heard.innerText()) === "The comparison is done", await heard.innerText());
console.log(`     ${took.toFixed(1)} s`);
is("and the page did not hold them up", took < 60, took);
const strip = result.getByRole("listbox").first();
const b = await strip.boundingBox();
// On a mark, and a hair further: a pointer never stands still.
const mark = Number((await strip.locator("path[opacity]").first().getAttribute("d")).match(/^M([\d.]+)/)[1]);
await p.mouse.move(b.x + mark, b.y + b.height / 2);
await p.mouse.move(b.x + mark + 1, b.y + b.height / 2);
await p.getByRole("tooltip").waitFor();
is("the pointer finds a run among them", /^#\d+: [89]\d\d/.test(await p.getByRole("tooltip").innerText()), await p.getByRole("tooltip").innerText());
await p.mouse.click(b.x + mark + 1, b.y + b.height / 2);
is("and a press holds it", (await strip.locator("[data-live]").count()) === 1);

// The cross takes the result away at once, also while runs go on.
await field("Samples").fill("20000");
await p.getByRole("button", { name: "Compare", exact: true }).click();
await p.getByRole("button", { name: /^Stop/ }).waitFor();
await p.getByRole("button", { name: "Remove the result" }).click();
await p.waitForTimeout(700);
is("a result that is removed stays away", (await p.getByRole("button", { name: "Remove the result" }).count()) === 0);

// All samples are used up long before the proof has looked at every way through the spiral.
await page("Plan");
await field("Samples").fill("2000");
await p.getByRole("button", { name: "Maps" }).click();
await p.getByRole("button", { name: "Spiral 3D", exact: true }).click();
await p.waitForFunction(() => window.stage.map.name === "Spiral 3D" && window.stage.path.visible);
await p.getByRole("switch", { name: "Prove that no path is better" }).click();
await p.getByRole("button", { name: "Plan", exact: true }).click();
await p.getByRole("button", { name: /^Stop \(proving, best \d/ }).click();
await result.getByText(/^The proof was not finished/).waitFor();
is("a proof that takes long is called one, and the result says that it has not come to its end", true);

await browser.close();
console.log(bad ? `${bad} failed` : "all good");
process.exit(bad ? 1 : 0);
