// The panes of the map editor: the map as a whole on the left, its obstacles on the right.
import { Circle, Combine, Copy, Flag, Magnet, MapPin, MousePointer2, Pentagon, Plus, Redo2, Scissors, Square, Trash2, Undo2, X } from "lucide-react";
import { useMemo, useRef, type ReactNode } from "react";
import { ask } from "../engine/client";
import type { Key, Map, Obstacle, P2 } from "../engine/types";
import { Drop, NumberField, Segments, Switch, TextField } from "../parts/controls";
import { back, clock, edit, follow, live, map, picked, planners, running, say, seal, settings, shown, state, undo, use } from "../store";
import { change, copy, corners, Handles, inside, magnet, raise, remove, shift, tall, tool, useHands, type Tool } from "../view/Hands";
import { stage } from "../view/Canvas";
import { area, box, clean, moving, offset, plan, side, span, tidy, warp, within } from "../view/shape";
import { far, meters, ms, num, per, t } from "../words";
import { useHurdle } from "./shared";

export function EditorLayer() {
  useHands();
  return <Handles />;
}

// ---- the tools over the map

export function Tools() {
  const now = use(tool);
  const { past, future } = use(undo);
  const on = use(magnet);
  const n = use(corners);
  const h = use(tall);
  const m = use(map);
  const one = (id: Tool, icon: ReactNode, label: string, key: number) => (
    <button
      key={id}
      type="button"
      className="btn btn-quiet btn-icon"
      aria-label={label}
      aria-pressed={now === id}
      data-tip={`${label} (${key})`}
      onClick={() => tool.set(id)}
    >
      {icon}
    </button>
  );
  const line = <span className="mx-1 h-5 w-px bg-line" />;
  return (
    <div className="pane !flex-row items-center p-1" role="toolbar" aria-label={t("Tools")}>
      {one("select", <MousePointer2 />, t("Select and move"), 1)}
      {one("polygon", <Pentagon />, t("Polygon"), 2)}
      {one("box", <Square />, t("Rectangle"), 3)}
      {one("round", <Circle />, t("Regular polygon or ellipse"), 4)}
      {one("start", <MapPin />, t("Place the start"), 5)}
      {one("goal", <Flag />, t("Place the goal"), 6)}
      {(now === "round" || (m.dim === 3 && now !== "select" && now !== "start" && now !== "goal")) && (
        <>
          {line}
          <Drop
            label={t("Next obstacle")}
            className="btn btn-quiet !px-2"
            tip={m.dim === 3 ? t("Shape and height of the next obstacle") : t("Corners of the next obstacle")}
            button={now === "round" ? t("{0} corners", n) : t("Height {0} %", `${num(h.lo * 100, 3)}–${num(h.hi * 100, 3)}`)}
          >
            {() => (
              <div className="grid w-56 grid-cols-2 gap-3 p-3">
                {now === "round" && <NumberField wide label={t("Corners")} value={n} onChange={(x) => corners.set(x!)} min={3} max={50} whole />}
                {m.dim === 3 && (
                  <>
                    <NumberField
                      label={t("From")}
                      value={+(h.lo * 100).toFixed(3)}
                      onChange={(x) => tall.set({ ...h, lo: x! / 100 })}
                      min={0}
                      max={+(h.hi * 100 - 0.1).toFixed(3)}
                      step={5}
                      unit="%"
                    />
                    <NumberField
                      label={t("To height")}
                      value={+(h.hi * 100).toFixed(3)}
                      onChange={(x) => tall.set({ ...h, hi: x! / 100 })}
                      min={+(h.lo * 100 + 0.1).toFixed(3)}
                      max={100}
                      step={5}
                      unit="%"
                    />
                  </>
                )}
              </div>
            )}
          </Drop>
        </>
      )}
      {line}
      <button
        type="button"
        className="btn btn-quiet btn-icon"
        aria-label={t("Snap")}
        aria-pressed={on}
        data-tip={t("Snap to round numbers and to other obstacles. Alt switches it off for a moment.")}
        onClick={() => magnet.set(!on)}
      >
        <Magnet />
      </button>
      <button
        type="button"
        className="btn btn-quiet btn-icon"
        aria-label={t("Undo")}
        data-tip={t("Undo (Ctrl Z)")}
        disabled={!past.length}
        onClick={() => back(-1)}
      >
        <Undo2 />
      </button>
      <button
        type="button"
        className="btn btn-quiet btn-icon"
        aria-label={t("Redo")}
        data-tip={t("Redo (Ctrl Shift Z)")}
        disabled={!future.length}
        onClick={() => back(1)}
      >
        <Redo2 />
      </button>
    </div>
  );
}

