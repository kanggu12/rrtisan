// Agents, scripts and the command line see and change the page that is open.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const program = process.env.PROGRAM ?? fileURLToPath(new URL("../../target/release/rrtisan", import.meta.url));
let bad = 0;
const is = (what, ok, more = "") => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok ? "" : ` ${JSON.stringify(more)}`}`), ok || bad++);

// ---- an agent of the kind that opens first, over standard input and output
const it = spawn(program, ["mcp", "--at", url], { stdio: ["pipe", "pipe", "inherit"] });
const waiting = new Map();
let rest = "";
it.stdout.on("data", (d) => {
  const lines = (rest + d).split("\n");
  rest = lines.pop();
  for (const l of lines) {
    const v = JSON.parse(l);
    waiting.get(v.id)?.(v);
  }
});
let ids = 0;
const send = (method, params) =>
  new Promise((f) => {
    const id = ++ids;
    waiting.set(id, f);
    it.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
  });
const tool = async (name, args = {}) => {
  const { result } = await send("tools/call", { name, arguments: args });
  const first = result.content[0].text;
  return result.isError ? { error: first } : { ...JSON.parse(first), image: result.content[1] };
};
const opened = await send("initialize", { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "test", version: "1" } });
is("a server for agents says who it is", opened.result.serverInfo.name === "rrtisan" && opened.result.protocolVersion === "2025-11-25", opened);
is("and has its tools", (await send("tools/list", {})).result.tools.length === 17);
is("without a page it says so", /no page of rrtisan is open/.test((await tool("see_page")).error), await tool("see_page"));

// ---- the page
const browser = await launch();
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" });
const page = async () => {
  const p = await context.newPage();
  p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
  await p.goto(url);
  await p.locator("button.btn-main", { hasText: "Plan" }).waitFor({ timeout: 15000 });
  await p.getByText("Checked", { exact: false }).first().waitFor({ timeout: 15000 });
  await p.waitForTimeout(400);
  return p;
};
const p = await page();
const name = () => p.locator("header").innerText();
let v = await tool("see_page");
is("an agent sees the map, the planner and the run that is shown", v.map?.map === "city" && v.planner === "apex-rrt-star" && v.run?.check === "passed", v);
is(
  "with a picture",
  v.image?.mimeType === "image/png" && Buffer.from(v.image.data, "base64").subarray(1, 4).toString() === "PNG" && v.image.data.length > 20000,
  v.image?.data?.length,
);
if (process.argv[2] && v.image) (await import("node:fs")).writeFileSync(process.argv[2], Buffer.from(v.image.data, "base64"));
const cost = v.run.cost;
v = await tool("describe_run", { run: "page" });
is("the run of the page has its points and is used like any other", v.path?.length > 2 && v.cost === cost, v);

// ---- another map in its place, which can be taken back
// The names on the page are those that the tools take.
const first = (await tool("describe_map", { map: "page", count: 1 })).list[0];
is("an obstacle is called as on the page", first.called === "Building 1" && first.index === 0, first);
v = await tool("change_map", { map: "page", name: "Without the first", remove: [first.called] });
is("a map is changed under a name of its own", /^m\d+$/.test(v.map), v);
v = await tool("show_on_page", { map: v.map });
is("and shown, planned at once", v.map?.name === "Without the first" && v.run?.check === "passed" && v.saved === false, v);
is("the page names it", /Without the first/.test(await name()), await name());
is("and says that it came from outside", (await p.getByText("From outside: Without the first").count()) > 0);
await p.getByRole("radio", { name: "Map", exact: true }).click();
await p.keyboard.press("Control+z");
await p.waitForTimeout(300);
is("the map from before comes back", /City crossing/.test(await name()), await name());
await p.getByRole("radio", { name: "Plan", exact: true }).click();

// ---- a run with its map, the settings and the moment
let r = await tool("plan", { map: "clutter", planner: "rrt-connect", seed: 3, settings: { stop_at_goal: true } });
v = await tool("show_on_page", { run: r.run });
is("a run comes with its map", v.map?.map === "clutter" && v.run?.cost === r.cost && v.run?.planner === "RRT-Connect", v);
const bar = () => p.getByRole("slider", { name: "Search", exact: true });
await bar().waitFor();
is("with the record of its search", +(await bar().getAttribute("aria-valuemax")) > 0 && !(await p.getByText("Loading", { exact: true }).count()));
v = await tool("show_on_page", { run: r.run });
const rows = await p.getByText("#3", { exact: true }).count();
is("the same run once more is one run", rows === 1, rows);
is("there is no run on another page than the one for planning", /page plan/.test((await tool("show_on_page", { run: r.run, page: "flight" })).error));
// A path from anywhere has no search, and its flight can be watched.
r = await tool("check_path", { run: r.run, improve: "contact", name: "Mine" });
v = await tool("show_on_page", { run: r.run, time: 1 });
is(
  "a path is shown with its flight",
  v.run?.planner === "Mine" && v.time === 1 && (await p.getByRole("slider", { name: "Time", exact: true }).count()) === 1,
  v,
);
is("and never waits for a search", !(await p.getByText("Loading", { exact: true }).count()));
v = await tool("show_on_page", { time: 1e6 });
is("the time ends with the flight", v.time > 1 && v.time < 1e4, v.time);
v = await tool("show_on_page", { planner: "sipp", plan: true });
is("a planner that cannot take the map says why", /moving/.test(v.cannot_plan ?? ""), v);
v = await tool("show_on_page", { planner: "rrt-star", settings: { samples: 1e12 }, plan: true });
is("and so does one that cannot be made", /samples/.test(v.cannot_plan ?? ""), v);
v = await tool("show_on_page", { seed: 7, settings: { samples: null }, plan: true });
is("a seed is set beside the settings", v.run?.seed === 7 && !v.cannot_plan, v);
v = await tool("show_on_page", { seed: 1 });
// On the Map page the run that is told is always one of the map that is there.
v = await tool("show_on_page", { page: "map", planner: "rrt-connect" });
v = await tool("show_on_page", { map: "rocks" });
is("a run is told with the map that it is on", v.map?.map === "rocks" && (v.run === null ? v.planning : v.run.map === "rocks"), v);
await p.waitForTimeout(500);
is(
  "and named after its own planner",
  /RRT-Connect: length/.test(await p.locator("section .pane-foot").last().innerText()),
  await p.locator("section .pane-foot").last().innerText(),
);
v = await tool("show_on_page", { page: "plan" });
v = await tool("show_on_page", { planner: "rrt-star", settings: { samples: 1500, step: 25 }, plan: true });
is(
  "settings are set and planned with",
  v.run?.planner === "RRT*" && v.settings?.samples === 1500 && (await p.getByLabel("Step length").inputValue()) === "25",
  v,
);
v = await tool("show_on_page", { settings: { step: null } });
is("and are taken away again", v.settings?.step === undefined && v.settings?.samples === 1500, v);
v = await tool("show_on_page", { map: "forest", view: "2D" });
is("a map in space replaces a flat one and is seen from above", v.map?.map === "forest" && v.view === "2D" && v.run?.check === "passed", v);
v = await tool("show_on_page", { page: "flight" });
is("another page is opened", v.page === "flight" && (await p.getByRole("radio", { name: "Flight", exact: true }).getAttribute("aria-checked")) === "true", v);
v = await tool("show_on_page", { page: "elsewhere" });
is("what there is not is refused with what there is", /plan, map, compare, flight, study/.test(v.error ?? ""), v);

// ---- by the command, and by the API
const files = mkdtempSync(join(tmpdir(), "rrtisan-"));
const run = (...a) => spawnSync(program, ["page", ...a, "--at", url], { encoding: "utf8", cwd: files });
let o = run("show", "--map", "maze", "--page", "plan");
is("the command shows a map", o.status === 0 && /Maze/.test(await name()), o.stderr);
o = run("see", "--picture", "seen.png");
is("and sees the page", JSON.parse(o.stdout).map.name === "Maze" && existsSync(join(files, "seen.png")), o.stderr);
const before = readFileSync(join(files, "seen.png")).length;
o = run("see", "--picture", "seen.png");
is("a file that is there stays", o.status === 2 && /there already/.test(o.stderr) && readFileSync(join(files, "seen.png")).length === before, o.stderr);
rmSync(files, { recursive: true });
const api = (body, headers = {}) => fetch(`${url}/api/page`, { method: "POST", body: JSON.stringify(body), headers });
let a = await (await api({ do: "see" })).json();
is("a script sees it too", a.map?.name === "Maze" && a.run?.path?.length > 2 && !a.picture, a);
a = await (await api({ do: "show", settings: { samples: "many" } })).json();
is("a setting of a wrong kind is refused", /samples must be a number/.test(a.error), a);
a = await (await api({ do: "show", map: { format: "rrtmap" } })).json();
is("and so is a map that is none", typeof a.error === "string", a);
is("a page from elsewhere is not let in", (await api({ do: "see" }, { Origin: "http://evil.example" })).status === 403);

// ---- an agent of today, over HTTP
const meta = { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} };
const http = await fetch(`${url}/mcp`, {
  method: "POST",
  headers: { "Content-Type": "application/json", "MCP-Protocol-Version": "2026-07-28", "Mcp-Method": "tools/call", "Mcp-Name": "see_page" },
  body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "see_page", arguments: { picture: false }, _meta: meta } }),
});
const got = await http.json();
is("over HTTP it is the same page", http.status === 200 && JSON.parse(got.result.content[0].text).map.map === "maze", got);

// ---- two pages: the one in front is meant
// They share their settings, and the next one plans with them at once.
v = await tool("show_on_page", { planner: "apex-rrt-star", settings: { samples: null } });
is("nothing in place of a setting is the usual one", v.planner === "apex-rrt-star" && !Object.keys(v.settings).length, v);
const q = await page();
v = await tool("see_page", { picture: false });
is("of two pages the one in front is seen", v.map?.map === "city", v);
await p.bringToFront();
await p.evaluate(() => dispatchEvent(new Event("focus")));
await p.waitForTimeout(200);
v = await tool("see_page", { picture: false });
is("also when the first one comes to the front again", v.map?.map === "maze", v);
await p.close();
await q.waitForTimeout(300);
v = await tool("see_page", { picture: false });
is("a page that was closed is not asked any more", v.map?.map === "city", v);
await q.close();
await browser.close();
it.stdin.end();
await new Promise((f) => it.once("exit", f));
is("the server for agents ends with its input", it.exitCode === 0, it.exitCode);
if (bad) process.exitCode = 1;
else console.log("all good");
