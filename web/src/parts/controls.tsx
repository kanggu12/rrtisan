// Fields, switches, menus and lists. Nothing here is drawn by the browser.
import { Check, ChevronDown, X } from "lucide-react";
import { createPortal } from "react-dom";
import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject, type PointerEvent as Pointing } from "react";
import { cell, use } from "../state/store";
import type { Look } from "./Swatch";
import { t } from "../words/words";

// ---- numbers

const plain = (x: number) => String(+x.toPrecision(12));

// A number that may be left out: the proposal then stands in the field in gray and is what counts. Arrows change
// it by a step, with Shift by ten.
export function NumberField({
  label,
  name = label,
  value,
  auto,
  onChange,
  min = -Infinity,
  max = Infinity,
  step,
  unit,
  whole,
  tip,
  wide,
  tight,
  free,
}: {
  label?: string;
  // Where no label stands beside the field, what it is called for those who do not see it.
  name?: string;
  value: number | undefined;
  auto?: number;
  onChange: (v: number | undefined) => void;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  whole?: boolean;
  tip?: string;
  wide?: boolean;
  tight?: boolean;
  // It may be left empty, and what it stands for is then chosen by the engine.
  free?: boolean;
}) {
  const id = useId();
  const [text, setText] = useState<string | null>(null);
  const read = (s: string) => {
    if (s.trim() === "") return auto === undefined && !free ? NaN : undefined;
    // Commas stand between thousands. "0,5" is not five.
    const x = /^\s*-?\d{1,3}(,\d{3})+(\.|\s*$)/.test(s) ? Number(s.replace(/,/g, "")) : Number(s);
    return Number.isFinite(x) && x >= min && x <= max && (!whole || Number.isInteger(x)) ? x : NaN;
  };
  const bad = text !== null && Number.isNaN(read(text));
  // What the field takes, while something else is typed.
  const takes =
    Number.isFinite(min) && Number.isFinite(max) && max < 1e9
      ? t(whole ? "a whole number from {0} to {1}" : "from {0} to {1}", plain(min), plain(max))
      : Number.isFinite(min)
        ? t(whole ? "a whole number from {0} on" : "from {0} on", plain(min))
        : t("a number");
  const set = (s: string) => {
    setText(s);
    const x = read(s);
    if (x === undefined || !Number.isNaN(x)) onChange(x);
  };
  const keys = (e: KeyboardEvent<HTMLInputElement>) => {
    // What is no number is not taken, so nothing begins with it either.
    if (e.key === "Enter" && bad) e.stopPropagation();
    if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur();
    const by = { ArrowUp: 1, ArrowDown: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    const now = value ?? auto ?? 0;
    const s = (step ?? (whole ? 1 : 10 ** Math.floor(Math.log10(Math.abs(now) || 1) - 1))) * (e.shiftKey ? 10 : 1);
    const x = Math.min(max, Math.max(min, +(now + by * s).toPrecision(10)));
    setText(null);
    onChange(x);
  };
  const box = (
    <div className="relative">
      <input
        id={id}
        className={`field mono ${tight ? "!px-1.5" : ""}`}
        inputMode="decimal"
        autoComplete="off"
        spellCheck={false}
        style={unit ? { paddingRight: 12 + unit.length * 8 } : undefined}
        value={text ?? (value === undefined ? "" : plain(value))}
        placeholder={auto === undefined ? (free ? t("auto") : undefined) : plain(auto)}
        aria-invalid={bad || undefined}
        aria-label={name}
        onChange={(e) => set(e.target.value)}
        onFocus={(e) => e.target.select()}
        onBlur={() => setText(null)}
        onKeyDown={keys}
      />
      {unit && <span className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 text-xs text-ink-3">{unit}</span>}
      {bad && (
        <span className="tip pointer-events-none !absolute top-full left-0 z-10 mt-1 whitespace-nowrap" role="alert">
          {takes}
        </span>
      )}
    </div>
  );
  if (!label) return box;
  return (
    <div data-tip={tip} className={wide ? "col-span-2" : ""}>
      <label className="label" htmlFor={id}>
        {label}
      </label>
      {box}
    </div>
  );
}

// With `long` it has no label, only its name in it while it is empty, and as many lines as its text needs.
export function TextField({
  label,
  value,
  onChange,
  placeholder,
  long,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  long?: boolean;
}) {
  const id = useId();
  if (long)
    return (
      <div className="grid text-xs leading-4 *:[grid-area:1/1]">
        {/* The same text below it gives the height: no browser has to be asked how far a field scrolls. */}
        <div aria-hidden="true" className="invisible border border-transparent px-[9px] py-[6px] break-words whitespace-pre-wrap">
          {`${value} `}
        </div>
        <textarea
          className="field overflow-hidden text-ink-2"
          rows={1}
          aria-label={label}
          value={value}
          placeholder={label}
          spellCheck={false}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && e.currentTarget.blur()}
        />
      </div>
    );
  return (
    <div>
      <label className="label" htmlFor={id}>
        {label}
      </label>
      <input
        id={id}
        className="field"
        value={value}
        placeholder={placeholder}
        autoComplete="off"
        spellCheck={false}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => (e.key === "Enter" || e.key === "Escape") && e.currentTarget.blur()}
      />
    </div>
  );
}

