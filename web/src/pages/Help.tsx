// Keys, and what this program is.
import { Dialog } from "../parts/controls";
import { t } from "../words";
import { version } from "../version";

const keys: [string, [string[], string][]][] = [
  [
    "Everywhere",
    [
      [["Enter"], "Plan"],
      [["Space"], "Play or pause"],
      [["Ctrl", "O"], "Open a map or a picture"],
      [["Ctrl", "S"], "Save the map"],
      [["Wheel"], "Closer or farther"],
      [["Right button"], "Move the view, or turn it"],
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
      [["Alt"], "Do not snap"],
      [["Shift"], "Straight, square, or one more"],
      [["Enter"], "Finish a polygon"],
      [["Backspace"], "Take back its last corner"],
    ],
  ],
  [
    "Map: what is chosen",
    [
      [["W", "A", "S", "D"], "Move"],
      [["Q", "E"], "Turn"],
      [["Z", "X"], "Less or more width"],
      [["F", "R"], "Less or more depth"],
      [["N", "M"], "Smaller or larger"],
      [["Shift"], "Twenty steps at once"],
      [["Ctrl", "D"], "Duplicate"],
      [["Delete"], "Remove"],
      [["Double click"], "Move single corners"],
      [["Ctrl", "A"], "Choose all"],
      [["Esc"], "Cancel, or choose nothing"],
      [["Ctrl", "Z"], "Undo"],
      [["Ctrl", "Y"], "Redo"],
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
        <p className="mt-2 text-xs text-ink-3">{`rrtisan ${version}, © 2026 J.-G. Kang, MIT`}</p>
      </div>
    </Dialog>
  );
}
