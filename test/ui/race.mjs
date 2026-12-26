// The race: every planner on one map, and what the page says at the beginning, on the way and at the end.
//   URL=http://localhost:8797 node race.mjs [picture.png]
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(15000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
const lanes = () => p.locator("section.lane:has([data-box])").evaluateAll((all) => all.map((e) => e.innerText.replaceAll("\n", " | ")));

await p.goto(url);
await p.waitForSelector("header");
await p.waitForTimeout(1500);
await p.getByRole("button", { name: "Maps" }).click();
await p.getByRole("button", { name: /^Clutter/ }).click();
await p.waitForTimeout(800);
await p.getByRole("radio", { name: "Compare" }).click();
await p.getByRole("radio", { name: "Race" }).click();
const ticks = p.getByRole("region", { name: "Comparison" }).getByRole("checkbox");
let n = 0;
for (let i = 0; i < (await ticks.count()); i++) {
  const k = ticks.nth(i);
  if (await k.isDisabled()) continue;
  n++;
  if ((await k.getAttribute("aria-checked")) !== "true") await k.click();
}
await p.getByRole("button", { name: "Race", exact: true }).click();
// Where the first box is, from the moment on that there is one.
const first = () => p.locator("[data-box]").first().boundingBox();
await p.locator("[data-box]").first().waitFor();
const place = await first();
const bar = p.getByRole("slider", { name: "Race" });
await bar.waitFor({ timeout: 90000 });
const then = await first();
// The bar below comes at the end and takes a little of the height.
is("the boxes stay where they are as planners are done", place.x === then.x && place.y === then.y && place.width === then.width, [place, then]);
is(`one box for each of ${n} planners`, (await lanes()).length === n, await lanes());
await p.getByRole("button", { name: "Pause" }).click();
await p.getByRole("button", { name: "To the beginning" }).click();
let l = await lanes();
is(
  "nobody has a path at the beginning",
  l.every((x) => x.includes("no path yet")),
  l,
);
await bar.press("End");
await p.waitForTimeout(300);
const [clock, edge] = await p
  .locator("[data-chart]")
  .evaluate((c) => [c.querySelector("[data-live] path").getBoundingClientRect().x, c.getBoundingClientRect().right]);
is("what falls at the very end is not at the edge of the chart", edge - clock > 6, edge - clock);
l = await lanes();
is("everybody is done at the end", (await p.locator("section.lane[data-over=true]").count()) === n, l);
is("the exact planner is the best at the end", l.find((x) => x.startsWith("Visibility Graph"))?.includes("best"), l);
is(
  "nobody is better than the exact planner",
  l.every((x) => x.includes("best") || x.includes("+")),
  l,
);
for (let i = 0; i < 6; i++) await bar.press("PageDown");
await p.waitForTimeout(400);
if (process.argv[2]) await p.screenshot({ path: process.argv[2] });
await p.getByRole("radio", { name: "Samples" }).click();
await bar.press("End");
await p.waitForTimeout(300);
is(
  "by samples too",
  (await p.locator("section.lane[data-over=true]").count()) === n && /^[\d,]+$/.test(await bar.getAttribute("aria-valuetext")),
  await bar.getAttribute("aria-valuetext"),
);
// Each box shows the same place of the map: the gold ring of the goal lies at the same place in each.
const boxes = await p.locator("[data-box]").evaluateAll((all) => all.map((e) => ((r) => [r.width, r.height])(e.getBoundingClientRect())));
is(
  "all boxes have one size",
  boxes.every((b) => Math.abs(b[0] - boxes[0][0]) < 1.1 && Math.abs(b[1] - boxes[0][1]) < 1.1),
  boxes,
);
// To the page of one planner, and back.
await p.locator("section.lane").nth(1).getByRole("button", { name: "Open on the Plan page" }).click();
await p.waitForTimeout(1200);
is(
  "a planner opens on the page of its own",
  (await p.getByRole("radio", { name: "Plan", exact: true }).getAttribute("aria-checked")) === "true" &&
    (await p.getByRole("button", { name: "Planner" }).innerText()).includes("RRT"),
);
await p.getByRole("radio", { name: "Compare" }).click();
await p.waitForTimeout(400);
is("the race is still there", (await lanes()).length === n);
// With two samples nobody arrives, and there is nothing to draw.
await p.getByLabel("Samples", { exact: true }).fill("2");
for (const one of ["Visibility Graph", "A*", "Theta*", "Taut-RRT*"]) await p.getByRole("checkbox", { name: one, exact: true }).click();
await p.getByRole("button", { name: "Race", exact: true }).click();
await p.getByRole("region", { name: "Cost over the race" }).getByText("No path", { exact: true }).waitFor();
is("a race without a path has no chart", (await p.locator("[data-chart]").count()) === 0);
await p.getByRole("radio", { name: "Statistics" }).click();
await p.waitForTimeout(400);
is(
  "the statistics have one picture again",
  (await p.locator("section.lane").count()) === 0 && (await p.evaluate(() => window.stage.boxes.length === 0 && window.stage.tiles.length === 0)),
);
console.log(bad ? `${bad} failed` : "all good");
await browser.close();
process.exit(bad ? 1 : 0);