// ---- on and off, one of a few

export function Switch({
  label,
  on,
  onChange,
  tip,
  disabled,
}: {
  label: ReactNode;
  on: boolean;
  onChange: (v: boolean) => void;
  tip?: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      disabled={disabled}
      data-tip={tip}
      className="flex min-h-[30px] w-full items-center justify-between gap-3 text-left disabled:opacity-45"
      onClick={() => onChange(!on)}
    >
      <span>{label}</span>
      <span className="switch" />
    </button>
  );
}

export function CheckRow({
  label,
  on,
  onChange,
  hint,
  disabled,
}: {
  label: ReactNode;
  on: boolean;
  onChange: (v: boolean) => void;
  hint?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <button type="button" role="checkbox" aria-checked={on} disabled={disabled} className="row" onClick={() => onChange(!on)}>
      <span className="check">
        <Check size={12} strokeWidth={3} />
      </span>
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {hint && <span className="text-xs text-ink-3">{hint}</span>}
    </button>
  );
}

export function Segments<V extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: V;
  options: { value: V; label: ReactNode; tip?: string; disabled?: boolean }[];
  onChange: (v: V) => void;
  label: string;
}) {
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!by) return;
    const all = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    e.preventDefault();
    const b = all[(i + by + all.length) % all.length];
    b?.focus();
    b?.click();
  };
  return (
    <div className="seg" role="radiogroup" aria-label={label} onKeyDown={keys}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          tabIndex={o.value === value ? 0 : -1}
          disabled={o.disabled}
          data-tip={o.tip}
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

// ---- what drops down

// Under what opens it, or over it where there is more room.
function usePlace(open: boolean, by: RefObject<HTMLElement | null>, panel: RefObject<HTMLElement | null>, end: boolean, close: () => void) {
  useLayoutEffect(() => {
    if (!open) return;
    const place = () => {
      const [b, p] = [by.current, panel.current];
      if (!b || !p) return;
      const r = b.getBoundingClientRect();
      p.style.minWidth = `${r.width}px`;
      const [below, above] = [innerHeight - r.bottom - 12, r.top - 12];
      const up = p.scrollHeight > below && above > below;
      p.style.maxHeight = `${up ? above : below}px`;
      p.style.left = `${Math.max(8, Math.min(innerWidth - p.offsetWidth - 8, end ? r.right - p.offsetWidth : r.left))}px`;
      p.style.top = up ? "" : `${r.bottom + 4}px`;
      p.style.bottom = up ? `${innerHeight - r.top + 4}px` : "";
      ends();
    };
    // Whether something follows below what is seen of it.
    const ends = () => panel.current?.toggleAttribute("data-more", panel.current.scrollHeight - panel.current.scrollTop - panel.current.clientHeight > 2);
    place();
    panel.current?.addEventListener("scroll", ends);
    const away = (e: Event) => !panel.current?.contains(e.target as Node) && !by.current?.contains(e.target as Node) && close();
    const key = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      close();
      by.current?.focus();
    };
    addEventListener("pointerdown", away, true);
    // The keyboard may walk out of it as well.
    addEventListener("focusin", away);
    addEventListener("keydown", key, true);
    // The keyboard of a phone makes the window smaller, and one is about to type.
    addEventListener("resize", place);
    const box = panel.current;
    return () => {
      box?.removeEventListener("scroll", ends);
      removeEventListener("pointerdown", away, true);
      removeEventListener("focusin", away);
      removeEventListener("keydown", key, true);
      removeEventListener("resize", place);
    };
  });
}

