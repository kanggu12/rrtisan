import { CircleHelp, Dices, FilePlus, FolderOpen, Moon, Save, Sun } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { choose, example, examples, leave, openFile, saveMap } from "./files";
import { Compare } from "./pages/Compare";
import { EditorLayer, MapPane, ObstaclePane, Tools } from "./pages/Editor";
import { FlightPage } from "./pages/Flight";
import { Help } from "./pages/Help";
import { Playback } from "./pages/Playback";
import { Random } from "./pages/Random";
import { Result } from "./pages/Result";
import { Settings } from "./pages/Settings";
import { View } from "./pages/View";
import { Drop, Questions, Segments, Tips } from "./parts/controls";
import { Mark } from "./parts/Logo";
import { back, charts, dirty, empty, map, mode, notes, open, plan, shown, state, theme, use, type Mode } from "./store";
import { Canvas, stage } from "./view/Canvas";
import { lang, setLang, t } from "./words";
import { version } from "./version";

const titles: Record<string, string> = {
  city: "City crossing",
  "low-altitude-traffic": "Low-altitude traffic",
  forest: "Forest",
  lanes: "Eight lanes",
  "drifting-clutter": "Drifting clutter",
  clutter: "Clutter",
  maze: "Maze",
};

export function App() {
  const page = use(mode);
  const [help, setHelp] = useState(false);
  const [dice, setDice] = useState(false);
  const [over, setOver] = useState(false);
  const [closeHelp, closeDice] = [useCallback(() => setHelp(false), []), useCallback(() => setDice(false), [])];
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest("input, textarea");
      const cmd = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
      if (cmd && k === "s") void saveMap();
      else if (cmd && k === "o") choose();
      else if (cmd && k === "z" && !typing) back(e.shiftKey ? 1 : -1);
      else if (cmd && k === "y" && !typing) back(1);
      else if (e.key === "?" && !typing) setHelp(true);
      else if (e.key === "Enter" && mode.get() === "plan" && !(e.target as HTMLElement).closest("button, [role=dialog], [role=listbox]")) void plan();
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
    all.forEach((n) => addEventListener(n, drag));
    return () => {
      removeEventListener("keydown", key);
      removeEventListener("beforeunload", quit);
      all.forEach((n) => removeEventListener(n, drag));
    };
  }, []);
  // The first picture is a finished plan on a map that has something to show.
  useEffect(() => {
    void example("city").then(() => {
      const off = state.on(() => state.get()?.ok && (off(), void plan()));
    });
  }, []);
  return (
    <>
      <Canvas />
      {page === "map" && <EditorLayer />}
      <Header onHelp={() => setHelp(true)} onRandom={() => setDice(true)} />
      {page === "compare" ? (
        <Compare />
      ) : page === "flight" ? (
        <FlightPage />
      ) : (
        <Panes left={page === "plan" ? <Settings /> : <MapPane />} right={page === "plan" ? <Result /> : <ObstaclePane />} />
      )}
      {dice && <Random onClose={closeDice} />}
      {help && <Help onClose={closeHelp} />}
      {over && (
        <div className="veil pointer-events-none fixed inset-0 z-50 grid place-items-center">
          <p className="sheet px-5 py-3 font-semibold">{t("Drop a map or a picture")}</p>
        </div>
      )}
      <Notes />
      <Questions />
      <Tips />
    </>
  );
}

// The panes at both sides, the tools above and the time bar below. The map is centred in what they leave free.
function Panes({ left, right }: { left: ReactNode; right: ReactNode }) {
  const [a, b, c] = [useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null)];
  const s = use(stage);
  const page = use(mode);
  useLayoutEffect(() => {
    if (!s) return;
    const fit = () => {
      const w = (r: typeof a) => (r.current && r.current.childElementCount ? r.current.offsetWidth + 24 : 0);
      s.insets({ l: w(a), r: w(b), t: 60, b: c.current?.childElementCount ? c.current.offsetHeight + 24 : 12 });
    };
    const o = new ResizeObserver(fit);
    [a, b, c].forEach((r) => r.current && o.observe(r.current));
    fit();
    return () => o.disconnect();
  }, [s, page]);
  return (
    <div className="pointer-events-none fixed inset-x-3 top-[60px] bottom-3 flex gap-3 *:pointer-events-auto">
      <div ref={a} className="flex w-[292px] flex-none flex-col">
        {left}
      </div>
      <div className="!pointer-events-none flex min-w-0 flex-1 flex-col justify-between *:pointer-events-auto">
        <div className="!pointer-events-none flex flex-wrap justify-end gap-3 *:pointer-events-auto">
          {page === "map" && (
            <>
              <Tools />
              <span className="!pointer-events-none flex-1" />
            </>
          )}
          <View trace={page === "plan"} />
        </div>
        <div ref={c}>
          <Playback />
        </div>
      </div>
      <Right box={b}>{right}</Right>
    </div>
  );
}

