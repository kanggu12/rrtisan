// What lies over the map on every page: a pane at each side, and between them the tools, the map and the time bar. The
// map is centered in what they leave free. A narrow window has room for one of the three at a time.
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { cell, use } from "../store";
import { stage } from "../view/Canvas";
import { t } from "../words";
import { Segments } from "./controls";

const slim = matchMedia("(max-width: 899px)");
const narrow = cell(slim.matches);
slim.addEventListener("change", () => narrow.set(slim.matches));

type Part = "left" | "map" | "right";
const part = cell<Part>("map");
// Where the answer to a press on a button is to be seen.
export const reveal = (p: Part) => part.set(p);

export function Columns({
  names,
  left,
  right,
  width,
  tools,
  below,
  cover,
  children,
}: {
  // What the panes are called where only one of them has room.
  names: [string, string];
  left: ReactNode;
  right?: ReactNode;
  width: string;
  tools?: ReactNode;
  below?: ReactNode;
  // The right pane may take all the room, and then there is no map.
  cover?: boolean;
  // Stands between the tools and the time bar, where otherwise the map is seen.
  children?: ReactNode;
}) {
  const s = use(stage);
  const one = use(narrow);
  const want = use(part);
  const now = want === "right" && !right ? "map" : want;
  const [a, b, c] = [useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null)];
  const has = !!right;
  useLayoutEffect(() => {
    const fit = () => {
      const w = (r: typeof a) => (one || !r.current?.offsetWidth ? 0 : r.current.offsetWidth + 12);
      const under = c.current?.childElementCount ? c.current.offsetHeight + 24 : 12;
      // Messages stand over the time bar.
      document.documentElement.style.setProperty("--below", `${under}px`);
      if (!s) return;
      s.insets({ l: w(a) + 12, r: w(b) + 12, t: parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--top")), b: under });
      s.show(one ? now === "map" : !cover || w(a) + w(b) + 36 < innerWidth);
    };
    const o = new ResizeObserver(fit);
    [a, b, c].forEach((r) => r.current && o.observe(r.current));
    fit();
    return () => (o.disconnect(), s?.show(true));
  }, [s, has, one, now, cover]);
  const gone = (p: Part) => (one && now !== p ? "hidden" : "");
  return (
    <div className="pointer-events-none fixed inset-x-3 top-[var(--top)] bottom-3 flex flex-col gap-3">
      {one && (
        <div className="pane pointer-events-auto flex-none p-1.5">
          <Segments<Part>
            label={t("Part of the page")}
            value={now}
            onChange={reveal}
            options={[
              { value: "left", label: names[0] },
              { value: "map", label: t("View") },
              { value: "right", label: names[1], disabled: !right },
            ]}
          />
        </div>
      )}
      <div className="flex min-h-0 flex-1 justify-between gap-3 *:pointer-events-auto">
        <div ref={a} className={`flex flex-col ${one ? "min-w-0 flex-1" : "w-[292px] flex-none"} ${gone("left")}`}>
          {left}
        </div>
        {(one || !(cover && has)) && (
          <div className={`!pointer-events-none flex min-w-0 flex-1 flex-col justify-between *:pointer-events-auto ${gone("map")}`}>
            <div className="!pointer-events-none flex flex-wrap justify-end gap-3 *:pointer-events-auto">{tools}</div>
            {children}
            <div ref={c}>{below}</div>
          </div>
        )}
        {right && (
          <div ref={b} className={`flex flex-col ${one ? "min-w-0 flex-1" : width} ${gone("right")}`}>
            {right}
          </div>
        )}
      </div>
    </div>
  );
}
