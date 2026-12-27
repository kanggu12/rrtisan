import { CircleHelp, Dices, FilePlus, FolderOpen, Moon, Save, Sun, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { listen } from "./state/agent";
import { choose, dimOf, draft, example, keep, kindOf, leave, named, openFile, papers, saveMap, speak, titles } from "./state/files";
import { Compare } from "./pages/Compare";
import { EditorLayer, MapPane, ObstaclePane, Tools } from "./pages/Editor";
import { StudyPage, Tour } from "./pages/Study";
import { FlightPage } from "./pages/Flight";
import { Help } from "./pages/Help";
import { Playback } from "./pages/Playback";
import { Random } from "./pages/Random";
import { Result } from "./pages/Result";
import { Settings } from "./pages/Settings";
import { costOf } from "./pages/shared";
import { Sheet } from "./pages/Sheet";
import { View, whole } from "./pages/View";
import { composing } from "./state/figures";
import { Columns } from "./parts/Columns";
import { Drop, Questions, Segments, Tips } from "./parts/controls";
import { free } from "./parts/keys";
import { Gear } from "./parts/Gear";
import { Mark, Name } from "./parts/Logo";
import { Safe } from "./parts/Safe";
import {
  back,
  blowing,
  charts,
  comparing,
  contest,
  dirty,
  empty,
  flying,
  forget,
  gale,
  map,
  mode,
  type Mode,
  notes,
  open,
  opened,
  picked,
  plan,
  planners,
  racers,
  shown,
  sorties,
  tables,
  theme,
  use,
  work,
} from "./state/store";
import { Canvas, stage } from "./view/Canvas";
import { found } from "./view/means";
import type { Stage } from "./view/stage";
import { lang, t } from "./words/words";
import { version } from "./version";

// The keys that change from where the map is seen. On the Map page the arrows move what is chosen, and over a pane they
// scroll it.
const look: Record<string, (s: Stage) => void> = {
  "+": (s) => s.zoom(0.8),
  "=": (s) => s.zoom(0.8),
  "-": (s) => s.zoom(1.25),
  "0": whole,
  ...Object.fromEntries(
    Object.entries({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] } as const).map(([k, [x, y]]) => [
      k,
      (s: Stage) => (mode.get() === "map" && picked.get().length) || document.querySelector(".pane:hover") || s.step(x, y),
    ]),
  ),
};

// The button that starts what the page is for.
const main = () => document.querySelector<HTMLButtonElement>(".pane .btn-main:not(:disabled)");

export function App() {
  const page = use(mode);
  // All words below are looked up again when the language changes.
  use(lang);
  const [help, setHelp] = useState(false);
  const [dice, setDice] = useState(false);
  const [over, setOver] = useState(false);
  const [closeHelp, closeDice] = [useCallback(() => setHelp(false), []), useCallback(() => setDice(false), [])];
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest("input, textarea");
      const cmd = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
      // Behind an open window nothing changes.
      if (document.querySelector("[aria-modal=true]") && !(cmd && k === "s")) return;
      if (cmd && k === "s") void saveMap();
      else if (cmd && k === "o") choose();
      else if (cmd && k === "z" && !typing && mode.get() === "map") back(e.shiftKey ? 1 : -1);
      else if (cmd && k === "y" && !typing && mode.get() === "map") back(1);
      else if (e.key === "?" && !typing) setHelp(true);
      // Also from a field, whose number is taken by then: one types it and wants to see what it does.
      else if (e.key === "Enter" && mode.get() !== "map" && !cmd && (typing ? typing.closest(".pane")?.contains(main()) : free(e))) main()?.click();
      // While a plan goes on its button only stops it. One that began with the numbers from before gives way to the new ones.
      else if (e.key === "Enter" && !cmd && typing?.closest(".pane")?.querySelector(".btn-stop")) void plan();
      // A slider that has the keyboard has taken its arrows already.
      else if (!cmd && !e.altKey && !e.defaultPrevented && look[e.key] && free(e)) return void (stage.get() && look[e.key]!(stage.get()!));
      else return;
      e.preventDefault();
    };
    // A map dropped anywhere on the page is opened.
    const drag = (e: DragEvent) => {
      if (!e.dataTransfer?.types.includes("Files")) return;
      e.preventDefault();
      setOver(e.type === "dragover");
      if (e.type === "drop" && e.dataTransfer.files[0]) void openFile(e.dataTransfer.files[0]);
    };
    const quit = (e: BeforeUnloadEvent) => dirty.get() && e.preventDefault();
    const all = ["dragover", "dragleave", "drop"] as const;
    addEventListener("keydown", key);
    addEventListener("beforeunload", quit);
    addEventListener("pagehide", keep);
    all.forEach((n) => addEventListener(n, drag));
    return () => {
      removeEventListener("keydown", key);
      removeEventListener("beforeunload", quit);
      removeEventListener("pagehide", keep);
      all.forEach((n) => removeEventListener(n, drag));
    };
  }, []);
  // The first picture is a finished plan on a map that has something to show.
  useEffect(() => {
    // Others see the page once it has something to show.
    void draft()
      .then((mine) => (mine ? undefined : example("city")))
      .then(listen);
  }, []);
  return (
    <>
      <Canvas />
      {page === "map" && <EditorLayer />}
      <Header onHelp={() => setHelp(true)} onRandom={() => setDice(true)} />
      <Safe key={page} page>
        {page === "compare" ? <Compare /> : page === "flight" ? <FlightPage /> : page === "study" ? <StudyPage /> : <Desk page={page} />}
      </Safe>
      {dice && <Random onClose={closeDice} />}
      {use(composing) && <Sheet />}
      {help && <Help onClose={closeHelp} />}
      {over && (
        <div className="veil pointer-events-none fixed inset-0 z-50 grid place-items-center">
          <p className="sheet px-5 py-3 font-semibold">{t("Drop a map or a picture")}</p>
        </div>
      )}
      <Notes />
      <Heard />
      <Questions />
      <Tips />
    </>
  );
}