// ---- the map as a whole

export function MapPane() {
  const m = use(map);
  const st = use(state);
  const why = useHurdle();
  // Without moving obstacles a map has no time. Switched on again it has the one from before.
  const time = useRef(m.duration);
  // How the obstacles moved, for a second press on the switch.
  const ways = useRef<Record<string, Obstacle["motion"]>>({});
  const on = use(live);
  const d = use(shown);
  const busy = use(running);
  const set = use(settings);
  const name = use(planners).find((p) => p.id === set.planner)?.name ?? "";
  const [lo, hi] = m.area;
  const three = m.dim === 3;
  const size = (i: number, x: number) => edit((n) => ({ ...n, area: [n.area[0], n.area[1].map((v, k) => (k === i ? n.area[0][k]! + x : v))] }), `size${i}`);
  const put = (e: "start" | "goal", i: number, x: number) => edit((n) => ({ ...n, [e]: n[e].map((v, k) => (k === i ? x : v)) }), `${e}${i}`);
  // Enough for a detour at an easy speed.
  const enough = () => {
    const x = (1.6 * Math.hypot(...m.start.map((v, i) => v - m.goal[i]!))) / m.vehicle.speed;
    return x > 10 && x < 1e5 ? Math.ceil(+x.toPrecision(3)) : 10;
  };
  const car = (k: "radius" | "margin" | "speed" | "accel", x: number) => edit((n) => ({ ...n, vehicle: { ...n.vehicle, [k]: x } }), k);
  const point = (e: "start" | "goal", label: string) => (
    <div>
      <div className="label">{label}</div>
      <div className={`grid gap-2 ${three ? "grid-cols-3" : "grid-cols-2"}`} onBlur={seal}>
        {m[e].map((v, i) => (
          <NumberField key={i} name={`${label} ${"xyz"[i]}`} value={v} onChange={(x) => put(e, i, x!)} min={lo[i]} max={hi[i]} unit={"xyz"[i]} />
        ))}
      </div>
    </div>
  );
  return (
    <section className="pane" aria-label={t("Map")}>
      <div className="pane-head">
        <h2>{t("Map")}</h2>
      </div>
      <div className="pane-body grid gap-3" onBlur={seal}>
        <TextField label={t("Name")} value={m.name ?? ""} onChange={(v) => edit((n) => ({ ...n, name: v }), "name")} />
        <div className={`grid gap-3 ${three ? "grid-cols-3" : "grid-cols-2"}`}>
          <NumberField label={t("Width")} unit={meters(m)} value={hi[0]! - lo[0]!} onChange={(x) => size(0, x!)} min={1e-6} max={1e7} />
          <NumberField label={t("Depth")} unit={meters(m)} value={hi[1]! - lo[1]!} onChange={(x) => size(1, x!)} min={1e-6} max={1e7} />
          {three && <NumberField label={t("Height")} unit={meters(m)} value={hi[2]! - lo[2]!} onChange={(x) => size(2, x!)} min={1e-6} max={1e7} />}
        </div>
        {point("start", t("Start"))}
        {point("goal", t("Goal"))}
        <div className="part !mt-1 grid gap-3">
          <Switch
            label={t("Obstacles move")}
            on={moving(m)}
            onChange={(v) => {
              clock.set(0);
              // An obstacle is known again by its shape, whatever has become of the list in the meantime.
              const shape = ({ motion: _, ...o }: Obstacle) => JSON.stringify(o);
              if (!v) {
                time.current = m.duration;
                ways.current = Object.fromEntries(m.obstacles.map((o) => [shape(o), o.motion]));
              }
              edit((n) => ({
                ...n,
                duration: v ? (time.current ?? enough()) : undefined,
                obstacles: n.obstacles.map((o) => {
                  const { motion: _, ...still } = o;
                  const way = v ? (o.motion ?? ways.current[shape(o)]) : undefined;
                  return way ? { ...still, motion: way } : still;
                }),
              }));
            }}
          />
          {moving(m) && (
            <NumberField
              label={t("Time from start to goal")}
              value={m.duration}
              onChange={(x) => edit((n) => ({ ...n, duration: x }), "time")}
              min={0.01}
              max={1e5}
              unit="s"
            />
          )}
        </div>
        <div className="part !mt-1">
          <h3 className="mb-2">{t("Vehicle")}</h3>
          <div className="grid grid-cols-2 gap-3">
            <NumberField label={t("Radius")} unit={meters(m)} value={m.vehicle.radius} onChange={(x) => car("radius", x!)} min={0} max={1e6} />
            <NumberField
              label={t("Margin")}
              unit={meters(m)}
              value={m.vehicle.margin}
              onChange={(x) => car("margin", x!)}
              min={0}
              max={1e6}
              tip={t("Distance that a planned path keeps from the obstacles beyond the radius, as room for the arcs in which the vehicle turns.")}
            />
            <NumberField label={t("Top speed")} unit={per(m)} value={m.vehicle.speed} onChange={(x) => car("speed", x!)} min={1e-6} max={1e7} />
            <NumberField label={t("Acceleration")} unit={`${per(m)}²`} value={m.vehicle.accel} onChange={(x) => car("accel", x!)} min={1e-6} max={1e7} />
          </div>
        </div>
        {/* What makes two maps comparable: how full they are, and how far one gets in them. */}
        {st?.ok && (
          <dl className="part !mt-1 grid grid-cols-[1fr_auto] gap-y-1.5">
            <dt className="text-ink-2" data-tip={t("Share of the map in which the vehicle cannot be, with its radius and margin.")}>
              {t("Blocked")}
            </dt>
            <dd className="mono text-right">{num(st.is.open.blocked * 100, 3)} %</dd>
            <dt
              className="text-ink-2"
              data-tip={t(
                "From a free place chosen by chance, in a direction chosen by chance, to the first obstacle or the edge. The share is that of the way in an empty map.",
              )}
            >
              {t("Free line of sight")}
            </dt>
            <dd className="mono text-right">{t("{0} ({1} %)", far(m, num(st.is.open.way, 3)), num(st.is.open.share * 100, 3))}</dd>
          </dl>
        )}
      </div>
      <div className="pane-foot flex-col !gap-1">
        <Switch
          label={t("Plan while editing")}
          on={on}
          onChange={(v) => (live.set(v), v ? void follow() : shown.set(null))}
          tip={t("After every change {0} plans again.", name)}
        />
        <p className={`min-h-4 text-xs ${why ? "text-bad" : "text-ink-3"}`}>
          {why ||
            (on && d
              ? d.run.cost === null
                ? t("{0}: no path", name)
                : `${name}: ${num(d.run.cost, 6)}, ${ms(d.run.counts.plan_ms + d.run.counts.post_ms)}`
              : busy
                ? t("Planning")
                : "")}
        </p>
      </div>
    </section>
  );
}

