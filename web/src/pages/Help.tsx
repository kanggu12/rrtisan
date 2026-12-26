// Keys, and what this program is.
import { Dialog } from "../parts/controls";
import { t } from "../words/words";
import { version } from "../version";

const keys: [string, [string[], string][]][] = [
  [
    "Everywhere",
    [
      [["Ctrl", "O"], "Open a map, a picture or a path"],
      [["Ctrl", "S"], "Save the map"],
      [["Space"], "Play or pause"],
      [[",", "."], "One step of a search back, or on"],
      [["Enter"], "Plan, on the page Plan"],
      [["Left button"], "Turn the view"],
      [["Right button"], "Move the view"],
      [["↑", "↓", "←", "→"], "Turn or move the view"],
      [["Wheel", "+", "-"], "Closer or farther"],
      [["0"], "Whole map"],
    ],
  ],
  [
    "Map: tools",
    [
      [["1"], "Select and move"],
      [["2"], "Polygon"],
      [["3"], "Rectangle"],
      [["4"], "Regular polygon or ellipse"],
      [["5"], "Place the start"],
      [["6"], "Place the goal"],
      [["Right button"], "Turn the view"],
      [["Shift", "Right button"], "Move the view"],
      [["Alt"], "Do not snap"],
      [["Shift"], "Right angles and equal sides"],
      [["Enter"], "Finish a polygon"],
      [["Backspace"], "Take back its last corner"],
      [["Ctrl", "Z"], "Undo"],
      [["Ctrl", "Shift", "Z"], "Redo"],
    ],
  ],
  [
    "Map: what is chosen",
    [
      [["Shift", "Click"], "Choose one more"],
      [["W", "A", "S", "D"], "Move"],
      [["Q", "E"], "Turn"],
      [["Z", "X"], "More or less width"],
      [["R", "F"], "More or less depth"],
      [["N", "M"], "Larger or smaller"],
      [["Shift"], "Twenty steps at once"],
      [["Alt", "W", "A", "S", "D"], "To the edge of the map"],
      [["Ctrl", "J"], "Join with what it touches"],
      [["Ctrl", "D"], "Duplicate"],
      [["Ctrl", "C", "X", "V"], "Copy, cut, paste"],
      [["Delete"], "Remove"],
      [["Double click"], "Move single corners"],
      [["Alt", "Click"], "Remove a corner"],
      [["Ctrl", "A"], "Choose all"],
      [["Esc"], "Cancel, or choose nothing"],
    ],
  ],
];

export function Help({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title={t("Help")} onClose={onClose} width={860}>
      <div className="grid gap-x-8 gap-y-4 sm:grid-cols-3">
        {keys.map(([group, rows]) => (
          <div key={group}>
            <h3 className="mb-2">{t(group)}</h3>
            <dl className="grid gap-1.5">
              {rows.map(([k, what]) => (
                <div key={what} className="flex items-center justify-between gap-3">
                  <dt>{t(what)}</dt>
                  <dd className="flex gap-1">
                    {k.map((x) => (
                      <kbd key={x}>{t(x)}</kbd>
                    ))}
                  </dd>
                </div>
              ))}
            </dl>
          </div>
        ))}
      </div>
      <div className="part">
        <p className="text-ink-2">
          {t(
            "rrtisan plans paths with RRT and its relatives, in the plane, in space, and among moving obstacles. Every path is checked by a second program part against the drawn shapes, and equal settings give equal runs on every machine.",
          )}
        </p>
        <p className="mt-2 text-xs text-ink-3">
          {`rrtisan ${version}, © 2026 J.-G. Kang, MIT, `}
          <a href="./licenses.txt" target="_blank" rel="noreferrer" className="text-ink-2 underline underline-offset-2 hover:text-ink">
            {t("licenses")}
          </a>
        </p>
      </div>
    </Dialog>
  );
}
