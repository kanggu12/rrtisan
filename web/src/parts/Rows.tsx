// Tables of runs as pictures: every row a planner, every mark a run.
import type { ReactNode } from "react";
import { duel, quantile, ticks, type Seen } from "../stats";
import { fixed, num, t } from "../words";
import { useWidth } from "./Chart";

// What can be read off a run: its name, its value, whether less is better, and whether it spans decades.
export type Measure<T> = { id: string; label: () => string; of: (r: T) => number | null; log?: boolean; more?: boolean; say: (x: number) => string };
export type Line<T> = { key: string; name: string; color: string; runs: T[]; of: number };

export const spread = <T,>(rows: T[], m: Measure<T>) => rows.flatMap((r) => (m.of(r) === null ? [] : [m.of(r)!])).sort((a, b) => a - b);

// Each planner as a line of runs on one axis: where they lie, their middle half and their median.
export function Rows<T>({
  rows,
  by,
  seed,
  ok: good,
  on,
  onKey,
  pick,
  head,
  solved,
}: {
  rows: Line<T>[];
  by: Measure<T>;
  seed: (r: T) => number;
  ok: (r: T) => boolean;
  on: string | null;
  onKey: (k: string | null) => void;
  pick: (r: T) => void;
  head: ReactNode;
  solved?: string;
}) {
  const [box, w] = useWidth();
  const all = rows.map((r) => ({ r, v: spread(r.runs, by) }));
  const flat = all.flatMap((a) => a.v).filter((x) => !by.log || x > 0);
  const [lo, hi] = flat.length ? [Math.min(...flat), Math.max(...flat)] : [0, 1];
  const f = by.log ? (x: number) => Math.log10(Math.max(x, 1e-9)) : (x: number) => x;
  const at = (x: number) => 6 + (hi > lo ? (f(x) - f(lo)) / (f(hi) - f(lo)) : 0.5) * Math.max(1, w - 12);
  const med = all.map((a) => (a.v.length ? quantile(a.v, 0.5) : NaN)).filter(Number.isFinite);
  const top = by.more ? Math.max(...med) : Math.min(...med);
  // The names keep their room; in a narrow pane the numbers and the gaps give way first.
  const cols = "grid grid-cols-[158px_minmax(0,1fr)_62px_44px] items-center gap-x-2 @[520px]:grid-cols-[190px_minmax(0,1fr)_74px_64px] @[520px]:gap-x-3";
  return (
    <figure>
      <div className={`${cols} mb-1 text-xs text-ink-3`}>
        <div className="col-span-2 max-w-[190px] text-[13px] text-ink">{head}</div>
        <span className="text-right">{t("median")}</span>
        <span className="text-right">{solved ?? t("solved")}</span>
      </div>
      <div className="relative">
        {all.map(({ r, v }, i) => {
          const [a, m, b] = v.length ? [0.25, 0.5, 0.75].map((p) => quantile(v, p)) : [NaN, NaN, NaN];
          const ok = r.runs.filter((q) => good(q)).length;
          return (
            <div
              key={r.key}
              className={`${cols} -mx-2 h-[30px] px-2 transition-colors`}
              style={{ background: on === r.key ? "var(--accent-soft)" : undefined }}
              onPointerEnter={() => onKey(r.key)}
              onPointerLeave={() => onKey(null)}
            >
              <span className="flex min-w-0 items-center gap-2">
                <span className="size-2 flex-none" style={{ background: r.color }} />
                <span className="truncate">{r.name}</span>
              </span>
              <div ref={i ? undefined : box} className="h-full min-w-0">
                <svg width={w} height="30" className="block" role="img" aria-label={v.length ? `${r.name}: ${by.say(m!)}` : r.name}>
                  <path d={`M0 15.5H${w}`} className="stroke-[var(--line)]" />
                  {v.length > 1 && <rect x={at(a!)} y="10" width={Math.max(1, at(b!) - at(a!))} height="11" fill={r.color} opacity="0.3" />}
                  {r.runs.map((q) => {
                    const x = by.of(q);
                    return x === null || (by.log && x <= 0) ? null : (
                      <g key={seed(q)} data-tip={`#${seed(q)}: ${by.say(x)}`} className="cursor-pointer" onPointerEnter={() => pick(q)}>
                        <rect x={at(x) - 3} y="4" width="6" height="22" fill="transparent" />
                        <path d={`M${at(x).toFixed(1)} 8V23`} stroke={r.color} strokeWidth="1.5" opacity={v.length > 60 ? 0.45 : 0.75} />
                      </g>
                    );
                  })}
                  {v.length > 0 && <path d={`M${at(m!)} 5V26`} className="stroke-[var(--ink)]" strokeWidth="2.5" />}
                </svg>
              </div>
              <span className={`mono text-right ${m === top ? "font-semibold" : ""}`}>{v.length ? by.say(m!) : "–"}</span>
              <span className={`mono text-right ${ok < r.runs.length ? "text-[var(--warn)]" : "text-ink-3"}`}>{`${ok}/${r.of}`}</span>
            </div>
          );
        })}
        <div className={cols}>
          <span />
          <svg width={w} height="16" aria-hidden="true">
            {flat.length > 0 &&
              ticks(lo, hi, Math.max(2, Math.floor(w / 70)), by.log).map((x) => (
                <text
                  key={x}
                  x={at(x)}
                  y="12"
                  textAnchor={at(x) < 20 ? "start" : at(x) > w - 20 ? "end" : "middle"}
                  className="fill-[var(--ink-3)] text-[11px] tabular-nums"
                >
                  {num(x, 4)}
                </text>
              ))}
          </svg>
        </div>
      </div>
    </figure>
  );
}