// ---- the obstacles

// What a map may call its obstacles without giving them names.
const kinds: Record<string, string> = {
  building: "Building {0}",
  drone: "Drone {0}",
  airship: "Airship {0}",
  car: "Car {0}",
  trunk: "Trunk {0}",
  crown: "Crown {0}",
};
const title = (o: Obstacle, i: number) => o.name || t(kinds[o.kind ?? ""] ?? "Obstacle {0}", i + 1);

export function ObstaclePane() {
  const m = use(map);
  const on = use(picked);
  const deep = use(inside);
  const one = on.length === 1 ? m.obstacles[on[0]!] : undefined;
  const all = on.map((i) => m.obstacles[i]!).filter(Boolean);
  const flat = all.length > 0 && all.every((o) => o.outline);
  const put = (gone: number[], fresh: Obstacle[]) =>
    edit(
      (n) => ({ ...n, obstacles: [...n.obstacles.filter((_, i) => !gone.includes(i)), ...fresh] }),
      "",
      false,
      fresh.map((_, i) => m.obstacles.length - gone.length + i),
    );
  // What two bodies have in common apart from their outlines.
  const same = (a: Obstacle, b: Obstacle) => JSON.stringify(a.motion ?? null) === JSON.stringify(b.motion ?? null);
  const dressed = (x: Obstacle, like: Obstacle, z: P2) => {
    const { outline: _, holes: __, z: ___, ...rest } = like;
    return clean(m, { ...rest, ...x, ...(m.dim === 3 ? { z } : {}) });
  };
  // Bodies that meet become one, from the lowest lower end to the highest upper end. Those that meet none stay.
  const join = async () => {
    const { obstacles } = await ask<{ obstacles: Obstacle[] }>({ op: "union", obstacles: all });
    const [gone, fresh]: [number[], Obstacle[]] = [[], []];
    for (const x of obstacles) {
      const of = on.filter((i) => within(x.outline!, core(m.obstacles[i]!)) && !(x.holes ?? []).some((h) => within(h, core(m.obstacles[i]!))));
      const parts = of.map((i) => m.obstacles[i]!);
      if (parts.length < 2) continue;
      if (!parts.every((p) => same(p, parts[0]!))) return say("Obstacles that move differently cannot be joined.", true);
      const z = parts.map((p) => span(m, p));
      gone.push(...of);
      fresh.push(dressed(x, parts.find((p) => p.name) ?? parts[0]!, [Math.min(...z.map((q) => q[0])), Math.max(...z.map((q) => q[1]))]));
    }
    if (!gone.length) return say("These obstacles do not meet, so there is nothing to join.");
    put(gone, fresh);
  };
  // The last one is cut out of each of the others, through its whole height. What it does not meet stays as it is.
  const cut = async () => {
    const last = on[on.length - 1]!;
    const size = (x: Obstacle) => Math.abs(area(x.outline!)) - (x.holes ?? []).reduce((s, h) => s + Math.abs(area(h)), 0);
    const [gone, fresh]: [number[], Obstacle[]] = [[last], []];
    for (const i of on.slice(0, -1)) {
      const o = m.obstacles[i]!;
      const { obstacles } = await ask<{ obstacles: Obstacle[] }>({ op: "subtract", from: [o], cut: [m.obstacles[last]!] });
      if (obstacles.length === 1 && Math.abs(size(obstacles[0]!) - size(o)) <= 1e-9 * size(o)) continue;
      gone.push(i);
      fresh.push(...obstacles.map((x) => dressed(x, o, span(m, o))));
    }
    put(gone, fresh);
  };
  const merge = (f: () => Promise<void>) => void f().catch((e: Error) => say(e.message, true));
  const act = (icon: ReactNode, label: string, f: () => void, off = false, bad = false, down?: boolean) => (
    <button type="button" className={`btn btn-icon ${bad ? "btn-bad" : ""}`} aria-label={label} aria-pressed={down} data-tip={label} disabled={off} onClick={f}>
      {icon}
    </button>
  );
  return (
    <section className="pane" aria-label={t("Obstacles")}>
      <div className="pane-head">
        <h2 className="flex-1 truncate">{one ? title(one, on[0]!) : on.length ? t("{0} obstacles chosen", on.length) : t("Obstacles")}</h2>
        {!on.length && <span className="mono pr-2 text-ink-3">{m.obstacles.length}</span>}
        {on.length > 0 && (
          <button
            type="button"
            className="btn btn-quiet btn-icon"
            aria-label={t("Choose nothing")}
            data-tip={t("Choose nothing")}
            onClick={() => picked.set([])}
          >
            <X />
          </button>
        )}
      </div>
      <div className="pane-body">
        {on.length > 0 && (
          <div className="mb-4 flex gap-2">
            {act(<Copy />, t("Duplicate (Ctrl D)"), copy)}
            {act(<Pentagon />, t("Move single corners (double click)"), () => inside.set(deep === null ? on[0]! : null), !one?.outline, false, deep !== null)}
            {act(<Combine />, t("Join into one"), () => merge(join), !(flat && on.length > 1))}
            {act(<Scissors />, t("Cut the last one out of the others, through their whole height"), () => merge(cut), !(flat && on.length > 1))}
            <span className="flex-1" />
            {act(<Trash2 />, t("Remove (Delete)"), remove, false, true)}
          </div>
        )}
        {deep !== null && (
          <p className="mb-3 text-xs text-ink-3">{t("Drag a corner to move it, or a dot between two to add one. Alt and a click take a corner away.")}</p>
        )}
        {one ? <One key={on[0]} o={one} i={on[0]!} m={m} /> : on.length ? <Many all={all} m={m} /> : <List m={m} />}
      </div>
    </section>
  );
}

