// The planner and everything that can be set about it, in one pane.
import { Play, Shuffle, Square } from "lucide-react";
import type { Post, Settings as Set } from "../engine/types";
import { reveal } from "../parts/Columns";
import { NumberField, Segments, Select, Switch } from "../parts/controls";
import { changing, crowd, kinds, machine, map, plan, planners, repeat, settings, state, stop, use, work } from "../state/store";
import { meters, num, per, t, told, lang } from "../words/words";
import { Hurdle, modes, posts, useHurdle } from "./shared";

// Why a planner cannot take the map, in a few words.
export function no(id: string, refused: Record<string, string>): string | undefined {
  const w = refused[id];
  if (!w) return undefined;
  if (w.includes("flat")) return t("2D only");
  if (w.includes("needs moving")) return t("needs motion");
  if (w.includes("cannot plan around")) return t("no motion");
  if (w.includes("room to turn")) return t("no arcs");
  return t("not here");
}

export function Settings() {
  const s = use(settings);
  const list = use(planners);
  const st = use(state);
  const n = use(repeat);
  const w = use(work);
  const pc = use(machine);
  // One that takes longer than a moment has said how far it is.
  const long = w?.of === 1 && w.share > 0;
  const percent = Math.floor((w?.share ?? 0) * 100);
  const m = use(map);
  const set = (x: Partial<Set>) => settings.set({ ...settings.get(), ...x });
  const now = list.find((p) => p.id === s.planner);
  const has = (k: string) => now?.uses.includes(k);
  const v = st?.ok ? st.is.values : undefined;
  // Without a limit these have no value of their own.
  const free = s.unlimited && has("unlimited");
  const refused = st?.ok ? st.is.refused : {};
  const why = refused[s.planner];
  const hurdle = useHurdle();
  const field = {
    step: v?.step,
    gamma: v?.gamma,
    reach: v?.reach,
    epsilon: v?.epsilon,
    cell: v?.cell,
    speed: v?.speed,
    pace: v?.pace,
    radius: v?.turn_radius,
    accel: v?.turn_accel,
  };
  return (
    <section className="pane" aria-label={t("Planner")}>
      <div className="pane-head">
        <h2>{t("Planner")}</h2>
      </div>
      <div className="pane-body">
        <Select
          label={t("Planner")}
          value={s.planner}
          onChange={(planner) => set({ planner })}
          options={kinds.flatMap(([g, ids]) =>
            ids.flatMap((id) => list.filter((p) => p.id === id).map((p) => ({ value: id, label: p.name, disabled: no(id, refused), group: t(g) }))),
          )}
        />
        {now && (
          <p className="mt-2 text-xs text-ink-2">
            {t(now.idea)} <span className="text-ink-3">{now.source}</span>
          </p>
        )}

        {has("samples") && (
          <div className="mt-4">
            <h3 className="mb-2">{t("The search ends")}</h3>
            <Segments
              label={t("The search ends")}
              value={s.time_ms ? "time" : "samples"}
              onChange={(x) => set(x === "time" ? { time_ms: s.time_ms ?? 100 } : { time_ms: undefined, samples: Math.min(s.samples, 5_000_000) })}
              options={[
                { value: "samples", label: t("After samples"), tip: t("Equal seeds give equal runs, on every machine.") },
                {
                  value: "time",
                  label: t("After a time"),
                  tip:
                    s.planner === "apex-rrt-star" && n === 1
                      ? t("ApexRRT* searches on every core at once then. There is no record of that to play, and no two runs are the same.")
                      : t("How far the search gets depends on the machine."),
                },
              ]}
            />
          </div>
        )}
        <div className="mt-3 grid grid-cols-2 gap-x-3 gap-y-3">
          {has("samples") && !!s.time_ms && (
            <NumberField
              label={t("Time limit")}
              unit="ms"
              value={s.time_ms}
              onChange={(time_ms) => set({ time_ms })}
              min={1}
              max={60_000}
              step={10}
              tip={t("The search ends after this time. To start it and to check the path comes on top.")}
            />
          )}
          {has("samples") && !s.time_ms && (
            <NumberField
              label={t("Samples")}
              value={s.samples}
              onChange={(x) => set({ samples: x })}
              min={1}
              max={5_000_000}
              whole
              step={100}
              tip={t("The search ends after this many random points.")}
            />
          )}
          {has("seed") && (
            <div data-tip={t("Equal seeds give equal runs, on every machine.")}>
              <NumberField label={t("Seed")} value={s.seed} onChange={(x) => set({ seed: x })} min={0} max={Number.MAX_SAFE_INTEGER} whole />
            </div>
          )}
          {has("step") && !free && (
            <NumberField
              label={t("Step length")}
              unit={meters(m)}
              value={s.step}
              auto={field.step}
              onChange={(step) => set({ step })}
              min={1e-9}
              tip={t("The greatest length of a new branch.")}
            />
          )}
          {has("reach") && !free && (
            <NumberField
              label={t("Greatest radius")}
              unit={meters(m)}
              value={s.reach}
              auto={field.reach}
              onChange={(reach) => set({ reach })}
              min={1e-9}
              tip={t("A new node looks for neighbors no farther than this.")}
            />
          )}
          {has("gamma") && !free && (
            <NumberField
              label="γ"
              value={s.gamma}
              auto={field.gamma}
              onChange={(gamma) => set({ gamma })}
              min={1e-9}
              tip={t("The search radius shrinks as γ (log n / n)^(1/d). The value in gray is the least that keeps RRT* optimal, and a tenth more.")}
            />
          )}
          {has("depth") && (
            <NumberField
              label={t("Ancestors")}
              value={s.depth}
              onChange={(x) => set({ depth: x })}
              min={0}
              max={1000}
              whole
              tip={t("How many generations of ancestors are tried as parents. 0 tries all.")}
            />
          )}
          {has("goal_bias") && (
            <NumberField
              label={t("Goal bias")}
              value={+(s.goal_bias * 100).toFixed(4)}
              onChange={(x) => set({ goal_bias: x! / 100 })}
              min={0}
              max={100}
              step={1}
              unit="%"
              tip={t("Share of samples that are the goal itself.")}
            />
          )}
          {has("cell") && (
            <NumberField
              label={t("Cell size")}
              unit={meters(m)}
              value={s.cell}
              auto={field.cell}
              onChange={(cell) => set({ cell })}
              min={1e-9}
              tip={t("Distance of the points of the grid.")}
            />
          )}
          {has("speed") && (
            <NumberField
              label={t("Speed")}
              unit={per(m)}
              value={s.speed}
              auto={field.speed}
              onChange={(speed) => set({ speed })}
              min={1e-9}
              tip={t("Speed of the vehicle on the grid.")}
            />
          )}
          {has("pace") && changing(m) && (
            <NumberField
              label={t("1 s counts as")}
              unit={meters(m)}
              value={s.pace}
              auto={field.pace}
              onChange={(pace) => set({ pace })}
              min={0}
              tip={t(
                "How much length counts as one second when a planner looks for the nodes nearby. More of it keeps together what happens at the same time.",
              )}
            />
          )}
          {has("per_batch") && (
            <NumberField
              label={t("Samples per batch")}
              value={s.per_batch}
              onChange={(x) => set({ per_batch: x })}
              min={1}
              max={1_000_000}
              whole
              step={50}
              tip={t("The search starts over with every batch and uses what it knows.")}
            />
          )}
          {has("batch") && (
            <NumberField
              label={t("Restarts per round")}
              value={s.batch}
              onChange={(x) => set({ batch: x })}
              min={1}
              max={256}
              whole
              tip={t("The most restarts in one round. Each looks for a new path from nothing with RRT-Connect.")}
            />
          )}
          {has("weave") && (
            <NumberField
              label={t("Work on weaving")}
              value={+(s.weave * 100).toFixed(4)}
              onChange={(x) => set({ weave: x! / 100 })}
              min={0}
              max={90}
              step={10}
              unit="%"
              tip={t("Share of the work that goes into paths put together from the places where they touch, without any sample.")}
            />
          )}
          {has("guess") && s.weave > 0 && (
            <NumberField
              label={t("Network's share")}
              value={+(s.guess * 100).toFixed(4)}
              onChange={(x) => set({ guess: x! / 100 })}
              min={0}
              max={100}
              step={10}
              unit="%"
              tip={t(
                "Share of the tries at weaving in which a small Transformer says which way around an obstacle comes first. In the others it is the cheapest one.",
              )}
            />
          )}
          {has("edges") && (
            <NumberField
              label={t("Samples at edges")}
              value={+(s.edges * 100).toFixed(4)}
              onChange={(x) => set({ edges: x! / 100 })}
              min={0}
              max={100}
              step={10}
              unit="%"
              tip={t("Share of the restarts that sample beside the edges at which a better path can bend.")}
            />
          )}
          {has("graph") && (
            <NumberField
              label={t("Work on the graph")}
              value={+(s.graph * 100).toFixed(4)}
              onChange={(x) => set({ graph: x! / 100 })}
              min={0}
              max={90}
              step={10}
              unit="%"
              tip={t("Share of the work that goes into a graph like that of BIT*, which grows beside the restarts. It finds short ways that they miss.")}
            />
          )}
        </div>
        <div className="mt-2">
          {has("gpu") && crowd({ ...s, threads: n > 1 ? 1 : 0 }) && !s.turn && (
            <Switch
              label={t("Graphics card")}
              on={s.gpu && !!pc?.gpu}
              onChange={(gpu) => set({ gpu })}
              disabled={!pc?.gpu}
              tip={
                pc?.gpu
                  ? t("{0} makes graphs beside the searches of the cores, on maps of 300 convex parts and more.", pc.gpu)
                  : pc?.why
                    ? told(pc.why)
                    : undefined
              }
            />
          )}
          {has("stop_at_goal") && <Switch label={t("Stop at the first path")} on={s.stop_at_goal} onChange={(x) => set({ stop_at_goal: x })} />}
          {has("skip_blocked") && <Switch label={t("Skip samples inside obstacles")} on={s.skip_blocked} onChange={(x) => set({ skip_blocked: x })} />}
          {has("unlimited") && (
            <Switch
              label={has("reach") ? t("No limit on steps and radius") : t("No limit on steps")}
              on={s.unlimited}
              onChange={(x) => set({ unlimited: x })}
              tip={
                has("reach") ? t("A branch reaches all the way to its sample, and every node is a neighbor.") : t("A branch reaches all the way to its sample.")
              }
            />
          )}
          {has("mutual") && (
            <Switch
              label={t("Neighbors rewire each other")}
              on={s.mutual}
              onChange={(x) => set({ mutual: x })}
              tip={t("After every new node its neighbors also try each other as parents. The paths are shorter, and there are more collision checks.")}
            />
          )}
          {has("informed") && s.planner !== "informed-rrt-star" && (
            <Switch label={t("Sample only where a shorter path fits")} on={s.informed} onChange={(x) => set({ informed: x })} />
          )}
          {has("prove") && !s.turn && (
            <Switch
              label={t("Prove that no path is better")}
              on={s.prove}
              onChange={(x) => set({ prove: x })}
              tip={t("Checks every order in which a path can touch the obstacles. This may take minutes on large maps.")}
            />
          )}
        </div>

        {/* It stays where another planner was chosen that has no arcs: from here it can be given up. */}
        {(has("turn") || s.turn) && (
          <div className="part">
            <h3 className="mb-2">{t("How the vehicle turns")}</h3>
            <Segments
              label={t("How the vehicle turns")}
              value={s.turn ? "arcs" : "sharp"}
              onChange={(x) => set({ turn: x === "arcs" })}
              options={[
                { value: "sharp", label: t("On the spot"), tip: t("The path has sharp corners, and is as short as it can be.") },
                { value: "arcs", label: t("In arcs"), tip: t("Every corner of the path is an arc that the vehicle can fly.") },
              ]}
            />
            {s.turn && (
              <div className="mt-3 grid grid-cols-2 gap-x-3">
                {changing(m) ? (
                  <NumberField
                    label={t("Acceleration")}
                    unit={`${per(m)}²`}
                    value={s.turn_accel}
                    auto={field.accel}
                    onChange={(turn_accel) => set({ turn_accel })}
                    min={1e-9}
                    tip={t("The most that an arc takes. The value in gray is the acceleration of the vehicle.")}
                  />
                ) : (
                  <NumberField
                    label={t("Turning radius")}
                    unit={meters(m)}
                    value={s.turn_radius}
                    auto={field.radius}
                    onChange={(turn_radius) => set({ turn_radius })}
                    min={1e-9}
                    tip={t("That of the tightest arc. The value in gray is what the vehicle needs at its top speed.")}
                  />
                )}
              </div>
            )}
          </div>
        )}

        {s.planner !== "apex-rrt-star" && (
          <div className="part">
            <h3 className="mb-2">{t("Improve the path")}</h3>
            <Select<Post>
              label={t("Improve the path")}
              value={s.post}
              onChange={(post) => set({ post })}
              options={posts.map((o) => ({ ...o, label: t(o.label) }))}
            />
            {["shortcut", "midpoint", "bisect"].includes(s.post) && (
              <div className="mt-3 grid gap-3">
                <Segments
                  label={t("How often")}
                  value={s.post_mode}
                  onChange={(post_mode) => set({ post_mode })}
                  options={modes.map((o) => ({ ...o, label: t(o.label), tip: o.tip && t(o.tip) }))}
                />
                {s.post !== "shortcut" && (
                  <NumberField
                    label="ε"
                    value={s.epsilon}
                    auto={field.epsilon}
                    onChange={(epsilon) => set({ epsilon })}
                    min={1e-9}
                    tip={t("Triangles lower than this are left alone.")}
                  />
                )}
              </div>
            )}
          </div>
        )}
      </div>
      <div className="pane-foot flex-col">
        {hurdle ? <Hurdle /> : why && <p className="text-xs text-bad">{told(why)}</p>}
        <div className="flex gap-3">
          {/* A long run needs the room, and until it is over there is nothing to choose. */}
          {has("seed") && !long && (
            <>
              <div className="w-[88px]" data-tip={t("Runs with seeds that follow each other. All paths are drawn, the best in gold.")}>
                <NumberField
                  name={t("Runs")}
                  value={n}
                  onChange={(x) => repeat.set(x!)}
                  min={1}
                  max={500}
                  whole
                  unit={n === 1 && lang.get() === "en" ? "run" : t("runs")}
                />
              </div>
              <button
                type="button"
                className="btn btn-icon"
                aria-label={t("Another seed")}
                data-tip={t("Another seed")}
                onClick={() => (set({ seed: s.seed + Math.max(1, n) }), reveal("map"), void plan())}
                disabled={!!w || !st?.ok || !!why}
              >
                <Shuffle />
              </button>
            </>
          )}
          {w ? (
            <button type="button" className="btn btn-stop relative flex-1 overflow-hidden" onClick={stop}>
              <span className="absolute inset-y-0 left-0 bg-[var(--accent-soft)]" style={{ width: `${(long ? w.share : w.done / w.of) * 100}%` }} />
              <Square className="relative" />
              <span className="relative">
                {w.of > 1
                  ? t("Stop ({0} of {1})", w.done, w.of)
                  : !long
                    ? t("Stop")
                    : !Number.isFinite(w.best)
                      ? t("Stop ({0} %)", percent)
                      : // All samples are used up, and what takes so long now is the proof.
                        percent >= 100 && has("prove") && s.prove
                        ? t("Stop (proving, best {0})", num(w.best, 5))
                        : t("Stop ({0} %, best {1})", percent, num(w.best, 5))}
              </span>
            </button>
          ) : (
            <button
              type="button"
              className="btn btn-main flex-1"
              onClick={() => (reveal("map"), void plan())}
              disabled={!st?.ok || !!why || !m}
              data-tip={t("Enter")}
            >
              <Play />
              {t("Plan")}
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
