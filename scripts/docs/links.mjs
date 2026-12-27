// Every link and picture of the Markdown files that leads into the repository leads to something, headings included, and so
// does what the drawings of the documents are made of.
//   node scripts/docs/links.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const files = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "*.md"], { cwd: root, encoding: "utf8" }).trim().split("\n");
const text = (f) => readFileSync(join(root, f), "utf8");
// What GitHub makes of a heading.
const anchors = (f) =>
  new Set(
    [...text(f).matchAll(/^#+ (.*)$/gm)].map((m) =>
      m[1]
        .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
        .toLowerCase()
        .replace(/[^\p{L}\p{N}\s_-]/gu, "")
        .replaceAll(" ", "-"),
    ),
  );
let bad = 0;
let seen = 0;
for (const f of files) {
  const plain = text(f)
    .replace(/^```[\s\S]*?^```/gm, "")
    .replace(/`[^`\n]*`/g, "");
  const to = [...plain.matchAll(/\]\(([^)\s]+)\)/g), ...plain.matchAll(/(?:src|srcset|href)="([^"]+)"/g)].map((m) => m[1]);
  for (const l of to) {
    if (/^[a-z]+:/.test(l)) continue;
    seen++;
    const [path, anchor] = l.split("#");
    const at = path ? normalize(join(dirname(f), path)) : f;
    if (!existsSync(join(root, at))) (bad++, console.log(`${f}: ${l} is not there`));
    else if (anchor && statSync(join(root, at)).isFile() && !anchors(at).has(anchor)) (bad++, console.log(`${f}: ${l} has no such heading`));
  }
}
// The headings of the changelog are links by their names: each needs its line at the end, and what is not released yet begins at the
// newest release.
const log = text("CHANGELOG.md");
const names = [...log.matchAll(/^## \[([^\]]+)\]/gm)].map((m) => m[1]);
const newest = names.find((n) => /^\d/.test(n));
for (const n of names) if (!log.includes(`\n[${n}]: https://`)) (bad++, console.log(`CHANGELOG.md: [${n}] has no address`));
if (!log.includes(`/compare/v${newest}...HEAD`)) (bad++, console.log(`CHANGELOG.md: [Unreleased] does not begin at ${newest}`));
// The drawings of the documents: without its letters or its background one is still a picture, and nobody would be told.
const drawings = "scripts/docs/figures";
for (const f of readdirSync(join(root, drawings)))
  for (const [, l] of text(`${drawings}/${f}`).matchAll(/(?:(?:src|href)="|url\(")([^":#]+)"/g)) {
    seen++;
    const at = normalize(join(drawings, l));
    // What npm brings is not there everywhere, but its place is known.
    if (!(at.startsWith("web/node_modules/") || existsSync(join(root, at)))) (bad++, console.log(`${drawings}/${f}: ${l} is not there`));
  }
console.log(bad ? `${bad} links lead nowhere` : `${seen} links`);
process.exit(bad ? 1 : 0);
