import { readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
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

// Scripts and styles are kept packed: the program is smaller for it, and sends them to the browser as they are.
const pack: Plugin = {
  name: "pack",
  apply: "build",
  writeBundle({ dir }, files) {
    for (const f of Object.keys(files).filter((f) => /\.(js|css)$/.test(f))) {
      writeFileSync(`${dir}/${f}.gz`, gzipSync(readFileSync(`${dir}/${f}`), { level: 9 }));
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
