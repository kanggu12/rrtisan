// A race: the search of every planner beside the others, all at the same time of the clock or after as many samples.
import { ArrowUpRight, ChevronDown, Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Columns } from "../parts/Columns";
import { Drop, NumberField, Segments } from "../parts/controls";
import { Curves, Figure, Print, TakeChart, type Curve, type Out } from "../parts/Chart";
import { add } from "../state/figures";
import { Swatch } from "../parts/Swatch";
import { columns, lapOf, latest, placed, reached, timed } from "../state/race";
import { alike, changing, comparing, contest, face, lap, lineup, map, planners, raced, type Racer, racers, slots, use } from "../state/store";
import { stage } from "../view/Canvas";
import { fixed, int, meters, ms, num, t } from "../words/words";
import { Key, Scrub, useSpace, useTicks } from "./Playback";
import { openRun } from "./shared";
import { View } from "./View";

const HEAD = 34;
const FOOT = 26;
// The words under a picture stand low in their row, so the picture has a little room over it as well.
const OVER = 9;
const GAP = 12;
// What the bar of the clock takes from the height when it comes at the end.
const BAR = 54;

// What the bar covers, and where on it each planner had its first path and its end.
export function useLap() {
  const list = use(racers);
  const { by } = use(contest);
  return useMemo(() => {
    const at = list.map((r) => {
      const end = r.clock[r.clock.length - 1]!;
      const g = r.run.gains[0];
      return by === "ms" ? { first: g ? g.ms : null, end: end[1] } : { first: g ? g.samples : null, end: end[2] };
    });
    return { span: lapOf(at), at };
  }, [list, by]);
}

export function Race({ setup }: { setup: ReactNode }) {
  const s = use(stage);
  const list = use(racers);
  const m = use(map);
  const of = use(raced);
  const { by } = use(contest);
  const place = use(lap);
  const busy = use(comparing);
  const { span } = useLap();
  const field = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  // A race on another state of the map would show paths through its obstacles.
  const here = alike(of, m) ? list : [];
  const n = here.length;
  // While it runs, those that come later have their boxes already: nothing jumps when one more is done.
  const next = use(lineup).slice(n);
  const wait = busy && alike(of, m) ? next : [];
  const all = n + wait.length;
  const shape = (m.area[1][0]! - m.area[0][0]!) / (m.area[1][1]! - m.area[0][1]!);
  // The last cell holds the costs of all. The bar of the clock is counted before it is there, or the boxes would move when it comes.
  const clock = n > 0 && !busy;
  const high = size.h - (clock ? 0 : BAR);
  const c = all ? columns(all + 1, size.w, high, m.dim === 3 ? Math.max(1.3, shape) : shape, GAP, HEAD + OVER + FOOT) : 1;
  useLayoutEffect(() => {
    const o = new ResizeObserver(([e]) => setSize({ w: e!.contentRect.width, h: e!.contentRect.height }));
    o.observe(field.current!);
    return () => o.disconnect();
  }, []);
  // The bar takes its height at once, and the observer tells of it a moment later: for that moment the boxes would jump.
  useLayoutEffect(() => {
    const r = field.current!.getBoundingClientRect();
    setSize({ w: r.width, h: r.height });
  }, [clock]);
  // The canvas draws into the boxes that the page lays out.
  useLayoutEffect(() => {
    if (!s || !field.current) return;
    s.setBoxes(
      [...field.current.querySelectorAll("[data-box]")].map((e) => {
        const r = e.getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height };
      }),
    );
  }, [s, n, c, size]);
  const x = timed(span, place);
  const now = here.map((r) => {
    const at = reached(r.clock, x, by);
    const k = latest(r.trace.paths, at === Infinity ? r.trace.moments : at).best;
    return { over: at === Infinity, cost: at === Infinity ? r.run.cost : k < 0 ? null : r.trace.paths[k]![3] };
  });
  const least = Math.min(...now.map((q) => q.cost ?? Infinity));
  return (
    <Columns names={[t("Planners"), t("Result")]} left={setup} width="" tools={<View trace={false} race={n > 0} />} below={clock ? <Clock x={x} /> : null}>
      <div
        ref={field}
        className="!pointer-events-none my-3 grid min-h-0 flex-1"
        style={{ gridTemplateColumns: `repeat(${c}, minmax(0, 1fr))`, gridAutoRows: "minmax(0, 1fr)", gap: GAP }}
      >
        {here.map((r, i) => (
          <Lane key={r.planner} of={r} cost={now[i]!.cost} over={now[i]!.over} least={least} />
        ))}
        {wait.map((id) => (
          <Later key={id} id={id} />
        ))}
        {n > 0 && <Costs of={here} x={x} span={span} height={(size.h - GAP * (Math.ceil((all + 1) / c) - 1)) / Math.ceil((all + 1) / c) - HEAD - 2} />}
      </div>
    </Columns>
  );
}

