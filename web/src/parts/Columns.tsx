// What lies over the map on every page: a pane at each side, and between them the tools, the map and the time bar. The
// map is centered in what they leave free. A narrow window has room for one of the three at a time.
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { cell, use, type Cell } from "../state/store";
import { stage } from "../view/Canvas";
import { t } from "../words/words";
import { Segments } from "./controls";

const known = new Map<number, Cell<boolean>>();
const under = (px: number) => {
  const had = known.get(px);
  if (had) return had;
  const q = matchMedia(`(max-width: ${px - 1}px)`);
  const is = cell(q.matches);
  q.addEventListener("change", () => is.set(q.matches));
  known.set(px, is);
  return is;
};
const narrow = under(900);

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
  // Below this width of the window the right pane leaves no room for the map, and the two take turns.
  cover?: number;
  // Stands between the tools and the time bar, where otherwise the map is seen.
  children?: ReactNode;
}) {
  const s = use(stage);
  const one = use(narrow);
  const want = use(part);
  // The left pane stays, and the result and the map take turns beside it.
  const two = use(under(cover ?? 900)) && !one && !!right;
  const now = want === "right" && !right ? "map" : two && want === "left" ? "right" : want;
  const [a, b, c] = [useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null), useRef<HTMLDivElement>(null)];
  const has = !!right;
  useLayoutEffect(() => {
    const fit = () => {
      const w = (r: typeof a) => (one || !r.current?.offsetWidth ? 0 : r.current.offsetWidth + 12);
      const under = c.current?.childElementCount ? c.current.offsetHeight + 24 : 12;
      // Messages stand over the time bar.
      document.documentElement.style.setProperty("--below", `${under}px`);
      if (!s) return;
      // The room that a map leaves for its scales is as high as the tools; the last number has to come out under them whole.
      const top = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--top")) + 8;
      s.insets({ l: w(a) + 12, r: w(b) + 12, t: top, b: under });
      s.show(!(one || two) || now === "map");
    };
    const o = new ResizeObserver(fit);
    [a, b, c].forEach((r) => r.current && o.observe(r.current));
    fit();
    return () => (o.disconnect(), s?.show(true));
  }, [s, has, one, two, now]);
  const gone = (p: Part) => ((one || (two && p !== "left")) && now !== p ? "hidden" : "");
  const turns = (
    <div className={`pane pointer-events-auto flex-none p-1.5 ${two ? "w-72" : ""}`}>
      <Segments<Part>
        label={t("Part of the page")}
        value={now}
        onChange={reveal}
        options={[
          ...(two ? [] : [{ value: "left" as const, label: names[0] }]),
          ...(two ? [{ value: "right" as const, label: names[1] }] : []),
          { value: "map", label: two ? t("Map") : t("View") },
          ...(two ? [] : [{ value: "right" as const, label: names[1], disabled: !right }]),
        ]}
      />
    </div>
  );
  return (
    <div className="pointer-events-none fixed inset-x-3 top-[var(--top)] bottom-3 flex flex-col gap-3">
      {one && turns}
      <div className="flex min-h-0 flex-1 justify-between gap-3 *:pointer-events-auto">
        <div ref={a} className={`flex flex-col ${one ? "min-w-0 flex-1" : "w-[clamp(272px,28vw,292px)] flex-none"} ${gone("left")}`}>
          {left}
        </div>
        <div className={`!pointer-events-none flex min-w-0 flex-1 flex-col justify-between *:pointer-events-auto ${gone("map")}`}>
          {/* The tools drop their words where the map has little room. */}
          <div className="!pointer-events-none @container">
            <div className="flex flex-wrap items-start justify-end gap-3 *:pointer-events-auto">
              {two && turns}
              {two && <span className="!pointer-events-none flex-1" />}
              {tools}
            </div>
          </div>
          {children}
          <div ref={c}>{below}</div>
        </div>
        {right && (
          <div ref={b} className={`flex flex-col gap-3 ${one || two ? "min-w-0 flex-1" : width} ${gone("right")}`}>
            {two && turns}
            {right}
          </div>
        )}
      </div>
    </div>
  );
}
