// What is drawn, and from where it is seen.
import { Box, Camera, Layers as Sheets, Maximize, Minus, Plus, Square } from "lucide-react";
import { CheckRow, Drop } from "../parts/controls";
import { layers, map, say, theme, use } from "../store";
import { save } from "../files";
import { stage } from "../view/Canvas";
import type { Layers } from "../view/stage";
import { t } from "../words";
import { useState } from "react";

export function View({ trace, race = false }: { trace: boolean; race?: boolean }) {
  const l = use(layers);
  const s = use(stage);
  const m = use(map);
  const [free, setFree] = useState<boolean | null>(null);
  const is = free ?? m.dim === 3;
  const row = (k: keyof Layers, label: string) => <CheckRow key={k} label={label} on={l[k]} onChange={(v) => layers.set({ ...l, [k]: v })} />;
  const picture = async () => {
    try {
      // Twice a full screen: enough for a page of a journal.
      const b = await s!.picture(3840, theme.get() === "dark" ? "#0d0d0e" : "#ffffff");
      save(`${m.name || "map"}.png`, b);
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  const key = "btn btn-quiet btn-icon";
  return (
    <div className="pane !flex-row p-1" role="toolbar" aria-label={t("View")}>
      <Drop end label={t("Layers")} className={key} tip={t("Layers")} button={<Sheets />}>
        {() => (
          <div className="w-56 py-1">
            {(trace || race) && row("tree", t("Tree"))}
            {trace && row("samples", t("Samples and step length"))}
            {trace && row("checks", t("Collision checks"))}
            {trace && row("radii", t("Search radii"))}
            {trace && row("tries", t("Paths on the way"))}
            {(m.duration ?? 0) > 0 && row("motion", t("Ways of moving obstacles"))}
            {!trace && !race && !m.duration && <p className="px-3 py-1 text-ink-3">{t("Nothing to choose here")}</p>}
          </div>
        )}
      </Drop>
      <button type="button" className={key} aria-label={is ? t("From above") : t("In perspective")} data-tip={is ? t("From above") : t("In perspective")} onClick={() => (s?.setFree(!is), setFree(!is))}>
        {is ? <Square /> : <Box />}
      </button>
      <button type="button" className={key} aria-label={t("Whole map")} data-tip={t("Whole map")} onClick={() => s?.fit()}>
        <Maximize />
      </button>
      <button type="button" className={key} aria-label={t("Closer")} data-tip={t("Closer")} onClick={() => s?.zoom(0.7)}>
        <Plus />
      </button>
      <button type="button" className={key} aria-label={t("Farther")} data-tip={t("Farther")} onClick={() => s?.zoom(1 / 0.7)}>
        <Minus />
      </button>
      <button type="button" className={key} aria-label={t("Save the picture")} data-tip={t("Save the picture")} onClick={() => void picture()}>
        <Camera />
      </button>
    </div>
  );
}
