// How a path bends at each of its contacts, seen along the edge that it touches. The obstacle lies below and stands still
// in this view, so its speed is taken off the path. Before and after the contact the path is equally fast, which puts
// both ends on one circle, and the change of velocity points into the obstacle.
//
// Unfolded, the half-plane of the way on is turned about the edge into that of the way up to it. A path that bends as it should
// is one straight line there, as light would be at a mirror.
import { useContext, useId, type ReactNode } from "react";
import { useWidth } from "./Chart";
import { Paper } from "./paper";

type P2 = [number, number];
type P3 = [number, number, number];
// Velocities before and after, and the directions from the edge along the two faces: to the right, upward and along the edge.
export type Section = { before: P3; after: P3; faces: [P3, P3] };
export type Bend = Section & { name: string; blue: boolean };

// One small picture for each contact, side by side: the size of a circle, and the room for the name under it.
type Cells = { columns: number; wide: number; high: number; r: number; all: number };
const cellsOf = (w: number, n: number): Cells => {
  const columns = Math.max(2, Math.min(n, Math.floor(w / 118)));
  const wide = w / columns;
  const r = Math.min(wide * 0.42, 62);
  const high = Math.round(2 * r + 32);
  return { columns, wide, high, r, all: Math.ceil(n / columns) * high };
};

// The frame of one, with its number and the obstacle under it. The middle of the circle is at zero.
function Cell({
  i,
  of,
  cells,
  chosen,
  pick,
  children,
}: {
  i: number;
  of: Bend;
  cells: Cells;
  chosen: boolean;
  pick: (i: number) => void;
  children: ReactNode;
}) {
  const { columns, wide, high, r } = cells;
  return (
    <g transform={`translate(${(i % columns) * wide} ${Math.floor(i / columns) * high})`} onClick={() => pick(i)} className="group cursor-pointer">
      <rect
        x="2"
        y="2"
        width={wide - 4}
        height={high - 4}
        className={chosen ? "fill-[var(--accent)]/12 stroke-[var(--accent)]" : "fill-transparent group-hover:fill-[var(--ink)]/5"}
      />
      <g transform={`translate(${wide / 2} ${r + 7})`}>{children}</g>
      <text x={wide / 2} y={high - 10} textAnchor="middle" className="fill-[var(--ink-2)] text-[11px] tabular-nums">
        {i + 1}
        <tspan dx="5" className="fill-[var(--ink-3)]">
          {of.name}
        </tspan>
      </text>
    </g>
  );
}

// The path in the two half-planes that meet in the edge, laid flat. The edge stands upright in the middle.
export function Unfolded({ of, on, pick, name }: { of: Bend[]; on: number | null; pick: (i: number) => void; name: string }) {
  const [box, w] = useWidth();
  const paper = useContext(Paper);
  const clip = useId();
  const cells = cellsOf(w, of.length);
  const { r } = cells;
  return (
    <div ref={box}>
      {w > 60 && (
        <svg data-chart width={w} height={cells.all} role="img" aria-label={name} className="block">
          <clipPath id={clip}>
            <circle r={r} />
          </clipPath>
          {of.map((b, i) => {
            const body = b.blue ? "var(--data)" : "var(--ink-3)";
            // How far it goes from the edge and along it, at the speed that is the radius of the circle.
            const k = r / (Math.hypot(...b.before) || 1);
            const end = (v: P3, side: number) => `${(side * Math.hypot(v[0], v[1]) * k).toFixed(2)} ${(-side * v[2] * k).toFixed(2)}`;
            return (
              <Cell key={i} i={i} of={b} cells={cells} chosen={on === i && !paper} pick={pick}>
                {/* The half that was turned over. */}
                <rect width={r} y={-r} height={2 * r} fill={body} fillOpacity="0.16" clipPath={`url(#${clip})`} />
                <circle r={r} fill="none" stroke="var(--ink-3)" strokeOpacity="0.45" />
                <path d={`M0 ${-r}V${r}`} stroke={body} strokeWidth="1.5" />
                <path d={`M${end(b.before, -1)}L0 0L${end(b.after, 1)}`} fill="none" stroke="var(--gold)" strokeWidth="2.25" strokeLinejoin="round" />
                <circle r="2.75" fill="var(--panel)" stroke="var(--gold)" strokeWidth="1.5" />
              </Cell>
            );
          })}
        </svg>
      )}
    </div>
  );
}

export function Bends({ of, on, pick, name }: { of: Bend[]; on: number | null; pick: (i: number) => void; name: string }) {
  const [box, w] = useWidth();
  const paper = useContext(Paper);
  const clip = useId();
  const cells = cellsOf(w, of.length);
  const { r } = cells;
  return (
    <div ref={box}>
      {w > 60 && (
        <svg data-chart width={w} height={cells.all} role="img" aria-label={name} className="block">
          <clipPath id={clip}>
            <circle r={r} />
          </clipPath>
          {of.map((b, i) => {
            const k = r / (Math.hypot(b.before[0], b.before[1]) || 1);
            const at = ([u, v]: P2 | P3, by = k) => `${(u * by).toFixed(2)} ${(-v * by).toFixed(2)}`;
            const [from, on_, to] = [at(b.before, -k), at(b.before), at(b.after)];
            const chosen = on === i && !paper;
            const body = b.blue ? "var(--data)" : "var(--ink-3)";
            // The head of the arrow, in the direction of the change and never longer than it.
            const [dx, dy] = [(b.after[0] - b.before[0]) * k, -(b.after[1] - b.before[1]) * k];
            const long = Math.hypot(dx, dy);
            const head = Math.min(6, long * 0.6);
            const [ex, ey] = [dx / (long || 1), dy / (long || 1)];
            const [tx, ty] = [b.after[0] * k, -b.after[1] * k];
            return (
              <Cell key={i} i={i} of={b} cells={cells} chosen={chosen} pick={pick}>
                <>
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
                </>
              </Cell>
            );
          })}
        </svg>
      )}
    </div>
  );
}
