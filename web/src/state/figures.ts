// The figure that is being put together from charts and pictures of the map, and how it is set on paper.
import type { ReactNode } from "react";
import { cell, kept } from "./cell";
import type { Letters } from "../parts/paper";

// Words beside places in a picture, as shares of its width and height.
// `off` is how many pixels a mark around the place takes.
export type Note = { x: number; y: number; text: string; off?: number };
// The colors of a figure: those of the program in the dark, or dark lines on white.
export type Tone = "dark" | "light";
// A picture of the map, in dots, with its words as letters. It is taken in both sets of colors.
export type Shot = { url: Record<Tone, string>; wide: number; high: number; notes: Note[]; way: [number, number][] };
export type Panel = {
  id: number;
  title: string;
  // What it is about, such as the name of the map.
  about: string;
  // A chart is kept as what draws it: it is laid out anew for every width and every size of the letters.
  body?: ReactNode;
  shot?: Shot;
  // Over how many columns it goes, and how high it is on paper, in millimeters. A picture without a height keeps its form.
  span: number;
  tall?: number;
  // Whether its height can be chosen: some charts are as high as their rows need.
  grows?: boolean;
};

export const panels = cell<Panel[]>([]);
// The panel whose settings are open.
export const chosenPanel = cell<number | null>(null);
export const composing = cell(false);
export const paperOf = kept<{
  // The width on paper in millimeters.
  mm: number;
  columns: number;
  // A figure is for paper, so it is on white whatever the pages look like, until the other one is chosen.
  tone: Tone;
  letters: Letters;
  // The size of the letters in points.
  pt: number;
  // Whether the panels are called (a), (b) and so on.
  marks: boolean;
  titles: "below" | "above" | "none";
  // Whether the names of curves stand at them where there is room, in place of a key.
  named: boolean;
  dpi: number;
}>("figure", { mm: 175, columns: 2, tone: "light", letters: "sans", pt: 8, marks: true, titles: "below", named: false, dpi: 600 });

// Charts are equally high at first, so that a row of them is even. A picture of the map keeps its form: cut at two sides it would lose
// its start or its goal.
const HIGH = 52;
let last = 0;
export function add(...all: (Pick<Panel, "title" | "about"> & Partial<Panel>)[]) {
  panels.set([...panels.get(), ...all.map((p) => ({ span: 1, tall: p.shot ? undefined : HIGH, ...p, id: ++last }))]);
  chosenPanel.set(null);
  composing.set(true);
}
export const alter = (id: number, x: Partial<Panel>) => panels.set(panels.get().map((p) => (p.id === id ? { ...p, ...x } : p)));
export function take(id: number) {
  const p = panels.get().find((q) => q.id === id);
  if (p?.shot) Object.values(p.shot.url).forEach((u) => URL.revokeObjectURL(u));
  panels.set(panels.get().filter((q) => q.id !== id));
  if (chosenPanel.get() === id) chosenPanel.set(null);
}
export function shift(id: number, by: -1 | 1) {
  const all = [...panels.get()];
  const i = all.findIndex((p) => p.id === id);
  const j = i + by;
  if (i < 0 || j < 0 || j >= all.length) return;
  [all[i], all[j]] = [all[j]!, all[i]!];
  panels.set(all);
}
