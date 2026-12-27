// One run from several sides: how its cost fell, how the vehicle flies the path, how near it comes to the
// obstacles, how sharply it turns, and where the work went. The charts of the flight move the vehicle on the map.
import { useEffect, useMemo, useState } from "react";
import { Curves, Figure, Histogram, Scatter, Split } from "../parts/Chart";
import { least, quantile } from "../state/stats";
import { About } from "../parts/paper";
import { changing, clock, type Done, endStand, map, moment, mute, show, stand, standing, stoodOf, tint, use } from "../state/store";
import { rounded } from "../view/arcs";
import { bar, stage, stride } from "../view/Canvas";
import { fixed, int, meters, ms, num, per, t } from "../words/words";

export function Analysis({ d, group }: { d: Done; group: Done[] }) {
  const m = use(map);
  const now = use(clock);
  const at = use(moment);
  // Of a path that was not searched here only the way is known.
  const chosen = use(bar);
  const which = mute(d) ? "flight" : chosen;
  const s = use(stage);
  const { run, trace, flight } = d;
  const cost = run.verdict.action !== null ? t("action") : t("length");
  // An action is no length.
  const still = run.verdict.action !== null ? undefined : meters(m);

  // ---- the search
  const search = useMemo(() => {
    if (!trace) return null;
    const best = trace.paths.filter((p) => p[4] === 0).map((p) => [p[2], p[3]] as [number, number]);
    // What the planner was working on: paths while they are pulled tight or improved.
    const work = trace.paths.filter((p) => p[4] === 2).map((p) => [p[2], p[3]] as [number, number]);
    return best.length + work.length > 1 ? { best, work } : null;
  }, [trace]);

  // ---- the flight
  const fly = useMemo(() => {
    if (!flight || flight.track.length < 3) return null;
    const p = (f: (i: number) => number | null) => flight.track.flatMap((q, i) => (f(i) === null ? [] : [[q[0]!, f(i)!] as [number, number]]));
    return {
      speed: p((i) => Math.hypot(flight.track[i]![4]!, flight.track[i]![5]!, flight.track[i]![6]!)),
      accel: p((i) => flight.accel[i]!),
      near: p((i) => flight.near[i]!),
      height: p((i) => flight.track[i]![3]!),
      apart: p((i) => flight.apart[i]!),
      // Of the body's own axis against the vertical.
      tilt: p((i) => (Math.acos(Math.max(-1, Math.min(1, 1 - 2 * (flight.track[i]![7]! ** 2 + flight.track[i]![8]! ** 2)))) * 180) / Math.PI),
      thrust: p((i) => (flight.thrust[i]!.reduce((a, b) => a + b, 0) / 4) * 100),
      spread: flight.track.map((q, i) => [q[0]!, Math.min(...flight.thrust[i]!) * 100, Math.max(...flight.thrust[i]!) * 100] as [number, number, number]),
      air: p((i) => Math.hypot(flight.air[i]![0], flight.air[i]![1])),
    };
  }, [flight]);
  const [land, setLand] = useState<ReturnType<NonNullable<typeof s>["heights"]> | null>(null);
  useEffect(() => {
    setLand(m.dim === 3 && s && flight && flight.track.length > 2 ? s.heights(flight.track, 400) : null);
  }, [m, s, flight]);

  // ---- the shape of the path: by how much it turns at each corner, and where
  const turns = useMemo(() => {
    const p = run.path;
    let along = 0;
    const out: [number, number][] = [];
    // With arcs a corner is where the vehicle passes the middle of its arc.
    const { way, bends } = rounded(p, run.turn);
    const at = new Map<ArrayLike<number>, number>();
    let far = 0;
    way.forEach((q, i) => {
      if (i) far += Math.hypot(...[0, 1, 2].map((k) => q[k]! - way[i - 1]![k]!));
      at.set(q, far);
    });
    for (let i = 1; i < p.length; i++) {
      const v = [0, 1, 2].map((k) => p[i]![k]! - p[i - 1]![k]!);
      const l = Math.hypot(...v);
      along += l;
      const w = p[i + 1] && [0, 1, 2].map((k) => p[i + 1]![k]! - p[i]![k]!);
      if (w && l > 0)
        out.push([
          run.turn ? at.get(bends[i - 1]!)! : along,
          (Math.acos(Math.max(-1, Math.min(1, (v[0]! * w[0]! + v[1]! * w[1]! + v[2]! * w[2]!) / (l * (Math.hypot(...w) || 1))))) * 180) / Math.PI,
        ]);
    }
    return { out, along: run.turn ? far : along };
  }, [run]);

  // ---- the work
  const c = run.counts;
  const until = c.first_ms ?? c.plan_ms;
  const checks = useMemo(() => {
    if (!trace) return null;
    let free = 0;
    const n = trace.checked.length / 2;
    for (let i = 0; i < n; i++) free += trace.checked[i * 2 + 1]!;
    return n ? { free, blocked: n - free } : null;
  }, [trace]);

  const seek = (x: number) => {
    bar.set("flight");
    clock.set(x);
  };
  const time = { label: t("time"), unit: "s", from: 0 };
  const pace = per(m);
  const metre = meters(m);
  const live = which === "flight" ? now : undefined;
  const solved = group.filter((g) => g.run.cost !== null);
  // Far below the cost it would only flatten the curve.
  const bound = run.bound > 0 && run.bound > run.cost! * 0.8;
  return (
    <About value={m.name || ""}>
      <div className="mt-4 grid gap-5">
        {solved.length > 2 && <Repeats group={group} solved={solved} cost={cost} on={d} />}
        {search && (
          <Figure
            title={t("Cost during the search")}
            note={t("Press into the chart to go to a step.")}
            // The bound is named here: in the chart its line may lie right under the curve.
            keys={[
              ...(search.work.length || bound ? [{ key: "best", name: t("best path"), color: "var(--gold)" }] : []),
              ...(search.work.length ? [{ key: "work", name: t("path in progress"), color: "var(--ink-3)" }] : []),
              ...(bound ? [{ key: "bound", name: t("bound {0}", num(run.bound, 5)), color: "var(--ink-2)", dash: true }] : []),
            ]}
          >
            <Curves
              name={t("Cost during the search")}
              curves={[
                ...(search.work.length ? [{ key: "work", name: t("path in progress"), color: "var(--ink-3)", p: search.work, step: true, width: 1.5 }] : []),
                { key: "best", name: t("best path"), color: "var(--gold)", p: search.best, step: true },
              ]}
              ax={{ label: t("step"), from: 0, to: trace!.moments }}
              ay={{ label: cost, unit: still }}
              lines={bound ? [{ y: run.bound, label: "", name: t("bound {0}", num(run.bound, 5)) }] : []}
              at={Number.isFinite(at) ? at : undefined}
              onPick={(x) => (bar.set("search"), stride.set(Math.max(1, trace!.moments / 400)), moment.set(x >= trace!.moments ? Infinity : Math.round(x)))}
            />
          </Figure>
        )}
        {fly && fly.near.length > 0 && (
          <Figure title={t("Distance to the nearest obstacle")} note={t("Measured from the surface of the vehicle to the drawn shapes, while it flies.")}>
            <Curves
              name={t("Distance to the nearest obstacle")}
              height={130}
              curves={[{ key: "near", name: t("distance"), color: "var(--data)", p: fly.near, fill: true }]}
              ax={time}
              ay={{ label: t("distance"), unit: metre, from: Math.min(0, least(fly.near.map((p) => p[1]))) }}
              lines={flight!.hit ? [{ y: 0, label: t("contact") }] : []}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {fly && (
          <Figure
            title={t("Distance from the path")}
            note={
              changing(m)
                ? t("From the place on the path at the same time. Corners and gusts push the vehicle off it.")
                : t("Corners and gusts push the vehicle off it.")
            }
          >
            <Curves
              name={t("Distance from the path")}
              height={120}
              curves={[{ key: "off", name: t("distance"), color: "var(--data)", p: fly.apart, fill: true }]}
              ax={time}
              ay={{ label: t("distance"), unit: metre, from: 0 }}
              lines={m.vehicle.margin > 0 ? [{ y: m.vehicle.margin, label: t("margin {0}", num(m.vehicle.margin, 3)) }] : []}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {fly && land && (
          <Figure
            title={t("Height over the ground")}
            keys={[
              { key: "h", name: t("vehicle"), color: "var(--gold)" },
              { key: "u", name: t("under it"), color: "var(--ink-3)" },
              ...(land.over.some((p) => Number.isFinite(p[1])) ? [{ key: "o", name: t("over it"), color: "var(--blue)" }] : []),
            ]}
          >
            <Curves
              name={t("Height over the ground")}
              height={140}
              curves={[
                { key: "u", name: t("under it"), color: "var(--ink-3)", p: land.under, fill: true, width: 1.5 },
                ...(land.over.some((p) => Number.isFinite(p[1])) ? [{ key: "o", name: t("over it"), color: "var(--blue)", p: land.over, width: 1.5 }] : []),
                { key: "h", name: t("vehicle"), color: "var(--gold)", p: fly.height },
              ]}
              ax={time}
              ay={{ label: t("height"), unit: metre, from: m.area[0][2] }}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {fly && (
          <Figure title={t("Speed")}>
            <Curves
              name={t("Speed")}
              height={120}
              curves={[{ key: "v", name: t("speed"), color: "var(--data)", p: fly.speed }]}
              ax={time}
              ay={{ label: "", unit: pace, from: 0 }}
              lines={[{ y: m.vehicle.speed, label: t("top speed {0}", num(m.vehicle.speed, 3)) }]}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {fly && (
          <Figure title={t("Acceleration")} note={t("Corners of the path need it; a taut path has few.")}>
            <Curves
              name={t("Acceleration")}
              height={120}
              curves={[{ key: "a", name: t("acceleration"), color: "var(--data)", p: fly.accel }]}
              ax={time}
              ay={{ label: "", unit: `${pace}²`, from: 0 }}
              lines={[{ y: m.vehicle.accel, label: t("in the plan, at most {0}", num(m.vehicle.accel, 3)) }]}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {fly && m.dim === 3 && (
          <Figure title={t("Tilt")} note={t("A multirotor accelerates by leaning, and leans against the air it flies through.")}>
            <Curves
              name={t("Tilt")}
              height={120}
              curves={[{ key: "tilt", name: t("tilt"), color: "var(--data)", p: fly.tilt }]}
              ax={time}
              ay={{ label: "", unit: "°", from: 0 }}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {fly && m.dim === 3 && (
          <Figure
            title={t("Thrust of the rotors")}
            note={t("Mean of the four, with a band from the weakest to the strongest. At 100 % nothing is left to correct with.")}
          >
            <Curves
              name={t("Thrust of the rotors")}
              height={120}
              curves={[{ key: "thrust", name: t("mean"), color: "var(--data)", p: fly.thrust, band: fly.spread }]}
              ax={time}
              ay={{ label: "", unit: "%", from: 0, to: 104 }}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {fly && flight!.wind.speed > 0 && (
          <Figure title={t("Wind at the vehicle")}>
            <Curves
              name={t("Wind at the vehicle")}
              height={120}
              curves={[{ key: "air", name: t("wind"), color: "var(--blue)", p: fly.air }]}
              ax={time}
              ay={{ label: "", unit: pace, from: 0 }}
              at={live}
              onPick={seek}
            />
          </Figure>
        )}
        {run.verdict.ok && <Stands key={run.hash} d={d} />}
        {turns.out.length > 0 && <Turns {...turns} metre={metre} />}
        {(c.plan_ms > 0 || checks) && (
          <Figure title={t("Where the work went")}>
            <div className="grid gap-3">
              <Split
                name={t("Time")}
                say={ms}
                parts={[
                  { name: t("until the first path"), value: until, color: "var(--ink-3)" },
                  { name: t("improving it"), value: Math.max(0, c.plan_ms - until), color: "var(--data)" },
                  { name: t("after the search"), value: c.post_ms, color: "color-mix(in oklab, var(--data) 48%, var(--panel))" },
                ].filter((p) => p.value >= 0.0005)}
              />
              {checks && (
                <Split
                  name={t("Collision checks")}
                  say={int}
                  parts={[
                    { name: t("lines that were free"), value: checks.free, color: "var(--ok-dot)" },
                    { name: t("lines that were blocked"), value: checks.blocked, color: "var(--bad-dot)" },
                  ]}
                />
              )}
            </div>
          </Figure>
        )}
        {!changing(m) && !fly && !search && <p className="text-ink-3">{t("There is nothing to draw for this run.")}</p>}
      </div>
    </About>
  );
}

// Angles as stems where they are on the way.
function Turns({ out, along, metre }: { out: [number, number][]; along: number; metre?: string }) {
  const sum = out.reduce((s, p) => s + p[1], 0);
  return (
    <Figure title={t("Turns")} note={t("{0} corners, {1}° in all", out.length, fixed(sum, 0))}>
      <Curves
        name={t("Turns")}
        height={110}
        // A stem goes up and down again at the same place.
        curves={[
          {
            key: "turn",
            name: t("turn"),
            color: "var(--gold)",
            p: out.flatMap(
              ([x, y]) =>
                [
                  [x, 0],
                  [x, y],
                  [x, 0],
                ] as [number, number][],
            ),
          },
        ]}
        ax={{ label: t("along the path"), unit: metre, from: 0, to: along }}
        ay={{ label: "", unit: "°", from: 0 }}
      />
    </Figure>
  );
}

// All runs of a repetition.
function Repeats({ group, solved, cost, on }: { group: Done[]; solved: Done[]; cost: string; on: Done }) {
  const v = solved.map((g) => g.run.cost!);
  return (
    <>
      <Figure title={t("Costs of all {0} runs", group.length)}>
        <Histogram
          name={t("Costs of all {0} runs", group.length)}
          values={v}
          ax={{ label: cost }}
          color={tint(on.run.settings.planner)}
          mark={{ x: on.run.cost!, label: t("shown run") }}
        />
      </Figure>
      <Figure title={t("Time and cost of each run")} note={t("Press on a run to see it on the map.")}>
        <Scatter
          name={t("Time and cost of each run")}
          height={170}
          clouds={[
            {
              key: "all",
              name: t("run"),
              color: tint(on.run.settings.planner),
              p: solved.map((g) => ({
                x: g.run.counts.plan_ms + g.run.counts.post_ms,
                y: g.run.cost!,
                say: `#${g.run.settings.seed}`,
                pick: () => void show(g),
              })),
            },
          ]}
          ax={{ label: t("planning time"), unit: "ms", log: true }}
          ay={{ label: cost }}
        />
      </Figure>
    </>
  );
}

// How much wind the path stands: flights from all directions at each speed.
function Stands({ d }: { d: Done }) {
  const m = d.of;
  const busy = use(standing);
  const now = busy?.d === d ? busy : null;
  const got = stoodOf(d) ?? null;
  const n = 24;
  const axis = { label: t("wind"), unit: m.dim === 3 ? "m/s" : "/s", from: 0 };
  const curves = useMemo(() => {
    if (!got) return null;
    const near = got.all.map((f) =>
      f
        .map((x) => x.clearance ?? NaN)
        .filter(Number.isFinite)
        .sort((a, b) => a - b),
    );
    const q = (p: number) => near.map((v) => (v.length ? quantile(v, p) : NaN));
    const [a, b, c] = [q(0.1), q(0.5), q(0.9)];
    return {
      share: got.speeds.map((x, i) => [x, (got.all[i]!.filter((f) => f.arrived).length / n) * 100] as [number, number]),
      near: got.speeds.map((x, i) => [x, b[i]!] as [number, number]),
      band: got.speeds.map((x, i) => [x, a[i]!, c[i]!] as [number, number, number]),
    };
  }, [got]);
  return (
    <Figure empty={!curves} title={t("How much wind it stands")} note={t("{0} flights at each speed, with wind from all sides.", n)}>
      {curves ? (
        <div className="grid gap-3">
          <Curves
            name={t("Flights that arrive")}
            height={130}
            curves={[{ key: "share", name: t("arrive"), color: "var(--gold)", p: curves.share, dots: true }]}
            ax={axis}
            ay={{ label: t("arrive"), unit: "%", from: 0, to: 104 }}
          />
          <Curves
            name={t("Closest to an obstacle")}
            height={130}
            curves={[{ key: "near", name: t("closest"), color: "var(--data)", p: curves.near, band: curves.band, dots: true }]}
            ax={axis}
            ay={{ label: t("closest"), unit: meters(m) }}
            lines={[{ y: 0, label: t("contact") }]}
          />
        </div>
      ) : (
        <button type="button" className="btn relative mt-1 w-full overflow-hidden" onClick={() => (now ? endStand() : void stand(d, n))}>
          {now && <span className="absolute inset-y-0 left-0 bg-[var(--accent-soft)]" style={{ width: `${(now.done / now.of) * 100}%` }} />}
          <span className="relative">{now ? `${t("Stop")}: ${t("{0} of {1} flights", now.done, now.of)}` : t("Fly it in wind")}</span>
        </button>
      )}
    </Figure>
  );
}
