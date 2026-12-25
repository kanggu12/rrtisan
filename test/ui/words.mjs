// Every English word of the page has its Korean, and no Korean is left without its English.
import { readFileSync, readdirSync } from "node:fs";

const src = new URL("../../web/src/", import.meta.url).pathname;
const files = readdirSync(src, { recursive: true }).filter((f) => /\.tsx?$/.test(f) && f !== "ko.ts");
const code = files.map((f) => readFileSync(src + f, "utf8")).join("\n");
const ko = readFileSync(`${src}ko.ts`, "utf8").split("export const faults")[0];
const known = new Set([...ko.matchAll(/^  ("(?:[^"\\]|\\.)*"):/gm)].map((m) => JSON.parse(m[1])));
const used = new Set([...code.matchAll(/\bt\(\s*("(?:[^"\\]|\\.)*")/g)].map((m) => JSON.parse(m[1])));
// Words that are looked up through a variable stand somewhere in the code as a string.
const strings = new Set([...code.matchAll(/"(?:[^"\\\n]|\\.)*"/g)].map((m) => JSON.parse(m[0])));
const engine = readFileSync(new URL("../../crates/engine/src/planner/mod.rs", import.meta.url), "utf8");
let bad = 0;
for (const w of used) if (!known.has(w)) (bad++, console.log("no Korean:", w));
for (const m of engine.matchAll(/idea: "([^"]*)"/g)) if (!known.has(m[1])) (bad++, console.log("no Korean:", m[1]));
for (const w of known) if (!strings.has(w) && !engine.includes(`"${w}"`)) (bad++, console.log("not used:", w));
console.log(bad ? `${bad} words are wrong` : `${known.size} words`);
process.exit(bad ? 1 : 0);