function Right({ box, children }: { box: React.RefObject<HTMLDivElement | null>; children: ReactNode }) {
  const d = use(shown);
  const page = use(mode);
  const wide = use(charts) && page === "plan";
  return (
    <div ref={box} className={`flex flex-none flex-col ${page === "map" || d ? (wide ? "w-[clamp(340px,30vw,460px)]" : "w-[272px]") : "hidden"}`}>
      {children}
    </div>
  );
}

function Header({ onHelp, onRandom }: { onHelp: () => void; onRandom: () => void }) {
  const page = use(mode);
  const dark = use(theme) === "dark";
  const m = use(map);
  const unsaved = use(dirty);
  const start = async (dim: 2 | 3) => {
    if (!(await leave())) return;
    open(empty(dim));
    mode.set("map");
  };
  return (
    <header className="bar fixed inset-x-0 top-0 z-20 flex h-12 items-center gap-4 px-4">
      <div className="flex items-center gap-2">
        <Mark />
        <span className="text-[17px] leading-5 font-bold tracking-tight">rrtisan</span>
        <span className="mono mt-0.5 text-ink-3">{version}</span>
      </div>
      <div className="w-80">
        <Segments<Mode>
          label={t("Page")}
          value={page}
          onChange={(v) => mode.set(v)}
          options={[
            { value: "plan", label: t("Plan") },
            { value: "map", label: t("Map") },
            { value: "compare", label: t("Compare") },
            { value: "flight", label: t("Flight") },
          ]}
        />
      </div>
      <Drop
        label={t("Maps")}
        className="btn btn-quiet min-w-0 !shrink"
        button={
          <>
            <FolderOpen />
            <span className="truncate">{m.name ? t(m.name) : t("Map without a name")}</span>
            {unsaved && <span className="size-1.5 flex-none rounded-full bg-ink-3" aria-label={t("not saved")} />}
          </>
        }
      >
        {(close) => {
          const row = (icon: ReactNode, label: string, f: () => void, hint = "") => (
            <button type="button" className="row" onClick={() => (close(), f())}>
              {icon}
              <span className="flex-1">{label}</span>
              {hint && <span className="mono text-ink-3">{hint}</span>}
            </button>
          );
          return (
            <div className="w-64 py-1">
              {row(<FilePlus size={15} />, t("New flat map"), () => void start(2))}
              {row(<FilePlus size={15} />, t("New map with height"), () => void start(3))}
              {row(<Dices size={15} />, t("Random map"), onRandom)}
              {row(<FolderOpen size={15} />, t("Open"), () => choose(), "Ctrl O")}
              {row(<Save size={15} />, t("Save"), () => void saveMap(), "Ctrl S")}
              <h3 className="mt-1 border-t border-line px-[10px] pt-2 pb-1">{t("Examples")}</h3>
              {[...examples]
                .sort((a, b) => Object.keys(titles).indexOf(a.id) - Object.keys(titles).indexOf(b.id))
                .map((e) => (
                  <button key={e.id} type="button" className="row" onClick={async () => (close(), (await leave()) && void example(e.id))}>
                    {t(titles[e.id] ?? e.id)}
                  </button>
                ))}
            </div>
          );
        }}
      </Drop>
      <div className="ml-auto flex items-center">
        <button type="button" className="btn btn-quiet" onClick={() => setLang(lang === "ko" ? "en" : "ko")}>
          {lang === "ko" ? "English" : "한국어"}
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

function Notes() {
  const list = use(notes);
  return (
    <div className="pointer-events-none fixed inset-x-0 top-[60px] z-[70] grid justify-items-center gap-2" role="status">
      {list.map((n) => (
        <p key={n.id} className="sheet flex max-w-[min(560px,calc(100vw-24px))] items-center gap-2 px-3 py-2">
          <span className={`size-2 flex-none rounded-full ${n.bad ? "bg-[var(--bad-dot)]" : "bg-[var(--ok-dot)]"}`} />
          {n.text}
        </p>
      ))}
    </div>
  );
}
