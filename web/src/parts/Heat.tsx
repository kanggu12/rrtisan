// Two charts of whole fields of numbers: a landscape over two axes with its level lines, and a table of small cells.
import { useContext, useId, useMemo, useState, type PointerEvent } from "react";
import { most, reading, rings } from "../stats";
import { Axes, Said, scale, upright, useTall, useWidth, type Axis } from "./Chart";
import { Paper } from "./paper";

export type Spot = { x: number; y: number; name: string; goal?: boolean };

// How high something is over a place: the higher, the more color. The levels lie closer together near the lowest place,
// where a bowl is flat: like this they are equally far from each other.
export function Land({
  x: xs,
  y: ys,
  z,
  ax,
  ay,
  az,
  spots = [],
  height: low = 260,
  name,
  color = "var(--p1)",
}: {
  x: number[];
  y: number[];
  // A row for each y.
  z: number[][];
  ax: Axis;
  ay: Axis;
  az: Axis;
  // The way from the first to the last one is drawn as well.
  spots?: Spot[];
  height?: number;
  name: string;
  color?: string;
}) {
  const [box, w] = useWidth();
  const [over, setOver] = useState<[number, number] | null>(null);
  const clip = useId();
  const paper = useContext(Paper);
  const height = useTall(low, false);
  const [b, top] = [32, 16];
  const [x0, x1, y0, y1] = [xs[0]!, xs[xs.length - 1]!, ys[0]!, ys[ys.length - 1]!];
  const up = upright(y0, y1, ay, height - b);
  const l = up.l;
  const x = scale(x0, x1, l, Math.max(l + 1, w - 1));
  const y = scale(y0, y1, height - b, top);
  const steps = 9;
  const high = useMemo(() => most(z.flat()), [z]);
  const levels = useMemo(() => Array.from({ length: steps - 1 }, (_, k) => ((k + 1) / steps) ** 2 * high), [high]);
  const lands = useMemo(() => levels.map((v) => rings(z, v)), [z, levels]);
  const px = (i: number) => x(x0 + ((x1 - x0) * i) / (xs.length - 1));
  const py = (i: number) => y(y0 + ((y1 - y0) * i) / (ys.length - 1));
  const d = (r: [number, number][][]) => r.map((q) => `M${q.map(([a, c]) => `${px(a).toFixed(1)} ${py(c).toFixed(1)}`).join("L")}Z`).join("");
  const move = (e: PointerEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const [a, c] = [x.back(e.clientX - r.left), y.back(e.clientY - r.top)];
    setOver(a < x0 || a > x1 || c < y0 || c > y1 ? null : [a, c]);
  };
  // The value between four places of the grid.
  const value = ([a, c]: [number, number]) => {
    const [i, j] = [((a - x0) / (x1 - x0)) * (xs.length - 1), ((c - y0) / (y1 - y0)) * (ys.length - 1)];
    const [p, q] = [Math.min(xs.length - 2, Math.floor(i)), Math.min(ys.length - 2, Math.floor(j))];
    const [u, v] = [i - p, j - q];
    return (z[q]![p]! * (1 - u) + z[q]![p + 1]! * u) * (1 - v) + (z[q + 1]![p]! * (1 - u) + z[q + 1]![p + 1]! * u) * v;
  };
  return (
    <div ref={box} className="relative" style={{ height }}>
      {w > 60 && (
        <svg
          data-chart
          width={w}
          height={height}
          role="img"
          aria-label={name}
          className="block cursor-crosshair"
          onPointerMove={move}
          onPointerLeave={() => setOver(null)}
        >
          <clipPath id={clip}>
            <rect x={l} y={top} width={Math.max(0, w - l - 1)} height={height - b - top} />
          </clipPath>
          <Axes x={x} y={y} ax={ax} ay={ay} w={w} h={height} l={l} b={b} up={up} />
          <g clipPath={`url(#${clip})`}>
            {lands.map((r, k) => (
              <path key={k} d={d(r)} fill={color} fillOpacity={paper ? 0.1 : 0.115} fillRule="evenodd" stroke={color} strokeOpacity="0.75" strokeWidth="1" />
            ))}
          </g>
          {spots.length > 1 && (
            <path
              d={`M${spots.map((p) => `${x(p.x).toFixed(1)} ${y(p.y).toFixed(1)}`).join("L")}`}
              fill="none"
              stroke="var(--gold)"
              strokeWidth="2"
              strokeLinejoin="round"
            />
          )}
          {spots.map((p) => {
            const right = x(p.x) > w - 9 - p.name.length * 6.4;
            return (
              <g key={p.name}>
                <circle cx={x(p.x)} cy={y(p.y)} r="4.5" fill={p.goal ? "var(--gold)" : "var(--panel)"} stroke="var(--gold)" strokeWidth="2" />
                <text
                  x={x(p.x) + (right ? -9 : 9)}
                  y={y(p.y) + 4}
                  textAnchor={right ? "end" : "start"}
                  className="fill-[var(--ink)] text-[11px]"
                  paintOrder="stroke"
                  stroke="var(--panel)"
                  strokeWidth="3"
                  strokeLinejoin="round"
                >
                  {p.name}
                </text>
              </g>
            );
          })}
          {over && (
            <g data-live>
              <path d={`M${x(over[0])} ${top}V${height - b}M${l} ${y(over[1])}H${w - 1}`} className="stroke-[var(--ink-3)]" />
            </g>
          )}
        </svg>
      )}
      {over && (
        <Said
          x={x(over[0])}
          w={w}
          head={`${ax.label} ${reading(over[0], x0, x1)}, ${ay.label} ${reading(over[1], y0, y1)}`}
          rows={[{ name: az.label, value: reading(value(over), 0, high) }]}
        />
      )}
    </div>
  );
}

