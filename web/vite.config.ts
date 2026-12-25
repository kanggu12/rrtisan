import { readFileSync } from "node:fs";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwind from "@tailwindcss/vite";

// One number for the whole project, from the workspace.
const version = /^version = "(.*)"/m.exec(readFileSync(new URL("../Cargo.toml", import.meta.url), "utf8"))?.[1] ?? "0";

export default defineConfig({
  define: { __VERSION__: JSON.stringify(version) },
  // Relative addresses: the same build runs from the program and from a folder of a web site.
  base: "./",
  plugins: [react(), tailwind()],
  // The API of a program that runs beside the development server.
  server: { proxy: { "/api": { target: "http://localhost:8797", headers: { Origin: "http://localhost:8797", Host: "localhost:8797" } } } },
  worker: { format: "es" },
  build: { target: "es2023", chunkSizeWarningLimit: 900 },
});
