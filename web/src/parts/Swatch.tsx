// What stands for a planner beside its name: its color, and a form that goes with its line.
// Six colors can be told apart, so the seventh planner has the first one again: with an open square and a dashed line,
// the thirteenth with a square cut in half and a dotted one.
export type Look = { color: string; style?: number };
export const dashes = [undefined, "7 4", "1.5 3.5"];

export function Swatch({ color, style = 0, className = "size-2" }: Look & { className?: string }) {
  // As a drawing, so that a figure that is saved has it as well.
  return (
    <svg viewBox="0 0 8 8" className={`flex-none ${className}`} aria-hidden="true">
      {style === 0 && <rect width="8" height="8" fill={color} />}
      {style === 1 && <rect x="1" y="1" width="6" height="6" fill="none" stroke={color} strokeWidth="2" />}
      {style > 1 && <path d="M0.5 0.5H7.5L0.5 7.5Z" fill={color} stroke={color} strokeWidth="1" />}
    </svg>
  );
}
