// A picture of every example map with its plan. `node maps.mjs <folder>`; the server must run at URL.
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const out = process.argv[2] ?? "shots";
const theme = process.env.THEME ?? "light";
mkdirSync(out, { recursive: true });
const b = await chromium.launch({ args: ["--use-angle=gl", "--enable-gpu", "--ignore-gpu-blocklist", "--enable-unsafe-swiftshader"] });
const c = await b.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: theme });
await c.addInitScript((t) => localStorage.setItem("theme", t), theme);
const p = await c.newPage();
p.setDefaultTimeout(4000);
p.setDefaultNavigationTimeout(20000);
p.on("console", (m) => ["error", "warning"].includes(m.type()) && !m.text().includes("GPU stall") && console.log(m.type(), m.text().slice(0, 200)));
p.on("pageerror", (e) => console.log("page error:", e.message));
await p.goto(process.env.URL ?? "http://localhost:8797");
await p.waitForTimeout(1500);
for (const name of (process.env.MAPS ?? "City crossing,Forest,Eight lanes,Clutter,Maze").split(",")) {
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: new RegExp(`^${name} .D(\\+t)?$`) }).click();
  await p.waitForTimeout(400);
  await p.getByRole("button", { name: "Plan", exact: true }).click();
  await p.waitForTimeout(1200);
  await p.screenshot({ path: `${out}/map-${name.toLowerCase().replace(/ /g, "-")}-${theme}.png` });
}
await b.close();
