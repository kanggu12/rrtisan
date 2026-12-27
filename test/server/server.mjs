// The server of the program: many connections at once, what it refuses, and requests in pieces.
//   node test/server/server.mjs        after `cargo build --release`
import { spawn, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { connect } from "node:net";
import { fileURLToPath } from "node:url";

const windows = process.platform === "win32";
const program = process.env.PROGRAM ?? fileURLToPath(new URL(`../../target/release/rrtisan${windows ? ".exe" : ""}`, import.meta.url));
// A server of the program, and the port that it has found.
const start = async (...more) => {
  const it = spawn(program, ["serve", "--no-open", "--port", "0", ...more], { stdio: ["ignore", "pipe", "inherit"] });
  const said = await new Promise((ok) => it.stdout.once("data", (d) => ok(String(d))));
  return [it, Number(/http:\/\/[^/]*?:(\d+)/.exec(said)[1])];
};
const [it, port] = await start();
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);

// Sends text on a connection of its own, which stays open, and gives the first bytes that come back.
const open = [];
const talk = (parts, wait = 5000, to = port, at = "127.0.0.1") =>
  new Promise((ok) => {
    const s = connect(to, at);
    open.push(s);
    let got = "";
    const end = () => ok(got);
    s.on("data", (d) => ((got += d.toString("latin1")), clearTimeout(quiet), (quiet = setTimeout(end, 150))));
    s.on("error", end).on("close", end);
    let quiet = setTimeout(end, wait);
    s.on("connect", async () => {
      s.setNoDelay(true);
      for (const p of [parts].flat()) (s.write(p), await new Promise((f) => setTimeout(f, 20)));
    });
  });
const host = `Host: localhost:${port}\r\n`;
const post = (body, more = "") =>
  `POST /api HTTP/1.1\r\n${host}Content-Type: application/json\r\nContent-Length: ${Buffer.byteLength(body)}\r\n${more}\r\n${body}`;
const planners = '{"op":"planners"}';

// A browser opens several connections at the same moment and keeps them. Each has to be served, whatever the others do.
let silent = 0;
for (let round = 0; round < 15; round++) {
  const all = await Promise.all(Array.from({ length: 12 }, () => talk(post(planners))));
  silent += all.filter((a) => !a.startsWith("HTTP/1.1 200")).length;
  // Let go of them now and then, so that the server also meets the end of many at once.
  if (round % 3 === 2) while (open.length) open.pop().destroy();
}
is("180 connections, twelve at the same moment, are all answered", silent === 0, `${silent} without an answer`);