// On how many of the common seeds the planner of the row has the better path. Blue for more than half, red for less.
export function Duels({ rows, on }: { rows: { key: string; name: string; color: string; once: boolean; seen: Seen[] }[]; on: string | null }) {
  return (
    <figure>
      <figcaption className="mb-1 flex min-h-[30px] items-center font-semibold">
        <span data-tip={t("Share of seeds on which the planner of the row finds the better path than the one of the column. A draw counts half.")}>
          {t("Who beats whom")}
        </span>
      </figcaption>
      <div className="grid gap-[2px] text-xs" style={{ gridTemplateColumns: `minmax(0,160px) repeat(${rows.length}, minmax(0,1fr))` }}>
        <span />
        {rows.map((b) => (
          <span key={b.key} className="flex h-6 items-end justify-center pb-1" data-tip={b.name}>
            <span className="size-2.5" style={{ background: b.color }} />
          </span>
        ))}
        {rows.map((a) => (
          <div key={a.key} className="contents">
            <span className="flex h-7 min-w-0 items-center gap-1.5 pr-2" style={{ opacity: on && on !== a.key ? 0.45 : 1 }}>
              <span className="size-2.5 flex-none" style={{ background: a.color }} />
              <span className="truncate">{a.name}</span>
            </span>
            {rows.map((b) => {
              const v = a === b ? null : duel(a.seen, b.seen, { a: a.once, b: b.once });
              // From grey in the middle to full at the ends.
              const k = v === null ? 0 : Math.abs(v - 0.5) * 2;
              return (
                <span
                  key={b.key}
                  className="grid h-7 place-items-center tabular-nums"
                  style={{
                    background:
                      v === null ? "transparent" : `color-mix(in oklab, ${v > 0.5 ? "var(--p1)" : "var(--bad-dot)"} ${(k * 78).toFixed(0)}%, var(--track))`,
                    color: k > 0.55 ? "#fff" : "var(--ink)",
                    opacity: on && on !== a.key ? 0.45 : 1,
                  }}
                  data-tip={v === null ? undefined : t("{0} beats {1} on {2} % of the seeds", a.name, b.name, fixed(v * 100, 0))}
                >
                  {v === null ? "" : fixed(v * 100, 0)}
                </span>
              );
            })}
          </div>
        ))}
      </div>
      <p className="mt-1.5 text-xs text-ink-3">{t("percent of the seeds on which the row is better than the column")}</p>
    </figure>
  );
}
