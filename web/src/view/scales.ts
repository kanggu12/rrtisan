// What an instrument shows beside its picture: rulers along the map with the place of the pointer, the names and places
// of the start and the goal, the speed and the height at the vehicle, the directions of the axes and the size of the map.
// It is drawn on a sheet of its own over the picture, so it is never in a picture that is saved.
import type { Map } from "../engine/types";
import { lang, num, swift, t } from "../words/words";
import type { Stage } from "./stage";

type At = [number, number];
// A box in the window: left, top, right, bottom.
type Room = [number, number, number, number];
const meet = (a: Room, b: Room) => a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];

// Whether a line comes into a box: what is left of it when each side cuts off its outer part.
function crosses(p: At, q: At, b: Room): boolean {
  let [from, to] = [0, 1];
  for (const d of [0, 1] as const) {
    const by = q[d] - p[d];
    const [u, v] = [b[d] - p[d], b[(d + 2) as 2 | 3] - p[d]];
    if (Math.abs(by) < 1e-9) {
      if (u > 0 || v < 0) return false;
    } else {
      from = Math.max(from, Math.min(u / by, v / by));
      to = Math.min(to, Math.max(u / by, v / by));
    }
  }
  return from <= to;
}

// The font of the numbers; the names are in that of the page.
const MONO = '10.5px "JetBrains Mono", monospace';
const SANS = '600 11.5px "Pretendard Variable", Pretendard, system-ui, sans-serif';

// A step of 1, 2 or 5 times a power of ten that is at least so long, and into how many parts it falls.
export function step(least: number): [number, number] {
  const k = 10 ** Math.floor(Math.log10(least));
  const m = [1, 2, 5, 10].find((x) => x * k >= least * (1 - 1e-9))!;
  return [m * k, m === 2 ? 4 : 5];
}

// Whether a place lies in the hull of others.
function within(p: At, all: At[]): boolean {
  // It does unless some line through it has all others at one side: then their directions leave a gap of half a turn.
  const a = all.map((q) => Math.atan2(q[1] - p[1], q[0] - p[0])).sort((x, y) => x - y);
  return a.every((x, i) => (i + 1 < a.length ? a[i + 1]! - x : a[0]! + 2 * Math.PI - x) < Math.PI);
}

// Tells where the pointer is while it is over the map, also over a handle that lies on it, and nothing elsewhere.
export function hovers(f: (at: At | null) => void): () => void {
  const tell = (e: PointerEvent) => {
    const on = e.pointerType !== "touch" && e.target instanceof Element && (e.target instanceof HTMLCanvasElement || e.target.closest("[data-over-map]"));
    f(on ? [e.clientX, e.clientY] : null);
  };
  const gone = () => f(null);
  addEventListener("pointermove", tell);
  document.documentElement.addEventListener("pointerleave", gone);
  return () => {
    removeEventListener("pointermove", tell);
    document.documentElement.removeEventListener("pointerleave", gone);
  };
}

// Where words stand at the moment, for what else is written over the map.
let written: Room[] = [];
export const clear = (r: Room) => !written.some((w) => meet(w, r));

export class Scales {
  // All that is written at the moment, for the tests.
  words: string[] = [];
  readonly sheet = document.createElement("canvas");
  private pen = this.sheet.getContext("2d")!;
  private on = true;
  private hand: At | null = null;
  // Where words stand already.
  private taken: Room[] = [];
  private ink = { line: "", dim: "", ink: "", desk: "", gold: "" };
  private off: (() => void)[] = [];

  constructor(
    private host: HTMLElement,
    private stage: Stage,
    private map: () => Map,
  ) {
    this.sheet.style.cssText = "position:absolute;inset:0;width:100%;height:100%;pointer-events:none";
    this.sheet.setAttribute("aria-hidden", "true");
    host.append(this.sheet);
    const draw = () => this.draw();
    stage.drawn.add(draw);
    // The letters may come after the first picture.
    void document.fonts?.load(MONO).then(draw, draw);
    this.off = [
      () => stage.drawn.delete(draw),
      hovers((at) => {
        if (!at && !this.hand) return;
        this.hand = at;
        draw();
      }),
      lang.on(draw),
    ];
    this.theme();
  }

  end() {
    this.off.forEach((f) => f());
    this.sheet.remove();
  }

  show(on: boolean) {
    if (on === this.on) return;
    this.on = on;
    this.draw();
  }

