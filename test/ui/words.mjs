// Every English word of the page has its Korean, and no Korean is left without its English.
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { ko } from "../../web/src/words/ko.ts";

const src = fileURLToPath(new URL("../../web/src/", import.meta.url));
const files = readdirSync(src, { recursive: true }).filter((f) => /\.tsx?$/.test(f) && !f.endsWith("ko.ts"));
const code = files.map((f) => readFileSync(src + f, "utf8")).join("\n");
const known = new Set(Object.keys(ko));

// The strings in the first argument of every t(...) and of every short message: a choice between two words counts as both.
const used = new Set();
for (const m of code.matchAll(/\b(?:t|say)\((?!`)/g)) {
  let deep = 0;
  for (let i = m.index + m[0].length; i < code.length; i++) {
    const c = code[i];
    if (c === '"') {
      const word = code.slice(i).match(/^"(?:[^"\\\n]|\\.)*"/)[0];
      // What stands behind a comparison or in brackets of its own is not shown.
      if (!deep && !/(===|!==)\s*$/.test(code.slice(0, i)) && !/^\s*(===|!==|\])/.test(code.slice(i + word.length))) used.add(JSON.parse(word));
      i += word.length - 1;
    } else if ("([{".includes(c)) deep++;
    else if (")]}".includes(c) && !deep--) break;
    else if (c === "," && !deep) break;
  }
}
// Words that are looked up through a variable stand somewhere in the code as a string.
const strings = new Set([...code.matchAll(/"(?:[^"\\\n]|\\.)*"/g)].map((m) => JSON.parse(m[0])));
const engine = readFileSync(new URL("../../crates/engine/src/planner/mod.rs", import.meta.url), "utf8");
let bad = 0;
for (const w of used) if (!known.has(w)) (bad++, console.log("no Korean:", w));
// The list of planners has the id, the name, the source and the idea of each; the idea is shown.
const ideas = [...engine.matchAll(/info!\((?:"[^"]*", ){3}"([^"]*)"/g)].map((m) => m[1]);
if (ideas.length < 18) (bad++, console.log("the ideas of the planners were not found"));
for (const w of ideas) if (!known.has(w)) (bad++, console.log("no Korean:", w));
for (const w of known) if (!strings.has(w) && !engine.includes(`"${w}"`)) (bad++, console.log("not used:", w));
// Every example is in the list of the pages, under the name that its file has.
const list = readFileSync(src + "state/files.ts", "utf8");
const titled = (what) =>
  Object.fromEntries(
    [...list.match(new RegExp(`${what}: Record<string, string> = \\{([^}]*)\\}`))[1].matchAll(/"?([\w-]+)"?: "([^"]*)"/g)].map((m) => [m[1], m[2]]),
  );
const shown = titled("titles");
for (const [id, name] of Object.entries(titled("papers"))) ((shown[id] = name), (shown[`${id}-3d`] = `${name} 3D`), (shown[`${id}-moving`] = `${name} 3D+t`));
const maps = new URL("../../examples/", import.meta.url);
const there = readdirSync(maps).filter((f) => f.endsWith(".rrtmap"));
for (const f of there) {
  const name = JSON.parse(readFileSync(new URL(f, maps), "utf8")).name;
  if (shown[f.replace(".rrtmap", "")] !== name) (bad++, console.log("not in the list of maps under its name:", f, name));
}
if (Object.keys(shown).length !== there.length) (bad++, console.log("the list of maps has more than there are"));
console.log(bad ? `${bad} words are wrong` : `${known.size} words`);
process.exit(bad ? 1 : 0);