// Up and down go from line to line. Left and right go to the other buttons of a line and back.
const walk = (e: KeyboardEvent<HTMLElement>) => {
  const all = [...e.currentTarget.querySelectorAll<HTMLElement>("button:not(:disabled):not([data-side]), input")];
  const now = document.activeElement as HTMLElement;
  const [next, before] = [now.nextElementSibling, now.previousElementSibling] as (HTMLElement | null)[];
  const i = all.findIndex((b) => b === now || (!!now.dataset.side && b.parentElement === now.parentElement));
  const typing = (e.target as HTMLElement).matches("input:not([type=checkbox])");
  const by = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  let to: HTMLElement | null | undefined;
  if (by) to = all[(i + by + all.length) % all.length];
  else if (typing || e.ctrlKey || e.metaKey || e.altKey) return;
  else if (e.key === "ArrowRight" && next?.dataset.side) to = next;
  else if (e.key === "ArrowLeft" && now.dataset.side) to = before;
  else if (e.key === "Home") to = all[0];
  else if (e.key === "End") to = all.at(-1);
  // A letter goes to the next name that begins with it.
  else if (e.key.length === 1 && e.key !== " ") {
    const k = e.key.toLowerCase();
    to = [...all.slice(i + 1), ...all.slice(0, i + 1)].find((b) => b.textContent.trim().toLowerCase().startsWith(k));
  } else return;
  e.preventDefault();
  to?.focus();
};