// Planning and drawing: what is set at the left, what came out or is chosen at the right.
function Desk({ page }: { page: "plan" | "map" }) {
  const d = use(shown);
  const wide = use(charts);
  const at = use(opened);
  const draw = page === "map";
  return (
    <Columns
      names={draw ? [t("Map"), t("Obstacles")] : [t("Planner"), t("Result")]}
      // What the pane remembers, such as the time of a map whose obstacles were made to stand still, is of one map.
      left={draw ? <MapPane key={at} /> : <Settings />}
      right={
        draw ? (
          <ObstaclePane />
        ) : (
          d && (
            <Safe key={d.id}>
              <Result />
            </Safe>
          )
        )
      }
      width={`flex-none ${draw ? "w-[clamp(284px,30vw,300px)]" : wide ? "w-[clamp(340px,30vw,460px)]" : "w-[272px]"}`}
      cover={!draw && wide ? 1200 : undefined}
      tools={
        <>
          {draw && (
            <>
              <Tools />
              <span className="!pointer-events-none flex-1" />
            </>
          )}
          {!draw && <Tour />}
          <View trace={!draw} />
        </>
      }
      below={<Playback />}
    />
  );
}

function Header({ onHelp, onRandom }: { onHelp: () => void; onRandom: () => void }) {
  const page = use(mode);
  const dark = use(theme) === "dark";
  const card = !use(found).why;
  const korean = use(lang) === "ko";
  const m = use(map);
  const unsaved = use(dirty);
  const start = async (dim: 2 | 3) => {
    if (!(await leave())) return;
    // The page first: on the Plan page a map that is opened is planned.
    mode.set("map");
    open(empty(dim));
  };
  return (
    // In a narrow window the pages stand in a row of their own.
    <header className="bar fixed inset-x-0 top-0 z-20 flex h-12 items-center gap-x-4 px-4 max-[719px]:h-[90px] max-[719px]:flex-wrap max-[719px]:content-center max-[719px]:gap-x-2 max-[719px]:gap-y-1.5 max-[719px]:px-3">
      <div className="flex items-center gap-2">
        <Mark className="size-[26px] max-[719px]:size-6" />
        {/* On a phone the word about the graphics takes its place, or the name of the map would be cut off. */}
        <Name className={`h-[17px] max-[719px]:h-[15px] ${card ? "" : "max-[439px]:hidden"}`} />
        <span className="mono mt-0.5 text-ink-3 max-[959px]:hidden">{version}</span>
      </div>
      <div className="w-96 flex-none max-[959px]:w-[345px] max-[719px]:order-last max-[719px]:w-full">
        <Segments<Mode>
          label={t("Page")}
          value={page}
          onChange={(v) => mode.set(v)}
          options={[
            { value: "plan", label: t("Plan") },
            { value: "map", label: t("Map") },
            { value: "compare", label: t("Compare") },
            { value: "flight", label: t("Flight") },
            { value: "study", label: t("Study") },
          ]}
        />
      </div>
      <Drop
        label={t("Maps")}
        className="btn btn-quiet min-w-0 !shrink max-[719px]:flex-1 max-[719px]:!justify-start"
        button={
          <>
            <FolderOpen />
            <span className="truncate">{m.name || t("Map without a name")}</span>
            {unsaved && <span className="size-1.5 flex-none rounded-full bg-ink-3" aria-label={t("not saved")} />}
          </>
        }
      >
        {(close) => {
          const row = (icon: ReactNode, label: string, f: () => void, hint = "") => (
            <button type="button" className="row" onClick={() => (close(), f())}>
              {icon}
              <span className="flex-1">{label}</span>
              {/* Where nothing but a finger is at hand there are no keys to name. */}
              {hint && <span className="mono text-ink-3 pointer-coarse:hidden">{hint}</span>}
            </button>
          );
          // A map of the program. The second and the third one of a kind are buttons of their own, beside the first.
          const show = (id: string, name: string, side = false) => {
            const kind = kindOf(id);
            const here = m.dim === dimOf(id) && m.name === named(side ? `${name} ${kind}` : name);
            return (
              <button
                key={id}
                type="button"
                className={`row ${side ? `flex-none justify-end ${kind.length > 2 ? "!w-13" : "!w-9"}` : "min-w-0 flex-1"}`}
                aria-label={`${t(name)} ${kind}`}
                aria-current={here || undefined}
                data-side={side || undefined}
                onClick={async () => (close(), (await leave()) && void example(id))}
              >
                {!side && <span className="min-w-0 flex-1 truncate">{t(name)}</span>}
                {/* In three columns down the whole list: flat, with height, and with height and motion. */}
                <span className={`mono text-ink-3 ${!(id in titles) || kind === "3D+t" ? "" : kind === "3D" ? "mr-13" : "mr-22"}`}>{kind}</span>
              </button>
            );
          };
          return (
            <div className="w-64 py-1">
              {row(<FilePlus size={15} />, t("New flat map"), () => void start(2))}
              {row(<FilePlus size={15} />, t("New map with height"), () => void start(3))}
              {row(<Dices size={15} />, t("Random map"), onRandom)}
              {row(<FolderOpen size={15} />, t("Open"), () => choose(), "Ctrl O")}
              {row(<Save size={15} />, t("Save"), () => void saveMap(), "Ctrl S")}
              <h3 className="mt-1 border-t border-line px-[10px] pt-2 pb-1">{t("Examples")}</h3>
              {Object.entries(titles).map(([id, name]) => show(id, name))}
              <h3 className="mt-1 border-t border-line px-[10px] pt-2 pb-1">{t("Maps of the papers")}</h3>
              {/* The flat map of a paper, what was built on it, and the same with drones. */}
              {Object.entries(papers).map(([id, name]) => (
                <div key={id} className="flex">
                  {show(id, name)}
                  {show(`${id}-3d`, name, true)}
                  {show(`${id}-moving`, name, true)}
                </div>
              ))}
            </div>
          );
        }}
      </Drop>
      <div className="ml-auto flex flex-none items-center">
        <Gear />
        <button type="button" className="btn btn-quiet" onClick={() => speak(korean ? "en" : "ko")}>
          {korean ? "English" : "한국어"}
        </button>
        <button
          type="button"
          className="btn btn-quiet btn-icon"
          aria-label={dark ? t("Light theme") : t("Dark theme")}
          data-tip={dark ? t("Light theme") : t("Dark theme")}
          onClick={() => theme.set(dark ? "light" : "dark")}
        >
          {dark ? <Sun /> : <Moon />}
        </button>
        <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Help")} data-tip={t("Help")} onClick={onHelp}>
          <CircleHelp />
        </button>
      </div>
    </header>
  );
}

