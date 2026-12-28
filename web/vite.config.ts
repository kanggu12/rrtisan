import { globSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwind from "@tailwindcss/vite";

// One number for the whole project, from the workspace.
const version = /^version = "(.*)"/m.exec(readFileSync(new URL("../crates/Cargo.toml", import.meta.url), "utf8"))?.[1] ?? "0";

// What the list of maps says about the examples. The maps themselves come from the program, which has them anyway.
const maps = new URL("../examples/", import.meta.url);
const examples = readdirSync(maps)
  .filter((f) => f.endsWith(".rrtmap"))
  .sort()
  .map((f) => {
    const m = JSON.parse(readFileSync(new URL(f, maps), "utf8")) as { dim: number; obstacles: { motion?: unknown }[] };
    return { id: f.replace(".rrtmap", ""), dim: m.dim, moving: m.obstacles.some((o) => o.motion) };
  });

// The Korean font comes in 92 files of some letters each. Those with a letter that the pages write stay. The others have syllables
// of which one in a thousand turns up in Korean text; in the name of a map they come from a font of the system.
const src = new URL("src/", import.meta.url);
const written = new Set(globSync("**/*.{ts,tsx}", { cwd: src }).flatMap((f) => [...readFileSync(new URL(f, src), "utf8")].map((c) => c.codePointAt(0)!)));
if (written.size < 500) throw new Error("the words of the pages were not found");
function fonts(css: string) {
  const gone: string[] = [];
  const faces = css.replace(/@font-face\s*\{[^}]*\}/g, (face) => {
    // Every browser that can show the pages reads the better one of the two formats.
    const one = face.replace(/,\s*url\((?:\.\/)?([^)]*\.woff)\)\s*format\("woff"\)/, (_, f: string) => (gone.push(f), ""));
    const range = /unicode-range:([^;}]*)/.exec(face)?.[1] ?? "";
    const has = range.split(",").some((r) => {
      const [a, b = a] = r
        .trim()
        .slice(2)
        .split("-")
        .map((x) => parseInt(x, 16));
      return [...written].some((c) => c >= a! && c <= b!);
    });
    if (has || !face.includes("Pretendard")) return one;
    gone.push(/url\((?:\.\/)?([^)]*)\)/.exec(face)![1]!);
    return "";
  });
  return { css: faces, gone };
}

// Scripts and styles are kept packed: the program is smaller for it, and sends them to the browser as they are.
const pack: Plugin = {
  name: "pack",
  apply: "build",
  writeBundle({ dir }, files) {
    for (const f of Object.keys(files).filter((f) => /\.(js|css)$/.test(f))) {
      let text = readFileSync(`${dir}/${f}`, "utf8");
      if (f.endsWith(".css")) {
        const { css, gone } = fonts(text);
        for (const g of gone) rmSync(`${dir}/assets/${g}`);
        text = css;
      }
      writeFileSync(`${dir}/${f}.gz`, gzipSync(text, { level: 9 }));
      rmSync(`${dir}/${f}`);
    }
  },
};

export default defineConfig({
  define: { __VERSION__: JSON.stringify(version), __EXAMPLES__: JSON.stringify(examples) },
  // Relative addresses, so that the pages also work below a path.
  base: "./",
  plugins: [react(), tailwind(), pack],
  // The API of a program that runs beside the development server.
  server: { proxy: { "/api": { target: "http://localhost:8797", ws: true, headers: { Origin: "http://localhost:8797", Host: "localhost:8797" } } } },
  build: { target: "es2023", chunkSizeWarningLimit: 1300 },
});