const status = async (t, wait) => (await talk(t, wait)).split("\r\n")[0];
is("a request in pieces", (await status([post(planners).slice(0, 30), post(planners).slice(30, 120), post(planners).slice(120)])).includes(" 200 "));
const two = await talk(post(planners) + post('{"op":"no"}'));
is("two requests on one connection", two.split("HTTP/1.1 200").length === 3 && two.includes("not a request"), two.slice(0, 200));
is("a page", (await talk(`GET / HTTP/1.1\r\n${host}\r\n`)).includes("text/html"));
const head = await talk(`HEAD / HTTP/1.1\r\n${host}\r\n`);
is("only the head of a page", head.includes(" 200 ") && head.endsWith("\r\n\r\n"), head);
is("no such page", (await status(`GET /no HTTP/1.1\r\n${host}\r\n`)).includes(" 404 "));
is("no page from outside the program", (await status(`GET /../Cargo.toml HTTP/1.1\r\n${host}\r\n`)).includes(" 404 "));
is("another name for this machine is refused", (await status(`GET / HTTP/1.1\r\nHost: evil.example:${port}\r\n\r\n`)).includes(" 403 "));
is("no name is refused", (await status("GET / HTTP/1.1\r\n\r\n")).includes(" 403 "));
is("a page from elsewhere is refused", (await status(post(planners, "Origin: http://evil.example\r\n"))).includes(" 403 "));
is("its own page is not", (await status(post(planners, `Origin: http://localhost:${port}\r\n`))).includes(" 200 "));
is("the API takes POST only", (await status(`GET /api HTTP/1.1\r\n${host}\r\n`)).includes(" 405 "));
is("too much is refused before it is sent", (await status(`POST /api HTTP/1.1\r\n${host}Content-Length: 999999999999\r\n\r\n`)).includes(" 413 "));
is("a head without end is refused", (await status(`GET / HTTP/1.1\r\n${"X: ".padEnd(100000, "x")}`)).includes(" 431 "));
// One that is held up in the middle, sends the rest and only then looks for an answer. If the connection were closed under
// it, it would get an error in place of the reason.
const late = await new Promise((ok) => {
  const s = connect(port, "127.0.0.1");
  open.push(s);
  let got = "";
  const wait = (ms) => new Promise((f) => setTimeout(f, ms));
  s.on("data", (d) => (got += d.toString("latin1")));
  s.on("error", (e) => ok(e.code)).on("end", () => ok(got));
  s.on("connect", async () => {
    s.pause();
    s.write(`GET / HTTP/1.1\r\n${"X: ".padEnd(200000, "x")}`);
    await wait(1500);
    for (let k = 0; k < 3; k++) (s.write("x".repeat(100000)), await wait(100));
    s.resume();
  });
});
is("and its sender gets to know, however slow it is", late.includes(" 431 "), late.slice(0, 80));
is("nonsense is refused", (await status("hello\r\n\r\n")).includes(" 400 "));
// curl asks before it sends much.
const asked = await talk([`POST /api HTTP/1.1\r\n${host}Expect: 100-continue\r\nContent-Length: ${planners.length}\r\n\r\n`, planners]);
is("a client that asks first is told to go on", asked.startsWith("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200"), asked.slice(0, 80));

// A long run ends when it is told to, and its answer still comes.
const map = JSON.parse((await talk(post('{"op":"random","kind":"clutter","seed":1,"count":40}'))).split("\r\n\r\n")[1]).map;
const long = post(JSON.stringify({ op: "run", map, settings: { planner: "rrt-star", samples: 5_000_000, stop_at_goal: false } }), "X-Run: one\r\n");
const began = Date.now();
const run = talk(long, 30000);
await new Promise((f) => setTimeout(f, 400));
is("a run is told to end", (await status(`POST /api/stop?one HTTP/1.1\r\n${host}Content-Length: 0\r\n\r\n`)).includes(" 204 "));
const answer = await run;
is("and answers with what it has", answer.includes('"cost"') && Date.now() - began < 10000, `${Date.now() - began} ms, ${answer.slice(0, 100)}`);

is("a name that is too long is refused", (await status(post(planners, `X-Run: ${"n".repeat(65)}\r\n`))).includes(" 400 "));

// The pages know the planners by a list of their own, which says where each of them stands.
const all = JSON.parse((await talk(post(planners))).split("\r\n\r\n")[1]).planners.map((q) => q.id);
const store = readFileSync(new URL("../../web/src/state/store.ts", import.meta.url), "utf8");
const listed = [...store.slice(store.indexOf("export const kinds"), store.indexOf("export const order")).matchAll(/"([a-z0-9-]+)"/g)].map((m) => m[1]);
is("every planner has its place on the pages", all.length > 10 && all.every((q) => listed.includes(q)) && listed.every((q) => all.includes(q)), [all, listed]);

// The script in the document does what stands below it. Not every machine has Python, and under Windows the name can stand
// for a shop.
const text = readFileSync(new URL("../../docs/api.md", import.meta.url), "utf8").replaceAll("\r\n", "\n");
const [, script, says] = /```python\n(.*?)```\n\nIt prints `(.*?)`/s.exec(text);
const ran = ["python3", "python"]
  .map((name) => spawnSync(name, ["-c", script.replace(":8797", `:${port}`)], { encoding: "utf8" }))
  .find((r) => r.status !== 9009 && !r.error);
