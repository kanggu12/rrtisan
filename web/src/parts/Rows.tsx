// Tables of runs as pictures: every row a planner, every mark a run.
import { X } from "lucide-react";
import { useContext, useId, useMemo, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { kept, use } from "../state/cell";
import { average, density, duel, labels, least, most, quantile, ticks, type Seen } from "../state/stats";
import { fixed, t } from "../words/words";
import { Fade, Figure, Ring, useWidth } from "./Chart";
import { Segments } from "./controls";
import { Paper, useInk } from "./paper";
import { Swatch, leads } from "./Swatch";

// What can be read off a run: its name, its value, whether less is better, and whether it spans decades.
export type Measure<T> = {
  id: string;
  label: () => string;
  unit?: string;
  of: (r: T) => number | null;
  log?: boolean;
  more?: boolean;
  say: (x: number) => string;
};
// `sub` stands small below the name, and `drop` takes the line away.
export type Line<T> = { key: string; name: string; sub?: string; color: string; style?: number; runs: T[]; of: number; drop?: () => void };

export const spread = <T,>(rows: T[], m: Measure<T>) => rows.flatMap((r) => (m.of(r) === null ? [] : [m.of(r)!])).sort((a, b) => a - b);

// The number that stands for all runs of a line: papers print either.
export const middle = kept<"median" | "average">("middle", "median");
export const middleOf = (v: number[]) => (middle.get() === "average" ? average(v) : quantile(v, 0.5));
// What it is called, and of which runs it is if some of them have no such value: a run without a path has no cost.
export const middleName = (some: boolean, solved = t("solved")) => {
  const name = middle.get() === "average" ? t("average") : t("median");
  return some ? t("{0}, {1} only", name, solved) : name;
};

// Each planner as a line of runs on one axis: a ridge that is high where most of them lie, a mark for each below it, the
// middle half as a bar on the line and the median as a ring. A press on a run holds it, and the map shows it from then on.
// The arrow keys go from run to run.
export function Rows<T>({
  rows,
  by,
  seed,
  ok: good,
  on: lit,
  onKey,
  peek,
  pick,
  held,
  head,
  solved,
}: {
  rows: Line<T>[];
  by: Measure<T>;
  seed: (r: T) => number;
  ok: (r: T) => boolean;
  on: string | null;
  onKey: (k: string | null) => void;
  // The run under the pointer, for a page that shows it at once.
  peek?: (r: T) => void;
  pick: (r: T) => void;
  held: { key: string; seed: number } | null;
  head: ReactNode;
  solved?: string;
}) {
  const now = use(middle);
  return (
    <Figure
      title={by.label()}
      head={head}
      tools={
        <div className="w-36 flex-none">
          <Segments
            label={t("What stands for all runs")}
            value={now}
            onChange={(v) => middle.set(v)}
            options={[
              { value: "median", label: t("Median") },
              { value: "average", label: t("Average") },
            ]}
          />
        </div>
      }
    >
      <Body {...{ rows, by, seed, ok: good, on: lit, onKey, peek, pick, held, solved }} />
    </Figure>
  );
}

function Body<T>({ rows, by, seed, ok: good, on: lit, onKey, peek, pick, held, solved }: Omit<Parameters<typeof Rows<T>>[0], "head">) {
  const [box, w] = useWidth();
  const id = useId();
  const paper = useContext(Paper);
  const on = paper ? null : lit;
  use(middle);
  const all = rows.map((r) => ({ r, v: spread(r.runs, by) }));
  const flat = all.flatMap((a) => a.v).filter((x) => !by.log || x > 0);
  const [lo, hi] = flat.length ? [least(flat), most(flat)] : [0, 1];
  const f = by.log ? (x: number) => Math.log10(Math.max(x, 1e-9)) : (x: number) => x;
  // The ridges run out at both sides of the runs.
  const at = (x: number) => 12 + (hi > lo ? (f(x) - f(lo)) / (f(hi) - f(lo)) : 0.5) * Math.max(1, w - 24);
  // The best one stands out. A planner that hardly ever arrives has only its lucky runs to show, and does not count.
  const some = all.filter((a) => a.v.length && a.r.runs.filter(good).length * 2 >= a.r.runs.length).map((a) => middleOf(a.v));
  const top = some.length ? by.say(by.more ? most(some) : least(some)) : null;
  // Runs in the order of their values, for the keys.
  const step = (r: Line<T>, e: KeyboardEvent) => {
    const list = r.runs.filter((q) => by.of(q) !== null).sort((a, b) => by.of(a)! - by.of(b)!);
    const i = held?.key === r.key ? list.findIndex((q) => seed(q) === held.seed) : -1;
    const next = { ArrowRight: i + 1, ArrowLeft: i < 0 ? list.length - 1 : i - 1, Home: 0, End: list.length - 1 }[e.key];
    if (next === undefined || !list.length) return;
    e.preventDefault();
    pick(list[Math.min(list.length - 1, Math.max(0, next))]!);
  };
  // The names keep their room. In a narrow pane the runs stand in a line of their own below the name.
  const cols =
    "grid grid-cols-[minmax(0,1fr)_62px_44px] items-center gap-x-2 @[440px]:grid-cols-[158px_minmax(0,1fr)_62px_44px] @[520px]:grid-cols-[190px_minmax(0,1fr)_74px_64px] @[520px]:gap-x-3";
  const strip = "min-w-0 @max-[440px]:col-span-3 @max-[440px]:row-start-2";
  const marks = flat.length ? ticks(lo, hi, Math.max(2, Math.floor(w / 70)), by.log) : [];
  const said = labels(marks, by.log);
  return (
    <>
      <div className={`${cols} mb-1 text-xs text-ink-3`}>
        <span className="@[440px]:col-span-2" />
        {/* The name may be longer than its column, and grows to the left. */}
        <span className="justify-self-end whitespace-nowrap">
          {middleName(
            all.some((a) => a.v.length && a.v.length < a.r.runs.length),
            solved,
          )}
        </span>
        <span className="text-right">{solved ?? t("solved")}</span>
      </div>
      {all.map(({ r, v }, i) => {
        const [a, m, b] = v.length ? [quantile(v, 0.25), middleOf(v), quantile(v, 0.75)] : [NaN, NaN, NaN];
        const ok = r.runs.filter((q) => good(q)).length;
        const best = v.length > 0 && by.say(m!) === top && some.includes(m!);
        const one = held?.key === r.key ? r.runs.find((q) => seed(q) === held.seed) : undefined;
        const ridge = v.length > 1 && w > 24 ? density(v.filter((x) => !by.log || x > 0).map(at), [3, w / 16]) : [];
        const edge = ridge.map(([x, y], k) => `${k ? "L" : "M"}${x.toFixed(1)} ${(BASE - y * (BASE - 4)).toFixed(1)}`).join("");
        return (
          <div
            key={r.key}
            className={`${cols} -mx-2 px-2 transition-colors @max-[440px]:pt-1`}
            style={{ background: on === r.key ? "var(--accent-soft)" : undefined }}
            onPointerEnter={() => onKey(r.key)}
            onPointerLeave={() => onKey(null)}
          >
            <span className="flex min-w-0 items-center gap-2">
              <Swatch color={r.color} style={r.style} />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className={`truncate ${r.sub ? "leading-4" : ""}`}>{r.name}</span>
                {r.sub && (
                  <span className="truncate text-[11px] leading-3 text-ink-3" data-tip={r.sub}>
                    {r.sub}
                  </span>
                )}
              </span>
              {r.drop && !paper && (
                <button
                  type="button"
                  className="btn btn-quiet btn-icon !size-6 flex-none"
                  aria-label={t("Remove {0}", [r.name, r.sub].filter(Boolean).join(", "))}
                  onClick={r.drop}
                >
                  <X className="!size-3" />
                </button>
              )}
            </span>
            <div ref={i ? undefined : box} className={`h-[36px] ${strip}`}>
              <svg
                width={w}
                height="36"
                className="block"
                role="listbox"
                aria-label={[r.name, r.sub].filter(Boolean).join(", ") + (v.length ? `: ${by.say(m!)}` : "")}
                tabIndex={paper || !v.length ? undefined : 0}
                onKeyDown={(e) => step(r, e)}
              >
                <path d={`M0 ${BASE}H${w}`} className="stroke-[var(--line)]" />
                {edge && (
                  <>
                    <Fade id={`${id}-${i}`} color={r.color} top={4} low={BASE} full={0.45} />
                    <path d={`${edge}V${BASE}H${ridge[0]![0].toFixed(1)}Z`} fill={`url(#${id}-${i})`} />
                    <path d={edge} fill="none" stroke={r.color} strokeWidth={leads(r.color) ? 2 : 1.5} strokeLinejoin="round" />
                    <path d={`M${at(a!).toFixed(1)} ${BASE}H${at(b!).toFixed(1)}`} stroke={r.color} strokeWidth="3.5" opacity="0.7" />
                  </>
                )}
                {r.runs.length > MANY && !paper ? (
                  <Crowd {...{ r, by, seed, at, w, pick }} peek={(q) => peek?.(q)} leave={() => peek && onKey(r.key)} />
                ) : (
                  r.runs.map((q) => {
                    const x = by.of(q);
                    return x === null || (by.log && x <= 0) ? null : (
                      <g
                        key={seed(q)}
                        role="option"
                        aria-selected={q === one}
                        aria-label={`#${seed(q)}: ${by.say(x)}`}
                        data-tip={`#${seed(q)}: ${by.say(x)}`}
                        className="cursor-pointer"
                        onPointerEnter={() => peek?.(q)}
                        onPointerLeave={() => peek && onKey(r.key)}
                        onClick={() => pick(q)}
                      >
                        <rect x={at(x) - 3} y="4" width="6" height="31" fill="transparent" />
                        <path d={`M${at(x).toFixed(1)} ${BASE + 4}v5.5`} stroke={r.color} strokeWidth="1.5" opacity={v.length > 60 ? 0.45 : 0.75} />
                      </g>
                    );
                  })
                )}
                {v.length > 0 && (
                  <g className="pointer-events-none">
                    <Ring x={at(m!)} y={BASE} color={r.color} />
                  </g>
                )}
                {/* The run that is held, as a flag over its mark. */}
                {one && by.of(one) !== null && (
                  <path
                    data-live
                    d={`M${at(by.of(one)!)} 35V7m-4.5 -6h9l-4.5 7z`}
                    className="pointer-events-none fill-[var(--accent)] stroke-[var(--accent)]"
                    strokeWidth="1.5"
                  />
                )}
              </svg>
            </div>
            <span className={`mono text-right ${best ? "font-semibold" : ""}`}>{v.length ? by.say(m!) : "–"}</span>
            <span className={`mono text-right ${ok < r.runs.length ? "text-[var(--warn)]" : "text-ink-3"}`}>{`${ok}/${r.of}`}</span>
          </div>
        );
      })}
      <div className={cols}>
        <span className="@max-[440px]:hidden" />
        <svg width={w} height="16" aria-hidden="true" className={strip}>
          {marks.map((x, i) => (
            <text
              key={x}
              x={at(x)}
              y="12"
              textAnchor={at(x) < 20 ? "start" : at(x) > w - 20 ? "end" : "middle"}
              className="fill-[var(--ink-3)] text-[11px] tabular-nums"
            >
              {said[i]}
            </text>
          ))}
        </svg>
        <span className="col-span-2 text-xs text-ink-3 @max-[440px]:hidden">{by.unit}</span>
      </div>
    </>
  );
}

// The line on which the runs of a planner stand.
const BASE = 25.5;
// More runs than these are one line of marks: a page with thousands of elements would answer slowly.
const MANY = 150;

// So many runs that each is not an element of its own. The pointer finds the nearest one.
function Crowd<T>({
  r,
  by,
  seed,
  at,
  w,
  peek,
  pick,
  leave,
}: {
  r: Line<T>;
  by: Measure<T>;
  seed: (r: T) => number;
  at: (x: number) => number;
  w: number;
  peek: (r: T) => void;
  pick: (r: T) => void;
  leave: () => void;
}) {
  const [near, setNear] = useState<T | null>(null);
  const list = useMemo(() => r.runs.filter((q) => by.of(q) !== null && !(by.log && by.of(q)! <= 0)).map((q) => ({ q, x: at(by.of(q)!) })), [r.runs, by, w]);
  // Marks in the same place are one.
  const d = useMemo(() => [...new Set(list.map((m) => m.x.toFixed(1)))].map((x) => `M${x} ${BASE + 4}v5.5`).join(""), [list]);
  const find = (e: PointerEvent<SVGElement>) => {
    const x = e.clientX - e.currentTarget.querySelector("[data-field]")!.getBoundingClientRect().left;
    let best = list[0];
    for (const m of list) if (Math.abs(m.x - x) < Math.abs(best!.x - x)) best = m;
    if (!best || best.q === near) return;
    setNear(best.q);
    peek(best.q);
  };
  const x = near === null ? null : by.of(near);
  return (
    <g className="cursor-pointer" onPointerMove={find} onPointerLeave={() => (setNear(null), leave())} onClick={() => near !== null && pick(near)}>
      <rect data-field y="4" width={w} height="31" fill="transparent" />
      <path d={d} stroke={r.color} strokeWidth="1.5" opacity="0.45" />
      {/* A new element for each run, which the pointer enters: that is when its words are shown. */}
      {near !== null && x !== null && (
        <g key={seed(near)} data-tip={`#${seed(near)}: ${by.say(x)}`}>
          <path d={`M${at(x)} ${BASE - 8}V35`} stroke={r.color} strokeWidth="2.5" />
          <rect x={at(x) - 3} y="4" width="6" height="31" fill="transparent" />
        </g>
      )}
    </g>
  );
}

// On how many of the common seeds the planner of the row has the better path. Blue for more than half, red for less.
type Side = { key: string; name: string; color: string; style?: number; once: boolean; seen: Seen[] };
export function Duels({ rows, on }: { rows: Side[]; on: string | null }) {
  return (
    <Figure title={t("Who beats whom")} note={t("Of the seeds on which at least one of the two has a path. A path is better than none.")}>
      <Field rows={rows} on={on} />
    </Figure>
  );
}

function Field({ rows, on: lit }: { rows: Side[]; on: string | null }) {
  const on = useContext(Paper) ? null : lit;
  const ink = useInk();
  const [box, w] = useWidth();
  const many = rows.length > 9;
  // The names have the room that they need, and the cells share what is left. Where that is too little for three digits, the
  // names give way, and at last the color alone tells.
  const wide = (names: number) => (w - names) / rows.length - 2;
  const names = wide(many ? 150 : 176) < 22 ? 84 : many ? 150 : 176;
  const digits = wide(names) >= 20;
  return (
    <>
      <div
        ref={box}
        className={`grid gap-[2px] ${many || names < 150 ? "text-[11px]" : "text-xs"}`}
        style={{ gridTemplateColumns: `minmax(${names}px,1fr) repeat(${rows.length}, minmax(0,40px))` }}
      >
        <span />
        {/* Names have no room over the columns. The numbers are those of the rows. */}
        {rows.map((b, i) => (
          <span key={b.key} className="flex h-9 flex-col items-center justify-end gap-1 pb-1" data-tip={b.name}>
            <span className="leading-3 text-ink-3 tabular-nums">{i + 1}</span>
            <Swatch color={b.color} style={b.style} />
          </span>
        ))}
        {rows.map((a, i) => (
          <div key={a.key} className="contents">
            <span className="flex h-7 min-w-0 items-center gap-1.5 pr-2" style={{ opacity: on && on !== a.key ? 0.45 : 1 }}>
              <span className={`${rows.length > 9 ? "w-3.5" : "w-2"} flex-none text-right text-ink-3 tabular-nums`}>{i + 1}</span>
              <Swatch color={a.color} style={a.style} />
              <span className="truncate" data-tip={names < 150 ? a.name : undefined}>
                {a.name}
              </span>
            </span>
            {rows.map((b) => {
              const v = a === b ? null : duel(a.seen, b.seen, { a: a.once, b: b.once });
              // The more seeds, the fuller.
              const ground = `color-mix(in oklab, var(--data-hi) ${((v ?? 0) * 100).toFixed(0)}%, var(--data-lo))`;
              return (
                <span
                  key={b.key}
                  className="grid h-7 place-items-center rounded-[3px] tabular-nums"
                  style={{
                    background: v === null ? "transparent" : ground,
                    color: v === null ? undefined : ink(ground),
                    opacity: on && on !== a.key ? 0.45 : 1,
                  }}
                  data-tip={v === null ? undefined : t("{0} beats {1} on {2} % of the seeds", a.name, b.name, fixed(v * 100, 0))}
                >
                  {v === null ? (a === b ? "" : "–") : digits && fixed(v * 100, 0)}
                </span>
              );
            })}
          </div>
        ))}
      </div>
      <p className="mt-1.5 text-xs text-ink-3">{t("percent of the seeds on which the row is better than the column, a draw as half a seed")}</p>
    </>
  );
}
