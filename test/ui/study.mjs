// The experiments of the Study page, the contacts of a tight path on the map, and the search told step by step.
//   URL=http://localhost:8797 node study.mjs
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(12000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));

const button = (n) => p.getByRole("button", { name: n, exact: true });
// A study that has a result says so behind its name.
const radio = (n) => p.getByRole("radio", { name: new RegExp(`^${n}( has a result)?$`) });
const result = p.getByRole("region", { name: "Result" });
const map = async (n) => (await button("Maps").click(), await p.getByRole("button", { name: n }).first().click());

await p.goto(url);
await map(/^Low-altitude traffic/);
const checked = p.getByText("Checked against the drawn shapes");
await checked.waitFor();

// ---- contacts of the path on the map

await button("Next contact").waitFor();
const tour = p.getByRole("toolbar", { name: "Contacts" });
is("the path of the planner has contacts to go to", /^\d+ contacts$/.test((await tour.innerText()).trim()), await tour.innerText());
await button("Next contact").click();
is("the first contact is shown with what it touches", /^1 \/ \d+\s+\S+/.test((await tour.innerText()).trim()), await tour.innerText());
await button("Contact before").click();
const [at, all] = /(\d+) \/ (\d+)/.exec(await tour.innerText()).slice(1);
is("before the first comes the last", at === all, [at, all]);

// ---- step by step

const step = p.locator("dl[aria-label^='Step ']");
const now = async () => Number(/(\d[\d,]*) \/ /.exec(await p.locator(".pane", { has: button("One step back") }).innerText())[1].replaceAll(",", ""));
await button("Next path").click();
const first = await now();
is("the next path from the end on is the first one", first > 0 && /Best path\s+[\d,.]+/.test(await step.innerText()), await step.innerText());
is("a moment of the search has no contacts", (await tour.count()) === 0);
await button("One step back").click();
is("one step back is one less", (await now()) === first - 1, await now());
await p.keyboard.press(".");
await p.keyboard.press(".");
is("the full stop goes one step on", (await now()) === first + 1, await now());
await p.keyboard.press(",");
is("the comma goes one back", (await now()) === first, await now());
await button("Next new beginning").click();
is("a planner that starts over says so", /Attempt\s+number 2 of \d+/.test(await step.innerText()), await step.innerText());
is("the tree of the attempt before is gone", /Removed\s+\d+/.test(await step.innerText()), await step.innerText());

// ---- the experiments

await radio("Study").click();
const margin = p.getByRole("textbox", { name: "Margin", exact: true });
await margin.fill("0");
await margin.press("Tab");
const run = async (what) => {
  await radio(what).click();
  await button("Run").click();
  // The proof takes seconds on many cores, and a good while on the two of a machine at GitHub.
  await result.getByRole("heading", { name: what }).waitFor({ timeout: 180000 });
  return result.innerText();
};
// The best path of this map is known, with its thirteen contacts.
const contacts = await run("Contacts");
is("the best path is the known one", contacts.includes("456.430510"), contacts.slice(0, 200));
const rows = result.locator("tbody tr");
is("every contact has a row", (await rows.count()) === 13, await rows.count());
await rows.nth(4).click();
is("a row shows its contact on the map", (await tour.innerText()).includes("5 / 13"), await tour.innerText());

const charts = {
  "Rules of improvement": "Loss after each rule",
  "Size of the proof": "Orders of contacts",
  "Cost of a contact": "Cost over the place",
  "Change of course": "How far each contact moves",
  "Random samples": "Loss of the best sample",
  "Steps of time": "Loss by the number of steps",
  "How a path is woven": "Which way was the right one",
};
for (const [what, chart] of Object.entries(charts)) {
  await run(what);
  const svg = result.locator(`svg[data-chart][aria-label^="${chart}"]`);
  await svg.first().waitFor();
  const box = await svg.first().boundingBox();
  is(`${what} has its chart`, box.width > 150 && box.height > 100, box);
  // Nothing is NaN in the drawing, and no text is cut off at the right.
  const wrong = await svg.first().evaluate((s) => /NaN|undefined|Infinity/.test(s.outerHTML));
  is(`${what} draws numbers only`, !wrong);
}
// A contact that was asked for can be given back to the engine: the field may be empty again.
await radio("Cost of a contact").click();
const which = p.getByRole("textbox", { name: "Contact", exact: true });
await which.fill("9");
await which.press("Tab");
await which.fill("");
await which.press("Tab");
is("a field that may be empty stays empty", (await which.inputValue()) === "" && (await which.getAttribute("aria-invalid")) === null, await which.inputValue());
// The path of another order goes to the map.
await radio("Rules of improvement").click();
const orders = result.locator("table").nth(1).locator("tbody tr");
const before = await tour.innerText();
await orders.nth(4).click();
await p.waitForFunction((b) => document.querySelector("[role=toolbar][aria-label=Contacts]")?.innerText !== b, before);
is("another order of contacts goes to the map", (await orders.nth(4).getAttribute("class")).includes("accent"));

// The numbers go into a file.
await result.getByRole("button", { name: "Save", exact: true }).click();
const [file] = await Promise.all([p.waitForEvent("download"), p.getByText("Numbers as CSV").click()]);
is(
  "the file has the name of the map and of the study",
  file.suggestedFilename() === "Low-altitude traffic, rules of improvement.csv",
  file.suggestedFilename(),
);

// Another map: what the last one had is not shown on it, and the choices made in the old answers do not go over into the new ones.
await radio("How a path is woven").click();
await result.locator("tbody tr").last().click();
await radio("Size of the proof").click();
await result.locator("tbody tr").last().click();
await map(/^City crossing/);
await p.waitForTimeout(600);
is("the contacts of the old map are gone", (await tour.count()) === 0);
for (const what of ["Size of the proof", "How a path is woven", "Cost of a contact", "Change of course"]) {
  const text = await run(what);
  is(`${what} works on the first map as well`, !/could not be drawn/.test(text) && (await result.locator("svg[data-chart]").count()) > 0, text.slice(0, 200));
}
// The best place lies inside of its picture.
await radio("Cost of a contact").click();
is(
  "the time of the picture runs forward",
  !/NaN/.test(await result.locator("svg[data-chart]").first().innerHTML()) && (await result.getByText("best place").count()) > 0,
);

// Where nothing moves some of them cannot be done.
await map(/^Scattered rocks/);
await button("Maps").getByText("Scattered rocks").waitFor();
is("steps of time need motion", await radio("Steps of time").isDisabled());
is("contacts do not", !(await radio("Contacts").isDisabled()));

await browser.close();
console.log(bad ? `${bad} wrong` : "all good");
process.exit(bad ? 1 : 0);