if (ran) is("the script in docs/api.md prints what is written there", ran.stdout.split(/\r?\n/)[0] === says, ran.stdout + ran.stderr);
else console.log("skip the script in docs/api.md: there is no Python");

// An agent speaks at /mcp, the old way and the new one, and asks for the page that is open.
const mcp = (msg, more = "", to = port) => {
  const body = JSON.stringify({ jsonrpc: "2.0", id: 1, ...msg });
  return talk(
    `POST /mcp HTTP/1.1\r\nHost: localhost:${to}\r\nContent-Type: application/json\r\nContent-Length: ${Buffer.byteLength(body)}\r\n${more}\r\n${body}`,
    5000,
    to,
  );
};
const hello = await mcp({ method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "test", version: "1" } } });
is("an agent of before is greeted", hello.includes(" 200 ") && hello.includes('"protocolVersion":"2025-06-18"'), hello);
const offered = await mcp({ method: "tools/list" });
is(
  "it gets the tools, without the one for files",
  offered.includes('"plan"') && offered.includes('"see_page"') && !offered.includes('"save_map"'),
  offered.slice(0, 300),
);
const planned = await mcp({ method: "tools/call", params: { name: "plan", arguments: { map: "maze" } } });
is("it plans", planned.includes("passed"), planned);
const file = await mcp({
  method: "tools/call",
  params: { name: "describe_map", arguments: { map: fileURLToPath(new URL("../../examples/maze.rrtmap", import.meta.url)) } },
});
is("a file is not read for it", file.includes('"isError":true'), file);
const meta = {
  "io.modelcontextprotocol/protocolVersion": "2026-07-28",
  "io.modelcontextprotocol/clientInfo": { name: "test", version: "1" },
  "io.modelcontextprotocol/clientCapabilities": {},
};
const news = "MCP-Protocol-Version: 2026-07-28\r\nMcp-Method: server/discover\r\n";
const found = await mcp({ method: "server/discover", params: { _meta: meta } }, news);
is("an agent of today asks what there is", found.includes(" 200 ") && found.includes("2026-07-28"), found);
is("a page of another site is not let in as an agent", (await mcp({ method: "tools/list" }, "Origin: https://evil.example\r\n")).includes(" 403 "));
const door = (to, more = "") =>
  `GET /api/page HTTP/1.1\r\nHost: localhost:${to}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n${more}\r\n`;
const seeing = '{"do":"see"}';
const see = (to) => talk(`POST /api/page HTTP/1.1\r\nHost: localhost:${to}\r\nContent-Length: ${seeing.length}\r\n\r\n${seeing}`, 5000, to);
is("without a page there is a word about it", /"error":"[^"]*open/.test(await see(port)), await see(port));
const met = await talk(door(port));
// The answer to the key that stands in RFC 6455.
is("a page is met", met.includes(" 101 ") && met.includes("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="), met);
is("but not that of another site", (await status(door(port, "Origin: https://evil.example\r\n"))).includes(" 403 "));

// Opened to others by an address and a name, which the first server is not.
const [wide, there] = await start("--listen", process.platform === "linux" ? "0.0.0.0" : "127.0.0.1", "--name", "lab.example");
const reach = async (name, at) => (await talk(`GET / HTTP/1.1\r\nHost: ${name}:${there}\r\n\r\n`, 5000, there, at)).split("\r\n")[0];
is("a name that it was told is answered", (await reach("lab.example")).includes(" 200 "));
is("and no other one", (await reach("evil.example")).includes(" 403 "));
// Only Linux has more than one address without being asked for it.
if (process.platform === "linux") {
  is("another address of this machine is answered", (await reach("127.0.0.2", "127.0.0.2")).includes(" 200 "));
  is("but not by a server that was not opened", (await talk(`GET / HTTP/1.1\r\n${host}\r\n`, 2000, port, "127.0.0.2")) === "");
}

