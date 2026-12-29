// Charts and pictures of the map as files, on the clipboard, and together as a figure for a paper.
//   URL=http://localhost:8797 node figure.mjs
import { readFileSync } from "node:fs";
import { launch, name } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const context = await browser.newContext({ viewport: { width: 1440, height: 1000 }, locale: "en-US", colorScheme: "dark", acceptDownloads: true });
// Only Chromium lets a test read the clipboard.
if (name === "chromium") await context.grantPermissions(["clipboard-read", "clipboard-write"]);
const p = await context.newPage();
p.setDefaultTimeout(20000);
p.setDefaultNavigationTimeout(60000);
let bad = 0;
const is = (what, ok, saw) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
p.on("console", (m) => m.type() === "error" && is(`no error in the console: ${m.text()}`, false));

const button = (n) => p.getByRole("button", { name: n, exact: true });
const radio = (n) => p.getByRole("radio", { name: new RegExp(`^${n}( has a result)?$`) });
const field = async (n, v) => {
  const f = p.getByRole("textbox", { name: n, exact: true });
  await f.fill(String(v));
  await f.press("Tab");
};
const file = async (press) => {
  const [d] = await Promise.all([p.waitForEvent("download"), press()]);
  return [d.suggestedFilename(), readFileSync(await d.path())];
};
// What the head of a PNG says: its size, and its dots per inch.
const head = (b) => {
  const at = b.indexOf("pHYs");
  return {
    png: b.subarray(1, 4).toString() === "PNG",
    wide: b.readUInt32BE(16),
    high: b.readUInt32BE(20),
    dpi: at < 0 ? 0 : Math.round(b.readUInt32BE(at + 4) * 0.0254),
  };
};
// How many different colors a picture has at places all over it, read by the browser.
const colors = (b) =>
  p.evaluate(async (data) => {
    const i = new Image();
    i.src = `data:image/png;base64,${data}`;
    await i.decode();
    const c = document.createElement("canvas");
    [c.width, c.height] = [i.width, i.height];
    const g = c.getContext("2d");
    g.drawImage(i, 0, 0);
    const d = g.getImageData(0, 0, c.width, c.height).data;
    const all = new Set();
    for (let k = 0; k < d.length; k += 4) all.add((d[k] << 16) | (d[k + 1] << 8) | d[k + 2]);
    return { many: all.size, corner: [d[0], d[1], d[2]] };
  }, b.toString("base64"));

await p.goto(url);
await button("Maps").click();
await p
  .getByRole("button", { name: /^Low-altitude traffic/ })
  .first()
  .click();
await p.getByText("Checked against the drawn shapes").waitFor();
await radio("Study").click();
await field("Margin", 0);
const run = async (what) => {
  await radio(what).click();
  await button("Run").click();
  await p.getByRole("region", { name: "Result" }).getByRole("heading", { name: what }).waitFor();
};
const chart = (n) => p.getByRole("region", { name: "Result" }).locator("figure").nth(n);
const menu = async (n, what) => {
  await chart(n).getByRole("button", { name: "Save this chart" }).click();
  await button(what).click();
};
const sheet = p.getByRole("dialog", { name: "Figure" });
const panels = sheet.locator("[data-sheet] > *");
const names = () => panels.evaluateAll((e) => e.map((x) => x.getAttribute("aria-label")));

// ---- one chart

await run("Steps of time");
const [svgName, svg] = await file(() => menu(0, "Save as SVG"));
is("a chart is saved as SVG under its name", svgName === "Low-altitude traffic, Loss by the number of steps.svg", svgName);
is("its letters are letters and its powers are raised", /<text/.test(svg) && !/[⁰¹⁴⁵⁶⁷⁸⁹]/.test(svg), String(svg).slice(0, 200));
const [pngName, png] = await file(() => menu(0, "Save as PNG"));
const one = head(png);
is("a chart is saved as PNG, sharp and with its true size", pngName.endsWith(".png") && one.png && one.dpi === 300 && one.wide > 1900, [pngName, one]);
const seen = await colors(png);
is("the picture is drawn, in the colors of the page", seen.many > 40 && seen.corner.every((c) => c > 18 && c < 25), seen);
if (name === "chromium") {
  await menu(0, "Copy as a picture");
  await p.getByText("Copied").waitFor();
  const types = await p.evaluate(async () => (await navigator.clipboard.read())[0].types);
  is("a chart goes to the clipboard as a picture", types.includes("image/png"), types);
}

