// Pictures of the app for the eye. `node look.mjs <folder> [name ...]`; the server must run at URL.
import { launch } from "./browser.mjs";
import { mkdirSync } from "node:fs";

const url = process.env.URL ?? "http://localhost:8797";
const out = process.argv[2] ?? "shots";
const only = process.argv.slice(3);
mkdirSync(out, { recursive: true });

const browser = await launch();

async function page(theme, lang, size = [1440, 900]) {
  const c = await browser.newContext({
    viewport: { width: size[0], height: size[1] },
    deviceScaleFactor: 1,
    colorScheme: theme,
    locale: lang === "ko" ? "ko-KR" : "en-US",
  });
  await c.addInitScript(([t, l]) => (localStorage.setItem("theme", t), localStorage.setItem("lang", l)), [theme, lang]);
  const p = await c.newPage();
  p.setDefaultTimeout(4000);
  p.setDefaultNavigationTimeout(20000);
  const said = new Set();
  p.on(
    "console",
    (m) =>
      !said.has(m.text().slice(-60)) &&
      said.add(m.text().slice(-60)) &&
      ["error", "warning"].includes(m.type()) &&
      !m.text().includes("GPU stall") &&
      console.log(`  ${m.type()}: ${m.text().slice(0, 300)}`),
  );
  p.on("pageerror", (e) => console.log("  page error:", e.message));
  await p.goto(url);
  await p.waitForSelector("header");
  await p.waitForTimeout(1500);
  return p;
}

const shots = {
  async plan(p) {},
  async tree(p) {
    await p.getByRole("button", { name: "Planner" }).click();
    await p.getByRole("option", { name: "Quick-RRT*-Connect", exact: false }).click();
    await p.getByRole("switch", { name: "Stop at the first path" }).click();
    await p.getByRole("button", { name: "Plan", exact: true }).click();
    await p.waitForTimeout(1500);
  },
  async charts(p) {
    await p.getByRole("radio", { name: /^(Charts|차트)$/ }).click();
    await p
      .getByRole("radio", { name: /^(Time|Flight|재생|시간|비행)$/ })
      .last()
      .click();
    await p.waitForTimeout(700);
  },
  // The lower charts of the same run.
  async deep(p) {
    await shots.charts(p);
    await p.getByRole("button", { name: /^(Fly it in wind|바람 속에서 비행)$/ }).click();
    await p.waitForTimeout(4000);
    await p
      .locator("section.pane")
      .last()
      .locator(".pane-body")
      .evaluate((e) => e.scrollTo(0, Number(new URLSearchParams("y=" + (window.deep ?? 1250)).get("y"))));
    await p.waitForTimeout(400);
  },
  async map(p) {
    await p.getByRole("radio", { name: /^(Map|지도)$/ }).click();
    await p.waitForTimeout(500);
    await p.getByRole("button", { name: /^(Building|건물) 12$/ }).click();
    await p.waitForTimeout(500);
  },
  // Five planners at the same time of the clock, about halfway.
  async race(p) {
    await p.getByRole("radio", { name: /^(Compare|비교)$/ }).click();
    await p.getByRole("radio", { name: /^(Race|경주)$/ }).click();
    await p.getByRole("button", { name: /^(Race|경주)$/ }).click();
    await p.getByRole("slider", { name: /^(Race|경주)$/ }).waitFor({ timeout: 60000 });
    await p.waitForTimeout(Number(process.env.WAIT ?? 6500));
    await p
      .getByRole("button", { name: /^(Pause|멈춤|일시 정지)$/ })
      .click()
      .catch(() => {});
    await p.waitForTimeout(400);
  },
  async compare(p) {
    await p.getByRole("radio", { name: /^(Compare|비교)$/ }).click();
    await p.waitForTimeout(300);
    const b = p.getByRole("button", { name: /^(Compare|비교)$/ });
    if (await b.count()) await b.click();
    await p.waitForTimeout(4000);
  },
  async flight(p) {
    await p.getByRole("button", { name: /^(Maps|지도 목록)$/ }).click();
    await p.getByRole("button", { name: /^(Drifting clutter|떠다니는 장애물)$/ }).click();
    await p.waitForTimeout(800);
    await p.getByRole("radio", { name: /^(Flight|비행)$/ }).click();
    await p.getByRole("button", { name: /^(Fly|비행)$/ }).click();
    await p.waitForTimeout(6000);
    // Into the middle of the flight.
    await p.getByRole("slider").last().click();
    await p.waitForTimeout(600);
  },
  // How a planned path is flown in wind.
  async fly(p) {
    await p
      .getByRole("radio", { name: /^(Time|Flight|재생|시간|비행)$/ })
      .last()
      .click();
    await p.getByRole("button", { name: /^(Wind|바람)$/ }).click();
    await p
      .getByRole("spinbutton", { name: /^(Wind|바람)$/ })
      .or(p.getByLabel(/^(Wind|바람)$/))
      .last()
      .fill("6");
    await p.keyboard.press("Enter");
    await p.waitForTimeout(1200);
    await p.keyboard.press("Escape");
    await p
      .getByRole("slider", { name: /Time|시간|Way|경로/ })
      .last()
      .click();
    await p.waitForTimeout(500);
  },
  async chase(p) {
    await shots.fly(p);
    await p.getByRole("button", { name: /^(Go with the vehicle|기체 따라가기)$/ }).click();
    await p.waitForTimeout(700);
  },
  async flat(p) {
    await p.getByRole("button", { name: /^(Maps|지도 목록)$/ }).click();
    await p.getByRole("button", { name: /^(Clutter|장애물 밭) 2D$/ }).click();
    await p.waitForTimeout(1200);
    await shots.wind(p);
  },
  async wind(p) {
    await p
      .getByRole("radio", { name: /^(Flight|비행)$/ })
      .first()
      .click();
    if (await p.getByRole("radio", { name: /^(Wind|바람)$/ }).count()) await p.getByRole("radio", { name: /^(Wind|바람)$/ }).click();
    await p.getByRole("button", { name: /^(Fly|비행)$/ }).click();
    await p.waitForFunction(() => /^(Fly|비행)$/.test(document.querySelector(".pane-foot button")?.textContent ?? ""), null, { timeout: 60000 });
    await p.waitForTimeout(1200);
  },
};

for (const theme of (process.env.THEMES ?? "dark,light").split(","))
  for (const [name, f] of Object.entries(shots)) {
    if (only.length && !only.includes(name)) continue;
    const p = await page(theme, process.env.UILANG ?? "en");
    try {
      await f(p);
      await p.screenshot({ path: `${out}/${name}-${theme}.png` });
      console.log(name, theme, "ok");
    } catch (e) {
      console.log(name, theme, "failed:", e.message.split("\n")[0]);
      await p.screenshot({ path: `${out}/${name}-${theme}.png` });
    }
    await p.context().close();
  }
if (!process.env.BROWSER) {
  const p = await browser.newPage();
  console.log(
    await p.evaluate(() => {
      const g = document.createElement("canvas").getContext("webgl2");
      const x = g?.getExtension("WEBGL_debug_renderer_info");
      return g ? g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER) : "no WebGL";
    }),
  );
}
await browser.close();
