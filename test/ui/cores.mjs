// A search that a time ends: every core and the graphics card at once, without a record, on the Plan page and while a map is drawn.
//   URL=http://localhost:8797 node cores.mjs [folder for pictures]
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const shots = process.argv[2];
const ask = async (q) => (await fetch(`${url}/api`, { method: "POST", body: JSON.stringify(q) })).json();
const pc = await ask({ op: "machine" });
const large = await ask({ op: "random", kind: "clutter", seed: 7, count: 2500 });
const text = (await ask({ op: "write", map: large.map })).text;

const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
p.setDefaultTimeout(8000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
const look = (name) => shots && p.screenshot({ path: `${shots}/${name}.png` });

const radio = (n) => p.getByRole("radio", { name: n, exact: true });
const field = (n) => p.getByRole("textbox", { name: n, exact: true });
const result = p.getByRole("region", { name: "Result" });
const row = async (k) => (await result.innerText()).split("\n").reduce((had, l, i, all) => (had === null && l === k ? all[i + 1] : had), null);
const card = p.getByRole("switch", { name: "Graphics card" });

await p.goto(url);
await result.getByText("Checked").waitFor();
is("the samples end a search at first", (await field("Samples").count()) === 1 && (await card.count()) === 0);
is("such a search can be played", await radio("Search").isVisible());

await radio("After a time").click();
is("a time takes the place of the samples", (await field("Samples").count()) === 0 && (await field("Time limit").inputValue()) === "100");
is("the switch of the graphics card tells whether there is one", (await card.isEnabled()) === !!pc.gpu);
await field("Time limit").fill("150");
await field("Time limit").press("Enter");
await result.getByText("Searches at once").waitFor();
await result.getByText("Checked").waitFor();
// A slow machine may need a little longer to come to an end.
const took = parseFloat(await row("Planning time"));
is("the time is kept to", took >= 149 && took < 250, await row("Planning time"));
is("there is one search for each core, up to 16", (await row("Searches at once")).startsWith(String(Math.min(pc.threads, 16))), await row("Searches at once"));
is("there is nothing to play", (await radio("Search").count()) === 0);
await look("time-small");

// A map that is worth the card.
const wait = p.waitForEvent("filechooser");
await p.getByRole("button", { name: "Maps" }).click();
await p.getByRole("button", { name: /^Open/ }).click();
await (await wait).setFiles({ name: "large.rrtmap", mimeType: "application/json", buffer: Buffer.from(text) });
await p.getByRole("button", { name: "Maps" }).getByText(large.map.name, { exact: true }).waitFor();
await result.getByText("Searches at once").waitFor();
await result.getByText("Checked").waitFor();
const with_ = await row("Searches at once");
is("the card takes part on a large map, if there is one", with_.includes("GPU") === !!pc.gpu, with_);
await look("time-large");
if (pc.gpu) {
  await card.click();
  await p.getByRole("button", { name: "Plan", exact: true }).click();
  await p.waitForFunction(() => !document.body.innerText.includes("+ GPU"));
  is("the switch turns it off", !(await row("Searches at once")).includes("GPU"), await row("Searches at once"));
  await card.click();
}

// Several runs with seeds are one search each. They go by the clock too, so there is no record of the very same search.
await field("Runs").fill("3");
await field("Runs").press("Enter");
await p.waitForFunction(() => document.body.innerText.includes("3 runs"));
is(
  "runs beside each other leave the cores to each other",
  (await row("Searches at once")) === null && (await card.count()) === 0,
  await row("Searches at once"),
);
is("a run among several has nothing to play either", (await radio("Search").count()) === 0);
await field("Runs").fill("1");
await field("Runs").press("Enter");
await p.waitForFunction(() => document.body.innerText.includes("Searches at once"));

// A planner that draws no samples ends by itself, and no time that was set for another one stops it.
await p.getByRole("button", { name: "Planner", exact: true }).click();
await p.getByRole("option", { name: "Visibility Graph" }).click();
await p.getByRole("button", { name: "Plan", exact: true }).click();
await p.waitForFunction(() => /^Visibility Graph/m.test(document.querySelector('[aria-label="Result"]')?.textContent ?? ""));
await result.getByText("Checked").waitFor();
is("a time does not stop a planner without samples", (await row("Time limit")) === null, await row("Time limit"));
await p.getByRole("button", { name: "Planner", exact: true }).click();
await p.getByRole("option", { name: /^ApexRRT/ }).click();

await radio("After samples").click();
is("the samples come back as they were", (await field("Samples").inputValue()).replaceAll(",", "") === "5000", await field("Samples").inputValue());
await browser.close();
process.exit(bad ? 1 : 0);
