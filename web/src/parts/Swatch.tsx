// What stands for a planner beside its name: its color, and a form that goes with its line.
// Six colors can be told apart, so the seventh planner has the first one again: with a ring and a dashed line, the
// thirteenth with half a dot and a dotted one.
export type Look = { color: string; style?: number };
export const dashes = [undefined, "7 4", "1.5 3.5"];
// What a chart is about is gold: it is drawn wider and over the others, and its name is bold.
export const leads = (color: string) => color === "var(--gold)";

// The dot of a planner inside a drawing.
export function Dot({ x, y, r, color, style = 0 }: Look & { x: number; y: number; r: number }) {
  if (style === 0) return <circle cx={x} cy={y} r={r} fill={color} />;
  if (style === 1) return <circle cx={x} cy={y} r={r - 0.9} fill="none" stroke={color} strokeWidth="1.8" />;
  return <path d={`M${x - r} ${y}a${r} ${r} 0 0 1 ${2 * r} 0z`} fill={color} stroke={color} strokeWidth="1" />;
}

// `box` is for what is drawn as an area, such as a column.
export function Swatch({ color, style = 0, box, className = "size-2" }: Look & { box?: boolean; className?: string }) {
  // As a drawing, so that a figure that is saved has it as well.
  return (
    <svg viewBox="0 0 8 8" className={`flex-none ${className}`} aria-hidden="true">
      {box ? <rect width="8" height="8" rx="1.5" fill={color} /> : <Dot x={4} y={4} r={4} color={color} style={style} />}
    </svg>
  );
}
