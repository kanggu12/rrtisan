// Charts: one frame with axes, a line under the pointer and a box that says every value there. What is drawn in it
// is chosen by the question: curves for what develops, dots for two measures of the same runs, steps for shares.
import { apart, labels, least, most, reading, thin, ticks } from "../state/stats";
import { Copy, FileImage, FilePenLine, Images, ImageDown, PanelsTopLeft } from "lucide-react";
import { useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type PointerEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { copyPicture, save } from "../state/files";
import { add, composing, panels } from "../state/figures";
import { say, theme, use } from "../state/store";
import { fixed, t } from "../words/words";
import { Drop } from "./controls";
import { About, Named, Paper, figure, useInk } from "./paper";
import { dots } from "./press";
import { Swatch, dashes } from "./Swatch";

// ---- scales

// What an axis measures and in which unit. `say` writes the values in words of their own.
// A count has whole numbers only. `on` has the places that were measured, where not every whole number was.
export type Axis = { label: string; unit?: string; log?: boolean; whole?: boolean; on?: number[]; from?: number; to?: number; say?: (x: number) => string };

// Every whole number, or every second, fifth, tenth one where there is no room for all.
function wholes(lo: number, hi: number, most: number): number[] {
  const s = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000].find((k) => (hi - lo) / k <= most) ?? Math.ceil((hi - lo) / most);
  const from = Math.max(s, Math.ceil(lo / s) * s);
  return Array.from({ length: Math.max(0, Math.floor((hi - from) / s) + 1) }, (_, i) => from + i * s);
}

// Of the places that were measured, those that have room for their numbers.
const roomy = (on: number[], x: Scale) => on.reduce<number[]>((all, v) => (all.length && x(v) - x(all.at(-1)!) < 20 ? all : [...all, v]), []);

const titled = (a: Axis) => (a.label && a.unit ? `${a.label} (${a.unit})` : a.label || a.unit || "");
const united = (s: string, unit?: string) => (!unit ? s : unit === "°" ? `${s}°` : `${s} ${unit}`);
const said_ = (a: Axis, v: number[]) => (a.say ? v.map(a.say) : labels(v, a.log));
const read = (a: Axis, s: Scale, v: number) => united(a.say ? a.say(v) : reading(v, s.lo, s.hi, a.log), a.unit);

export type Scale = { (x: number): number; back: (y: number) => number; lo: number; hi: number };
export function scale(lo: number, hi: number, a: number, b: number, log = false): Scale {
  const f = log ? (x: number) => Math.log10(Math.max(x, 1e-12)) : (x: number) => x;
  const [l, h] = [f(lo), f(hi)];
  const s = ((x: number) => a + (h > l ? (f(x) - l) / (h - l) : 0.5) * (b - a)) as Scale;
  s.back = (y) => (log ? 10 ** (l + ((y - a) / (b - a)) * (h - l)) : l + ((y - a) / (b - a)) * (h - l));
  [s.lo, s.hi] = [lo, hi];
  return s;
}

export function domain(v: number[], a: Axis, pad = 0.06): [number, number] {
  const f = v.filter((x) => Number.isFinite(x) && (!a.log || x > 0));
  let [lo, hi] = f.length ? [least(f), most(f)] : [a.log ? 0.1 : 0, 1];
  if (a.log) [lo, hi] = [lo / 1.15, hi * 1.15];
  else if (apart(lo, hi)) [lo, hi] = [lo - (hi - lo) * pad, hi + (hi - lo) * pad];
  else [lo, hi] = [lo - Math.abs(lo) * 0.05 - 1e-9, hi + Math.abs(hi) * 0.05 + 1e-9];
  return [a.from ?? lo, a.to ?? hi];
}

export function useWidth(): [React.RefObject<HTMLDivElement | null>, number] {
  const box = useRef<HTMLDivElement>(null);
  const [w, set] = useState(0);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const f = () => set(el.clientWidth);
    f();
    const o = new ResizeObserver(f);
    o.observe(el);
    return () => o.disconnect();
  }, []);
  return [box, w];
}

// The height of a chart in a result. In a tall window it takes more of it, up to twice as much. On paper it has the height
// that was chosen for it, and otherwise always the same.
export function useTall(height: number, grow = true): number {
  const paper = useContext(Paper);
  const [k, set] = useState(1);
  useLayoutEffect(() => {
    if (!grow || paper) return;
    const f = () => set(Math.min(2, Math.max(1, innerHeight / 1100)));
    f();
    addEventListener("resize", f);
    return () => removeEventListener("resize", f);
  }, [grow, paper]);
  const { tall, asks } = paper ?? {};
  useLayoutEffect(() => asks?.(), [asks]);
  return Math.round(paper ? (tall ?? height) : height * k);
}

// A text with powers in it: the small raised digits that a font may lack are written as digits that are small and raised.
const RAISED = "⁰¹²³⁴⁵⁶⁷⁸⁹⁻";
export function powers(s: string): ReactNode {
  const parts = s.split(/([⁰¹²³⁴⁵⁶⁷⁸⁹⁻]+)/);
  if (parts.length < 2) return s;
  return parts.map((p, i) =>
    i % 2 ? (
      <tspan key={i} dy="-4" fontSize="8">
        {[...p].map((c) => "0123456789−"[RAISED.indexOf(c)]).join("")}
      </tspan>
    ) : i && p ? (
      <tspan key={i} dy="4">
        {p}
      </tspan>
    ) : (
      p
    ),
  );
}

// ---- around a chart

// What becomes of the copy of a figure: a file of lines and letters, one of dots, or a picture on the clipboard.
export type Out = "svg" | "png" | "copy";
// Dots to the inch of a figure that is saved on its own: three times as sharp as a screen.
const SHARP = 300;

