// Every link and picture of the Markdown files that leads into the repository leads to something, headings included.
//   node scripts/docs/links.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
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
console.log(bad ? `${bad} links lead nowhere` : `${seen} links`);
process.exit(bad ? 1 : 0);
