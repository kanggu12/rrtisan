// Pictures of the map for a figure on paper, with the names of what is in them as letters.
import { add, paperOf, panels, type Note, type Panel, type Shot } from "../state/figures";
import { title } from "../pages/shared";
import { changing, clock, contest, layers, map, mode, planners, racers } from "../state/store";
import { gripped, near, type Touch } from "../state/study";
import { fixed, num, t } from "../words/words";
import { stage } from "./Canvas";
import type { Frame } from "./stage";

// One picture. `mark` says which contacts get their numbers.
async function take(f: Frame, mark: (i: number) => boolean, ringed = false): Promise<Shot> {
  const s = stage.get()!;
  const m = map.get();
  const { pictures, way, at } = await s.shot(f);
  const notes: Note[] = [];
  const put = (p: ArrayLike<number>, text: string, off?: number) => {
    const q = at(p);
    if (q) notes.push({ x: q[0], y: q[1], text, off });
  };
  put(m.start, t("Start"));
  put(m.goal, t("Goal"));
  const of = layers.get().touches ? gripped() : null;
  of?.touches.forEach((c, i) => mark(i) && put(c.at, String(i + 1), ringed ? 13 : undefined));
  const url = { dark: URL.createObjectURL(pictures.dark), light: URL.createObjectURL(pictures.light) };
  return { url, wide: f.wide, high: f.high, notes, way };
}

// How large a picture is laid out: a panel over all columns is as wide as two of the usual ones.
const WIDE = 360;
const SHARP = 6;
const frame = (wide: number, form: number): Frame => ({ wide, high: Math.round(wide * form), width: Math.min(4096, wide * SHARP) });
// What the window leaves free for the map has a form of its own.
const form = () => {
  const r = stage.get()!.clearing;
  return Math.min(1.4, Math.max(0.4, r.h / r.w));
};

// The map as it is seen now. The pictures of a race come one by one, each with the name of its planner.
export async function addMap() {
  const about = map.get().name || t("map");
  if (mode.get() === "compare" && contest.get().what === "race" && racers.get().length) {
    const list = planners.get();
    const out: Pick<Panel, "title" | "about" | "shot">[] = [];
    for (const [tile, r] of racers.get().entries())
      out.push({
        title: list.find((p) => p.id === r.planner)?.name ?? r.planner,
        about,
        shot: await take({ ...frame(WIDE, 0.8), tile, whole: true }, () => false),
      });
    return add(...out);
  }
  const k = mode.get() === "study" || mode.get() === "plan" ? near.get() : null;
  add({ title: k === null ? about : contactName(k), about, shot: await take(frame(WIDE, form()), (i) => k === null || i === k, k !== null) });
}

function contactName(k: number): string {
  const g = gripped();
  const c = g?.touches[k];
  if (!g || !c) return "";
  const at = changing(g.map) ? `${fixed(c.at[3], 1)} s` : num(c.at[3], 3);
  return `${t("Contact {0}: {1}", k + 1, title(g.map.obstacles[c.obstacle]!, c.obstacle))}, ${at}`;
}

// The whole path, and close-ups of the contacts at which it bends most, each at the time at which it is there.
export async function addContacts(most = 4) {
  const s = stage.get();
  const g = gripped();
  if (!s || !g?.touches.length) return;
  const about = map.get().name || t("map");
  const picks = [...g.touches.keys()]
    .sort((a, b) => g.touches[b]!.jump - g.touches[a]!.jump)
    .slice(0, most)
    .sort((a, b) => a - b);
  const columns = Math.max(1, picks.length);
  // The numbers of the close-ups are those of the picture over them.
  const out: (Pick<Panel, "title" | "about" | "shot"> & { span: number; tall?: number })[] = [];
  try {
    s.setContacts(g.touches);
    out.push({ title: about, about, span: columns, tall: undefined, shot: await take({ ...frame(WIDE * 2, 0.5), path: true }, () => true) });
    for (const k of picks) {
      const c = g.touches[k]!;
      if (changing(g.map)) s.setClock(c.at[3]);
      s.setContacts(g.touches, k);
      out.push({
        title: contactName(k),
        about,
        span: 1,
        tall: undefined,
        shot: await take({ ...frame(240, 0.9), near: { at: c.at, wide: Math.min(room(g.map, c), whole(g.map) / 9) } }, (i) => i === k, true),
      });
    }
  } finally {
    s.setClock(clock.get());
    s.setContacts(layers.get().touches ? g.touches : [], near.get());
  }
  if (!panels.get().length) paperOf.set({ ...paperOf.get(), columns });
  add(...out);
}

// How much of the map around a contact a close-up shows: as much as the edge and the vehicle need.
const whole = (m: { area: [number[], number[]] }) => Math.hypot(...[0, 1, 2].map((i) => (m.area[1][i] ?? 0) - (m.area[0][i] ?? 0)));
export function room(m: { area: [number[], number[]] }, c: Touch): number {
  const all = whole(m);
  const edge = Math.hypot(...[0, 1, 2].map((i) => c.line[1][i]! - c.line[0][i]!));
  return Math.min(all / 3, Math.max(all / 14, edge * 3));
}