// One that has not run yet.
function Later({ id }: { id: string }) {
  const name = use(planners).find((p) => p.id === id)?.name ?? id;
  use(slots);
  return (
    <section className="lane" aria-label={name}>
      <div className="bar flex flex-none items-center gap-2 border-b border-line px-3" style={{ height: HEAD }}>
        <Swatch {...face(id)} className="size-2.5" />
        <h3 className="min-w-0 flex-1 truncate font-semibold text-ink-3">{name}</h3>
      </div>
    </section>
  );
}

// One planner: its name and what it has, the box for the picture, and when it got there.
function Lane({ of, cost, over, least }: { of: Racer; cost: number | null; over: boolean; least: number }) {
  const name = use(planners).find((p) => p.id === of.planner)?.name ?? of.planner;
  use(slots);
  const { by } = use(contest);
  const g = of.run.gains[0];
  const end = of.clock[of.clock.length - 1]!;
  const say = (msec: number, samples: number) => (by === "ms" ? ms(msec) : t("{0} samples", int(samples)));
  const more = cost === null ? null : (cost / least - 1) * 100;
  const has = (
    <>
      <span className="mono">
        {cost === null ? (
          <span className={over ? "text-bad" : "text-ink-3"}>{over ? t("no path") : t("no path yet")}</span>
        ) : (
          fixed(cost, Math.max(0, 5 - Math.max(0, Math.floor(Math.log10(least)))))
        )}
      </span>
      {more !== null && (
        <span className={`mono w-[62px] text-right ${more < 1e-4 ? "font-semibold" : "text-ink-3"}`}>
          {more < 1e-4 ? t("best") : `+${fixed(more, more < 9.95 ? 2 : more < 99.95 ? 1 : 0)} %`}
        </span>
      )}
    </>
  );
  return (
    <section className="lane @container" aria-label={name} data-over={over}>
      <div className="bar pointer-events-auto flex flex-none items-center gap-2 border-b border-line pr-1 pl-3" style={{ height: HEAD }}>
        <Swatch {...face(of.planner)} className="size-2.5" />
        <h3 className="min-w-0 flex-1 truncate font-semibold @max-[190px]:text-[11px] @max-[190px]:leading-[14px] @max-[190px]:whitespace-normal">{name}</h3>
        <span className="flex flex-none @max-[320px]:hidden">{has}</span>
        <button
          type="button"
          className="btn btn-quiet btn-icon !h-7 !w-7"
          aria-label={t("Open on the Plan page")}
          data-tip={t("Open on the Plan page")}
          onClick={() => openRun(of.run.settings)}
        >
          <ArrowUpRight />
        </button>
      </div>
      <div data-box className="min-h-0 flex-1" style={{ marginTop: OVER }} />
      {/* A narrow box has its name above and what it has below; when it got there stands on the bar. */}
      <div className="flex flex-none items-center justify-between px-3 @min-[320px]:hidden" style={{ height: FOOT }}>
        {has}
      </div>
      <div className="mono flex flex-none items-center justify-between px-3 whitespace-nowrap text-ink-3 @max-[320px]:hidden" style={{ height: FOOT }}>
        <span>{g && cost !== null ? t("First path {0}", say(g.ms, g.samples)) : ""}</span>
        <span>{over ? t("Done {0}", say(end[1], end[2])) : ""}</span>
      </div>
    </section>
  );
}

// Who is ahead: the best cost of each planner over the race, with the place of the bar in it.
function Costs({ of, x, span, height }: { of: Racer[]; x: number; span: [number, number]; height: number }) {
  const list = use(planners);
  const { by } = use(contest);
  const m = use(map);
  use(slots);
  const curves: Curve[] = useMemo(
    () =>
      of.map((r) => ({
        key: r.planner,
        name: list.find((p) => p.id === r.planner)?.name ?? r.planner,
        ...face(r.planner),
        step: true,
        p: r.run.gains.map((g) => [Math.max(span[0], g[by]), g.cost] as [number, number]),
      })),
    [of, by, span, list],
  );
  const title = t("Cost over the race");
  const [out, setOut] = useState<Out | null>(null);
  const none = curves.every((c) => !c.p.length);
  // What falls at the very end lies beside the line of the clock and not under it.
  const past = span[1] * (span[1] / span[0]) ** 0.04;
  const chart = (h: number) => (
    <Curves
      name={title}
      height={h}
      curves={curves}
      ax={{ ...(by === "ms" ? { label: t("planning time"), unit: "ms" } : { label: t("samples") }), log: true, from: span[0], to: past }}
      ay={changing(m) ? { label: t("action") } : { label: t("length"), unit: meters(m) }}
      at={Math.max(span[0], x)}
      onPick={(v) => lap.set(Math.min(1, placed(span, v)))}
    />
  );
  const body = (
    <Figure title={title} keys={curves}>
      {chart(260)}
    </Figure>
  );
  return (
    <section className="lane !overflow-visible" aria-label={title}>
      <div className="bar pointer-events-auto flex flex-none items-center border-b border-line pr-1 pl-3" style={{ height: HEAD }}>
        <h3 className="min-w-0 flex-1 truncate font-semibold">{title}</h3>
        {!none && <TakeChart onTake={setOut} onAdd={() => add({ title, about: m.name || "", body })} />}
      </div>
      {none ? (
        <p className="grid flex-1 place-items-center text-ink-3">{t("No path")}</p>
      ) : (
        <div className="pointer-events-auto px-2 pt-1">{height > 80 && chart(height - 10)}</div>
      )}
      {/* On the page the boxes tell the planners apart; the file has a key. */}
      {out && (
        <Print as={out} name={m.name ? `${m.name}, ${title}` : title} done={() => setOut(null)}>
          {body}
        </Print>
      )}
    </section>
  );
}

