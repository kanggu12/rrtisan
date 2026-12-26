// What the browser draws with, where it is not the graphics card: said once, and there to be read again.
import { Copy, Cpu, RotateCcw } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import { kept, use } from "../state/cell";
import { copyText } from "../state/files";
import { redraw } from "../view/Canvas";
import { found, insist, lost, switchOf } from "../view/means";
import { t } from "../words/words";
import { Drop, Segments } from "./controls";

const told = kept("told", "");

export function Gear() {
  const is = use(found);
  if (is.by === "card") return null;
  // A device that was lost for a moment comes back by itself, and opens nothing over the work.
  const kind = is.why;
  return <About key={kind} kind={kind} first={kind !== "lost" && told.get() !== kind} />;
}

const about: Record<string, [string, string]> = {
  none: [
    "Drawn without a graphics card",
    "The browser gives this page no WebGL, so the map is drawn in a simpler way. Everything works, and large maps turn more slowly.",
  ],
  soft: [
    "Drawn without a graphics card",
    "The browser draws on the processor, so the map is drawn in a simpler way. Everything works, and large maps turn more slowly.",
  ],
  lost: ["The graphics were reset", "The browser has ended its graphics. The map is drawn in a simpler way until they are back."],
};

function About({ kind, first }: { kind: string; first: boolean }) {
  const [is, program] = [use(found), use(insist)];
  const by = switchOf();
  useEffect(() => {
    if (first) told.set(kind);
  }, [first, kind]);
  const [title, text] = about[kind]!;
  // An address of the browser itself: no page may open it, so it is there to be copied.
  const address = (a: string): ReactNode => (
    <button type="button" className="btn w-full !justify-between" aria-label={`${t("Copy")} ${a}`} onClick={() => void copyText(a, "address")}>
      <span className="mono truncate">{a}</span>
      <Copy />
    </button>
  );
  return (
    <Drop end begin={first} label={t(title)} tip={t(title)} className="btn btn-quiet btn-icon" button={<Cpu />}>
      {(close) => (
        <div className="grid w-80 max-w-full gap-3 p-4">
          <div className="grid gap-1.5">
            <p className="font-semibold">{t(title)}</p>
            <p className="text-ink-2">{t(text)}</p>
            {is.name && kind === "soft" && <p className="mono text-xs text-ink-3">{is.name}</p>}
          </div>
          {by && kind !== "lost" && (
            <div className="grid gap-2">
              <p className="text-ink-2">
                {t("The switch in {0}", by.browser)}
                <br />
                <span className="text-ink">{by.way.map((w) => t(w)).join(" › ")}</span>
              </p>
              {address(by.address)}
              {by.browser === "Firefox" && kind === "none" && (
                <>
                  <p className="text-ink-2">{t("WebGL has one of its own, {0}, which is to be false.", "webgl.disabled")}</p>
                  {address("about:config")}
                </>
              )}
            </div>
          )}
          {kind === "soft" ? (
            <div className="grid gap-1.5">
              <span className="text-ink-2">{t("Drawing")}</span>
              <Segments
                label={t("Drawing")}
                value={program ? "gl" : "pen"}
                onChange={(v) => insist.set(v === "gl")}
                options={[
                  { value: "pen", label: t("Simple") },
                  { value: "gl", label: "WebGL" },
                ]}
              />
            </div>
          ) : (
            <button type="button" className="btn" onClick={() => (close(), lost.set(false), redraw.set(redraw.get() + 1))}>
              <RotateCcw /> {t("Try again")}
            </button>
          )}
        </div>
      )}
    </Drop>
  );
}