export function Drop({
  button,
  label,
  className = "btn",
  end = false,
  tip,
  begin = false,
  children,
}: {
  button: ReactNode;
  label: string;
  className?: string;
  end?: boolean;
  tip?: string;
  // Whether it is open from the beginning, for what is said once.
  begin?: boolean;
  children: (close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(begin);
  const by = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  usePlace(open, by, panel, end, () => setOpen(false));
  // What opens by itself leaves the keyboard where it is.
  const asked = useRef(!begin);
  useEffect(() => {
    if (open && asked.current) panel.current?.querySelector<HTMLElement>("button, input")?.focus({ preventScroll: true });
    asked.current = true;
  }, [open]);
  return (
    <>
      <button
        ref={by}
        type="button"
        className={className}
        aria-label={label}
        aria-haspopup="dialog"
        aria-expanded={open}
        data-tip={open ? undefined : tip}
        onClick={() => setOpen(!open)}
      >
        {button}
      </button>
      {open &&
        createPortal(
          <div ref={panel} className="drop" role="dialog" aria-label={label} onKeyDown={walk}>
            {children(() => setOpen(false))}
          </div>,
          document.body,
        )}
    </>
  );
}

export type Option<V> = { value: V; label: string; hint?: string; disabled?: string; group?: string };

export function Select<V extends string>({ label, value, options, onChange }: { label: string; value: V; options: Option<V>[]; onChange: (v: V) => void }) {
  const [open, setOpen] = useState(false);
  const by = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const now = options.find((o) => o.value === value);
  usePlace(open, by, panel, false, () => setOpen(false));
  useEffect(() => {
    if (open) panel.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
  }, [open]);
  return (
    <>
      <button
        ref={by}
        type="button"
        className="field"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={(e) => e.key === "ArrowDown" && (e.preventDefault(), setOpen(true))}
      >
        <span className="min-w-0 flex-1 truncate font-semibold">{now?.label ?? value}</span>
        <ChevronDown size={14} className="text-ink-3" />
      </button>
      {open &&
        createPortal(
          <div ref={panel} className="drop" role="listbox" aria-label={label} onKeyDown={walk}>
            {options.map((o, i) => (
              <div key={o.value} className={o.group && o.group !== options[i - 1]?.group ? (i ? "border-t border-line" : "") : "contents"}>
                {o.group && o.group !== options[i - 1]?.group && <h3 className="px-[10px] pt-2 pb-1">{o.group}</h3>}
                <button
                  type="button"
                  role="option"
                  aria-selected={o.value === value}
                  disabled={!!o.disabled}
                  className="row"
                  onClick={() => (onChange(o.value), setOpen(false), by.current?.focus())}
                >
                  <span className="flex-1 whitespace-nowrap">{o.label}</span>
                  <span className="text-xs font-normal text-ink-3">{o.disabled ?? o.hint}</span>
                </button>
              </div>
            ))}
          </div>,
          document.body,
        )}
    </>
  );
}

// ---- a dialog

export function Dialog({
  title,
  onClose,
  children,
  foot,
  width = 520,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  foot?: ReactNode;
  width?: number;
}) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const old = document.activeElement as HTMLElement | null;
    box.current?.focus();
    const key = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Escape") return onClose();
      if (e.key !== "Tab" || !box.current) return;
      // The keyboard stays inside.
      const all = [...box.current.querySelectorAll<HTMLElement>("button:not(:disabled), input, textarea, a[href]")];
      const at = all.indexOf(document.activeElement as HTMLElement);
      if (e.shiftKey ? at <= 0 : at === all.length - 1) {
        e.preventDefault();
        all[e.shiftKey ? all.length - 1 : 0]?.focus();
      }
    };
    addEventListener("keydown", key);
    return () => (removeEventListener("keydown", key), old?.focus?.());
  }, [onClose]);
  return createPortal(
    <div
      className="veil fixed inset-0 z-50 grid grid-rows-[minmax(0,1fr)] place-items-center p-4"
      onPointerDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        ref={box}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        className="sheet flex max-h-full flex-col outline-none"
        style={{ width: `min(${width}px, 100%)` }}
      >
        <div className="pane-head">
          <h2 className="flex-1">{title}</h2>
          <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Close")} onClick={onClose}>
            <X />
          </button>
        </div>
        <div className="pane-body select-text">{children}</div>
        {foot && <div className="pane-foot justify-end">{foot}</div>}
      </div>
    </div>,
    document.body,
  );
}

// A question before something is lost. Resolves to the answer. `first` is what can be done before the answer is yes.
type First = { label: string; run: () => Promise<boolean> };
type Question = { title: string; text: string; yes: string; first?: First; done: (v: boolean) => void };
const question = cell<Question | null>(null);
export const askUser = (title: string, text: string, yes: string, first?: First) =>
  new Promise<boolean>((done) => question.set({ title, text, yes, first, done }));