// The copy of a figure that becomes a file, in the colors that the page has. The widths in it are measured after it has been laid out for the first
// time, so it is read two pictures later.
export function Print({ name, as = "svg", done, children }: { name: string; as?: Out; done: () => void; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const tone = use(theme);
  useEffect(() => {
    // A browser lets a page write to the clipboard only right after the press: the picture is promised to it, and comes.
    let drawn: (svg: string) => void = () => {};
    if (as === "copy")
      void copyPicture(
        new Promise<string>((f) => (drawn = f)).then((svg) => dots(svg, SHARP)),
        name,
      );
    let id = requestAnimationFrame(() => {
      id = requestAnimationFrame(() => {
        const svg = figure(box.current!);
        if (as === "svg") save(`${name}.svg`, svg, "image/svg+xml");
        else if (as === "copy") drawn(svg);
        else
          void dots(svg, SHARP).then(
            (b) => save(`${name}.png`, b),
            (e: Error) => say(e.message, true),
          );
        done();
      });
    });
    return () => cancelAnimationFrame(id);
  }, []);
  return createPortal(
    <div ref={box} data-theme={tone} className="paper @container" aria-hidden="true">
      <Paper value={{}}>{children}</Paper>
    </div>,
    document.body,
  );
}

// `style` is the form of a line that shares its color with another one; `dash` marks a level, which is no planner.
export type Key = { key: string; name: string; color: string; style?: number; dash?: boolean; box?: boolean };
// The button for what can be made of a chart or of the map.
export function Take({
  what,
  onTake,
  onAdd,
  svg = true,
  className = "",
}: {
  what: string;
  onTake: (as: Out) => void;
  onAdd: () => void;
  svg?: boolean;
  className?: string;
}) {
  const many = use(panels).length;
  return (
    <Drop end label={what} tip={what} className={`btn btn-quiet btn-icon ${className}`} button={<ImageDown className={className ? "!size-3.5" : ""} />}>
      {(close) => {
        const row = (icon: ReactNode, label: string, f: () => void) => (
          <button type="button" className="row" onClick={() => (close(), f())}>
            {icon}
            <span className="flex-1 whitespace-nowrap">{label}</span>
          </button>
        );
        return (
          <div className="min-w-52 py-1">
            {row(<Copy size={15} />, t("Copy as a picture"), () => onTake("copy"))}
            {row(<FileImage size={15} />, t("Save as PNG"), () => onTake("png"))}
            {svg && row(<FilePenLine size={15} />, t("Save as SVG"), () => onTake("svg"))}
            <div className="my-1 border-t border-line" />
            {row(<Images size={15} />, t("Put into a figure"), onAdd)}
            {many > 0 && row(<PanelsTopLeft size={15} />, t("Open the figure"), () => composing.set(true))}
          </div>
        );
      }}
    </Drop>
  );
}
// The same beside the title of a chart, where it steps back until it is needed.
const SMALL = "!h-[26px] !w-[26px] opacity-55 hover:opacity-100 focus-visible:opacity-100 aria-expanded:opacity-100";
export const TakeChart = (p: { onTake: (as: Out) => void; onAdd: () => void }) => <Take what={t("Save this chart")} className={SMALL} {...p} />;

type Framed = {
  title: string;
  // Stands on the page in place of the title, such as a list to choose what is measured.
  head?: ReactNode;
  note?: string;
  keys?: Key[];
  on?: string | null;
  onKey?: (k: string | null) => void;
  tools?: ReactNode;
  // Nothing is drawn yet that a file could show.
  empty?: boolean;
  children: ReactNode;
};
export function Figure(p: Framed) {
  const { title, head, note, keys = [], onKey, tools, empty, children } = p;
  const paper = useContext(Paper);
  const about = useContext(About);
  const on = paper ? null : p.on;
  const [out, setOut] = useState<Out | null>(null);
  // On a sheet the names may stand at the curves, and then nothing is left for a key to say.
  const [named, setNamed] = useState(false);
  return (
    <figure className="min-w-0">
      {paper ? (
        !paper.bare && <figcaption className="mb-1.5 text-[14px] font-semibold">{title}</figcaption>
      ) : (
        <figcaption className={`mb-1 flex min-h-[30px] items-center gap-2 ${head ? "flex-wrap justify-end" : ""}`}>
          {head ? (
            // On a phone the tools stand in a line of their own below it.
            <div className="min-w-0 flex-1 basis-[180px]">
              <div className="max-w-[190px]">{head}</div>
            </div>
          ) : (
            <span className="min-w-0 flex-1 font-semibold" data-tip={note}>
              {title}
            </span>
          )}
          {tools}
          {!empty && <TakeChart onTake={setOut} onAdd={() => add({ title, about, body: <Figure {...p} /> })} />}
        </figcaption>
      )}
      {keys.length > 1 && !named && (
        <div className="mb-1 flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-ink-2">
          {keys.map((k) => (
            <span
              key={k.key}
              className="flex items-center gap-1.5 transition-opacity"
              style={{ opacity: on && on !== k.key ? 0.4 : 1 }}
              // A dashed line is a level and not a planner: there is nothing else of it to point out.
              onPointerEnter={() => !k.dash && onKey?.(k.key)}
              onPointerLeave={() => onKey?.(null)}
            >
              {k.box ? (
                <Swatch color={k.color} style={k.style} />
              ) : (
                <svg width={k.style ? 20 : 14} height="4" aria-hidden="true" className="flex-none">
                  <path d={`M0 2H${k.style ? 20 : 14}`} stroke={k.color} strokeWidth="2.5" strokeDasharray={k.dash ? "4 3" : dashes[k.style ?? 0]} />
                </svg>
              )}
              {k.name}
            </span>
          ))}
        </div>
      )}
      {paper?.named ? <Named value={setNamed}>{children}</Named> : children}
      {out && (
        <Print as={out} name={about ? `${about}, ${title}` : title} done={() => setOut(null)}>
          <Figure {...p} />
        </Print>
      )}
    </figure>
  );
}

export const text = "fill-[var(--ink-3)] text-[11px] tabular-nums";

// What lies under a curve is ruled and not painted over, so that the numbers behind it are seen through it.
export function Ruled({ id, color }: { id: string; color: string }) {
  return (
    <pattern id={id} width="4" height="4" patternUnits="userSpaceOnUse">
      <rect width="1.5" height="4" fill={color} opacity="0.42" />
    </pattern>
  );
}
// A column: its body steps back a little behind its upper edge, which says the number.
export function Column({ x, y, w, h, color, full }: { x: number; y: number; w: number; h: number; color: string; full?: boolean }) {
  return (
    <>
      <rect x={x} y={y} width={w} height={h} fill={color} opacity={full ? 1 : 0.62} />
      {!full && h > 3 && <rect x={x} y={y} width={w} height="1.5" fill={color} />}
    </>
  );
}

// The ticks of the axis at the left, and the room that their numbers take.
export function upright(lo: number, hi: number, a: Axis, height: number, room = 46): { v: number[]; said: string[]; l: number } {
  const v = ticks(lo, hi, Math.max(2, Math.floor(height / 34)), a.log);
  const said = said_(a, v);
  return { v, said, l: Math.max(room, Math.ceil(Math.max(...said.map((s) => s.length)) * 6.2) + 9) };
}

export function Axes({
  x,
  y,
  ax,
  ay,
  w,
  h,
  l,
  b,
  up,
}: {
  x: Scale;
  y: Scale;
  ax: Axis;
  ay: Axis;
  w: number;
  h: number;
  l: number;
  b: number;
  up: { v: number[]; said: string[] };
}) {
  const all = ax.on
    ? roomy(ax.on, x)
    : ax.whole
      ? wholes(x.lo, x.hi, (w - l) / 24)
      : ticks(x.lo, x.hi, Math.max(2, ax.log ? (w - l) / 44 : Math.floor((w - l) / 64)), ax.log);
  // The numbers of a scale in powers do not stand equally far apart: where two would touch, only the first one stays.
  const xs = ax.log
    ? all.reduce<number[]>((v, a) => {
        const half = (q: number) => 3.3 * said_(ax, [q])[0]!.length;
        return v.length && x(a) - x(v.at(-1)!) < half(a) + half(v.at(-1)!) + 5 ? v : [...v, a];
      }, [])
    : all;
  const said = said_(ax, xs);
  return (
    <>
      {/* A row of points at each number, and one line: the ground, with a short rule over each number below it. */}
      <path d={`M${l} ${h - b + 0.5}H${w - 1}`} className="stroke-[var(--line-2)]" />
      <path d={xs.map((v) => `M${Math.round(x(v)) + 0.5} ${h - b + 1}v3`).join("")} className="stroke-[var(--line-2)]" />
      {up.v.map((v, i) => (
        <g key={v}>
          {Math.abs(y(v) - h + b) > 1 && <path d={`M${l} ${Math.round(y(v)) + 0.5}H${w - 1}`} className="stroke-[var(--line-2)]" strokeDasharray="1 5" />}
          <text x={l - 6} y={y(v) + 4} textAnchor="end" className={text}>
            {powers(up.said[i]!)}
          </text>
        </g>
      ))}
      {xs.map((v, i) => (
        <text key={v} x={x(v)} y={h - b + 15} textAnchor={x(v) > w - 16 ? "end" : "middle"} className={text}>
          {powers(said[i]!)}
        </text>
      ))}
      <text x={w - 1} y={h - 2} textAnchor="end" className={text}>
        {titled(ax)}
      </text>
      <text x={0} y={9} className={text}>
        {titled(ay)}
      </text>
    </>
  );
}

export function Said({ x, w, head, rows }: { x: number; w: number; head: string; rows: { name?: string; color?: string; style?: number; value: string }[] }) {
  return (
    <div className="tip !absolute top-3 !z-10 !animate-none whitespace-nowrap" style={x > w / 2 ? { right: w - x + 10 } : { left: x + 10 }}>
      <div className="text-ink-3">{head}</div>
      {rows.map((r, i) => (
        <div key={i} className="flex items-center gap-1.5">
          {r.color && (
            <svg width={r.style ? 20 : 12} height="4" aria-hidden="true">
              <path d={`M0 2H${r.style ? 20 : 12}`} stroke={r.color} strokeWidth="2.5" strokeDasharray={dashes[r.style ?? 0]} />
            </svg>
          )}
          <span className="font-semibold tabular-nums">{r.value}</span>
          {r.name && <span className="text-ink-3">{r.name}</span>}
        </div>
      ))}
    </div>
  );
}

// ---- curves

// What was measured only at some places has marks there in place of a line, which would say something of what lies between:
// a column from the ground for a count, a stem with a head for a distance, a dot for a result. A band around them is a
// whisker at each. `hot` is the place that the chart is about, and is gold.
export type Curve = Key & {
  p: [number, number][];
  step?: boolean;
  band?: [number, number, number][];
  fill?: boolean;
  width?: number;
  dots?: boolean;
  form?: "columns" | "stems" | "dots";
  hot?: number;
};

// The last point at or before x for steps; between two points for a line.
function value(c: Curve, x: number): number | null {
  const p = c.p;
  if (!p.length || x < p[0]![0]) return null;
  let [i, j] = [0, p.length - 1];
  if (x >= p[j]![0]) return c.step ? p[j]![1] : x > p[j]![0] * 1.0001 + 1e-9 ? null : p[j]![1];
  while (j - i > 1) {
    const k = (i + j) >> 1;
    if (p[k]![0] <= x) i = k;
    else j = k;
  }
  if (c.step) return p[i]![1];
  const s = (x - p[i]![0]) / (p[j]![0] - p[i]![0] || 1);
  const v = p[i]![1] + s * (p[j]![1] - p[i]![1]);
  return Number.isFinite(v) ? v : null;
}

// Where the names of the curves can stand: over, under or beside a part of the curve, on nothing else, and nearer to it than
// to any other. Nothing if one of them has no such place.
type Name = { c: Curve; x: number; y: number };
function names(curves: Curve[], x: Scale, y: Scale, [l, top, right, low]: number[], long: (s: string) => number): Name[] | null {
  const step = 4;
  const n = Math.max(1, Math.floor((right! - l!) / step));
  // Each curve as its height at every few pixels.
  const lies = curves.map((c) =>
    Array.from({ length: n + 1 }, (_, i) => {
      const v = value(c, x.back(l! + i * step));
      return v === null ? null : y(v);
    }),
  );
  // Marks and their whiskers are wider than a line. Words that were placed are added to them.
  const taken: number[][] = curves.flatMap((c) =>
    c.form && c.form !== "columns"
      ? c.p.map(([a, v], k) => [x(a) - 5, (c.band?.[k] ? y(c.band[k]![2]) : y(v)) - 5, x(a) + 5, (c.band?.[k] ? y(c.band[k]![1]) : y(v)) + 5])
      : [],
  );
  // A stem has nothing written over it from its head to the ground.
  for (const c of curves) if (c.form === "stems") taken.push(...c.p.map(([a, v]) => [x(a), y(v), x(a), low!]));
  const out: Name[] = [];
  for (const [k, c] of curves.entries()) {
    const wide = long(c.name);
    const cells = Math.ceil(wide / step);
    let best = { score: Infinity, x: 0, y: 0 };
    const look = (i: number, base: number) => {
      const px = l! + i * step;
      const [from, to] = [base - 11, base + 4];
      if (i < 1 || i + cells >= n || from < top! - 6 || to > low! - 2) return;
      if (taken.some((t) => px < t[2]! + 4 && px + wide > t[0]! - 4 && from < t[3]! + 2 && to > t[1]! - 2)) return;
      // How far each curve is from the word on the whole, and that none of them runs through it.
      const far = curves.map((other, j) => {
        const v = lies[j]!.slice(i - 1, i + cells + 2).filter((q) => q !== null);
        if (!v.length) return Infinity;
        const [hi, lo] = [least(v), other.form === "columns" ? low! : most(v)];
        if (hi < to + 1 && lo > from - 1) return -1;
        // To the side the nearest part of it counts, and over or under it the middle.
        return Math.min(...v.map((q) => Math.abs(q - base + 4))) / 2 + v.reduce((q, z) => q + Math.abs(z - base + 4), 0) / v.length / 2;
      });
      // A steep curve stands beside its word and not over it.
      const side = lies[k]!.slice(Math.max(0, i - 4), i + cells + 5);
      const beside = side.some(
        (v, q) => q && v !== null && side[q - 1] !== null && Math.min(v, side[q - 1]!) < base - 4 && Math.max(v, side[q - 1]!) > base - 4,
      );
      if (far.some((d) => d < 0)) return;
      const own = beside ? 8 : far[k]!;
      const other = Math.min(...far.filter((_, j) => j !== k), 60);
      if (own > 40 || (!beside && other < own + 1.5)) return;
      // Near its own curve, away from the others, and rather toward the right end.
      const score = own - 0.5 * Math.min(30, other - own) - (6 * i) / n;
      if (score < best.score) best = { score, x: px, y: base };
    };
    for (let i = 1; i + cells < n; i++) {
      const own = lies[k]!.slice(i - 1, i + cells + 2).filter((v) => v !== null);
      if (own.length < cells * 0.7) continue;
      // Marks need more room than a line.
      const gap = c.form ? 6 : 0;
      look(i, least(own) - 7 - gap);
      look(i, most(own) + 15 + gap);
    }
    // Beside it, at every height that it runs through.
    for (let i = 1; i <= n; i++) {
      const [a, b] = [lies[k]![i - 1], lies[k]![i]];
      if (a == null || b == null || Math.abs(a - b) < 5) continue;
      for (let h = Math.min(a, b) + 4; h <= Math.max(a, b); h += 9) (look(i + 2, h), look(i - cells - 3, h));
    }
    if (best.score === Infinity) return null;
    taken.push([best.x, best.y - 11, best.x + wide, best.y + 4]);
    out.push({ c, x: best.x, y: best.y });
  }
  return out;
}

// How long a word is in the letters of the page: those of Korean take twice the room.
export const longOf = (s: string) => [...s].reduce((n, c) => n + (c > "\u1100" ? 10.6 : c === " " ? 3.4 : 6), 0);

export function Curves({
  curves,
  ax,
  ay,
  lines = [],
  span,
  height: low = 150,
  grow,
  at: now,
  onPick,
  on: lit,
  name,
}: {
  curves: Curve[];
  ax: Axis;
  ay: Axis;
  // `name` is for a sheet on which the curves have their names beside them, and nothing else says what the line is.
  lines?: { y: number; label: string; name?: string }[];
  // A part of the axis below that the chart is about, with its name.
  span?: { from: number; to: number; label: string };
  height?: number;
  grow?: boolean;
  // The moment that the map shows. A press into the chart asks for another one.
  at?: number;
  onPick?: (x: number) => void;
  on?: string | null;
  name: string;
}) {
  const [box, w] = useWidth();
  const clip = useId();
  const [over, setOver] = useState<number | null>(null);
  const height = useTall(low, !!grow);
  const paper = useContext(Paper);
  const [at, on] = paper ? [undefined, null] : [now, lit];
  const [b, top] = [32, 20];
  const [xs, ys] = useMemo(() => {
    const all = curves.flatMap((c) => c.p);
    const band = curves.flatMap((c) => (c.band ?? []).flatMap((q) => [q[1], q[2]]));
    return [
      domain(
        all.map((p) => p[0]),
        { from: ax.log ? undefined : least(all.map((p) => p[0])), to: most(all.map((p) => p[0])), ...ax },
      ),
      domain([...all.map((p) => p[1]), ...band, ...lines.map((q) => q.y)], ay),
    ];
  }, [curves, ax, ay, lines]);
  const up = upright(ys[0], ys[1], ay, height - b);
  const l = up.l;
  // A dot at either end of the scale is seen whole.
  const rim = curves.some((c) => c.dots || c.form === "dots") ? 5 : 0;
  const x = scale(xs[0], xs[1], l, Math.max(l + 1, w - 1 - rim), ax.log);
  const y = scale(ys[0], ys[1], height - b, top, ay.log);
  // Where marks begin: at zero, or at the lower end of a scale that has none.
  const ground = y(Math.max(ys[0], ay.log ? 0 : Math.min(0, ys[1])));
  // Columns stand a little apart, and never as wide as a wall.
  const slim = (c: Curve) => {
    const at = c.p.map((q) => x(q[0]));
    const apart_ = least(
      at
        .slice(1)
        .map((v, i) => v - at[i]!)
        .concat(c.p.length > 1 ? [] : [40]),
    );
    return Math.max(2, Math.min(26, apart_ * 0.62));
  };
  // Marks have values where they stand and nowhere else: the pointer goes from one to the next.
  const marks = curves.find((c) => c.form);
  const snap = (v: number) => {
    const all = marks?.p ?? [];
    return all.length ? all.reduce((a, q) => (Math.abs(x(q[0]) - x(v)) < Math.abs(x(a) - x(v)) ? q[0] : a), all[0]![0]) : v;
  };
  const path = (c: Curve) => {
    // A value that is not there leaves a gap.
    const parts: [number, number][][] = [[]];
    for (const [a, v] of c.p)
      if (Number.isFinite(v)) parts[parts.length - 1]!.push([x(a), y(v)]);
      else if (parts[parts.length - 1]!.length) parts.push([]);
    return parts
      .map((q) =>
        (c.step ? q : thin(q))
          .map(([a, v], i) => (i ? (c.step ? `H${a.toFixed(1)}V${v.toFixed(1)}` : `L${a.toFixed(1)} ${v.toFixed(1)}`) : `M${a.toFixed(1)} ${v.toFixed(1)}`))
          .join(""),
      )
      .join("");
  };
  // How far steps go on after the last of them.
  const end = (c: Curve) => x(Math.min(xs[1], Math.max(c.p[c.p.length - 1]![0], ax.to ?? xs[1])));
  // A curve that is alone in its chart has what lies under it ruled.
  const ruled = (c: Curve) => c.p.length > 1 && !c.form && !c.dash && (c.fill || (curves.length === 1 && !c.band && c.p.every((q) => Number.isFinite(q[1]))));
  const move = (e: PointerEvent<SVGSVGElement>) => {
    const v = snap(Math.min(xs[1], Math.max(xs[0], x.back(e.clientX - e.currentTarget.getBoundingClientRect().left))));
    setOver(v);
    if (e.buttons) onPick?.(v);
  };
  // A curve on which later ones lie for most of its way is wider, so that it is seen at both sides of them.
  const wide = (c: Curve, i: number) => {
    const [a, z] = [c.p[0]?.[0] ?? 0, c.p[c.p.length - 1]?.[0] ?? 0];
    const at = Array.from({ length: 13 }, (_, k) => x.back(x(a) + ((x(z) - x(a)) * k) / 12)).flatMap((v) =>
      value(c, v) === null ? [] : [[v, y(value(c, v)!)] as const],
    );
    const lies = (d: Curve) => at.filter(([v, h]) => value(d, v) !== null && Math.abs(y(value(d, v)!) - h) < 1.5).length > 0.8 * at.length;
    return 2 + 3 * curves.slice(i + 1).filter(lies).length;
  };
  const seen = over ?? null;
  // The name of the part stands in it at the first height at which no curve runs.
  const spanned = span?.label
    ? (() => {
        const [long, mid] = [longOf(span.label), (x(span.from) + x(span.to)) / 2];
        const free = (base: number) =>
          up.v.every((q) => Math.abs(y(q) - base + 4) > 8) &&
          curves.every((c) => {
            const v = Array.from({ length: 13 }, (_, i) => value(c, x.back(mid - long / 2 - 6 + ((long + 12) * i) / 12)))
              .filter((q) => q !== null)
              .map(y);
            // Under the head of a column or a stem there is no room.
            return !v.length || least(v) > base + 9 || (most(v) < base - 14 && (!c.form || c.form === "dots"));
          });
        const rows = Array.from({ length: Math.max(1, Math.floor((height - b - top) / 6)) }, (_, i) => top + 8 + i * 6);
        return { x: mid, y: rows.find(free) ?? top + 8 };
      })()
    : null;
  const tell = useContext(Named);
  const called = useMemo(
    () => (tell && w > 60 && curves.length > 1 ? names(curves, x, y, [l, top, w - 2, height - b], (s) => longOf(s) + 16) : null),
    [tell, curves, w, height, xs, ys],
  );
  useLayoutEffect(() => tell?.(!!called), [tell, called]);
  const across = lines.map((q) => (q.label || !called ? q : { ...q, label: q.name ?? "" }));
  // Where the name of a line across the chart runs into no curve: at its right or left end, over or under it.
  const spot = (q: { y: number; label: string }) => {
    const long = q.label.length * 6.4 + 8;
    const free = (from: number, base: number) => {
      const [hi, lo] = [base - 13, base + 5];
      if (hi < top - 6 || lo > height - b + 2) return false;
      return curves.every((c) => {
        const ys = Array.from({ length: 13 }, (_, i) => value(c, x.back(from + (long * i) / 12)))
          .filter((v) => v !== null)
          .map((v) => y(v));
        // Curves that cross the place count as well as those that lie in it.
        return !ys.length || most(ys) < hi || least(ys) > lo;
      });
    };
    const line = y(q.y);
    const all = [w - 2 - long, l + 4].flatMap((from) => [line - 5, line + 13].map((base) => [from, base] as const));
    const [from, base] = all.find(([f, g]) => free(f, g)) ?? all[line - 5 < top + 6 ? 1 : 0]!;
    return from > l + 4 ? ({ x: w - 2, y: base, textAnchor: "end" } as const) : ({ x: l + 4, y: base, textAnchor: "start" } as const);
  };
  return (
    <div ref={box} className="relative" style={{ height }}>
      {w > 60 && (
        <svg
          data-chart
          width={w}
          height={height}
          role="img"
          aria-label={name}
          className="block"
          style={{ cursor: onPick ? "ew-resize" : "crosshair" }}
          onPointerMove={move}
          onPointerDown={(e) =>
            onPick &&
            (e.currentTarget.setPointerCapture(e.pointerId),
            onPick(Math.min(xs[1], Math.max(xs[0], x.back(e.clientX - e.currentTarget.getBoundingClientRect().left)))))
          }
          onPointerLeave={() => setOver(null)}
        >
          <clipPath id={clip}>
            <rect x={l - rim} y={top - 4} width={Math.max(0, w - l + rim)} height={height - b - top + 8} />
          </clipPath>
          {/* A mark that is looked at has light behind it, and is not crossed out by a line. */}
          <g data-live>
            {marks &&
              [at, seen ?? undefined].map(
                (v, i) =>
                  v !== undefined &&
                  v >= xs[0] &&
                  v <= xs[1] && (
                    <rect
                      key={i}
                      x={x(v) - slim(marks) / 2 - 3}
                      y={top - 4}
                      width={slim(marks) + 6}
                      height={height - b - top + 4}
                      fill={i ? "var(--hover)" : "var(--accent-soft)"}
                    />
                  ),
              )}
          </g>
          {span && (
            <rect x={x(span.from)} y={top - 4} width={Math.max(0, x(span.to) - x(span.from))} height={height - b - top + 4} fill="var(--gold)" opacity="0.13" />
          )}
          <Axes x={x} y={y} ax={ax} ay={ay} w={w} h={height} l={l} b={b} up={up} />
          <g clipPath={`url(#${clip})`}>
            {curves.map((c, i) => (
              <g key={c.key} style={{ opacity: on && on !== c.key ? 0.18 : 1 }} className="transition-opacity">
                {c.band && c.band.length > 1 && !c.form && (
                  <path
                    d={`M${c.band.map((q) => `${x(q[0]).toFixed(1)} ${y(q[2]).toFixed(1)}`).join("L")}L${[...c.band]
                      .reverse()
                      .map((q) => `${x(q[0]).toFixed(1)} ${y(q[1]).toFixed(1)}`)
                      .join("L")}Z`}
                    fill={c.color}
                    opacity="0.12"
                  />
                )}
                {ruled(c) && (
                  <>
                    <Ruled id={`${clip}-${i}`} color={c.color} />
                    <path d={`${path(c)}${c.step ? `H${end(c)}` : ""}V${ground}H${x(c.p[0]![0])}Z`} fill={`url(#${clip}-${i})`} />
                  </>
                )}
                {!c.form && (
                  <path
                    d={`${path(c)}${c.step && c.p.length ? `H${end(c)}` : ""}`}
                    fill="none"
                    stroke={c.color}
                    strokeWidth={c.width ?? wide(c, i)}
                    strokeLinejoin="round"
                    strokeDasharray={c.dash ? "5 4" : dashes[c.style ?? 0]}
                  />
                )}
                {c.form &&
                  c.p.map(([a, v], k) => {
                    if (!Number.isFinite(v)) return null;
                    const color = c.hot === a ? "var(--gold)" : c.color;
                    const [px, py] = [x(a), y(v)];
                    const q = c.band?.[k];
                    const wide = c.form === "columns" ? slim(c) : 0;
                    return (
                      <g key={a}>
                        {q && (
                          <path d={`M${px} ${y(q[1])}V${y(q[2])}M${px - 3} ${y(q[1])}h6M${px - 3} ${y(q[2])}h6`} fill="none" stroke={color} strokeWidth="1.5" />
                        )}
                        {c.form === "columns" && (
                          <Column x={px - wide / 2} y={Math.min(py, ground - 1.5)} w={wide} h={Math.max(1.5, ground - py)} color={color} full={c.hot === a} />
                        )}
                        {c.form === "stems" && <path d={`M${px} ${ground}V${py}`} stroke={color} strokeWidth="1.5" opacity={c.hot === a ? 1 : 0.55} />}
                        {c.form !== "columns" && (
                          <circle
                            cx={px}
                            cy={py}
                            r={c.form === "stems" || q ? 4 : c.p.length > 60 ? 1.8 : 2.6}
                            fill={color}
                            stroke="var(--panel)"
                            strokeWidth={c.form === "stems" || q ? 1.5 : 0}
                          />
                        )}
                      </g>
                    );
                  })}
                {c.dots && c.p.map(([a, v]) => Number.isFinite(v) && <circle key={a} cx={x(a)} cy={y(v)} r="3.2" fill={c.color} />)}
              </g>
            ))}
            {across.map((q) => (
              <path key={q.label} d={`M${l} ${y(q.y)}H${w}`} className="stroke-[var(--ink-2)]" strokeWidth="1.5" strokeDasharray="6 4" />
            ))}
          </g>
          {span && spanned && (
            <text x={spanned.x} y={spanned.y} textAnchor="middle" className="fill-[var(--ink-2)] text-[11px]">
              {span.label}
            </text>
          )}
          {called?.map(({ c, x: px, y: py }) => (
            <g key={c.key}>
              <path d={`M${px} ${py - 4}h12`} stroke={c.color} strokeWidth="2.5" strokeDasharray={c.dash ? "4 3" : dashes[c.style ?? 0]} />
              <text
                x={px + 16}
                y={py}
                className="fill-[var(--ink)] text-[11px]"
                paintOrder="stroke"
                stroke="var(--panel)"
                strokeWidth="3"
                strokeLinejoin="round"
              >
                {c.name}
              </text>
            </g>
          ))}
          {across
            .filter((q) => q.label)
            .map((q) => (
              <text
                key={q.label}
                {...spot(q)}
                className="fill-[var(--ink-2)] text-[11px] tabular-nums"
                paintOrder="stroke"
                stroke="var(--panel)"
                strokeWidth="3"
                strokeLinejoin="round"
              >
                {q.label}
              </text>
            ))}
          <g data-live>
            {at !== undefined && at >= xs[0] && at <= xs[1] && !marks && (
              <path d={`M${x(at)} ${top - 4}V${height - b}`} className="stroke-[var(--ink)]" strokeWidth="1.5" />
            )}
            {seen !== null && !marks && <path d={`M${x(seen)} ${top - 4}V${height - b}`} className="stroke-[var(--ink-3)]" />}
            {seen !== null &&
              curves.map((c) => {
                const v = value(c, seen);
                return v === null || v < ys[0] || v > ys[1] || c.form === "columns" ? null : (
                  <circle key={c.key} cx={x(seen)} cy={y(v)} r="4" fill={c.color} className="stroke-[var(--panel)] stroke-2" />
                );
              })}
          </g>
        </svg>
      )}
      {seen !== null && (
        <Said
          x={x(seen)}
          w={w}
          head={ax.unit ? read(ax, x, seen) : `${ax.label} ${read(ax, x, seen)}`}
          rows={curves.map((c) => ({
            name: curves.length > 1 ? c.name : undefined,
            color: c.color,
            style: c.style,
            value: value(c, seen) === null ? "–" : read(ay, y, value(c, seen)!),
          }))}
        />
      )}
    </div>
  );
}

// ---- two measures of the same runs

export type Cloud = Key & { p: { x: number; y: number; say: string; pick?: () => void }[]; mid?: [number, number] };
export function Scatter({
  clouds,
  ax,
  ay,
  height: low = 230,
  on: lit,
  onKey,
  held,
  name,
}: {
  clouds: Cloud[];
  ax: Axis;
  ay: Axis;
  height?: number;
  on?: string | null;
  onKey?: (k: string | null) => void;
  // The dot of the run that the map shows, by its words.
  held?: { key: string; say: string } | null;
  name: string;
}) {
  const [box, w] = useWidth();
  const [over, setOver] = useState<{ c: Cloud; i: number } | null>(null);
  const height = useTall(low);
  const paper = useContext(Paper);
  const on = paper ? null : lit;
  const [b, top] = [32, 20];
  const all = clouds.flatMap((c) => c.p);
  const xs = domain(
    all.map((p) => p.x),
    ax,
  );
  const ys = domain(
    all.map((p) => p.y),
    ay,
  );
  const up = upright(ys[0], ys[1], ay, height - b);
  const l = up.l;
  const x = scale(xs[0], xs[1], l, Math.max(l + 1, w - 1), ax.log);
  const y = scale(ys[0], ys[1], height - b, top, ay.log);
  // The nearest dot is the one that is meant.
  const find = (e: PointerEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    let best = { d: 26, c: null as Cloud | null, i: 0 };
    for (const c of clouds)
      c.p.forEach((p, i) => {
        const d = Math.hypot(x(p.x) - e.clientX + r.left, y(p.y) - e.clientY + r.top);
        if (d < best.d) best = { d, c, i };
      });
    const next = best.c ? { c: best.c, i: best.i } : null;
    if (next?.c !== over?.c || next?.i !== over?.i) {
      setOver(next);
      onKey?.(next?.c.key ?? null);
    }
  };
  // Names beside the medians, right or left of the dot, where no other one is nearer to them. The others are found by
  // their color, over the chart.
  const names = useMemo(() => {
    const mids = clouds.filter((c) => c.mid).map((c) => ({ c, mx: x(c.mid![0]), my: y(c.mid![1]) }));
    const put: { x: number; y: number; w: number }[] = mids.map((m) => ({ x: m.mx - 7, y: m.my + 4, w: 14 }));
    return mids.map((m) => {
      const len = m.c.name.length * 6.1;
      const free = (q: { x: number; y: number; w: number }) =>
        mids.every((o) => o === m || Math.hypot(Math.max(q.x - o.mx, 0, o.mx - q.x - q.w), o.my + 4 - q.y) > 16) &&
        q.x >= l &&
        q.x + q.w <= w &&
        q.y >= top &&
        q.y <= height - b - 3 &&
        !put.some((o) => Math.abs(o.y - q.y) < 13 && q.x < o.x + o.w + 3 && o.x < q.x + q.w + 3);
      const at = [0, -8, 8]
        .flatMap((d) => [
          { x: m.mx + 10, y: m.my + 4 + d, w: len },
          { x: m.mx - 10 - len, y: m.my + 4 + d, w: len },
        ])
        .find(free);
      if (at) put.push(at);
      return { ...m, at };
    });
  }, [clouds, w, height, xs[0], xs[1], ys[0], ys[1]]);
  const p = over && over.c.p[over.i];
  // Those that no name stands beside are told by their color, in the corner where the slow and bad ones would be.
  const rest = w > 60 ? clouds.filter((c) => c.p.length && !names.some((n) => n.c === c && n.at)) : [];
  return (
    <div ref={box} className="relative" style={{ height }}>
      {rest.length > 0 && (
        <div className="absolute top-0 right-0 flex max-w-[60%] flex-wrap justify-end gap-x-3 text-[11px] text-ink-2">
          {rest.map((c) => (
            <span key={c.key} className="flex items-center gap-1.5">
              <Swatch color={c.color} style={c.style} />
              {c.name}
            </span>
          ))}
        </div>
      )}
      {w > 60 && (
        <svg
          data-chart
          width={w}
          height={height}
          role="img"
          aria-label={name}
          className="block"
          style={{ cursor: p?.pick ? "pointer" : "crosshair" }}
          onPointerMove={find}
          onPointerLeave={() => (setOver(null), onKey?.(null))}
          onClick={() => p?.pick?.()}
        >
          <Axes x={x} y={y} ax={ax} ay={ay} w={w} h={height} l={l} b={b} up={up} />
          {clouds.map((c) => (
            <g key={c.key} fill={c.color} style={{ opacity: on && on !== c.key ? 0.15 : 1 }} className="transition-opacity">
              {c.p.map((q, i) => (
                // A point that is alone in its color is the one that the chart is about.
                <circle key={i} cx={x(q.x)} cy={y(q.y)} r={c.p.length > 1 ? 2.8 : 4.5} opacity={c.p.length === 1 ? 1 : c.mid ? 0.42 : 0.8} />
              ))}
            </g>
          ))}
          {names.map(({ c, mx, my, at }) => (
            <g key={c.key} style={{ opacity: on && on !== c.key ? 0.25 : 1 }} className="transition-opacity">
              <circle cx={mx} cy={my} r="6" fill={c.color} className="stroke-[var(--panel)] stroke-2" />
              {/* The form of its line, inside the dot. */}
              {c.style === 1 && <circle cx={mx} cy={my} r="2.4" className="fill-[var(--panel)]" />}
              {(c.style ?? 0) > 1 && <path d={`M${mx - 5} ${my}h10`} className="stroke-[var(--panel)]" strokeWidth="2" />}
              {at && (
                <text
                  x={at.x}
                  y={at.y}
                  className="fill-[var(--ink)] text-[11px]"
                  paintOrder="stroke"
                  stroke="var(--panel)"
                  strokeWidth="3"
                  strokeLinejoin="round"
                >
                  {c.name}
                </text>
              )}
            </g>
          ))}
          {held &&
            clouds.map((c) =>
              c.p.map(
                (q, i) =>
                  c.key === held.key &&
                  q.say === held.say && (
                    <circle data-live key={`${c.key} ${i}`} cx={x(q.x)} cy={y(q.y)} r="5" fill={c.color} className="stroke-[var(--ink)] stroke-[1.5]" />
                  ),
              ),
            )}
          {p && <circle data-live cx={x(p.x)} cy={y(p.y)} r="5" fill={over.c.color} className="stroke-[var(--ink)] stroke-[1.5]" />}
        </svg>
      )}
      {p && (
        <Said
          x={x(p.x)}
          w={w}
          head={`${over.c.name}, ${p.say}`}
          rows={[
            { value: read(ay, y, p.y), name: ay.label },
            { value: read(ax, x, p.x), name: ax.label },
          ]}
        />
      )}
    </div>
  );
}

// ---- how often each value came out

export function Histogram({
  values,
  ax,
  height: low = 120,
  name,
  color,
  mark,
}: {
  values: number[];
  ax: Axis;
  height?: number;
  name: string;
  color: string;
  mark?: { x: number; label: string };
}) {
  const [box, w] = useWidth();
  const [over, setOver] = useState<number | null>(null);
  const height = useTall(low, false);
  const [b, top] = [32, 20];
  const lo = least(values);
  const hi = apart(lo, most(values)) ? most(values) : lo;
  // Bins of a round width, about as many as Freedman and Diaconis propose.
  const v = [...values].sort((p, q) => p - q);
  const iqr = v[Math.floor(v.length * 0.75)]! - v[Math.floor(v.length * 0.25)]!;
  const want = iqr > 0 && hi > lo ? (hi - lo) / ((2 * iqr) / Math.cbrt(v.length)) : 8;
  const e = ticks(lo, hi > lo ? hi : lo + Math.max(1e-3 * Math.abs(lo), 1e-9), Math.min(24, Math.max(5, want)));
  const s = e.length > 1 ? e[1]! - e[0]! : 1;
  // Values that are all the same stand in the middle.
  const from = hi > lo ? Math.floor(lo / s + 1e-9) * s : lo - s / 2;
  const bins = Array.from({ length: Math.max(1, Math.floor((hi - from) / s + 1e-9) + 1) }, () => 0);
  v.forEach((q) => bins[Math.min(bins.length - 1, Math.floor((q - from) / s + 1e-9))]!++);
  const ay: Axis = { label: t("runs"), say: (q) => (Number.isInteger(q) ? String(q) : "") };
  const up = upright(0, Math.max(...bins) * 1.08, ay, height - b, 30);
  const l = up.l;
  const x = scale(from, from + bins.length * s, l, Math.max(l + 1, w - 1));
  const y = scale(0, Math.max(...bins) * 1.08, height - b, top);
  return (
    <div ref={box} className="relative" style={{ height }}>
      {w > 60 && (
        <svg data-chart width={w} height={height} role="img" aria-label={name} className="block" onPointerLeave={() => setOver(null)}>
          <Axes x={x} y={y} ax={ax} ay={ay} w={w} h={height} l={l} b={b} up={up} />
          {bins.map((n, i) => {
            const [p, q] = [x(from + i * s) + 1, x(from + (i + 1) * s) - 1];
            // One bar alone would fill the whole chart.
            const wide = Math.max(1, bins.length > 1 ? q - p : Math.min(q - p, 40));
            return (
              <g key={i} onPointerEnter={() => setOver(i)}>
                <rect x={p - 1} y={top} width={Math.max(1, q - p + 2)} height={height - b - top} fill="transparent" />
                {n > 0 && <Column x={(p + q - wide) / 2} y={y(n)} w={wide} h={y(0) - y(n)} color={color} full={over === i} />}
              </g>
            );
          })}
          {mark && <path d={`M${x(mark.x)} ${top - 2}V${height - b}`} className="stroke-[var(--ink)]" strokeWidth="1.5" strokeDasharray="6 4" />}
          {mark && (
            <text
              x={x(mark.x) + (x(mark.x) > w * 0.7 ? -5 : 5)}
              y={top + 5}
              textAnchor={x(mark.x) > w * 0.7 ? "end" : "start"}
              className="fill-[var(--ink-2)] text-[11px]"
              paintOrder="stroke"
              stroke="var(--panel)"
              strokeWidth="3"
            >
              {mark.label}
            </text>
          )}
        </svg>
      )}
      {over !== null && (
        <Said
          x={x(from + (over + 0.5) * s)}
          w={w}
          head={labels([from + over * s, from + (over + 1) * s]).join(" – ")}
          rows={[{ value: String(bins[over]), name: t("runs") }]}
        />
      )}
    </div>
  );
}

// ---- a whole and its parts

// Bare, it is one bar of several, which share their key and carry numbers instead of shares.
export function Split({
  parts,
  say,
  name,
  bare,
}: {
  bare?: boolean;
  parts: { name: string; value: number; color: string }[];
  say: (x: number) => string;
  name: string;
}) {
  const sum = parts.reduce((s, p) => s + p.value, 0);
  const [box, w] = useWidth();
  const ink = useInk();
  let at = 0;
  return (
    <div>
      <div ref={box}>
        <svg data-chart width={w} height={24} role="img" aria-label={name} className="block">
          {parts.map((p) => {
            const [from, len] = [at, sum > 0 ? (p.value / sum) * w : 0];
            at += len;
            const label = bare ? say(p.value) : `${fixed((p.value / sum) * 100, 1)} %`;
            return (
              p.value > 0 && (
                <g key={p.name} data-tip={bare ? `${p.name}: ${say(p.value)}` : undefined}>
                  <rect x={from} y={0} width={Math.max(1, len - 2)} height={24} fill={p.color} />
                  {len > label.length * 7 + 12 && (
                    <text x={from + 7} y={16} className="text-[11px] font-semibold" fill={ink(p.color)}>
                      {label}
                    </text>
                  )}
                </g>
              )
            );
          })}
        </svg>
      </div>
      {!bare && (
        <div className="mt-1.5 flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-ink-2">
          {parts.map((p) => (
            <span key={p.name} className="flex items-center gap-1.5">
              <span className="size-2" style={{ background: p.color }} />
              {p.name} <span className="text-ink-3 tabular-nums">{say(p.value)}</span>
            </span>
          ))}
        </div>
      )}
    </div>
  );
}
