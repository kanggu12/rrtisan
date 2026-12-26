// Looks for text that is cut off, controls that leave the window or lie on each other, and panes that nearly touch, on
// every page, in both languages and in several sizes of the window.
//   URL=http://localhost:8797 node layout.mjs [folder for pictures]
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const out = process.argv[2];
// ONLY=900 looks at the windows of that width, ONLY=ko at one language.
const only = process.env.ONLY ?? "";
const browser = await launch();
let bad = 0;
const words = {
  "en-US": {
    plan: "Plan",
    map: "Map",
    compare: "Compare",
    flight: "Flight",
    charts: "Charts",
    race: "Race",
    wind: "Wind",
    part: "Part of the page",
    obstacle: /^Building 1$/,
  },
  "ko-KR": {
    plan: "경로 계획",
    map: "지도",
    compare: "비교",
    flight: "비행",
    charts: "차트",
    race: "경주",
    wind: "바람",
    part: "화면의 부분",
    obstacle: /^건물 1$|^Building 1$/,
  },
};
const sizes = [
  [1920, 1080],
  [1440, 900],
  [1280, 720],
  [1024, 700],
  [900, 700],
  // Here one pane is seen at a time.
  [820, 1100],
  [390, 844],
];

const look = () => {
  const [W, H] = [innerWidth, innerHeight];
  const said = [];
  const name = (e) =>
    `${e.tagName.toLowerCase()}.${String(e.className?.baseVal ?? e.className)
      .split(" ")
      .slice(0, 3)
      .join(".")} "${(e.getAttribute("aria-label") ?? e.textContent ?? "").trim().replace(/\s+/g, " ").slice(0, 40)}"`;
  // What scrolls hides on purpose, and what is not drawn is nowhere.
  const clip = (e) => {
    let r = { l: 0, t: 0, r: W, b: H };
    for (let p = e.parentElement; p; p = p.parentElement) {
      const c = getComputedStyle(p);
      if (/auto|scroll|hidden/.test(c.overflowX + c.overflowY)) {
        const q = p.getBoundingClientRect();
        r = { l: Math.max(r.l, q.left), t: Math.max(r.t, q.top), r: Math.min(r.r, q.right), b: Math.min(r.b, q.bottom) };
      }
    }
    return r;
  };
  const drawn = (e) => e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && e.getBoundingClientRect().width > 0;
  const scrolls = (e) => {
    for (let p = e.parentElement; p; p = p.parentElement)
      if (/auto|scroll/.test(getComputedStyle(p).overflowY) && p.scrollHeight > p.clientHeight + 1) return true;
    return false;
  };
  for (const e of document.querySelectorAll("body *")) {
    // What only a screen reader gets has no place on the page.
    if (!drawn(e) || e.closest("svg, .sr-only") !== null) continue;
    const own = [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
    if (!own) continue;
    const c = getComputedStyle(e);
    if (e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0 && c.overflowX !== "visible" && c.display !== "inline")
      said.push(`text cut off: ${name(e)} ${e.scrollWidth} in ${e.clientWidth}`);
    // The text itself, as it runs, against what cuts it.
    const g = document.createRange();
    g.selectNodeContents(e);
    const q = g.getBoundingClientRect();
    // A line made of several texts ends in dots as a whole, and the last of them is gone.
    const line = [e.parentElement, e.parentElement?.parentElement].find((p) => p && getComputedStyle(p).textOverflow === "ellipsis");
    if (line && q.right > line.getBoundingClientRect().right + 1) said.push(`text cut off: ${name(e)} in ${name(line)}`);
    const k = clip(e);
    if (!scrolls(e) && (q.left < k.l - 1 || q.right > k.r + 1))
      said.push(`text leaves its place: ${name(e)} ${Math.round(q.left)}..${Math.round(q.right)} in ${Math.round(k.l)}..${Math.round(k.r)}`);
  }
  const keys = [...document.querySelectorAll("button, input, [role=slider], select")].filter(drawn);
  const box = new Map(keys.map((e) => [e, e.getBoundingClientRect()]));
  for (const e of keys) {
    const q = box.get(e);
    if (!scrolls(e) && (q.left < -1 || q.top < -1 || q.right > W + 1 || q.bottom > H + 1))
      said.push(`outside the window: ${name(e)} ${Math.round(q.left)},${Math.round(q.top)} ${Math.round(q.right)},${Math.round(q.bottom)}`);
  }
  for (let i = 0; i < keys.length; i++)
    for (let j = i + 1; j < keys.length; j++) {
      const [a, b] = [keys[i], keys[j]];
      if (a.contains(b) || b.contains(a) || scrolls(a) !== scrolls(b)) continue;
      const [p, q] = [box.get(a), box.get(b)];
      const [w, h] = [Math.min(p.right, q.right) - Math.max(p.left, q.left), Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top)];
      if (w > 1.5 && h > 1.5) said.push(`on each other: ${name(a)} and ${name(b)}, ${Math.round(w)} x ${Math.round(h)}`);
    }
  // What a pane holds stays in it, unless the pane scrolls.
  for (const e of document.querySelectorAll(".pane *")) {
    if (!drawn(e) || (e.tagName !== "svg" && e.closest("svg")) || scrolls(e)) continue;
    const pane = e.closest(".pane");
    const [q, r] = [e.getBoundingClientRect(), pane.getBoundingClientRect()];
    if (q.right > r.right + 1 || q.left < r.left - 1 || q.bottom > r.bottom + 1 || q.top < r.top - 1)
      said.push(
        `leaves its pane: ${name(e)} ${Math.round(q.left)},${Math.round(q.top)} ${Math.round(q.right)},${Math.round(q.bottom)} in ${Math.round(r.left)},${Math.round(r.top)} ${Math.round(r.right)},${Math.round(r.bottom)}`,
      );
  }
  // Panes are flush, or ten pixels and more apart.
  const panes = [...document.querySelectorAll(".pane")].filter(drawn).map((e) => [e, e.getBoundingClientRect()]);
  for (let i = 0; i < panes.length; i++)
    for (let j = i + 1; j < panes.length; j++) {
      const [[a, p], [b, q]] = [panes[i], panes[j]];
      if (a.contains(b) || b.contains(a)) continue;
      const [dx, dy] = [Math.max(p.left - q.right, q.left - p.right), Math.max(p.top - q.bottom, q.top - p.bottom)];
      const gap = Math.max(dx, dy);
      if (gap < -1.5 || (gap > 0.6 && gap < 9.5)) said.push(`panes ${gap.toFixed(1)} px apart: ${name(a)} and ${name(b)}`);
    }
  return { said: [...new Set(said)], panes: panes.length };
};