function One({ o, i, m }: { o: Obstacle; i: number; m: Map }) {
  const [a, b] = box(plan(o));
  const r = tidy(m);
  const mid = [r((a[0] + b[0]) / 2), r((a[1] + b[1]) / 2)];
  const three = m.dim === 3;
  const z = span(m, o);
  const move = (dx: number, dy: number) => change((x) => clean(m, shift(x, dx, dy)), "at");
  // Always from the shape as it was before the typing: "100" passes through "1" and "10", and each of them would round
  // the corners anew.
  const size = (d: 0 | 1, x: number) =>
    change(
      (q) => {
        const [a, b] = box(plan(q));
        const [c, k] = [(a[d] + b[d]) / 2, x / (b[d] - a[d] || 1)];
        return clean(
          m,
          warp(q, (p) => (d ? [p[0], c + (p[1] - c) * k] : [c + (p[0] - c) * k, p[1]])),
        );
      },
      `size${d}`,
      true,
    );
  const mo = o.motion;
  const kind = !mo ? "none" : "velocity" in mo ? "straight" : "path";
  const T = m.duration ?? 10;
  const zero = three ? [0, 0, 0] : [0, 0];
  const setKind = (k: string) =>
    change((x) => {
      if (k === "none") return (({ motion: _, ...rest }) => rest)(x);
      // A velocity has more digits than a map needs, and its way until the end is a place on the map.
      const end = offset(x.motion, T)
        .slice(0, three ? 3 : 2)
        .map(r);
      const far = end.some((v) => v) ? end : [r(side(m) * 0.2), ...zero.slice(1)];
      return {
        ...x,
        motion:
          k === "straight"
            ? { velocity: far.map((v) => +(v / T).toPrecision(9)) }
            : {
                path: [
                  { t: 0, by: zero },
                  { t: T, by: far },
                ],
              },
      };
    });
  const keys = mo && "path" in mo ? mo.path : [];
  const setKeys = (f: (k: Key[]) => Key[], name = "") =>
    change((x) => ({ ...x, motion: { path: f(x.motion && "path" in x.motion ? x.motion.path : []) } }), name);
  return (
    <div className="grid gap-3" onBlur={seal}>
      <TextField label={t("Name")} value={o.name ?? ""} placeholder={title(o, i)} onChange={(name) => change((x) => ({ ...x, name }), "name")} />
      <div className="grid grid-cols-2 gap-3">
        <NumberField label={t("Middle x")} unit={meters(m)} value={mid[0]} onChange={(x) => move(x! - mid[0]!, 0)} />
        <NumberField label={t("Middle y")} unit={meters(m)} value={mid[1]} onChange={(x) => move(0, x! - mid[1]!)} />
        <NumberField label={t("Width")} unit={meters(m)} value={r(b[0] - a[0])} onChange={(x) => size(0, x!)} min={side(m) * 1e-6} />
        <NumberField label={t("Depth")} unit={meters(m)} value={r(b[1] - a[1])} onChange={(x) => size(1, x!)} min={side(m) * 1e-6} />
        {three && o.outline && (
          <>
            <NumberField label={t("Lower end")} unit={meters(m)} value={z[0]} onChange={(x) => change(end(m, 0, x!), "z0", true)} />
            <NumberField label={t("Upper end")} unit={meters(m)} value={z[1]} onChange={(x) => change(end(m, 1, x!), "z1", true)} />
          </>
        )}
        {three && o.points && (
          <NumberField label={t("Middle z")} unit={meters(m)} value={r((z[0] + z[1]) / 2)} onChange={(x) => change((q) => raise(m, q, () => x!), "z", true)} />
        )}
      </div>
      {moving(m) && (
        <div className="part !mt-1 grid gap-3">
          <h3>{t("Motion")}</h3>
          <Segments
            label={t("Motion")}
            value={kind}
            onChange={setKind}
            options={[
              { value: "none", label: t("Still") },
              { value: "straight", label: t("Straight") },
              { value: "path", label: t("Waypoints") },
            ]}
          />
          {mo && "velocity" in mo && (
            <div>
              <div className="label">{t("Velocity")}</div>
              <div className={`grid gap-2 ${three ? "grid-cols-3" : "grid-cols-2"}`}>
                {mo.velocity.map((v, i) => (
                  <NumberField
                    key={i}
                    name={`${t("Velocity")} ${"xyz"[i]}`}
                    value={v}
                    unit={"xyz"[i]}
                    onChange={(x) => change((q) => ({ ...q, motion: { velocity: mo.velocity.map((w, k) => (k === i ? x! : w)) } }), `v${i}`)}
                  />
                ))}
              </div>
            </div>
          )}
          {keys.length > 0 && (
            <div className="grid gap-2">
              <div className={`grid gap-2 text-xs text-ink-3 ${three ? "grid-cols-[1fr_1fr_1fr_1fr_26px]" : "grid-cols-[1fr_1fr_1fr_26px]"}`}>
                <span>{`${t("time")} (s)`}</span>
                {["Δx", "Δy", "Δz"].slice(0, m.dim).map((x) => (
                  <span key={x}>{x}</span>
                ))}
              </div>
              {keys.map((k, i) => (
                <div key={i} className={`grid gap-2 ${three ? "grid-cols-[1fr_1fr_1fr_1fr_26px]" : "grid-cols-[1fr_1fr_1fr_26px]"}`}>
                  <NumberField
                    tight
                    name={`${t("Waypoint")} ${i + 1}, ${t("time")}`}
                    value={k.t}
                    min={i ? keys[i - 1]!.t + 1e-6 : -1e6}
                    max={keys[i + 1] ? keys[i + 1]!.t - 1e-6 : 1e6}
                    onChange={(x) => setKeys((l) => l.map((q, j) => (j === i ? { ...q, t: x! } : q)), `t${i}`)}
                  />
                  {k.by.map((v, d) => (
                    <NumberField
                      key={d}
                      tight
                      name={`${t("Waypoint")} ${i + 1}, ${["Δx", "Δy", "Δz"][d]}`}
                      value={v}
                      onChange={(x) => setKeys((l) => l.map((q, j) => (j === i ? { ...q, by: q.by.map((w, e) => (e === d ? x! : w)) } : q)), `k${i}${d}`)}
                    />
                  ))}
                  <button
                    type="button"
                    className="btn btn-quiet !h-[30px] !w-[26px] !p-0"
                    aria-label={t("Remove the waypoint")}
                    disabled={keys.length < 2}
                    onClick={() => setKeys((l) => l.filter((_, j) => j !== i))}
                  >
                    <X />
                  </button>
                </div>
              ))}
              <button
                type="button"
                className="btn"
                onClick={() =>
                  setKeys((l) => {
                    const e = l[l.length - 1]!;
                    const p = l[l.length - 2];
                    // On in the same direction, for as long as the stretch before.
                    const dt = p ? e.t - p.t : T / 4;
                    // At the end of the time there is no later one: it goes between the last two, on the line that joins them.
                    if (p && e.t >= T - 1e-9)
                      return [...l.slice(0, -1), { t: +((p.t + e.t) / 2).toPrecision(9), by: e.by.map((v, d) => r((v + p.by[d]!) / 2)) }, e];
                    const k = Math.min(1, (T - e.t) / dt);
                    return [...l, { t: +(e.t + k * dt).toPrecision(9), by: e.by.map((v, d) => r(v + k * (p ? v - p.by[d]! : side(m) * 0.1))) }];
                  })
                }
              >
                <Plus />
                {t("Waypoint")}
              </button>
            </div>
          )}
        </div>
      )}
      <p className="text-xs text-ink-3">
        {o.points
          ? t("A body from {0} points", o.points.length)
          : `${t("{0} corners", o.outline!.length)}, ${t("area {0}", num(Math.abs(area(o.outline!)) - (o.holes ?? []).reduce((s, h) => s + Math.abs(area(h)), 0), 5))}`}
        {o.holes?.length ? `, ${t("{0} holes", o.holes.length)}` : ""}
      </p>
    </div>
  );
}

