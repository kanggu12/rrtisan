// Writes docs/THIRD_PARTY_NOTICES.md: everything that the program and its pages are built from, with the licenses.
//   node scripts/docs/notices.mjs        after `npm ci` in web
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const cargo = (...a) => execFileSync("cargo", a, { cwd: join(root, "crates"), encoding: "utf8", maxBuffer: 1 << 28 });

// ---- crates: what is linked into the program on any system, without tools of the build
const systems = ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "x86_64-apple-darwin", "aarch64-apple-darwin", "x86_64-pc-windows-msvc"];
const list = new Set(
  systems.flatMap((s) => cargo("tree", "--locked", "-p", "rrtisan", "-e", "normal", "--target", s, "--prefix", "none", "-f", "{p}").split("\n")),
);
const names = new Set([...list].map((l) => l.trim().split(" ").slice(0, 2).join(" ")));
const crates = JSON.parse(cargo("metadata", "--format-version", "1", "--locked"))
  .packages.filter((p) => p.source && names.has(`${p.name} v${p.version}`))
  .map((p) => ({
    name: p.name,
    version: p.version,
    license: p.license,
    authors: p.authors,
    from: `https://crates.io/crates/${p.name}`,
    dir: dirname(p.manifest_path),
  }));

// ---- packages: what the pages have in them, with what these need themselves
const web = join(root, "web");
const lock = JSON.parse(readFileSync(join(web, "package-lock.json"), "utf8")).packages;
const seen = new Set();
// Tailwind is a tool of the build, but its base styles are in the pages.
const open = [...Object.keys(lock[""].dependencies), "tailwindcss"];
while (open.length) {
  const n = open.pop();
  if (seen.has(n)) continue;
  seen.add(n);
  open.push(...Object.keys(lock[`node_modules/${n}`].dependencies ?? {}));
}
const packages = [...seen].map((name) => {
  const p = lock[`node_modules/${name}`];
  return { name, version: p.version, license: p.license, from: `https://www.npmjs.com/package/${name}`, dir: join(web, "node_modules", name) };
});

// ---- the texts, each of them once
const texts = new Map();
const by = (p) => `Copyright (c) ${p.authors?.length ? p.authors.map((a) => a.replace(/ *<.*>/, "")).join(", ") : `the authors of ${p.name}`}`;
const plain = readFileSync(join(root, "LICENSE"), "utf8").split("\n\n").slice(2).join("\n\n");
for (const p of [...crates, ...packages]) {
  const found = (d) =>
    (existsSync(d) ? readdirSync(d).filter((f) => /^(licen[cs]e|copying|notice|unlicense)/i.test(f) && !/\.(html|rs)$/i.test(f)) : []).map((f) => join(d, f));
  // Pretendard keeps its text beside the fonts, and libmimalloc-sys that of the library in C beside its source.
  const files = [p.dir, join(p.dir, "dist"), join(p.dir, "mimalloc")].map(found).find((v) => v.length) ?? [];
  // With a choice of licenses the MIT one is taken, and its text is the one to show.
  const mit = files.filter((f) => /mit[^/\\]*$/i.test(f));
  const use = /\bMIT\b/.test(p.license) && mit.length ? mit : files;
  // Some crates come without a file. The text of their license is here then under another one.
  const all = use.length
    ? use.map((f) => readFileSync(f, "utf8"))
    : [
        /\bMIT\b/.test(p.license)
          ? `${by(p)}\n\n${plain}`
          : `${by(p)}\nLicensed under the Apache License, Version 2.0. Its text is in this file under nalgebra.`,
      ];
  for (const t of all) {
    const text = t
      .replaceAll("\r", "")
      .replace(/[ \t]+$/gm, "")
      .trim();
    if (!texts.has(text)) texts.set(text, []);
    texts.get(text).push(p.name);
  }
}

// What comes with the compiler: its own library, and that of C in the files for Linux.
texts.set(`Copyright (c) The Rust Project Developers\n\n${plain}`, ["The Rust standard library"]);
texts.set(`Copyright (c) 2005-2020 Rich Felker, et al.\n\n${plain}`, ["musl libc"]);

const order = (a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0);
const table = (v) =>
  [
    "| Component | Version | License | Source |",
    "|:---|:---:|:---:|:---|",
    ...v.sort(order).map((p) => `| \`${p.name}\` | ${p.version} | ${p.license} | ${p.from} |`),
  ].join("\n");
const md = `# Third-party notices

rrtisan's own code is under the MIT License. The program is built from the Rust standard library (MIT or Apache-2.0) and the
crates below, and in the files for Linux also from [musl libc](https://musl.libc.org) (MIT). Its pages are built from the
packages below, the fonts Pretendard and JetBrains Mono among them. Their licenses follow. The Rust project lists the
sources of its library at https://github.com/rust-lang/rust/blob/main/COPYRIGHT. \`make notices\` writes this file from what
a release is built from.

The equations of the simulated vehicle are those of RotorPy, written anew. No code of it is in rrtisan.

## In the program

${table(crates)}

## In the pages

${table(packages)}

## Licenses

${[...texts].map(([t, who]) => `### ${who.sort().join(", ")}\n\n\`\`\`text\n${t}\n\`\`\``).join("\n\n")}
`;
const out = join(root, "docs/THIRD_PARTY_NOTICES.md");
if (!existsSync(dirname(out))) throw new Error("no docs folder");
writeFileSync(out, md);
console.log(`${crates.length} crates and ${packages.length} packages, ${texts.size} texts`);
