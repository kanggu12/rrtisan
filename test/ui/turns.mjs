// A vehicle that needs room to turn: the setting, the path with its arcs, planners that have none, and paths with arcs from a file.
//   URL=http://localhost:8797 node turns.mjs
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(10000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));

const pane = p.getByRole("region", { name: "Planner", exact: true });
const result = p.getByRole("region", { name: "Result" });
const radio = (n) => p.getByRole("radio", { name: n, exact: true });
const field = (n) => p.getByRole("textbox", { name: n, exact: true });
// The large number of the result, which is the length or the action.
const cost = async () => Number((await result.innerText()).match(/\n([\d,]+(?:\.\d+)?)\n/)?.[1].replaceAll(",", ""));
const choose = async (n) => {
  await p.getByRole("button", { name: "Planner", exact: true }).click();
  await p.getByRole("option", { name: n }).first().click();
};
const open = async (n) => {
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: n, exact: true }).click();
  await p.waitForFunction((x) => window.stage?.map?.name === x, n.replace(/ [23]D(\+t)?$/, ""));
};
// Plans and waits until the last thing that is told is the end of a run that was not there before.
let runs = 0;
p.on("response", (r) => r.url().endsWith("/api") && r.request().postData()?.includes('"op":"run"') && runs++);
const plan = async () => {
  const had = runs;
  await p.getByRole("button", { name: "Plan", exact: true }).click();
  for (let i = 0; i < 100 && runs === had; i++) await p.waitForTimeout(100);
  await p.getByRole("button", { name: "Plan", exact: true }).waitFor();
  await p.waitForTimeout(500);
};

await p.goto(url);
await open("Maze 2D");
await p.getByRole("switch", { name: "Stop at the first path" }).setChecked(false);
await plan();
const sharp = await cost();
is("a vehicle turns on the spot until it is told otherwise", await radio("On the spot").isChecked());

// With arcs the path is longer, and both the settings and the result say how tight they are.
await radio("In arcs").click();
const auto = await field("Turning radius").getAttribute("placeholder");
is("the radius that the vehicle needs stands there in gray", auto === "100", auto);
is("there is no proof for paths with arcs", (await p.getByRole("switch", { name: "Prove that no path is better" }).count()) === 0);
await plan();
const wide = await cost();
is("a path with arcs is longer than the sharp one", wide > sharp && wide < sharp * 1.05, [sharp, wide]);
is("it passes the check", (await result.innerText()).includes("Checked"));
is("the settings of the run name the arcs", /arcs/i.test(await result.innerText()), await result.innerText());
await field("Turning radius").fill("20");
await field("Turning radius").press("Enter");
await p.waitForTimeout(1500);
const tight = await cost();
is("tighter arcs make it shorter again", tight > sharp && tight < wide, [sharp, tight, wide]);

// Planners without arcs cannot be taken now, and the list says why.
await p.getByRole("button", { name: "Planner", exact: true }).click();
const no = p
  .getByRole("option", { name: /^A\* / })
  .or(p.getByRole("option", { name: "A*", exact: true }))
  .first();
is("the list of the planners says which have no arcs", /no arcs/.test(await no.innerText()), await no.innerText());
await p.keyboard.press("Escape");
await choose(/^RRT\*/);
is("another planner keeps the setting", await radio("In arcs").isChecked());
await plan();
is("RRT* plans with arcs too", (await result.innerText()).includes("Checked"), (await result.innerText()).slice(0, 200));

// Where obstacles move it is the acceleration that counts.
await choose(/^ApexRRT\*/);
await open("City crossing 3D+t");
is("on a map with motion the arcs have an acceleration", (await field("Acceleration").count()) === 1 && (await field("Turning radius").count()) === 0);
await plan();
is("the path among moving obstacles passes the check", (await result.innerText()).includes("Checked"));

// A path with arcs from a file is measured with them.
await open("Clutter 2D");
await radio("On the spot").click();
const file = async (name, of) => {
  await p.getByRole("button", { name: "Maps" }).click();
  const wait = p.waitForEvent("filechooser");
  await p.getByRole("button", { name: /^Open/ }).click();
  await (await wait).setFiles({ name, mimeType: "application/json", buffer: Buffer.from(JSON.stringify(of)) });
  // The page plans the map that was just opened by itself, and that may come later than the file.
  await result.getByText(of.name, { exact: true }).first().waitFor();
  await p.waitForTimeout(900);
  return cost();
};
const path = [
  [60, 300],
  [60, 10],
  [940, 10],
  [940, 300],
];
const corners = await file("corners.json", { name: "Corners", path });
const arcs = await file("arcs.json", { name: "Arcs", path, turn: { radius: 50 } });
// Two quarters of a circle in the place of two right corners.
is("a file keeps its arcs", Math.abs(corners - arcs - (4 * 50 - Math.PI * 50)) < 0.01, [corners, arcs]);
// Arcs that are none are not left out in silence.
await p.getByRole("button", { name: "Maps" }).click();
const wait = p.waitForEvent("filechooser");
await p.getByRole("button", { name: /^Open/ }).click();
await (await wait).setFiles({ name: "odd.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify({ name: "Odd", path, turn: "x" })) });
const word = p.getByText(/"turn" must be/).first();
is(
  "a file whose arcs are none says so",
  await word.waitFor().then(
    () => true,
    () => false,
  ),
);

// Runs that differ in their arcs alone are told apart in the list.
await open("Maze 2D");
await choose(/^ApexRRT\*/);
await radio("In arcs").click();
for (const r of ["20", "40"]) {
  await field("Turning radius").fill(r);
  await field("Turning radius").press("Enter");
  await plan();
}
const rows = await result.locator("button.row span.line-clamp-2").evaluateAll((l) => l.map((e) => [e.textContent, e.scrollHeight <= e.clientHeight + 1]));
is(
  "runs with other arcs are told apart, and nothing of it is cut off",
  new Set(rows.map((r) => r[0])).size === rows.length && rows.length > 1 && rows.every((r) => r[1]),
  rows,
);

// No path of the search is called the best one if the vehicle cannot fly it.
await field("Turning radius").fill("900");
await field("Turning radius").press("Enter");
await plan();
is("there is no path with such arcs", /No path/i.test(await result.innerText()), (await result.innerText()).slice(0, 200));
const next = p.getByRole("button", { name: "Next path", exact: true });
if (await next.count()) {
  await next.first().click();
  await p.waitForTimeout(500);
}
is("and the record calls none the best", (await p.getByText(/Best path/).count()) === 0);
await p.screenshot({ path: process.argv[2] ?? "/dev/null" }).catch(() => {});

// Where arcs do not count, the way back to the proposals leads out of the list that says so.
await radio("Study").click();
await p.waitForTimeout(1200);
const back = p.getByRole("button", { name: "Back to the proposals" });
is("a page without arcs says that they do not count there", (await p.getByText("not here").count()) > 0);
await back.first().click();
await p.waitForTimeout(300);
is("and its button turns them off", (await p.getByText("not here").count()) === 0);
await browser.close();
process.exitCode = bad ? 1 : 0;
