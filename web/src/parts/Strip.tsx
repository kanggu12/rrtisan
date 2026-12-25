// Runs as ticks on a line from the best to the worst, with the middle half as a bar and the median as a gap in it.
export function quantile(v: number[], p: number): number {
  const x = p * (v.length - 1);
  const i = Math.floor(x);
  return i + 1 < v.length ? v[i]! + (v[i + 1]! - v[i]!) * (x - i) : (v[i] ?? NaN);
}

export function Strip({ range, marks, height = 22 }: { range: [number, number]; marks: { x: number; on?: boolean; tip: string; pick?: () => void; over?: (on: boolean) => void }[]; height?: number }) {
  const [lo, hi] = range;
  const at = (x: number) => (hi > lo ? ((x - lo) / (hi - lo)) * 100 : 50);
  const v = marks.map((m) => m.x).sort((a, b) => a - b);
  const [a, m, b] = [0.25, 0.5, 0.75].map((p) => at(quantile(v, p)));
  return (
    <div className="relative mx-1" style={{ height }}>
      <div className="absolute inset-x-0 bottom-[3px] h-px bg-[var(--track)]" />
      <div className="absolute bottom-0 h-[7px] bg-[var(--ink-3)] opacity-45" style={{ left: `${a}%`, width: `max(1px, ${b! - a!}%)` }} />
      <div className="absolute bottom-0 h-[7px] w-[2px] -translate-x-1/2 bg-[var(--ink)]" style={{ left: `${m}%` }} />
      {marks.map((k, i) => (
        // The place to point at is wider than the tick.
        <button
          key={i}
          type="button"
          tabIndex={-1}
          aria-label={k.tip}
          data-tip={k.tip}
          className="group absolute top-0 h-[13px] w-[7px] -translate-x-1/2"
          style={{ left: `${at(k.x)}%`, zIndex: k.on ? 2 : 1 }}
          onClick={k.pick}
          onPointerEnter={() => k.over?.(true)}
          onPointerLeave={() => k.over?.(false)}
        >
          <span className={`mx-auto block h-[11px] group-hover:h-[13px] ${k.on ? "w-[3px] bg-gold" : "w-[1.5px] bg-ink-3 opacity-70 group-hover:opacity-100"}`} />
        </button>
      ))}
    </div>
  );
}
