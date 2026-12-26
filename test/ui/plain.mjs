// Browsers that lack something: one without WebGL, one whose graphics end while the page is open, one that is too old, and
// one that did not get all of the page.
//   URL=http://localhost:8797 node plain.mjs
import { launch, name } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
let bad = 0;
const is = (what, ok, saw) => (
  console.log(
    `${ok ? "ok  " : "FAIL"} ${what}${ok || saw === undefined ? "" : `: ${JSON.stringify(saw)}`}`,
  ),
  ok || bad++
);

const open = async (browser, { init, block, more } = {}) => {
  const c = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    locale: "en-US",
    colorScheme: "dark",
    acceptDownloads: true,
    ...more,
  });
  if (init) await c.addInitScript(init);
  const p = await c.newPage();
  p.setDefaultTimeout(process.env.BROWSER ? 25000 : 12000);
  if (block) await p.route(block, (r) => r.abort());
  return p;
};
const ready = (p) =>
  p.waitForFunction(() => window.stage?.map && window.stage.path.visible);
const means = (p) =>
  p.evaluate(() => [
    window.stage.means,
    document.documentElement.dataset.means,
  ]);
// How many colors the picture of the map has, on the canvas itself: an empty one has a single one.
const colors = (p) =>
  p.evaluate(async () => {
    const b = await createImageBitmap(
      await window.stage.picture(600, "#0d0d0e"),
    );
    const c = Object.assign(document.createElement("canvas"), {
      width: b.width,
      height: b.height,
    }).getContext("2d");
    c.drawImage(b, 0, 0);
    const px = c.getImageData(0, 0, b.width, b.height).data;
    const all = new Set();
    for (let i = 0; i < px.length; i += 28)
      all.add((px[i] << 16) | (px[i + 1] << 8) | px[i + 2]);
    return all.size;
  });

// No WebGL at all. WebKit has no switch for it, so there the page is told so.
const none = await launch({ without: true });
const no =
  name === "webkit"
    ? () =>
        (HTMLCanvasElement.prototype.getContext = new Proxy(
          HTMLCanvasElement.prototype.getContext,
          {
            apply: (f, c, [k, ...a]) =>
              /webgl/.test(k) ? null : Reflect.apply(f, c, [k, ...a]),
          },
        ))
    : undefined;
const without = async () => {
  const p = await open(none, { init: no });
  p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
  await p.goto(url);
  await ready(p);
  is(
    "without WebGL the map is drawn",
    (await means(p)).join() === "pen,pen",
    await means(p),
  );
  const said = p.getByRole("dialog", { name: "Drawn without a graphics card" });
  is("the page says so by itself", await said.isVisible());
  is(
    "and leaves the keyboard where it was",
    await p.evaluate(() => document.activeElement === document.body),
  );
  const n = await colors(p);
  is("the picture has bodies, shadows and a path", n > 200, n);
  await p.keyboard.press("Escape");
  is("the word goes", !(await said.isVisible()));
  await p.reload();
  await ready(p);
  is("and is said once", !(await said.isVisible()));
  await p
    .getByRole("button", { name: "Drawn without a graphics card" })
    .click();
  is("it can be read again", await said.isVisible());
  await said.getByRole("button", { name: "Try again" }).click();
  await ready(p);
  is(
    "another try draws again",
    (await means(p))[0] === "pen" && (await p.locator("canvas").count()) >= 1,
  );
  // The view stays through such a change.
  const kept = await p.evaluate(async () => {
    const s = window.stage;
    s.visit(s.map.goal, 40, false);
    return s.pose.view;
  });
  await p
    .getByRole("button", { name: "Drawn without a graphics card" })
    .click();
  await said.getByRole("button", { name: "Try again" }).click();
  await ready(p);
  const now = await p.evaluate(() => window.stage.pose.view);
  is(
    "the map is seen from the same place",
    Math.abs(now.x - kept.x) + Math.abs(now.far - kept.far) < 1e-6,
    [kept, now],
  );
  // The hands work on it: a body is found under the pointer, and the view turns.
  await p.evaluate(() => window.stage.fit(false));
  await p.waitForTimeout(200);
  const at = await p.evaluate(() => {
    const o = window.stage.map.obstacles.findIndex(
      (o) => !o.motion && o.outline,
    );
    const q = window.stage.map.obstacles[o];
    const mid = [0, 1].map(
      (k) => q.outline.reduce((s, x) => s + x[k], 0) / q.outline.length,
    );
    return { o, at: window.stage.project([...mid, q.z?.[1] ?? 0]) };
  });
  is(
    "bodies are found under the pointer",
    (await p.evaluate((q) => window.stage.bodyAt(...q.at), at)) !== null,
  );
  await p.context().close();
};

// The graphics end while the page is open, and come back.
const lose = async () => {
  const some = await launch();
  const p = await open(some);
  p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
  await p.goto(url);
  await ready(p);
  const first = await means(p);
  is(
    "with WebGL the shaders draw",
    ["card", "soft"].includes(first[0]) || !!process.env.PEN,
    first,
  );
  if (first[0] !== "pen") {
    await p.evaluate(() =>
      window.stage.renderer
        .getContext()
        .getExtension("WEBGL_lose_context")
        .loseContext(),
    );
    await p.waitForFunction(() => window.stage?.means === "pen");
    await ready(p);
    is("when the graphics end the map stays", (await colors(p)) > 200);
    is(
      "and the page can say why",
      await p
        .getByRole("button", { name: "The graphics were reset" })
        .isVisible(),
    );
    await p.waitForFunction((m) => window.stage?.means === m, first[0], {
      timeout: 15000,
    });
    await ready(p);
    is("they are taken again once they are back", (await colors(p)) > 200);
  }
  await some.close();
};

// A browser from before a function that the page needs, in both languages; and a page that came in part.
const old = async () => {
  for (const [locale, word] of [
    ["en-US", "This browser is too old"],
    ["ko-KR", "이 브라우저에서는 열 수 없습니다"],
  ]) {
    const p = await open(none, {
      init: () => delete Array.prototype.toSorted,
      more: { locale },
    });
    await p.goto(url);
    is(
      `an old browser is told so (${locale})`,
      await p.getByRole("alert").getByText(word).isVisible(),
    );
    is(
      "and nothing else is drawn",
      (await p.locator("#root > *").count()) === 0,
    );
    await p.context().close();
  }
  const p = await open(none, { block: "**/assets/*.js" });
  await p.goto(url);
  await p.getByText("The page could not be opened").waitFor();
  is(
    "a page that came in part says so",
    await p.getByRole("button", { name: "Load it again" }).isVisible(),
  );
  await p.unroute("**/assets/*.js");
  await p.getByRole("button", { name: "Load it again" }).click();
  await ready(p);
  is("and opens when it is loaded again", true);
  await p.context().close();
  const q = await open(none, { more: { javaScriptEnabled: false } });
  await q.goto(url);
  is(
    "without JavaScript there is a word as well",
    await q.locator(".unscripted").isVisible(),
  );
  await q.context().close();
};

await Promise.all([without(), lose(), old()]);
await none.close();
process.exit(bad ? 1 : 0);