// The race that the bar has begun to play last.
let begun: unknown = null;

// The bar of the race: a decade of the clock takes as long as any other.
function Clock({ x }: { x: number }) {
  const { by, seconds } = use(contest);
  const place = use(lap);
  const list = use(racers);
  const name = use(planners);
  const { span, at } = useLap();
  const [on, setOn] = useState(false);
  const set = (v: Partial<ReturnType<typeof contest.get>>) => contest.set({ ...contest.get(), ...v });
  useTicks(on, (dt) => {
    const v = lap.get() + dt / seconds;
    lap.set(Math.min(1, v));
    if (v >= 1) setOn(false);
  });
  // A race that has just been run begins at once; one that has been seen stays where it was left.
  useEffect(() => {
    if (list === begun) return;
    begun = list;
    lap.set(0);
    setOn(true);
  }, [list]);
  const go = (v: number) => (setOn(false), lap.set(v));
  const start = () => {
    if (!on && place >= 1) lap.set(0);
    setOn(!on);
  };
  useSpace(start);
  const marks = useMemo(() => {
    const out: number[] = [];
    for (let k = Math.ceil(Math.log10(span[0])); 10 ** k < span[1]; k++) out.push(10 ** k);
    // Not where its number would hang over the end of the bar.
    return out.filter((v) => placed(span, v) > 0.02 && placed(span, v) < 0.97);
  }, [span]);
  const say = (v: number) => (by === "ms" ? ms(v) : int(v));
  return (
    <div className="pane @container">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2">
        <div className="w-40 flex-none">
          <Segments
            label={t("Compared at")}
            value={by}
            onChange={(by) => set({ by })}
            options={[
              { value: "ms", label: t("Time"), tip: t("All at the same time of the clock. Every planner was timed alone on one thread, without a record.") },
              { value: "samples", label: t("Samples"), tip: t("All after the same number of samples, whatever each one costs.") },
            ]}
          />
        </div>
        <div className="flex flex-none items-center">
          <Key label={t("To the beginning")} onClick={() => go(0)}>
            <SkipBack />
          </Key>
          <Key label={on ? t("Pause") : t("Play")} onClick={start}>
            {on ? <Pause /> : <Play />}
          </Key>
          <Key label={t("To the end")} onClick={() => go(1)}>
            <SkipForward />
          </Key>
          <Drop label={t("Speed")} className="btn btn-quiet btn-icon !w-6" tip={t("Speed")} button={<ChevronDown />}>
            {() => (
              <div className="w-52 p-3">
                <NumberField label={t("Whole race in")} value={seconds} onChange={(v) => set({ seconds: v! })} min={1} max={600} step={2} unit="s" />
              </div>
            )}
          </Drop>
        </div>
        <Scrub
          at={place}
          to={1}
          onChange={go}
          label={t("Race")}
          value={say(x)}
          over={
            <>
              {marks.map((v) => (
                <span
                  key={v}
                  className="mono pointer-events-none absolute top-0 -translate-x-1/2 text-[11px] text-ink-3"
                  style={{ left: `${placed(span, v) * 100}%` }}
                >
                  {by === "ms" ? num(v, 3) : int(v)}
                </span>
              ))}
              {/* When each planner had its first path, on the bar itself: above it stand the numbers. */}
              {list.map((r, i) =>
                at[i]!.first === null ? null : (
                  <span
                    key={r.planner}
                    className="absolute bottom-[2px] flex -translate-x-1/2 bg-[var(--panel)] p-[1.5px]"
                    style={{ left: `${placed(span, at[i]!.first!) * 100}%` }}
                    data-tip={t("{0}, first path {1}", name.find((p) => p.id === r.planner)?.name ?? r.planner, say(at[i]!.first!))}
                  >
                    <Swatch {...face(r.planner)} />
                  </span>
                ),
              )}
            </>
          }
        />
        <div className="mono w-24 flex-none text-right">{say(x)}</div>
      </div>
    </div>
  );
}