// Whoever comes from elsewhere shares neither maps nor pages, unless that was asked for.
if (process.platform === "linux") {
  const answers = async (to) =>
    [await mcp({ method: "tools/list" }, "", to), await see(to), await talk(door(to), 5000, to)].map((a) => a.slice(9, 12)).join(" ");
  is("agents are not let in where others are", (await answers(there)) === "403 403 403", await answers(there));
  const [shared, at] = await start("--listen", "0.0.0.0", "--agents");
  is("but are with --agents", (await answers(at)) === "200 200 101", await answers(at));
  shared.kill();
}
// By standard input: a call says how far it is, can be given up, and ends with the input.
const agent = spawn(program, ["mcp"], { stdio: ["pipe", "pipe", "inherit"] });
const heard = [];
let line = "";
agent.stdout.on("data", (d) => {
  const all = (line + d).split("\n");
  line = all.pop();
  heard.push(...all.map((l) => JSON.parse(l)));
});
const tell = (m) => agent.stdin.write(JSON.stringify({ jsonrpc: "2.0", ...m }) + "\n");
const hear = async (like, most = 15000) => {
  for (const end = Date.now() + most; Date.now() < end; await new Promise((f) => setTimeout(f, 20))) {
    const m = heard.find(like);
    if (m) return m;
  }
};
const callLong = (id) =>
  tell({ id, method: "tools/call", params: { name: "plan", arguments: { map: "city", settings: { samples: 2e7 } }, _meta: { progressToken: `p${id}` } } });
callLong(1);
const far = await hear((m) => m.method === "notifications/progress" && m.params.progressToken === "p1");
is("a long call says how far it is", far?.params.progress >= 0 && far.params.total === 1, far);
tell({ method: "notifications/cancelled", params: { requestId: 1 } });
tell({ id: 2, method: "tools/call", params: { name: "plan", arguments: { map: "maze", seed: 3, settings: { samples: 500 } } } });
is("beside it another one is answered", !(await hear((m) => m.id === 2))?.result?.isError);
agent.stdin.write(`{"text":"${"x".repeat(81 << 20)}"}\n`);
is("a message that is too long is refused", /80 MB/.test((await hear((m) => m.error))?.error.message ?? ""));
tell({ id: 3, method: "tools/call", params: { name: "list_maps", arguments: {} } });
is("and the runs from before are still there", /"r1"/.test(JSON.stringify((await hear((m) => m.id === 3)) ?? "").replaceAll("\\", "")));
is("a call that was given up is not answered", !heard.some((m) => m.id === 1));
// The one that was given up has stopped: otherwise the program would wait for it.
const ended = new Promise((ok) => agent.once("exit", ok));
const since = Date.now();
agent.stdin.end();
is("without a call the end of the input is the end", (await ended) === 0 && Date.now() - since < 3000, Date.now() - since);
const busy = spawn(program, ["mcp"], { stdio: ["pipe", "ignore", "inherit"] });
const gone = new Promise((ok) => busy.once("exit", ok));
const call = { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "plan", arguments: { map: "city", settings: { samples: 2e7 } } } };
busy.stdin.end(JSON.stringify(call) + "\n");
const from = Date.now();
is("and a long call does not keep it for long", (await gone) === 0 && Date.now() - from < 15000, Date.now() - from);

const [behind, proxied] = await start("--name", "lab.example");
is("a name for others keeps agents out as well", (await mcp({ method: "tools/list" }, "", proxied)).includes(" 403 "));
behind.kill();
const [closed, shut] = await start("--agents=false");
is("and --agents=false keeps them out here", (await mcp({ method: "tools/list" }, "", shut)).includes(" 403 "));
closed.kill();

for (const s of open) s.destroy();
it.kill();
wide.kill();
console.log(bad ? `${bad} failed` : "all good");
process.exit(bad ? 1 : 0);
