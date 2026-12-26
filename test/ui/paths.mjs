// A path from a file: drawn, measured, checked and flown like one that was planned here.
import { launch } from "./browser.mjs";

const url = process.env.URL ?? "http://localhost:8797";
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
let bad = 0;
const is = (what, ok) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
p.setDefaultNavigationTimeout(60000);
await p.goto(url);
await p.waitForTimeout(1500);
await p.getByRole("button", { name: "Maps" }).click();
await p.getByRole("button", { name: "Clutter 2D", exact: true }).click();
await p.waitForTimeout(800);

const open = async (name, text) => {
  await p.getByRole("button", { name: "Maps" }).click();
  const wait = p.waitForEvent("filechooser");
  await p.getByRole("button", { name: /^Open/ }).click();
  await (await wait).setFiles({ name, mimeType: "text/plain", buffer: Buffer.from(text) });
  await p.waitForTimeout(900);
  return p.locator("section.pane").last().innerText();
};
// Through everything: the referee has to say so.
let said = await open(
  "straight.json",
  JSON.stringify({
    name: "Straight on",
    path: [
      [60, 300],
      [500, 302],
      [940, 300],
    ],
    ms: 2,
  }),
);
is("the name of the file's planner is shown", said.includes("Straight on"));
is("a path through obstacles is refused", /meets/.test(said));
// The same as lines of numbers with a head, and another way.
said = await open("mine.csv", "x,y\n60,300\n60,10\n940,10\n940,300\n");
is("a table of numbers is a path", said.includes("mine"));
is("its length is measured", said.includes("1,460"));
said = await open("bad.json", '{"path": [[1, 2]]}');
is(
  "what is neither map nor path is named",
  (await p.getByText("not a map", { exact: false }).count()) > 0 || (await p.locator("[role=status], [role=alert]").allInnerTexts()).join().length > 0,
);
await p.screenshot({ path: process.argv[2] ?? "/dev/null" }).catch(() => {});
await browser.close();
process.exit(bad ? 1 : 0);