export function Questions() {
  const q = use(question);
  if (!q) return null;
  const end = (v: boolean) => (question.set(null), q.done(v));
  return (
    <Dialog
      title={q.title}
      width={440}
      onClose={() => end(false)}
      foot={
        <>
          <button type="button" className="btn" onClick={() => end(false)}>
            {t("Cancel")}
          </button>
          <button type="button" className={q.first ? "btn" : "btn btn-main"} onClick={() => end(true)}>
            {q.yes}
          </button>
          {q.first && (
            <button type="button" className="btn btn-main" onClick={async () => end(await q.first!.run())}>
              {q.first.label}
            </button>
          )}
        </>
      }
    >
      <p className="text-ink-2">{q.text}</p>
    </Dialog>
  );
}

// ---- what a thing says of itself under the pointer: any element with data-tip

export function Tips() {
  const [tip, setTip] = useState<{ text: string; r: DOMRect } | null>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let timer = 0;
    // What was pressed says no more until the pointer has left its place: its words would lie on what the press has opened. The
    // place counts and not the element, for a button may give way to another one there, such as "Plan" to "Stop".
    let pressed: DOMRect | undefined;
    const over = (e: Event) => {
      const el = (e.target as HTMLElement).closest?.<HTMLElement>("[data-tip]");
      clearTimeout(timer);
      const text = el?.dataset.tip;
      const { clientX: x, clientY: y } = e as PointerEvent;
      if (pressed && (x < pressed.left || x > pressed.right || y < pressed.top || y > pressed.bottom)) pressed = undefined;
      if (!text || pressed) return setTip(null);
      // Fingers have no pointer that rests.
      if (e.type === "pointerover" && (e as PointerEvent).pointerType !== "mouse") return;
      timer = window.setTimeout(() => el.isConnected && setTip({ text, r: el.getBoundingClientRect() }), 450);
    };
    const off = (e: Event) => {
      clearTimeout(timer);
      if (e.type === "pointerdown") pressed = (e.target as HTMLElement).closest?.("[data-tip]")?.getBoundingClientRect();
      setTip(null);
    };
    addEventListener("pointerover", over);
    addEventListener("pointerdown", off, true);
    addEventListener("keydown", off, true);
    return () => (removeEventListener("pointerover", over), removeEventListener("pointerdown", off, true), removeEventListener("keydown", off, true));
  }, []);
  useLayoutEffect(() => {
    const [b, r] = [box.current, tip?.r];
    if (!b || !r) return;
    const under = r.bottom + 6 + b.offsetHeight < innerHeight;
    b.style.top = `${under ? r.bottom + 6 : r.top - 6 - b.offsetHeight}px`;
    b.style.left = `${Math.max(8, Math.min(innerWidth - b.offsetWidth - 8, r.left + r.width / 2 - b.offsetWidth / 2))}px`;
  }, [tip]);
  return (
    tip &&
    createPortal(
      <div ref={box} className="tip" role="tooltip">
        {tip.text}
      </div>,
      document.body,
    )
  );
}

// A row that is switched on and off, in the color that stands for it in the charts.
export function Tick({
  on,
  onChange,
  look: { color, style },
  tip,
  hint,
  disabled,
  children,
}: {
  on: boolean;
  onChange: (on: boolean) => void;
  look: Look;
  tip?: string;
  hint?: string;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <button type="button" role="checkbox" aria-checked={on} disabled={disabled} className="row !min-h-7 !px-4" data-tip={tip} onClick={() => onChange(!on)}>
      <span
        className="grid size-4 flex-none place-items-center border"
        // Full, open or half full, as the square beside its name is.
        style={
          !on
            ? { borderColor: "var(--field-line)", background: "var(--field)" }
            : style
              ? { borderColor: color, background: "var(--field)", borderWidth: 2, borderStyle: style > 1 ? "dotted" : "solid" }
              : { borderColor: color, background: color }
        }
      >
        {on && (
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1.5 5.2 4 7.7 8.5 2.6" fill="none" stroke={style ? "var(--ink)" : "#fff"} strokeWidth="2" />
          </svg>
        )}
      </span>
      <span className="min-w-0 flex-1 truncate">{children}</span>
      {hint && <span className="text-xs">{hint}</span>}
    </button>
  );
}