// Short messages at the lower edge, over the time bar: there they lie on no heading.
// What a finished search has come to, for those who do not see it.
function Heard() {
  const [plans, compares, flies, blows] = [use(work), use(comparing), use(flying), use(blowing)];
  const now = plans ? "plan" : compares ? "compare" : flies || blows ? "fly" : "";
  const was = useRef<{ now: string; had: unknown }>({ now: "", had: null });
  const [text, setText] = useState("");
  useEffect(() => {
    const { now: ended, had } = was.current;
    was.current = { now, had: shown.get() };
    const d = shown.get();
    const said = {
      // One that was stopped before it had anything left the result of the one before it.
      plan: () =>
        !d || d === had
          ? ""
          : `${planners.get().find((p) => p.id === d.run.settings.planner)?.name}, ${d.run.cost === null ? t("no path") : costOf(d.of, d.run.cost)}`,
      compare: () =>
        contest.get().what === "race" ? (racers.get().length ? t("The race is done") : "") : tables.get().length ? t("The comparison is done") : "",
      fly: () => (sorties.get().length || gale.get() ? t("The flights are done") : ""),
    }[now ? "" : ended];
    setText(said?.() ?? "");
  }, [now]);
  return (
    <p className="sr-only" role="status">
      {text}
    </p>
  );
}

// Over a dialog, and under an open menu: that is what somebody has just asked for.
function Notes() {
  const list = use(notes);
  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-[var(--below)] z-[55] grid justify-items-center gap-2" role="status">
      {list.map((n) => (
        <div key={n.id} className="sheet pointer-events-auto flex max-w-[min(560px,calc(100vw-24px))] items-center gap-2 py-1.5 pr-1.5 pl-3">
          <span className={`size-2 flex-none rounded-full ${n.bad ? "bg-[var(--bad-dot)]" : "bg-[var(--ok-dot)]"}`} />
          <p className="select-text">{n.text}</p>
          <button type="button" className="btn btn-quiet btn-icon !h-6 !w-6" aria-label={t("Close")} onClick={() => forget(n.id)}>
            <X className="!size-3.5" />
          </button>
        </div>
      ))}
    </div>
  );
}