// ---- several together

await menu(0, "Put into a figure");
await sheet.waitFor();
is("a chart alone needs no letter", JSON.stringify(await names()) === '["Loss by the number of steps"]', await names());
await p.keyboard.press("Escape");
await run("Random samples");
await menu(0, "Put into a figure");
await sheet.waitFor();
is("two charts are called (a) and (b)", (await names())[0].startsWith("(a) Loss by") && (await names())[1].startsWith("(b) Loss of"), await names());
// Both at the same moment: the window may still be growing.
const [a, b] = await panels.evaluateAll((e) => e.map((x) => x.getBoundingClientRect().toJSON()));
is("they stand side by side and end on one line", Math.abs(a.y + a.height - b.y - b.height) < 1.5 && b.x > a.x + a.width, [a, b]);
await panels.nth(1).click();
await sheet.getByRole("textbox", { name: "Title", exact: true }).fill("Loss by sampling");
await sheet.getByRole("button", { name: "Before the one before it" }).click();
is(
  "a panel gets another title and another place",
  JSON.stringify(await names()) === '["(a) Loss by sampling","(b) Loss by the number of steps"]',
  await names(),
);
const high = async () =>
  await panels
    .nth(0)
    .locator("svg[data-chart]")
    .evaluate((e) => +e.getAttribute("height"));
const before = await high();
await sheet.getByRole("textbox", { name: "Height", exact: true }).fill("80");
await p.waitForTimeout(300);
is("a panel gets another height", Math.abs((await high()) / before - 80 / 52) < 0.02, [before, await high()]);
await sheet.getByRole("radio", { name: "One column" }).click();
await sheet.getByRole("radio", { name: "1", exact: true }).click();
await sheet.getByRole("textbox", { name: "Dots per inch of a picture", exact: true }).fill("400");
const [, plain] = await file(() => sheet.getByRole("button", { name: "PNG", exact: true }).click());
is("a figure is on white at first, over dark pages too", String((await colors(plain)).corner) === "255,255,255", (await colors(plain)).corner);
await sheet.getByRole("radio", { name: "Dark", exact: true }).click();
await p.waitForTimeout(300);
const [, night] = await file(() => sheet.getByRole("button", { name: "PNG", exact: true }).click());
is(
  "it is dark like the pages when that is chosen",
  (await colors(night)).corner.every((c) => c > 18 && c < 25),
  (await colors(night)).corner,
);
await sheet.getByRole("radio", { name: "On white" }).click();
await sheet.getByRole("radio", { name: "Serif", exact: true }).click();
await p.waitForTimeout(300);
const [, page] = await file(() => sheet.getByRole("button", { name: "SVG", exact: true }).click());
const text = String(page);
is("the drawing is as wide as a column", / width="85mm" /.test(text), text.slice(0, 200));
// Programs that know no paint-order would draw the edge of a word over it.
const tags = [...text.matchAll(/<text[^>]*>/g)].map((m) => m[0]);
is(
  "no word can be covered by its own edge",
  tags.every((m) => !m.includes("paint-order") && (!m.includes(` stroke="#`) || m.includes("aria-hidden"))),
  tags,
);
// Letters are 11 units high, and so many units go over the width that they come to 8 points.
const units = +/viewBox="-2 -2 (\d+)/.exec(text)[1];
is("its letters have the size that was asked for", Math.abs((11 / units) * (85 / 25.4) * 72 - 8) < 0.03, units);
is("its letters are those of a journal", text.includes('font-family="STIX Two Text') && !text.includes('font-family="Pretendard,'), "");
const [, dots] = await file(() => sheet.getByRole("button", { name: "PNG", exact: true }).click());
const two = head(dots);
is("it is on white again when that is chosen", String((await colors(dots)).corner) === "255,255,255", (await colors(dots)).corner);
is("the picture has the dots that were asked for", two.dpi === 400 && Math.abs(two.wide - (85 / 25.4) * 400) < 2, two);