  // The colors are those of the page.
  theme() {
    const s = getComputedStyle(document.documentElement);
    const c = (n: string) => s.getPropertyValue(n).trim();
    this.ink = { line: c("--ink-3"), dim: c("--ink-3"), ink: c("--ink"), desk: c("--desk"), gold: c("--gold-ink") };
    this.draw();
  }

  private write(s: string, x: number, y: number, color: string, side: CanvasTextAlign = "left", font = MONO) {
    const g = this.pen;
    g.font = font;
    g.textAlign = side;
    g.textBaseline = "middle";
    // A rim in the color of the ground keeps the letters apart from what is under them.
    g.globalAlpha = 0.8;
    g.strokeStyle = this.ink.desk;
    g.lineWidth = 3.5;
    g.lineJoin = "round";
    g.strokeText(s, x, y);
    g.globalAlpha = 1;
    g.fillStyle = color;
    g.fillText(s, x, y);
    this.words.push(s);
    const wide = g.measureText(s).width;
    const from = x - (side === "right" ? wide : side === "center" ? wide / 2 : 0);
    written.push([from, y - 7, from + wide, y + 7]);
  }

  // A plate under words that lie on the picture itself.
  private plate(r: Room) {
    this.pen.globalAlpha = 0.66;
    this.pen.fillStyle = this.ink.desk;
    this.pen.fillRect(r[0], r[1], r[2] - r[0], r[3] - r[1]);
    this.pen.globalAlpha = 1;
  }

  private line(alpha: number, ...p: At[]) {
    const g = this.pen;
    g.globalAlpha = alpha;
    g.strokeStyle = this.ink.line;
    g.lineWidth = 1;
    g.beginPath();
    p.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
    g.stroke();
    g.globalAlpha = 1;
  }