// A place inside an outline and outside its holes: the middle of the first stretch in which a line across is inside.
function core(o: Obstacle): P2 {
  const rings = [o.outline!, ...(o.holes ?? [])];
  const ys = [...new Set(rings.flat().map((p) => p[1]))].sort((a, b) => a - b);
  const y = (ys[0]! + ys[1]!) / 2;
  const xs = rings.flatMap((r) =>
    r.flatMap((a, i) => {
      const b = r[(i + 1) % r.length]!;
      return a[1] > y !== b[1] > y ? [a[0] + ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1])] : [];
    }),
  );
  xs.sort((a, b) => a - b);
  return [(xs[0]! + xs[1]!) / 2, y];
}

// One end of a body at another height. The other end stays, unless it would then lie on the wrong side: a lower end
// above the body takes the body along, and an upper end below it brings the foot down with it, to the ground at most.
const end =
  (m: Map, i: 0 | 1, x: number) =>
  (o: Obstacle): Obstacle => {
    if (!o.outline) return o;
    const [a, b] = span(m, o);
    if (i === 0) return { ...o, z: [x, x < b ? b : x + b - a] };
    const foot = x > a ? a : Math.max(x - (b - a), Math.min(a, m.area[0][2]!));
    return { ...o, z: [foot < x ? foot : x - (b - a), x] };
  };

