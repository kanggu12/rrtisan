// The program ends while its page is open, and is started again: the page says so, and goes on.
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { launch } from "./browser.mjs";

const program = process.env.PROGRAM ?? fileURLToPath(new URL("../../target/release/rrtisan", import.meta.url));
// Gives the program and its port, once it listens.
const start = async (port) => {
  const it = spawn(program, ["serve", "--no-open", "--port", String(port)], { stdio: ["ignore", "pipe", "inherit"] });
  const said = await new Promise((ok) => it.stdout.once("data", (d) => ok(String(d))));
  return [it, Number(/localhost:(\d+)/.exec(said)[1])];
};
let [it, port] = await start(0);
const browser = await launch();
const p = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, locale: "en-US", colorScheme: "dark" })).newPage();
let bad = 0;
const is = (what, ok) => (console.log(`${ok ? "ok  " : "FAIL"} ${what}`), ok || bad++);
p.on("pageerror", (e) => is(`no error on the page: ${e.message}`, false));
await p.goto(`http://localhost:${port}`);
const plan = p.locator("button.btn-main", { hasText: "Plan" });
await plan.waitFor({ timeout: 15000 });
await p.waitForFunction(() => !document.querySelector("[aria-busy=true]"));
await p.waitForTimeout(1500);

const ended = new Promise((f) => it.once("exit", f));
it.kill();
await ended;
const clutter = async () => {
  await p.getByRole("button", { name: "Maps" }).click();
  await p.getByRole("button", { name: "Clutter 2D", exact: true }).click();
};
await clutter();
const word = p.getByText("The program does not answer. Is it still running?").first();
await word.waitFor({ timeout: 10000 }).catch(() => {});
is("the page says that the program is gone", await word.isVisible());
// Another setting asks which planners suit it: no answer, and no plan.
await p.getByLabel("Step length").fill("20");
await p.waitForTimeout(1200);
is("nothing can be planned meanwhile", await plan.isDisabled());
await p.screenshot({ path: process.argv[2] ?? "/dev/null" }).catch(() => {});
// Nor compared, and a comparison without a single run leaves no result.
await p.getByRole("radio", { name: "Compare" }).click();
const compare = p.locator("button.btn-main", { hasText: "Compare" });
if (await compare.isEnabled()) await compare.click();
await p.waitForTimeout(800);
is("there is no comparison of nothing", (await p.getByRole("region", { name: "Result" }).count()) === 0);
await p.getByRole("radio", { name: "Plan" }).click();

[it] = await start(port);
for (let i = 0; i < 60 && (await plan.isDisabled()); i++) await p.waitForTimeout(200);
is("it goes on by itself once the program is back", await plan.isEnabled());
await clutter();
await p.waitForTimeout(800);
await plan.click();
await p
  .getByText("Checked", { exact: false })
  .first()
  .waitFor({ timeout: 15000 })
  .catch(() => {});
is("and plans", (await p.getByText("Checked", { exact: false }).count()) > 0);
await browser.close();
it.kill();
process.exit(bad ? 1 : 0);