// A value on a line between two others: pulled along it, or moved with the arrow keys.
export function Slider(p: { label: string; value: number; min: number; max: number; text: string; onChange: (v: number) => void }) {
  // A hundredth of the greatest round number in the range is fine enough for a hand, and ten of them for a key.
  const fine = 10 ** Math.floor(Math.log10(p.max - p.min)) / 100;
  const set = (x: number) => p.onChange(Math.min(p.max, Math.max(p.min, +(Math.round(x / fine) * fine).toPrecision(10))));
  const pull = (e: Pointing<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    set(p.min + ((e.clientX - r.left) / r.width) * (p.max - p.min));
  };
  const at = `${((p.value - p.min) / (p.max - p.min)) * 100}%`;
  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={p.label}
      aria-valuemin={p.min}
      aria-valuemax={p.max}
      aria-valuenow={p.value}
      aria-valuetext={p.text}
      className="relative h-8 min-w-16 flex-1 cursor-ew-resize touch-none"
      onPointerDown={(e) => (e.currentTarget.setPointerCapture(e.pointerId), pull(e))}
      onPointerMove={(e) => e.buttons && pull(e)}
      onKeyDown={(e) => {
        const by = { ArrowLeft: -10, ArrowDown: -10, ArrowRight: 10, ArrowUp: 10, Home: -1e9, End: 1e9 }[e.key];
        if (!by) return;
        e.preventDefault();
        set(p.value + by * fine);
      }}
    >
      <div className="absolute inset-x-0 top-[15px] h-[2px] bg-[var(--track)]" />
      <div className="absolute top-[15px] left-0 h-[2px] bg-[var(--ink)]" style={{ width: at }} />
      <div className="absolute top-[9px] h-3.5 w-[7px] -translate-x-1/2 bg-[var(--ink)]" style={{ left: at }} />
    </div>
  );
}

// A direction as an arrow in a circle: pulled round, or turned with the arrow keys. Degrees run counterclockwise from
// the right, as on the map.
export function Dial({ label, value, onChange }: { label: string; value: number; onChange: (v: number) => void }) {
  const turn = (x: number) => onChange(((Math.round(x) % 360) + 360) % 360);
  const pull = (e: Pointing<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const a = (Math.atan2(r.top + r.height / 2 - e.clientY, e.clientX - r.left - r.width / 2) * 180) / Math.PI;
    turn(e.shiftKey ? a : Math.round(a / 5) * 5);
  };
  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={359}
      aria-valuenow={value}
      aria-valuetext={`${value}°`}
      className="relative mb-5 grid size-[72px] flex-none cursor-grab touch-none place-items-center rounded-full border border-[var(--field-line)] bg-[var(--field)] active:cursor-grabbing"
      onPointerDown={(e) => (e.currentTarget.setPointerCapture(e.pointerId), pull(e))}
      onPointerMove={(e) => e.buttons && pull(e)}
      onKeyDown={(e) => {
        const by = { ArrowLeft: 5, ArrowUp: 5, ArrowRight: -5, ArrowDown: -5 }[e.key];
        if (!by) return;
        e.preventDefault();
        turn(value + by);
      }}
    >
      <svg width="62" height="62" viewBox="-31 -31 62 62" aria-hidden="true">
        {[0, 45, 90, 135, 180, 225, 270, 315].map((a) => (
          <path key={a} d="M26 0H30" transform={`rotate(${a})`} stroke="var(--ink-3)" />
        ))}
        <path d="M-20 0H18M10 -6.5 19 0 10 6.5" transform={`rotate(${-value})`} fill="none" stroke="var(--ink)" strokeWidth="2.25" strokeLinecap="square" />
      </svg>
      <span className="mono absolute top-full left-1/2 mt-1 -translate-x-1/2 text-xs text-ink-2">{`${value}°`}</span>
    </div>
  );
}
