// The two time bars: how the search went, sample by sample, and the way of the vehicle, second by second.
import { ChevronDown, Flag, GitFork, Pause, Play, RotateCw, SkipBack, SkipForward, Video, Wind as Air } from "lucide-react";
import { useEffect, useMemo, useRef, useState, useSyncExternalStore, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { Dial, Drop, NumberField, Segments } from "../parts/controls";
import { useWidth } from "../parts/Chart";
import { free } from "../parts/keys";
import { alike, changing, clock, type Done, gale, held, map, mode, moment, mute, seen, shown, sortiesOf, trial, trialOf, use, wind } from "../state/store";
import type { Flight } from "../engine/types";
import { bar, known, stage, stride } from "../view/Canvas";
import { step as graduation } from "../view/scales";
import { least, most } from "../state/stats";
import { type Events, type Step, stepsOf } from "../state/steps";
import { pace } from "../view/shape";
import { fixed, int, num, swift, t } from "../words/words";

// A bar over a span of time. What stands behind it is drawn by the caller in a box of 100 by 36.
export function Scrub({
  at,
  to,
  onChange,
  label,
  value,
  children,
  over,
}: {
  at: number;
  to: number;
  onChange: (v: number) => void;
  label: string;
  value: string;
  children?: ReactNode;
  over?: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const move = (e: PointerEvent) => {
    const r = box.current!.getBoundingClientRect();
    onChange(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * to);
  };
  const keys = (e: KeyboardEvent) => {
    const by = { ArrowRight: 1, ArrowLeft: -1, PageUp: 10, PageDown: -10 }[e.key];
    if (e.key === "Home") onChange(0);
    else if (e.key === "End") onChange(to);
    else if (by) onChange(Math.min(to, Math.max(0, at + (by * to) / 200)));
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  const p = to > 0 ? (Math.min(at, to) / to) * 100 : 0;
  // The graduation under the line, as fine as its width allows.
  const [scale, wide] = useWidth();
  const ticks = useMemo(() => {
    if (!(to > 0) || wide < 40) return ["", ""];
    const [big, parts] = graduation((46 * to) / wide);
    const out: [string, string] = ["", ""];
    for (let i = 0; (i * big) / parts <= to * (1 + 1e-9); i++)
      out[i % parts ? 1 : 0] += `M${((i * big) / parts / to) * 100} ${i % parts ? "33V34.5" : "33V36"}`;
    return out;
  }, [to, wide]);
  return (
    <div
      ref={box}
      className="scrub min-w-24 flex-1 basis-28"
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={to}
      aria-valuenow={at}
      aria-valuetext={value}
      onKeyDown={keys}
      onPointerDown={(e) => (e.currentTarget.setPointerCapture(e.pointerId), move(e))}
      onPointerMove={(e) => e.buttons && move(e)}
    >
      <svg className="absolute inset-0 h-full w-full overflow-visible" viewBox="0 0 100 36" preserveAspectRatio="none" aria-hidden="true">
        {children}
        {ticks.map((d, i) => (
          <path key={i} d={d} stroke="var(--ink-3)" strokeOpacity={i ? 0.5 : 0.9} strokeWidth="1" vectorEffect="non-scaling-stroke" />
        ))}
      </svg>
      <div ref={scale} className="absolute inset-x-0 bottom-[5px] h-[2px] bg-[var(--track)]" />
      <div className="absolute bottom-[5px] left-0 h-[2px] bg-[var(--ink)]" style={{ width: `${p}%` }} />
      {over}
      {/* A needle over the curve, with a grip on the line. */}
      <div className="absolute top-0.5 bottom-1.5 w-px -translate-x-1/2 bg-[var(--ink)] opacity-45" style={{ left: `${p}%` }} />
      <div className="absolute bottom-[1px] h-2.5 w-[7px] -translate-x-1/2 rounded-[2px] bg-[var(--ink)]" style={{ left: `${p}%` }} />
    </div>
  );
}

// Calls back on every picture while on, with the seconds that have passed.
export function useTicks(on: boolean, f: (dt: number) => void) {
  const now = useRef(f);
  now.current = f;
  useEffect(() => {
    if (!on) return;
    let last = performance.now();
    let id = requestAnimationFrame(function go(t) {
      now.current(Math.min(0.1, (t - last) / 1000));
      last = t;
      id = requestAnimationFrame(go);
    });
    return () => cancelAnimationFrame(id);
  }, [on]);
}

export const Key = ({ label, onClick, children, on, off }: { label: string; onClick: () => void; children: ReactNode; on?: boolean; off?: boolean }) => (
  <button
    type="button"
    className={`btn btn-quiet ${typeof children === "string" ? "!px-2" : "btn-icon"}`}
    aria-label={label}
    data-tip={label}
    aria-pressed={on}
    disabled={off}
    onClick={onClick}
  >
    {children}
  </button>
);

// The pane of the bar, which tells what is in it how much room there is.
function Bar({ children }: { children: (w: number) => ReactNode }) {
  const [box, w] = useWidth();
  return (
    <div ref={box} className="pane pointer-events-auto">
      {children(w)}
    </div>
  );
}

export function Playback() {
  const d = use(shown);
  const which = use(bar);
  const m = use(map);
  const page = use(mode);
  const moving = changing(m);
  const plan = page === "plan" && !!d;
  const [seen_, blown] = [use(seen), use(held)];
  const [of, storm] = [use(sortiesOf), use(gale)];
  use(trial);
  const what = trialOf(m);
  // Flights over another map are not to be seen on this one, and so not to be played.
  const sortie = page === "flight" && what === "again" && alike(of, m) ? seen_ : null;
  // A flight that was only summed up has no course to play.
  const got = page !== "flight" ? undefined : what === "again" ? sortie?.flight : alike(storm?.of ?? null, m) ? blown?.flight : undefined;
  const other = got && got.track.length > 1 ? got : undefined;
  if (!plan && !moving && !other) return null;
  // Without a run there is only the time of the map.
  // A path that was not searched here has nothing to show of a search.
  const flight = !plan || which === "flight" || mute(d);
  return (
    <Bar>
      {(w) => (
        <>
          {/* In a narrow window the scale and its numbers get a row of their own, over the keys: those stay where they are. */}
          <div className="flex flex-wrap-reverse items-center gap-x-3 gap-y-2 px-3 py-2">
            {plan && !mute(d) && (
              <div className="w-40 flex-none">
                <Segments
                  label={t("Time bar")}
                  value={which}
                  onChange={(v) => bar.set(v)}
                  options={[
                    { value: "search", label: t("Search"), tip: t("How the planner searched") },
                    {
                      value: "flight",
                      label: moving ? t("Time") : t("Flight"),
                      tip: moving ? t("The map and the vehicle at every second") : t("The vehicle on the path"),
                    },
                  ]}
                />
              </div>
            )}
            {/* What does not fit moves into a menu, by the width of the bar itself: it lies between two panes. */}
            {flight ? (
              <Way
                f={plan ? d?.flight : other}
                cycles={sortie?.flown.steps.map((q) => q.t)}
                windy={plan || !!sortie}
                tight={w < 460}
                moving={moving}
                duration={m.duration ?? 0}
              />
            ) : (
              <Search d={d!} tight={w < 540} />
            )}
          </div>
        </>
      )}
    </Bar>
  );
}

function Search({ d, tight }: { d: Done; tight: boolean }) {
  const at = use(moment);
  const [on, setOn] = useState(false);
  const [custom, setCustom] = useState(500);
  const [seconds, setSeconds] = useState(6);
  const end = d.trace?.moments ?? 0;
  const now = Math.min(at, end);
  const go = (v: number, by: number) => {
    stride.set(Math.max(1, by));
    moment.set(v >= end ? Infinity : Math.max(0, Math.round(v)));
  };
  // Small runs in steps that can be followed, large ones within a few seconds. The steps in which a path is pulled tight are
  // few, and each is worth a look: they get up to half of the time.
  const pulls = useMemo(() => new Set((d.trace?.paths ?? []).filter((p) => p[4] === 2).map((p) => p[2])), [d.trace]);
  const whole = Math.min(seconds, (end * seconds) / 8);
  const slow = pulls.size ? Math.min(0.045, whole / 2 / pulls.size) : 0;
  const fast = (whole - slow * pulls.size) / Math.max(1, end - pulls.size);
  const exact = useRef(0);
  useTicks(on, (dt) => {
    let [x, left] = [Math.max(exact.current, now), dt];
    while (left > 0 && x < end) {
      const k = Math.floor(x) + 1;
      const each = Math.max(pulls.has(k) ? slow : fast, 1e-9);
      if ((k - x) * each > left) {
        x += left / each;
        break;
      }
      left -= (k - x) * each;
      x = k;
    }
    exact.current = x;
    if (Math.floor(x) > now) go(x, pulls.has(Math.floor(x)) ? 1 : (x - now) * 4);
    if (x >= end) setOn(false);
  });
  useEffect(() => setOn(false), [d.id]);
  // A path that needed no search, such as the straight way, has no steps to go through.
  const none = end === 0;
  const play = () => {
    if (on || none) return setOn(false);
    exact.current = now >= end ? 0 : now;
    if (now >= end) go(0, 1);
    setOn(true);
  };
  useSpace(play);
  const step = (by: number) => {
    setOn(false);
    go((now >= end && by > 0 ? 0 : now) + by, by);
  };
  // Cost over the moments, as steps that go down.
  const best = useMemo(() => (d.trace?.paths ?? []).filter((p) => p[4] === 0), [d.trace]);
  const curve = useMemo(() => {
    if (!best.length || !end) return "";
    const [lo, hi] = [least(best.map((p) => p[3])), most(best.map((p) => p[3]))];
    const y = (c: number) => (hi > lo ? 24 - ((c - lo) / (hi - lo)) * 20 : 14);
    let s = "";
    best.forEach((p, i) => (s += `${i ? `H${(p[2] / end) * 100}V` : `M${(p[2] / end) * 100} `}${y(p[3])}`));
    return `${s}H100`;
  }, [best, end]);
  const cost = useMemo(() => known(d, at).cost, [d, at]);
  const steps = [-1, 1, 10, 100, custom].map((n, i) => (
    <Key key={i} off={none} label={n === -1 ? t("One step back") : n === 1 ? t("One step") : t("{0} steps", int(n))} onClick={() => step(n)}>
      {n < 0 ? "−1" : `+${n}`}
    </Key>
  ));
  // From event to event; behind the last one it goes on with the first.
  const told = useMemo(() => (d.trace && end ? stepsOf(d.trace) : null), [d.trace, end]);
  const next = (kind: keyof Events) => {
    setOn(false);
    go((now < end ? told!.next(kind, now) : null) ?? told!.events[kind][0]!, 1);
  };
  const events = (
    [
      ["paths", t("Next path"), Flag],
      ["rewired", t("Next rewiring"), GitFork],
      ["again", t("Next new beginning"), RotateCw],
    ] as const
  ).filter(([kind]) => told?.events[kind].length);
  // The keys that step through a film.
  const keyed = useRef(step);
  keyed.current = step;
  useEffect(() => {
    const key = (e: globalThis.KeyboardEvent) => {
      const by = { ",": -1, ".": 1 }[e.key];
      if (!by || none || !free(e)) return;
      e.preventDefault();
      keyed.current(by);
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [none]);
  return (
    <>
      {/* It stands above the keys, so that they stay under the pointer when it comes. */}
      {told && now < end && <Happened s={told.at(now)} at={now} attempts={told.events.again.length ? [told.begun(now), told.events.again.length] : null} />}
      <div className="flex flex-none items-center">
        <Key off={none} label={t("To the beginning")} onClick={() => (setOn(false), go(0, 1))}>
          <SkipBack />
        </Key>
        <Key off={none} label={on ? t("Pause") : t("Play")} onClick={play}>
          {on ? <Pause /> : <Play />}
        </Key>
        <Key off={none} label={t("To the end")} onClick={() => (setOn(false), go(end, 1))}>
          <SkipForward />
        </Key>
        {!tight && <span className="mx-1 h-5 w-px bg-line" />}
        {!tight && steps}
        <Drop label={t("Step and speed")} className="btn btn-quiet btn-icon !w-6" tip={t("Step and speed")} button={<ChevronDown />}>
          {() => (
            <div className="grid w-52 gap-3 p-3">
              {tight && <div className="-mx-2 flex justify-between">{steps}</div>}
              {tight && events.length > 1 && (
                <div className="-mx-2 grid">
                  {events.slice(1).map(([kind, label, Icon]) => (
                    <button key={kind} type="button" className="btn btn-quiet !justify-start !px-2" onClick={() => next(kind)}>
                      <Icon />
                      {label}
                    </button>
                  ))}
                </div>
              )}
              <NumberField label={t("Own step")} value={custom} onChange={(x) => setCustom(x!)} min={1} max={5_000_000} whole />
              <NumberField label={t("Whole search in")} value={seconds} onChange={(x) => setSeconds(x!)} min={0.5} max={600} step={1} unit="s" />
            </div>
          )}
        </Drop>
        {(tight ? events.slice(0, 1) : events).map(([kind, label, Icon]) => (
          <Key key={kind} label={label} onClick={() => next(kind)}>
            <Icon />
          </Key>
        ))}
      </div>
      {/* The scale and its numbers stay together where they need a row of their own. */}
      <div className="flex min-w-60 flex-1 items-center gap-3">
        <Scrub at={now} to={end} onChange={(v) => (setOn(false), go(v, end / 400))} label={t("Search")} value={t("Step {0} of {1}", int(now), int(end))}>
          <path d={curve} fill="none" stroke="var(--gold)" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
        </Scrub>
        <div className="mono w-32 flex-none text-right leading-4">
          <div>{d.trace ? `${int(now)} / ${int(end)}` : t("Loading")}</div>
          <div className="text-gold-ink">{cost === null ? <span className="text-ink-3">{t("no path yet")}</span> : num(cost, 6)}</div>
        </div>
      </div>
    </>
  );
}

// What the step that is looked at has done. Every number has its place, so that it can be followed while the search runs.
function Happened({ s, at, attempts }: { s: Step; at: number; attempts: [number, number] | null }) {
  const m = use(map);
  const p = s.sample;
  const place = p ? [...p.subarray(0, m.dim), ...(changing(m) ? [p[3]!] : [])].map((x) => fixed(x, 1)).join(" ") : "";
  // As many letters as the farthest corner of the map takes.
  const ends = [...m.area[1].slice(0, m.dim), ...(changing(m) ? [m.duration!] : [])];
  const wide = ends.reduce((n, x) => n + fixed(x, 1).replace(",", "").length + 1, -1);
  // The last step of tightening or weaving a path can be the best one so far.
  const path: [string, string] =
    s.best !== null
      ? [t("Best path"), num(s.best, 6)]
      : s.tight !== null
        ? [t("Pulled tight"), num(s.tight, 6)]
        : s.candidate !== null
          ? [t("Candidate"), num(s.candidate, 6)]
          : [t("Best path"), ""];
  const cells: [string, string, string?][] = [
    ...(attempts ? [[t("Attempt"), t("number {0} of {1}", int(attempts[0] + 1), int(attempts[1] + 1))] as [string, string]] : []),
    [s.samples > 1 ? t("Samples") : t("Sample"), s.samples > 1 ? int(s.samples) : place],
    [t("Lines tested"), s.tested ? int(s.tested) : ""],
    [t("Lines blocked"), s.blocked ? int(s.blocked) : ""],
    [t("New branches"), s.grown ? int(s.grown) : ""],
    [t("Rewired"), s.rewired ? int(s.rewired) : ""],
    [t("Removed"), s.gone ? int(s.gone) : ""],
    [...path, "text-gold-ink"],
  ];
  return (
    <dl className="order-first flex w-full flex-wrap gap-x-4 gap-y-1 border-b border-line pb-2" aria-label={t("Step {0}", int(at))}>
      {cells.map(([k, v, tone], i) => (
        <div key={i}>
          <dt className="text-xs whitespace-nowrap text-ink-3">{k}</dt>
          {/* A place has always the same room, so that the others stay where they are. */}
          <dd style={{ minWidth: i === +!!attempts ? `${wide}ch` : undefined }} className={`mono whitespace-nowrap ${v ? (tone ?? "") : "text-ink-3"}`}>
            {v || "–"}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Way({
  f,
  cycles,
  windy,
  tight,
  moving,
  duration,
}: {
  f?: Flight;
  cycles?: number[];
  windy: boolean;
  tight: boolean;
  moving: boolean;
  duration: number;
}) {
  const at = use(clock);
  const [on, setOn] = useState(false);
  const [rate, setRate] = useState(1);
  const end = moving ? duration : (f?.seconds ?? 0);
  useTicks(on, (dt) => {
    const v = clock.get() + dt * rate;
    clock.set(Math.min(end, v));
    if (v >= end) setOn(false);
  });
  const play = () => {
    if (!on && at >= end) clock.set(0);
    setOn(!on);
  };
  useSpace(play);
  // The speed of the vehicle behind the bar.
  const curve = useMemo(() => {
    if (!f || !end) return "";
    const v = f.track.map((q) => Math.hypot(q[4]!, q[5]!, q[6]!));
    const top = Math.max(most(v), 1e-9);
    const k = Math.max(1, Math.floor(v.length / 300));
    return v.flatMap((x, i) => (i % k ? [] : [`${i ? "L" : "M"}${((f.track[i]![0]! / end) * 100).toFixed(2)} ${(25 - (x / top) * 20).toFixed(2)}`])).join("");
  }, [f, end]);
  const speed = f?.track.length ? pace(f.track, at) : null;
  return (
    <>
      <div className="flex flex-none items-center">
        <Key label={t("To the beginning")} onClick={() => (setOn(false), clock.set(0))}>
          <SkipBack />
        </Key>
        <Key label={on ? t("Pause") : t("Play")} onClick={play}>
          {on ? <Pause /> : <Play />}
        </Key>
        <span className="mx-1 h-5 w-px bg-line" />
        {tight ? (
          // One key goes round them.
          <div className="flex w-11 justify-center">
            <Key label={t("{0} times as fast", rate)} onClick={() => setRate(rate === 1 ? 4 : rate === 4 ? 0.25 : 1)}>{`${rate}×`}</Key>
          </div>
        ) : (
          [0.25, 1, 4].map((r) => <Key key={r} label={t("{0} times as fast", r)} on={rate === r} onClick={() => setRate(r)}>{`${r}×`}</Key>)
        )}
        {windy && <Weather />}
        {f && <Follow />}
      </div>
      <div className="flex min-w-60 flex-1 items-center gap-3">
        <Scrub at={at} to={end} onChange={(v) => (setOn(false), clock.set(v))} label={t("Time")} value={`${fixed(at, 2)} s`}>
          {cycles && cycles.length < 200 && (
            <path d={cycles.map((q) => `M${(q / end) * 100} 26V31`).join("")} stroke="var(--ink-3)" strokeWidth="1" vectorEffect="non-scaling-stroke" />
          )}
          <path d={curve} fill="none" stroke="var(--ink-3)" strokeWidth="1.25" vectorEffect="non-scaling-stroke" />
          {f?.broken != null && end > 0 && (
            <path d={`M${(f.broken / end) * 100} 0V31`} stroke="var(--bad-dot)" strokeWidth="2" vectorEffect="non-scaling-stroke" />
          )}
          {f?.clearance != null && f.broken === null && end > 0 && (
            <path
              d={`M${(f.closest_at / end) * 100} 3V28`}
              stroke={f.hit ? "var(--bad-dot)" : "var(--ink-3)"}
              strokeWidth="1.25"
              strokeDasharray="2 2"
              vectorEffect="non-scaling-stroke"
            />
          )}
        </Scrub>
        <div className="mono w-28 flex-none text-right leading-4">
          <div>{`${fixed(at, 2)} / ${fixed(end, 2)} s`}</div>
          {speed !== null && <div className="text-ink-3">{swift(speed, map.get().dim)}</div>}
        </div>
      </div>
    </>
  );
}

// The wind that the vehicle flies in.
function Weather() {
  const w = use(wind);
  const m = use(map);
  const set = (x: Partial<typeof w>) => wind.set({ ...wind.get(), ...x });
  return (
    <Drop
      label={t("Wind")}
      tip={t("Wind")}
      className={`btn btn-quiet ${w.speed > 0 ? "!px-2" : "btn-icon"}`}
      button={
        <>
          <Air />
          {w.speed > 0 && <span className="mono">{num(w.speed, 3)}</span>}
        </>
      }
    >
      {() => (
        <div className="grid w-64 gap-3 p-3">
          <div className="flex items-end gap-3">
            <Dial label={t("Direction of the wind")} value={w.to} onChange={(to) => set({ to })} />
            <div className="grid flex-1 gap-2">
              <NumberField
                label={t("Wind")}
                value={w.speed}
                onChange={(x) => set({ speed: x! })}
                min={0}
                max={m.vehicle.speed * 2}
                step={m.dim === 3 ? 1 : m.vehicle.speed / 20}
                unit={m.dim === 3 ? "m/s" : "/s"}
                tip={m.dim === 3 ? t("Mean speed ten meters above the ground. It grows with the height.") : t("Mean speed in units of the map.")}
              />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <NumberField
              label={t("Gusts")}
              value={Math.round(w.gusts * 100)}
              onChange={(x) => set({ gusts: x! / 100 })}
              min={0}
              max={500}
              step={25}
              unit="%"
              tip={t("Strength of the turbulence; 100 % is usual for the speed.")}
            />
            <NumberField label={t("Seed")} value={w.seed} onChange={(x) => set({ seed: x! })} min={0} whole />
          </div>
        </div>
      )}
    </Drop>
  );
}

// The camera goes with the vehicle.
function Follow() {
  const s = use(stage);
  // The view itself knows: other keys end it as well.
  const on = useSyncExternalStore(
    (f) => (s?.drawn.add(f), () => void s?.drawn.delete(f)),
    () => !!s?.chasing,
  );
  useEffect(() => () => s?.setChase(false), [s]);
  const label = on ? t("Whole map") : t("Go with the vehicle");
  return (
    <Key label={label} on={on} onClick={() => s?.setChase(!on)}>
      <Video />
    </Key>
  );
}

// The space bar plays, unless something that takes it has the keyboard.
export function useSpace(f: () => void) {
  const now = useRef(f);
  now.current = f;
  useEffect(() => {
    const key = (e: globalThis.KeyboardEvent) => {
      if (e.key !== " " || !free(e)) return;
      e.preventDefault();
      now.current();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
}
