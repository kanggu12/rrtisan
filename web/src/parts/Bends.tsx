// How a path bends at each of its contacts, seen along the edge that it touches. The obstacle lies below and stands still
// in this view, so its speed is taken off the path. Before and after the contact the path is equally fast, which puts
// both ends on one circle, and the change of velocity points into the obstacle.
import { useContext, useId } from "react";
import { useWidth } from "./Chart";
import { Paper } from "./paper";

type P2 = [number, number];
// Velocities before and after, and the directions from the edge along the two faces.
export type Section = { before: P2; after: P2; faces: [P2, P2] };
export type Bend = Section & { name: string; blue: boolean };

export function Bends({ of, on, pick, name }: { of: Bend[]; on: number | null; pick: (i: number) => void; name: string }) {
  const [box, w] = useWidth();
  const paper = useContext(Paper);
  const clip = useId();
  const columns = Math.max(2, Math.min(of.length, Math.floor(w / 118)));
  const wide = w / columns;
  // The circle, and the room for the name under it.
  const r = Math.min(wide * 0.42, 62);
  const high = Math.round(2 * r + 32);
  return (
    <div ref={box}>
      {w > 60 && (
        <svg data-chart width={w} height={Math.ceil(of.length / columns) * high} role="img" aria-label={name} className="block">
          <clipPath id={clip}>
            <circle r={r} />
          </clipPath>
          {of.map((b, i) => {
            const [x, y] = [(i % columns) * wide, Math.floor(i / columns) * high];
            const k = r / (Math.hypot(...b.before) || 1);
            const at = ([u, v]: P2, by = k) => `${(u * by).toFixed(2)} ${(-v * by).toFixed(2)}`;
            const [from, on_, to] = [at(b.before, -k), at(b.before), at(b.after)];
            const chosen = on === i && !paper;
            const body = b.blue ? "var(--p1)" : "var(--ink-3)";
            // The head of the arrow, in the direction of the change and never longer than it.
            const [dx, dy] = [(b.after[0] - b.before[0]) * k, -(b.after[1] - b.before[1]) * k];
            const long = Math.hypot(dx, dy);
            const head = Math.min(6, long * 0.6);
            const [ex, ey] = [dx / (long || 1), dy / (long || 1)];
            const [tx, ty] = [b.after[0] * k, -b.after[1] * k];
            return (
              <g key={i} transform={`translate(${x} ${y})`} onClick={() => pick(i)} className="group cursor-pointer">
                <rect
                  x="2"
                  y="2"
                  width={wide - 4}
                  height={high - 4}
                  className={chosen ? "fill-[var(--accent)]/12 stroke-[var(--accent)]" : "fill-transparent group-hover:fill-[var(--ink)]/5"}
                />
                <g transform={`translate(${wide / 2} ${r + 7})`}>
                  {/* What of the obstacle lies in the circle. */}
                  <g clipPath={`url(#${clip})`}>
                    <path
                      d={`M${at(b.faces[0], 1.1 * r)}L0 0L${at(b.faces[1], 1.1 * r)}V${(1.1 * r).toFixed(2)}H${(b.faces[0][0] * 1.1 * r).toFixed(2)}Z`}
                      fill={body}
                      fillOpacity="0.22"
                    />
                    <path d={`M${at(b.faces[0], 1.1 * r)}L0 0L${at(b.faces[1], 1.1 * r)}`} fill="none" stroke={body} strokeWidth="1.25" />
                  </g>
                  <circle r={r} fill="none" stroke="var(--ink-3)" strokeOpacity="0.45" />
                  <path d={`M0 0L${on_}`} stroke="var(--ink-3)" strokeDasharray="4 3" fill="none" />
                  <path d={`M${from}L0 0L${to}`} fill="none" stroke="var(--gold)" strokeWidth="2.25" strokeLinejoin="round" />
                  {long > 3 && (
                    <>
                      <path d={`M${on_}L${(tx - ex * head).toFixed(2)} ${(ty - ey * head).toFixed(2)}`} stroke="var(--p2)" strokeWidth="1.75" fill="none" />
                      <path
                        d={`M${tx.toFixed(2)} ${ty.toFixed(2)}L${(tx - ex * head - ey * head * 0.42).toFixed(2)} ${(ty - ey * head + ex * head * 0.42).toFixed(2)}L${(tx - ex * head + ey * head * 0.42).toFixed(2)} ${(ty - ey * head - ex * head * 0.42).toFixed(2)}Z`}
                        fill="var(--p2)"
                      />
                    </>
                  )}
                  <circle r="2.75" fill="var(--panel)" stroke="var(--gold)" strokeWidth="1.5" />
                </g>
                <text x={wide / 2} y={high - 10} textAnchor="middle" className="fill-[var(--ink-2)] text-[11px] tabular-nums">
                  {i + 1}
                  <tspan dx="5" className="fill-[var(--ink-3)]">
                    {b.name}
                  </tspan>
                </text>
              </g>
            );
          })}
        </svg>
      )}
    </div>
  );
}