// ---- as a page

// The window of the browser for printing would wait for a person.
await p.evaluate(() => {
  const own = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, "contentWindow").get;
  Object.defineProperty(HTMLIFrameElement.prototype, "contentWindow", {
    get() {
      const w = own.call(this);
      w.print = () => {
        window.printed = this.contentDocument.documentElement.outerHTML;
        w.dispatchEvent(new Event("afterprint"));
      };
      return w;
    },
  });
});
await sheet.getByRole("button", { name: "PDF", exact: true }).click();
await p.waitForFunction(() => window.printed);
const html = await p.evaluate(() => window.printed);
is("the page has the size of the drawing", /@page\s*\{\s*size:\s*85mm [\d.]+mm/.test(html), html.slice(0, 300));
is("the page carries its letters", html.includes("@font-face") && html.includes('format("woff2")'), "");
is("nothing of it stays behind", (await p.locator("iframe").count()) === 0);
if (name === "chromium") {
  const q = await (await browser.newContext()).newPage();
  await q.setContent(`<!doctype html>${html}`);
  await q.evaluate(() => document.fonts.ready);
  const pdf = String(await q.pdf({ preferCSSPageSize: true }));
  is("it is one page", (pdf.match(/\/Type \/Page\b(?!s)/g) ?? []).length === 1, (pdf.match(/\/Type \/Page\b(?!s)/g) ?? []).length);
  await q.context().close();
}

// ---- pictures of the map

while (await panels.count()) {
  if ((await panels.first().getAttribute("aria-pressed")) !== "true") await panels.first().click();
  await sheet.getByRole("button", { name: "Take out" }).click();
  if (!(await sheet.isVisible())) break;
}
is("a figure without panels is closed", !(await sheet.isVisible()));
await run("Contacts");
await button("Picture with close-ups").click();
await sheet.waitFor();
await p.waitForFunction(() => document.querySelectorAll("[data-sheet] > *").length === 5);
const said = await names();
is(
  "the whole path stands over four close-ups",
  said[0] === "(a) Low-altitude traffic" && said.slice(1).every((s) => /^\([b-e]\) Contact \d+: .+ s$/.test(s)),
  said,
);
const words = await panels.first().locator("text").allTextContents();
is(
  "the picture names the start, the goal and its contacts",
  words.includes("Start") && words.includes("Goal") && words.filter((w) => /^\d+$/.test(w)).length > 8,
  words,
);
const [, with_] = await file(() => sheet.getByRole("button", { name: "SVG", exact: true }).click());
const own = () => panels.first().locator("image").getAttribute("href");
const day = await own();
await sheet.getByRole("radio", { name: "Dark", exact: true }).click();
is("the map changes its colors with the charts", (await own()) !== day);
is("the drawing carries its pictures", (String(with_).match(/href="data:image\/jpeg/g) ?? []).length === 5 && !String(with_).includes("blob:"), with_.length);
await p.keyboard.press("Escape");
is(
  "the window behind it is as it was",
  (await p
    .locator("canvas")
    .first()
    .evaluate((c) => c.width)) === 1440,
  await p
    .locator("canvas")
    .first()
    .evaluate((c) => c.width),
);

await p.getByRole("button", { name: "Save the picture" }).click();
is("the map can open the figure again", (await button("Open the figure").count()) === 1);
const [mapName, picture] = await file(() => button("Save as PNG").click());
is("the map is saved as a large picture", mapName === "Low-altitude traffic.png" && head(picture).wide === 3840, [mapName, head(picture)]);

await browser.close();
console.log(bad ? `${bad} wrong` : "all good");
process.exit(bad ? 1 : 0);