function Many({ all, m }: { all: Obstacle[]; m: Map }) {
  const z = all.filter((o) => o.outline).map((o) => span(m, o));
  const same = (i: 0 | 1) => (z.length && z.every((q) => q[i] === z[0]![i]) ? z[0]![i] : undefined);
  if (m.dim === 2 || !z.length)
    return (
      <p className="text-xs text-ink-3">
        {t(
          "{0} corners",
          all.reduce((s, o) => s + plan(o).length, 0),
        )}
      </p>
    );
  return (
    <div className="grid grid-cols-2 gap-3" onBlur={seal}>
      <NumberField label={t("Lower end")} unit={meters(m)} value={same(0)} onChange={(x) => x !== undefined && change(end(m, 0, x), "z0", true)} />
      <NumberField label={t("Upper end")} unit={meters(m)} value={same(1)} onChange={(x) => x !== undefined && change(end(m, 1, x), "z1", true)} />
    </div>
  );
}

function List({ m }: { m: Map }) {
  const s = use(stage);
  // A map from a picture can have thousands; the list shows the largest.
  const rows = useMemo(() => {
    const all = m.obstacles.map((o, i) => ({ o, i, a: m.obstacles.length > 300 ? Math.abs(area(plan(o))) : 0 }));
    return m.obstacles.length > 300 ? all.sort((x, y) => y.a - x.a).slice(0, 300) : all;
  }, [m]);
  const box = useRef<HTMLDivElement>(null);
  if (!rows.length) return <p className="text-ink-3">{t("This map is empty.")}</p>;
  return (
    <div ref={box} className="-mx-4">
      {rows.map(({ o, i }) => (
        <button
          key={i}
          type="button"
          className="row !min-h-7 !px-4"
          onClick={() => picked.set([i])}
          onPointerEnter={() => s?.pick([i])}
          onPointerLeave={() => s?.pick(picked.get())}
        >
          <span className={`size-2 flex-none ${o.motion && moving(m) ? "bg-[var(--blue)]" : "bg-ink-3"}`} />
          <span className="min-w-0 flex-1 truncate">{title(o, i)}</span>
        </button>
      ))}
      {m.obstacles.length > rows.length && <p className="px-4 pt-2 text-xs text-ink-3">{t("The {0} largest of {1}", rows.length, m.obstacles.length)}</p>}
    </div>
  );
}