async function walk([lang, w], [width, height]) {
  const c = await browser.newContext({ viewport: { width, height }, locale: lang, colorScheme: width === 1440 ? "light" : "dark" });
  const p = await c.newPage();
  p.setDefaultTimeout(12000);
  p.setDefaultNavigationTimeout(60000);
  p.on("pageerror", (e) => (bad++, console.log(`FAIL error on the page: ${e.message}`)));
  await p.goto(url);
  await p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
  await p.waitForTimeout(700);
  // The pages come first in the window. One of them has the same name as a part of a page.
  const go = (n) => p.getByRole("radio", { name: n, exact: true }).first().click();
  const parts = p.getByRole("radiogroup", { name: w.part }).getByRole("radio");
  // Three parts take turns in a narrow window; in one of middle width the result and the map do, and the left stays.
  const names = async () => ({ 2: ["right", "view"], 3: ["left", "view", "right"] })[await parts.count()] ?? [];
  const open = async (n) => {
    const i = (await names()).indexOf(n);
    if (i >= 0) await parts.nth(i).click();
  };
  // In a narrow window everything that can be opened is looked at.
  const see = async (what) => {
    if (!(await parts.count())) return look1(what);
    for (const [i, n] of (await names()).entries())
      if (await parts.nth(i).isEnabled()) {
        await parts.nth(i).click();
        await look1(`${what} ${n}`);
      }
  };
  const look1 = async (what) => {
    await p.waitForTimeout(350);
    const { said, panes } = await p.evaluate(look);
    if (out) await p.screenshot({ path: `${out}/${lang.slice(0, 2)}-${width}-${what.replaceAll(" ", "-")}.png`, timeout: 40000 });
    console.log(`${said.length ? "FAIL" : "ok  "} ${lang} ${width} x ${height}, ${what}, ${panes} panes`);
    for (const s of said) console.log(`       ${s}`);
    // A message on the page may be what lies on something, and it says what went wrong.
    if (said.length) console.log(`       messages: ${await p.getByRole("status").allTextContents()}`);
    bad += said.length;
  };
  await see("plan");
  await open("right");
  await go(w.charts);
  await see("plan charts");
  await go(w.map);
  await see("map");
  await open("right");
  await p.getByText(w.obstacle).first().click();
  await see("map obstacle");
  await go(w.compare);
  // Each trial before it is made, and with its results.
  const run = async (what) => {
    await see(what);
    await open("left");
    await p.locator(".pane .btn-main").first().click();
    await p.waitForTimeout(400);
    // The button counts while it runs.
    await p.waitForFunction(
      () => /^\D+$/.test(document.querySelector(".pane .btn-main")?.textContent ?? "1") && document.querySelectorAll("[data-chart], .lane").length > 0,
      null,
      {
        timeout: 90000,
      },
    );
    await p.waitForTimeout(900);
    await see(`${what} done`);
  };
  await run("compare");
  await open("right");
  // Of the second planner, whose name is longer.
  await p.getByRole("listbox").nth(1).locator("[role=option]").last().click();
  await see("compare held");
  await open("left");
  await go(w.race);
  await run("race");
  await go(w.flight);
  await run("flight");
  await open("left");
  await go(w.wind);
  await run("wind");
  await c.close();
}
// Three windows at a time: most of the work is waiting.
const all = Object.entries(words)
  .flatMap((l) => sizes.map((s) => [l, s]))
  .filter(([l, s]) => `${l[0]} ${s[0]}`.includes(only));
await Promise.all(
  [0, 1, 2].map(async () => {
    for (let j = all.shift(); j; j = all.shift()) await walk(...j);
  }),
);
await browser.close();
console.log(bad ? `${bad} wrong` : "all good");
process.exit(bad ? 1 : 0);