  draw() {
    const [s, m, g] = [this.stage, this.map(), this.pen];
    const dpr = devicePixelRatio || 1;
    const [w, h] = [this.host.clientWidth, this.host.clientHeight];
    if (this.sheet.width !== Math.round(w * dpr) || this.sheet.height !== Math.round(h * dpr)) {
      this.sheet.width = Math.round(w * dpr);
      this.sheet.height = Math.round(h * dpr);
    }
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, h);
    this.words = [];
    this.taken = [];
    written = [];
    // The pictures of a race are too small for it, and a hidden map has no scale.
    if (!this.on || !s.whole || !s.visible) return;
    if (!s.chasing) {
      this.ends(m);
      if (s.free) this.edges(m);
      else this.rulers(m);
      this.datum(m);
    }
    this.vehicle(m);
  }

  // ---- from above: rulers at the left and under the map, or at the edge of the view where the map goes beyond it

  private rulers(m: Map) {
    const [s, a] = [this.stage, this.stage.clearing];
    const [lo, hi] = m.area;
    const [l, b] = s.project([lo[0]!, lo[1]!, 0]);
    const [r, top] = s.project([hi[0]!, hi[1]!, 0]);
    const px = (r - l) / (hi[0]! - lo[0]!);
    const [big, parts] = step(64 / px);
    const digits = Math.max(0, -Math.floor(Math.log10(big)));
    const y = Math.round(Math.min(b, a.y + a.h - 24)) + 0.5;
    const x = Math.round(Math.max(l, a.x + 38)) - 0.5;
    const hand = this.hand && s.onGround(...this.hand);
    const over = hand && this.hand![0] > a.x && this.hand![0] < a.x + a.w && [0, 1].every((d) => hand[d]! >= lo[d]! && hand[d]! <= hi[d]!) ? this.hand : null;
    // Where the ruler has left the edge of the map it needs a line of its own.
    if (y < b - 1) this.line(0.45, [Math.max(l, a.x), y], [Math.min(r, a.x + a.w), y]);
    if (x > l + 1) this.line(0.45, [x, Math.max(top, a.y)], [x, Math.min(b, y)]);
    const small = big / parts;
    const run = (d: 0 | 1) => {
      const from = Math.ceil(lo[d]! / small - 1e-6);
      const to = Math.floor(hi[d]! / small + 1e-6);
      // A map that is seen from very near has its ticks only where they are to be seen.
      const [p, q] = d ? [s.onGround(0, a.y + a.h)[1], s.onGround(0, a.y)[1]] : [s.onGround(a.x, 0)[0], s.onGround(a.x + a.w, 0)[0]];
      for (let i = Math.max(from, Math.floor(p / small)); i <= Math.min(to, Math.ceil(q / small)); i++) {
        const v = i * small;
        const whole = i % parts === 0;
        const at = d ? b - (v - lo[1]!) * px : l + (v - lo[0]!) * px;
        if (d ? at < a.y || at > y + 1 : at < x - 1 || at > a.x + a.w) continue;
        const k = Math.round(at) + 0.5;
        const long = whole ? 7 : 3.5;
        if (d) this.line(whole ? 0.75 : 0.4, [x, k], [x - long, k]);
        else this.line(whole ? 0.75 : 0.4, [k, y], [k, y + long]);
        // The place of the pointer takes the room of the numbers beside it.
        if (!whole || (over && Math.abs(over[d] - at) < (d ? 13 : 30))) continue;
        if (d) this.write(v.toFixed(digits), x - 11, k, this.ink.dim, "right");
        else this.write(v.toFixed(digits), k, y + 15, this.ink.dim, "center");
      }
    };
    run(0);
    run(1);
    if (!over) return;
    // A mark on each ruler, and what it reads there: to a tenth of the smallest part.
    const g = this.pen;
    const fine = Math.max(0, 1 - Math.floor(Math.log10(small) + 1e-9));
    const mark = (...p: At[]) => {
      g.fillStyle = this.ink.ink;
      g.beginPath();
      p.forEach(([u, v]) => g.lineTo(u, v));
      g.fill();
    };
    if (over[0] > x) {
      mark([over[0], y + 1], [over[0] - 4, y + 8], [over[0] + 4, y + 8]);
      this.write(hand![0].toFixed(fine), over[0], y + 15, this.ink.ink, "center");
    }
    if (over[1] < y) {
      mark([x - 1, over[1]], [x - 8, over[1] - 4], [x - 8, over[1] + 4]);
      this.write(hand![1].toFixed(fine), x - 11, over[1], this.ink.ink, "right");
    }
  }

  // ---- in perspective: ticks along the edges of the ground that are nearest, and up the corner at the left

  private edges(m: Map) {
    const s = this.stage;
    const [lo, hi] = m.area;
    const eye = s.from;
    const flat = m.dim === 2;
    // The marks of a flat map lie a little over its ground.
    const z = flat ? -s.deck : lo[2]!;
    const ends = [...this.taken];
    // The edges that lie toward the camera, and away from the map.
    const near = [0, 1].map((d) => (eye[d]! < (lo[d]! + hi[d]!) / 2 ? lo[d]! : hi[d]!)) as At;
    const out = [0, 1].map((d) => (near[d] === lo[d]! ? -1 : 1)) as At;
    const run = (d: number, at: (v: number) => number[], away: (p: number[], px: number) => number[] | At) => {
      const [p, q] = [s.seen(at(lo[d]!)), s.seen(at(hi[d]!))];
      if (!p || !q) return;
      const px = Math.hypot(p[0] - q[0], p[1] - q[1]) / (hi[d]! - lo[d]!);
      // An edge that points at the camera has no room for a scale.
      if (px * (hi[d]! - lo[d]!) < 40) return;
      const [big, parts] = step((d === 2 ? 34 : 46) / px);
      const digits = Math.max(0, -Math.floor(Math.log10(big)));
      const small = big / parts;
      for (let i = Math.ceil(lo[d]! / small - 1e-6); i <= hi[d]! / small + 1e-6; i++) {
        const v = i * small;
        const whole = i % parts === 0;
        const foot = at(v);
        const a = s.seen(foot);
        if (!a) continue;
        const per = s.scale(foot);
        const to = (l: number): At | null => {
          const x = away(foot, l / per);
          return x.length === 2 ? [a[0] + x[0]! * l, a[1] + x[1]! * l] : s.seen(x);
        };
        const [end, word] = [to(whole ? 9 : 4.5), to(24)];
        if (!end || !word) continue;
        if ((whole || px * small > 4) && !ends.some((r) => crosses(a, end, r))) this.line(whole ? 0.75 : 0.4, a, end);
        if (!whole) continue;
        const says = v.toFixed(digits);
        const box: Room = [word[0] - says.length * 3.3 - 3, word[1] - 7, word[0] + says.length * 3.3 + 3, word[1] + 7];
        if (this.taken.some((r) => meet(r, box))) continue;
        this.taken.push(box);
        this.write(says, word[0], word[1], this.ink.dim, "center");
      }
    };
    run(
      0,
      (v) => [v, near[1], z],
      (p, l) => [p[0]!, p[1]! + out[1] * l, z],
    );
    run(
      1,
      (v) => [near[0], v, z],
      (p, l) => [p[0]! + out[0] * l, p[1]!, z],
    );
    if (flat) return;
    // Of the two corners at the sides, the one that is further left.
    const sides = [
      [near[0], lo[1]! + hi[1]! - near[1]],
      [lo[0]! + hi[0]! - near[0], near[1]],
    ].map((c) => ({ c, at: s.seen([...c, z]) }));
    const left = sides.filter((x) => x.at).sort((a, b) => a.at![0] - b.at![0])[0];
    if (left)
      run(
        2,
        (v) => [...left.c, v],
        () => [-1, 0],
      );
  }

  // ---- the start and the goal

  private ends(m: Map) {
    const [s, a] = [this.stage, this.stage.clearing];
    const [lo, hi] = m.area;
    // Beside a wide result the picture is small, and has room for the names alone.
    const brief = a.w < 420;
    const at = [m.start, m.goal].map((p) => s.seen([p[0]!, p[1]!, p[2] ?? 0]));
    const way = s.course;
    // Seen from above the words stay inside the map, and otherwise in the free part of the window.
    const [p, q] = [s.project([lo[0]!, lo[1]!, 0]), s.project([hi[0]!, hi[1]!, 0])];
    const all: Room = s.free
      ? [a.x + 4, a.y + 4, a.x + a.w - 4, a.y + a.h - 4]
      : [Math.max(a.x, p[0]) + 3, Math.max(a.y, q[1]) + 3, Math.min(a.x + a.w, q[0]) - 3, Math.min(a.y + a.h, p[1]) - 3];
    at.forEach((p, i) => {
      const o = at[1 - i];
      if (!p || p[0] < a.x || p[0] > a.x + a.w || p[1] < a.y || p[1] > a.y + a.h) return;
      const place = (i ? m.goal : m.start).slice(0, m.dim).map((v) => num(v, 4));
      const name = i ? t("Goal") : t("Start");
      const text = place.join("  ");
      this.pen.font = MONO;
      const wide = Math.max(32, brief ? 0 : this.pen.measureText(text).width);
      // Away from the other end first, and over the point rather than under it.
      const out = o && o[0] < p[0] ? 1 : -1;
      const spots = [
        [out, -1],
        [out, 1],
        [-out, -1],
        [-out, 1],
      ].map(([side, up]) => {
        const [x, y] = [p[0] + side! * 10, p[1] + up! * 10];
        const [u, v] = [x + side! * 12, y + up! * 12];
        const from = u + side! * 12;
        const box: Room = [Math.min(from, from + side! * wide) - 2, v - 13, Math.max(from, from + side! * wide) + 2, v + (brief ? 2 : 14)];
        // What is worse to lie on: the border, then the words of the other end, then the path.
        const bad =
          (box[0] < all[0] || box[1] < all[1] || box[2] > all[2] || box[3] > all[3] ? 4 : 0) +
          (this.taken.some((r) => meet(r, box)) ? 2 : 0) +
          (way.some((w, k) => k > 0 && crosses(way[k - 1]!, w, box)) ? 1 : 0);
        return { side: side!, x, y, u, v, from, box, bad };
      });
      const c = spots.reduce((a, b) => (b.bad < a.bad ? b : a));
      if (c.bad >= 4) return;
      this.taken.push(c.box);
      this.plate(c.box);
      this.line(0.8, [c.x, c.y], [c.u, c.v], [c.u + c.side * 8, c.v]);
      const align = c.side > 0 ? "left" : "right";
      this.write(name, c.from, c.v - 6, this.ink.ink, align, SANS);
      if (!brief) this.write(text, c.from, c.v + 8, this.ink.dim, align);
    });
  }

  // ---- the vehicle: how fast it is, and how high

  private vehicle(m: Map) {
    const s = this.stage;
    const c = s.vehicle;
    if (!c) return;
    const p = s.seen(c.at);
    if (!p) return;
    // At the ends of the way its words would lie on those of the start and the goal.
    const ends = s.chasing ? [] : [m.start, m.goal].map((q) => s.seen([q[0]!, q[1]!, q[2] ?? 0]));
    const r = c.px + 5;
    if (ends.some((q) => q && Math.hypot(q[0] - p[0], q[1] - p[1]) < r + 14)) return;
    const [x, y] = [p[0] + r * 0.8, p[1] + r * 0.7];
    this.line(0.8, [x, y], [x + 10, y + 10], [x + 18, y + 10]);
    const rows = m.dim === 3 ? [swift(c.speed, 3), `${(c.at[2]! - m.area[0][2]!).toFixed(1)} m`] : [swift(c.speed, 2)];
    this.pen.font = MONO;
    const wide = Math.max(...rows.map((w) => this.pen.measureText(w).width));
    this.plate([x + 18, y + 1, x + 26 + wide, y + 5 + rows.length * 14]);
    rows.forEach((w, i) => this.write(w, x + 22, y + 10 + i * 14, i ? this.ink.dim : this.ink.ink));
  }

  // ---- the axes and the size of the map, in the lower left corner

  private datum(m: Map) {
    const [s, a, g] = [this.stage, this.stage.clearing, this.pen];
    const [lo, hi] = m.area;
    const size = [0, 1, 2].slice(0, m.dim).map((d) => num(hi[d]! - lo[d]!, 4));
    const moving = m.obstacles.filter((o) => o.motion).length;
    const rows = [
      `${size.join(" × ")}${m.dim === 3 ? " m" : ""}`,
      [m.obstacles.length === 1 ? t("1 obstacle") : t("{0} obstacles", m.obstacles.length), ...(moving ? [t("{0} moving", moving)] : [])].join(", "),
    ];
    g.font = MONO;
    const wide = Math.max(...rows.map((w) => g.measureText(w).width)) + (s.free ? 62 : 10);
    const [x, y] = [a.x + 4, a.y + a.h - 4];
    // It stays away where the map needs the corner.
    const z = m.dim === 3 ? [lo[2]!, hi[2]!] : [0];
    const map = z.flatMap((c) => [lo[0]!, hi[0]!].flatMap((u) => [lo[1]!, hi[1]!].map((v) => s.seen([u, v, c]))));
    if (map.some((p) => !p)) return;
    // The rulers and their numbers belong to the map as well.
    const box: At[] = [
      [x, y - 60],
      [x + wide + 30, y - 60],
      [x + wide + 30, y],
      [x, y],
    ];
    if (wide + 30 > a.w || box.some((p) => within(p, map as At[])) || (map as At[]).some((p) => p[0] < x + wide + 30 && p[1] > y - 88)) return;
    let from = x;
    if (s.free) {
      const [turn, tilt] = s.turned;
      const [ct, st, cs, ss] = [Math.cos(turn), Math.sin(turn), Math.cos(tilt), Math.sin(tilt)];
      const o: At = [x + 24, y - 18];
      const dirs: [string, number, number][] = [
        ["x", ct, cs * st],
        ["y", st, -cs * ct],
        ["z", 0, -ss],
      ];
      for (const [n, u, v] of dirs.slice(0, m.dim)) {
        // An axis that points at the camera is only a dot, and its letter would lie on the others.
        if (Math.hypot(u, v) < 0.25) continue;
        this.line(0.9, o, [o[0] + u * 17, o[1] + v * 17]);
        const l = Math.hypot(u, v);
        this.write(n, o[0] + u * 17 + (u / l) * 7, o[1] + v * 17 + (v / l) * 7, this.ink.dim, "center");
      }
      from = x + 56;
      // Over it the place of the pointer on the ground, which from above is read off the rulers.
      const p = this.hand && s.onGround(...this.hand);
      if (p && [0, 1].every((d) => p[d]! >= lo[d]! && p[d]! <= hi[d]!)) {
        const digits = Math.max(0, 3 - Math.floor(Math.log10(Math.max(...[0, 1].map((d) => hi[d]! - lo[d]!)))));
        this.write(["x", "y"].map((n, d) => `${n} ${p[d]!.toFixed(digits)}`).join("  "), from, y - 36, this.ink.ink);
      }
    }
    rows.forEach((w, i) =>
      this.write(w, from, y - 22 + i * 14, this.ink.dim, "left", i && lang.get() === "ko" ? SANS.replace("600 11.5px", "400 11px") : MONO),
    );
  }
}
