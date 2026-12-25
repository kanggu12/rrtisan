// A map by chance. The same numbers always give the same map.
import { Shuffle } from "lucide-react";
import { useState } from "react";
import { ask } from "../engine/client";
import type { Map } from "../engine/types";
import { leave, named } from "../files";
import { Dialog, NumberField, Select } from "../parts/controls";
import { dirty, kept, map, mode, open, plan, say, use } from "../store";
import { t } from "../words";

// What was made last comes back the next time.
const made = kept("random", { kind: "city", count: 60, moving: 25, seed: 1 });
// The map that came from here and was not changed since.
let last: Map | null = null;

const kinds = [
  { value: "clutter", label: "Clutter", hint: "2D", moves: true },
  { value: "maze", label: "Maze", hint: "2D", moves: false },
  { value: "traffic", label: "Traffic", hint: "2D", moves: false },
  { value: "city", label: "City", hint: "3D", moves: true },
  { value: "forest", label: "Forest", hint: "3D", moves: false },
];

export function Random({ onClose }: { onClose: () => void }) {
  const r = use(made);
  const [busy, setBusy] = useState(false);
  const set = (x: Partial<typeof r>) => made.set({ ...made.get(), ...x });
  const make = async () => {
    setBusy(true);
    try {
      const { kind, count, moving, seed } = made.get();
      const { map: m } = await ask<{ map: Map }>({ op: "random", kind, seed, count, moving: moving / 100 });
      open({ ...m, name: named(m.name) });
      last = map.get();
      dirty.set(true);
      if (mode.get() === "plan") void plan();
      return true;
    } catch (e) {
      say((e as Error).message, true);
      return false;
    } finally {
      setBusy(false);
    }
  };
  // The first map takes the place of another one, which is asked about; the next ones only replace each other.
  const ready = async () => map.get() === last || (await leave());
  return (
    <Dialog
      title={t("Random map")}
      width={420}
      onClose={onClose}
      foot={
        <button type="button" className="btn btn-main" disabled={busy} onClick={async () => (await ready()) && (await make()) && onClose()}>
          {t("Make the map")}
        </button>
      }
    >
      <div className="grid gap-3">
        <Select
          label={t("Kind")}
          value={r.kind}
          onChange={(kind) => set({ kind })}
          options={kinds.map((k) => ({ value: k.value, label: t(k.label), hint: k.hint }))}
        />
        <div className="grid grid-cols-2 gap-3">
          <NumberField label={t("Obstacles")} value={r.count} onChange={(x) => set({ count: x! })} min={4} max={5000} step={10} whole />
          {kinds.find((k) => k.value === r.kind)?.moves && (
            <NumberField label={t("Of them moving")} unit="%" value={r.moving} onChange={(x) => set({ moving: x! })} min={0} max={100} step={5} whole />
          )}
          <div className="flex items-end gap-2">
            <div className="flex-1">
              <NumberField label={t("Seed")} value={r.seed} onChange={(x) => set({ seed: x! })} min={0} max={4294967295} whole />
            </div>
            <button
              type="button"
              className="btn btn-icon"
              aria-label={t("Another seed")}
              data-tip={t("Another seed")}
              onClick={() => set({ seed: r.seed + 1 })}
            >
              <Shuffle />
            </button>
          </div>
        </div>
      </div>
    </Dialog>
  );
}