// Small cells in rows and columns, each filled from below as far as its share says. Signs have two colors.
export function Cells({ rows, columns, z, name }: { rows: string[]; columns: string[]; z: number[][]; name: string }) {
  const [box, w] = useWidth();
  const [over, setOver] = useState<[number, number] | null>(null);
  // As wide as the longest name is drawn: a letter of Korean takes twice the room of others.
  const l = Math.ceil(most(rows.map((r) => [...r].reduce((n, c) => n + (c > "\u1100" ? 10.6 : c === " " ? 3.4 : 6), 0)))) + 10;
  const [high, wide] = [22, Math.max(4, (w - l) / Math.max(1, columns.length))];
  const all = z.flat().map(Math.abs);
  const top = Math.max(1, most(all.length ? all : [1]));
  return (
    <div ref={box} className="relative">
      {w > 60 && (
        <svg data-chart width={w} height={rows.length * high + 20} role="img" aria-label={name} className="block" onPointerLeave={() => setOver(null)}>
          {rows.map((r, i) => (
            <g key={r}>
              <text x={0} y={i * high + 15} className="fill-[var(--ink-2)] text-[11px]">
                {r}
              </text>
              {columns.map((_, j) => {
                const v = z[j]![i]!;
                const h = Math.min(1, Math.abs(v) / top) * (high - 4);
                return (
                  <g key={j} onPointerEnter={() => setOver([j, i])}>
                    <rect x={l + j * wide} y={i * high} width={wide} height={high} fill="transparent" />
                    <rect x={l + j * wide + 1} y={i * high + 2} width={Math.max(1, wide - 2)} height={high - 4} fill="var(--track)" fillOpacity="0.4" />
                    <rect
                      x={l + j * wide + 1}
                      y={i * high + high - 2 - h}
                      width={Math.max(1, wide - 2)}
                      height={h}
                      fill={v < 0 ? "var(--p2)" : "var(--p1)"}
                      opacity={!over || (over[0] === j && over[1] === i) ? 1 : 0.6}
                    />
                  </g>
                );
              })}
            </g>
          ))}
          {columns.map((c, j) => (
            <text key={c} x={l + (j + 0.5) * wide} y={rows.length * high + 14} textAnchor="middle" className="fill-[var(--ink-3)] text-[11px] tabular-nums">
              {c}
            </text>
          ))}
        </svg>
      )}
      {over && (
        <Said x={l + (over[0] + 0.5) * wide} w={w} head={rows[over[1]]!} rows={[{ value: reading(z[over[0]]![over[1]]!, 0, 1), name: columns[over[0]]! }]} />
      )}
    </div>
  );
}
