// What is drawn, and from where it is seen.
import { ChevronDown, Layers as Sheets, Maximize, Minus, Plus, Radius } from "lucide-react";
import { useSyncExternalStore, type ReactNode } from "react";
import { CheckRow, Drop, NumberField, Segments, Slider } from "../parts/controls";
import { cut, layers, map, mode, planners, radii, say, settings, shown, state, theme, use } from "../state/store";
import { copyPicture, save } from "../state/files";
import { Take, type Out } from "../parts/Chart";
import { stage } from "../view/Canvas";
import { addMap } from "../view/shots";
import type { Layers, Radii as Kinds, Stage } from "../view/stage";
import { far, meters, num, t } from "../words/words";

// The whole map again, also for a camera that goes with the vehicle.
export const whole = (s: Stage) => (s.chasing ? s.setChase(false) : s.fit());

export function View({ trace, race = false }: { trace: boolean; race?: boolean }) {
  const l = use(layers);
  const d = use(shown);
  const s = use(stage);
  const m = use(map);
  // The view itself knows from where it looks: another map or another page may have changed it.
  const is = useSyncExternalStore(
    (f) => (s?.drawn.add(f), () => void s?.drawn.delete(f)),
    () => s?.free ?? m.dim === 3,
  );
  const row = (k: keyof Layers, label: string) => <CheckRow key={k} label={label} on={l[k]} onChange={(v) => layers.set({ ...l, [k]: v })} />;
  const picture = async (as: Out) => {
    const name = m.name || "map";
    // Twice a full screen: enough for a page of a journal.
    const b = s!.picture(3840, theme.get() === "dark" ? "#0d0d0e" : "#ffffff");
    if (as === "copy") return copyPicture(b, name);
    try {
      save(`${name}.png`, await b);
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  const key = "btn btn-quiet btn-icon";
  // Beside the tools for drawing the words need more room than alone.
  const page = use(mode);
  const roomy = page === "map" ? "@max-[740px]:hidden" : "@max-[330px]:hidden";
  return (
    <div className="pane !flex-row p-1" role="toolbar" aria-label={t("View")}>
      <Drop
        end
        label={t("Layers")}
        className="btn btn-quiet !px-2"
        button={
          <>
            <Sheets />
            <span className={roomy}>{t("Layers")}</span>
          </>
        }
      >
        {() => (
          <div className="w-64 py-1">
            {(trace || race) && row("tree", t("Tree"))}
            {trace && !!d?.trace?.sights.length && row("sights", t("Lines of sight"))}
            {trace && row("samples", t("All samples"))}
            {trace && row("checks", t("Collision checks"))}
            {trace && row("tries", t("Paths on the way"))}
            {(trace || page === "study") && row("touches", t("Contacts of a tight path"))}
            {(m.duration ?? 0) > 0 && row("motion", t("Paths of moving obstacles"))}
            {!race && row("scales", t("Scales and readings"))}
            {m.dim === 3 && <Cut />}
          </div>
        )}
      </Drop>
      <Radii word={roomy} />
      <button
        type="button"
        className="btn btn-quiet !px-2"
        aria-label={t("In perspective")}
        aria-pressed={is}
        data-tip={is ? t("From above") : t("In perspective")}
        onClick={() => s?.setFree(!is)}
      >
        3D
      </button>
      {m.dim === 3 && (
        <Drop end label={t("Seen from")} className="btn btn-quiet btn-icon !w-6" tip={t("Seen from")} button={<ChevronDown />}>
          {(close) => (
            <div className="w-40 py-1">
              {(
                [
                  [t("From above"), () => s?.setFree(false)],
                  [t("From a corner"), () => s?.face()],
                  [t("From the front"), () => s?.face(0)],
                  [t("From the side"), () => s?.face(Math.PI / 2)],
                ] as const
              ).map(([label, f]) => (
                <button key={label} type="button" className="row" onClick={() => (close(), f())}>
                  {label}
                </button>
              ))}
            </div>
          )}
        </Drop>
      )}
      <button type="button" className={key} aria-label={t("Whole map")} data-tip={`${t("Whole map")} (0)`} onClick={() => s && whole(s)}>
        <Maximize />
      </button>
      <button type="button" className={key} aria-label={t("Closer")} data-tip={`${t("Closer")} (+)`} onClick={() => s?.zoom(0.7)}>
        <Plus />
      </button>
      <button type="button" className={key} aria-label={t("Farther")} data-tip={`${t("Farther")} (-)`} onClick={() => s?.zoom(1 / 0.7)}>
        <Minus />
      </button>
      <Take what={t("Save the picture")} svg={false} onTake={(as) => void picture(as)} onAdd={() => void addMap().catch((e: Error) => say(e.message, true))} />
    </div>
  );
}

// The height above which the bodies are cut off. At the top of the map nothing is.
function Cut() {
  const m = use(map);
  const z = use(cut);
  const [lo, hi] = [m.area[0][2]!, m.area[1][2]!];
  const set = (x: number | undefined) => cut.set(x === undefined || x >= hi ? undefined : x);
  return (
    <div className="mt-1 flex items-center gap-3 border-t border-line px-3 pt-2.5 pb-1.5">
      <span className="flex-none">{t("Cut at")}</span>
      <Slider label={t("Cut at")} value={z ?? hi} min={lo} max={hi} text={far(m, num(z ?? hi, 3))} onChange={set} />
      <div className="w-[84px] flex-none">
        <NumberField name={t("Cut at")} value={z} auto={hi} min={lo} max={hi} unit={meters(m)} onChange={set} tight />
      </div>
    </div>
  );
}

// The radii that matter for a plan, each with its size on this map and in the color of its circles.
function Radii({ word }: { word: string }) {
  const r = use(radii);
  const m = use(map);
  const page = use(mode);
  const st = use(state);
  const d = use(shown);
  const set = use(settings);
  const uses = use(planners).find((p) => p.id === set.planner)?.uses ?? [];
  const v = st?.ok ? st.is.values : null;
  const row = (k: keyof Kinds, label: string, value: string, mark: ReactNode, off = false) => (
    <CheckRow
      key={k}
      disabled={off}
      on={r[k] && !off}
      onChange={(x) => radii.set({ ...r, [k]: x })}
      hint={<span className="mono">{value}</span>}
      label={
        <span className="flex items-center gap-2">
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true" className="flex-none">
            {mark}
          </svg>
          {label}
        </span>
      }
    />
  );
  const ring = (c: string) => <circle cx="8" cy="8" r="6" fill={c} fillOpacity="0.12" stroke={c} strokeWidth="1.4" />;
  const search = page === "plan" || page === "map";
  const both = m.vehicle.radius + m.vehicle.margin;
  // The radius of the last search for neighbors: it shrinks as the tree grows.
  // Of the search that is shown, or on the Map page of the one that would be made.
  const free = uses.includes("unlimited") && set.unlimited;
  const last = d?.trace?.ringed.length ? d.trace.ringed[d.trace.ringed.length - 1]! : null;
  return (
    <Drop
      end
      label={t("Radii")}
      className="btn btn-quiet !px-2"
      button={
        <>
          <Radius />
          <span className={word}>{t("Radii")}</span>
        </>
      }
    >
      {() => (
        <div className="w-72 py-1">
          {row(
            "room",
            t("Vehicle and margin"),
            both > 0 ? far(m, `${num(m.vehicle.radius, 3)} + ${num(m.vehicle.margin, 3)}`) : "0",
            <>
              <rect x="0" y="3" width="16" height="10" fill="var(--gold)" fillOpacity="0.2" />
              <path d="M0 3.5H16M0 12.5H16" stroke="var(--gold)" strokeOpacity="0.6" />
              <path d="M0 8H16" stroke="var(--gold)" strokeWidth="2" />
            </>,
            both <= 0,
          )}
          {search &&
            row(
              "step",
              t("Step length"),
              free ? "∞" : uses.includes("step") && v ? far(m, num(v.step, 4)) : "–",
              ring("var(--ink-2)"),
              free || !uses.includes("step"),
            )}
          {search && row("search", t("Search radius"), free ? "∞" : last ? far(m, num(last, 4)) : "–", ring("var(--accent)"), free || !uses.includes("reach"))}
          {search &&
            row("region", t("Where a better path can be"), "", <ellipse cx="8" cy="8" rx="7" ry="4.5" fill="none" stroke="var(--ink)" strokeWidth="1.4" />)}
          {page === "plan" && (
            <div className="mt-1 border-t border-line px-3 pt-2.5 pb-1.5">
              <Segments
                label={t("Step length and search radius")}
                value={r.all ? "all" : "path"}
                onChange={(x) => radii.set({ ...r, all: x === "all" })}
                options={[
                  {
                    value: "path",
                    label: t("Along the path"),
                    tip: t(
                      "Step length and search radius only at the start, the goal and the nodes of the path. While the search is played, at the node that is being made.",
                    ),
                  },
                  { value: "all", label: t("At every node") },
                ]}
              />
            </div>
          )}
        </div>
      )}
    </Drop>
  );
}
