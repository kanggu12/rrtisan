// A figure for a paper: charts and pictures of the map side by side on a sheet as wide as a column or a page, in letters of
// the size that the text around it has. What is seen here is what the file holds.
import { ArrowLeft, ArrowRight, Copy, FileImage, FilePenLine, FileText, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { copyPicture, save } from "../state/files";
import { alter, chosenPanel, composing, panels, paperOf, shift, take, type Panel, type Shot, type Tone } from "../state/figures";
import { longOf, useWidth } from "../parts/Chart";
import { Dialog, NumberField, Segments, Switch, TextField } from "../parts/controls";
import { FONTS, Paper, figure } from "../parts/paper";
import { carried, dots, print } from "../parts/press";
import { say, use } from "../state/store";
import { t } from "../words/words";

// The letters of charts are 11 pixels high. A sheet is laid out so wide that they come to the size that was asked for.
const LETTER = 11;
// What stays free around the panels. White goes over into the paper, and a dark ground has an edge that is seen.
const PAD: Record<Tone, number> = { dark: 14, light: 2 };
export const across = (mm: number, pt: number) => (mm / 25.4) * 72 * (LETTER / pt);
const letterOf = (i: number) => `(${String.fromCharCode(97 + (i % 26))})`;

// The height that a picture has by its form, in whole millimeters.
function heightOf(q: Panel, p: { mm: number; columns: number; pt: number }, pad: number) {
  const gap = 20 / across(1, p.pt);
  const span = Math.min(q.span, p.columns);
  const one = (p.mm - (2 * pad) / across(1, p.pt) - gap * (p.columns - 1)) / p.columns;
  return Math.round(((one * span + gap * (span - 1)) * q.shot!.high) / q.shot!.wide);
}

export function Sheet() {
  const all = use(panels);
  const asked = use(paperOf);
  // No more columns than the pictures fill: beside one that is alone nothing stays empty.
  const filled = Math.max(
    1,
    all.reduce((n, q) => n + q.span, 0),
  );
  const p = { ...asked, columns: Math.min(asked.columns, filled) };
  const on = use(chosenPanel);
  const tone = p.tone;
  const root = useRef<HTMLDivElement>(null);
  const [desk, room] = useWidth();
  const [high, setHigh] = useState(0);
  const [busy, setBusy] = useState(false);
  const close = useCallback(() => composing.set(false), []);
  // An empty sheet has nothing to show.
  useEffect(() => void (all.length || close()), [all.length, close]);
  useEffect(() => {
    if (!root.current) return;
    const o = new ResizeObserver(() => setHigh(root.current?.offsetHeight ?? 0));
    o.observe(root.current);
    return () => o.disconnect();
  }, []);
  const set = (x: Partial<typeof p>) => paperOf.set({ ...paperOf.get(), ...x });
  const wide = across(p.mm, p.pt) - 2 * PAD[tone];
  // As large as there is room for, and never more than twice as large as on paper.
  const zoom = room > 0 ? Math.min((room - 72) / wide, (2 * p.pt * 96) / 72 / LETTER) : 1;
  const names = [...new Set(all.map((q) => q.about).filter(Boolean))];
  const file = `${names.length === 1 ? `${names[0]}, ` : ""}${t("figure")}`;
  // The sheet as a drawing. It is read in its own size, with the pictures of the map in it.
  const draw = async () => {
    const e = root.current!;
    const was = e.style.transform;
    e.style.transform = "none";
    let svg = figure(e, { mm: p.mm, pad: PAD[tone], letters: p.letters });
    e.style.transform = was;
    for (const { shot } of panels.get()) if (shot) svg = svg.replaceAll(shot.url[tone], await carried(shot.url[tone]));
    return svg;
  };
  const run = (f: () => Promise<unknown>) => async () => {
    setBusy(true);
    try {
      await f();
    } catch (e) {
      say((e as Error).message, true);
    } finally {
      setBusy(false);
    }
  };
  const one = all.find((q) => q.id === on);
  // The settings of a panel are the first ones. Where they stand below the sheet, they come into view.
  const side = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (on === null || !side.current) return;
    side.current.scrollTop = 0;
    side.current.firstElementChild?.scrollIntoView({ block: "nearest" });
  }, [on]);
  const out = (icon: ReactNode, label: string, f: () => Promise<unknown>, main = false) => (
    <button type="button" className={`btn max-[560px]:px-2 ${main ? "btn-main" : ""}`} disabled={busy || !all.length} onClick={run(f)}>
      {icon}
      {label}
    </button>
  );
  return (
    <Dialog
      title={t("Figure")}
      width={1240}
      onClose={close}
      foot={
        <div className="grid flex-1 grid-cols-4 gap-2 min-[560px]:flex min-[560px]:justify-end">
          {out(<Copy />, t("Copy"), () =>
            copyPicture(
              draw().then((svg) => dots(svg, p.dpi)),
              file,
            ),
          )}
          {out(<FileImage />, "PNG", async () => save(`${file}.png`, await dots(await draw(), p.dpi)))}
          {out(<FilePenLine />, "SVG", async () => save(`${file}.svg`, await draw(), "image/svg+xml"))}
          {out(<FileText />, "PDF", async () => print(await draw(), file), true)}
        </div>
      }
    >
      <div className="grid gap-4 min-[860px]:grid-cols-[minmax(0,1fr)_252px]">
        <div ref={desk} className="min-w-0 self-start bg-[var(--panel-2)] p-6" onClick={() => chosenPanel.set(null)}>
          {/* The room that the sheet takes on the screen. */}
          <div
            data-theme={tone}
            className="mx-auto box-content bg-[var(--panel)] p-3 shadow-[0_0_0_1px_var(--line),0_10px_28px_-14px_rgb(0_0_0/0.5)]"
            style={{ width: wide * zoom, height: high * zoom }}
          >
            <div
              ref={root}
              data-theme={tone}
              data-sheet
              className="grid items-end text-[11px] leading-[15px] text-ink [&_.text-xs]:text-[11px]"
              style={{
                width: wide,
                transform: `scale(${zoom})`,
                transformOrigin: "0 0",
                fontFamily: FONTS[p.letters].replace("Pretendard", '"Pretendard Variable"').replace("STIX Two Text", '"STIX Two Text"'),
                gridTemplateColumns: `repeat(${p.columns}, minmax(0, 1fr))`,
                gap: "16px 20px",
              }}
            >
              {all.map((q, i) => (
                <Piece
                  key={q.id}
                  of={q}
                  mark={p.marks && all.length > 1 ? letterOf(i) : ""}
                  titles={p.titles}
                  columns={p.columns}
                  named={p.named}
                  tone={tone}
                  pt={p.pt}
                  on={q.id === on}
                />
              ))}
            </div>
          </div>
        </div>
        {/* It stays where it is while the sheet is scrolled, so that what is pressed there has its settings beside it. */}
        <div
          ref={side}
          className="grid content-start gap-3 self-start min-[860px]:sticky min-[860px]:top-0 min-[860px]:max-h-[calc(100dvh-9.5rem)] min-[860px]:overflow-y-auto min-[860px]:pr-1"
        >
          {one && <Chosen of={one} natural={one.shot && heightOf(one, p, PAD[tone])} columns={p.columns} first={all[0] === one} last={all.at(-1) === one} />}
          <div className={`grid grid-cols-2 gap-3 ${one ? "border-t border-line pt-3" : ""}`}>
            <NumberField label={t("Width on paper")} value={p.mm} onChange={(mm) => set({ mm: mm! })} min={30} max={420} step={5} unit="mm" />
            <NumberField label={t("Letters")} value={p.pt} onChange={(pt) => set({ pt: pt! })} min={4} max={24} step={0.5} unit="pt" />
          </div>
          <Segments
            label={t("Width on paper")}
            value={p.mm === 85 ? "one" : p.mm === 175 ? "two" : "own"}
            onChange={(v) => set({ mm: v === "one" ? 85 : 175 })}
            options={[
              { value: "one", label: t("One column") },
              { value: "two", label: t("Full width") },
            ]}
          />
          <Segments<Tone>
            label={t("Colors")}
            value={tone}
            onChange={(tone) => set({ tone })}
            options={[
              { value: "light", label: t("On white") },
              { value: "dark", label: t("Dark") },
            ]}
          />
          <Segments
            label={t("Font")}
            value={p.letters}
            onChange={(letters) => set({ letters })}
            options={[
              { value: "sans", label: t("Sans serif") },
              { value: "serif", label: <span style={{ fontFamily: '"STIX Two Text", serif' }}>{t("Serif")}</span> },
            ]}
          />
          {filled > 1 && (
            <div>
              <p className="label">{t("Side by side")}</p>
              <Segments
                label={t("Side by side")}
                value={String(p.columns)}
                onChange={(v) => set({ columns: +v })}
                options={["1", "2", "3", "4"].slice(0, filled).map((v) => ({ value: v, label: v }))}
              />
            </div>
          )}
          <div>
            <p className="label">{t("Titles")}</p>
            <Segments
              label={t("Titles")}
              value={p.titles}
              onChange={(titles) => set({ titles })}
              options={[
                { value: "below", label: t("Below") },
                { value: "above", label: t("Above") },
                { value: "none", label: t("None") },
              ]}
            />
          </div>
          <Switch label={t("Letters (a), (b), (c)")} on={p.marks} onChange={(marks) => set({ marks })} />
          <Switch label={t("Names at the curves")} on={p.named} onChange={(named) => set({ named })} />
          <NumberField
            label={t("Dots per inch of a picture")}
            value={p.dpi}
            onChange={(dpi) => set({ dpi: dpi! })}
            min={72}
            max={1200}
            step={50}
            whole
            unit="dpi"
          />
        </div>
      </div>
    </Dialog>
  );
}

// What is set of the panel that was pressed.
function Chosen({ of, natural, columns, first, last }: { of: Panel; natural?: number; columns: number; first: boolean; last: boolean }) {
  const key = "btn btn-icon";
  return (
    <div className="grid gap-3">
      <TextField label={t("Title")} value={of.title} onChange={(title) => alter(of.id, { title })} />
      <div className="grid grid-cols-2 gap-3">
        <NumberField label={t("Columns")} value={Math.min(of.span, columns)} onChange={(span) => alter(of.id, { span: span! })} min={1} max={columns} whole />
        {of.grows && (
          <NumberField
            label={t("Height")}
            value={of.tall}
            auto={of.shot ? natural : undefined}
            onChange={(tall) => alter(of.id, { tall })}
            min={20}
            max={300}
            step={2}
            unit="mm"
          />
        )}
      </div>
      <div className="flex gap-2">
        <button
          type="button"
          className={key}
          aria-label={t("Before the one before it")}
          data-tip={t("Before the one before it")}
          disabled={first}
          onClick={() => shift(of.id, -1)}
        >
          <ArrowLeft />
        </button>
        <button
          type="button"
          className={key}
          aria-label={t("After the next one")}
          data-tip={t("After the next one")}
          disabled={last}
          onClick={() => shift(of.id, 1)}
        >
          <ArrowRight />
        </button>
        <span className="flex-1" />
        <button type="button" className="btn" onClick={() => take(of.id)}>
          <Trash2 />
          {t("Take out")}
        </button>
      </div>
    </div>
  );
}

function Piece({
  of,
  mark,
  titles,
  columns,
  named,
  tone,
  pt,
  on,
}: {
  of: Panel;
  mark: string;
  titles: "below" | "above" | "none";
  columns: number;
  named: boolean;
  tone: Tone;
  // The size of the letters, which says how many pixels a millimeter has.
  pt: number;
  on: boolean;
}) {
  const { id, grows, tall } = of;
  const asks = useCallback(() => void (grows || alter(id, { grows: true })), [id, grows]);
  const look = useMemo(
    () => ({ tone, bare: true, tall: tall === undefined ? undefined : Math.round(across(tall, pt)), named, asks }),
    [tone, tall, pt, named, asks],
  );
  const said = [mark, titles === "none" ? "" : of.title].filter(Boolean).join(" ");
  const line = said && <p className={`text-center ${titles === "above" ? "mb-1.5" : "mt-1.5"}`}>{said}</p>;
  return (
    <div
      role="button"
      tabIndex={0}
      aria-label={said || of.title}
      aria-pressed={on}
      className="@container min-w-0 cursor-pointer outline-offset-4 aria-pressed:outline-2 aria-pressed:outline-[var(--focus)]"
      style={{ gridColumn: `span ${Math.min(of.span, columns)}` }}
      onClick={(e) => (e.stopPropagation(), chosenPanel.set(on ? null : of.id))}
      onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), chosenPanel.set(on ? null : of.id))}
    >
      {titles === "above" && line}
      <div inert className="pointer-events-none">
        <Paper value={look}>{of.shot ? <Photo of={of.shot} tone={tone} tall={look.tall} asks={asks} /> : of.body}</Paper>
      </div>
      {titles !== "above" && line}
    </div>
  );
}

// A picture of the map. Its words stand where they hide neither a place that is named nor each other.
// With a height of its own it is cut at two sides.
function Photo({ of, tone, tall, asks }: { of: Shot; tone: Tone; tall?: number; asks: () => void }) {
  const [box, w] = useWidth();
  useEffect(asks, [asks]);
  const h = tall ?? (w * of.high) / of.wide;
  const k = Math.max(w / of.wide, h / of.high);
  const place = ([a, b]: readonly [number, number]) => [w / 2 + (a - 0.5) * of.wide * k, h / 2 + (b - 0.5) * of.high * k] as const;
  const way = of.way.map(place);
  const at = of.notes
    .map((n) => ({ ...n, off: n.off ?? 3, p: place([n.x, n.y]), long: longOf(n.text) }))
    .map((n) => ({ ...n, px: n.p[0], py: n.p[1] }))
    .filter((n) => n.px > 0 && n.px < w && n.py > 0 && n.py < h);
  const put: number[][] = at.map((n) => [n.px - n.off - 2, n.py - n.off - 2, n.px + n.off + 2, n.py + n.off + 2]);
  const words = at.flatMap((n, i) => {
    const l = n.long;
    // Its own place does not count. That a word lies on the path is allowed if there is no other room.
    const clear = ([x, y]: readonly [number, number]) => !way.some(([a, b]) => a > x - 1 && a < x + l + 1 && b > y - 10 && b < y + 3);
    const free = ([x, y]: readonly [number, number]) =>
      x > 2 && x + l < w - 2 && y > 11 && y < h - 2 && !put.some((q, k) => k !== i && x < q[2]! && x + l > q[0]! && y - 9 < q[3]! && y + 3 > q[1]!);
    const spots = [
      [n.px + n.off + 5, n.py - n.off - 2],
      [n.px - n.off - 5 - l, n.py - n.off - 2],
      [n.px + n.off + 5, n.py + n.off + 10],
      [n.px - n.off - 5 - l, n.py + n.off + 10],
      [n.px - l / 2, n.py - n.off - 8],
      [n.px - l / 2, n.py + n.off + 17],
    ] as const;
    const s = spots.find((q) => free(q) && clear(q)) ?? spots.find(free);
    if (!s) return [];
    put.push([s[0], s[1] - 9, s[0] + l, s[1] + 3]);
    return [{ x: s[0], y: s[1], text: n.text }];
  });
  return (
    <div ref={box}>
      {w > 0 && (
        <svg width={w} height={h} className="block" role="img" aria-label={t("Map")}>
          <image href={of.url[tone]} width={w} height={h} preserveAspectRatio="xMidYMid slice" />
          {words.map((q) => (
            <text
              key={q.text}
              x={q.x}
              y={q.y}
              className="fill-[var(--ink)] text-[11px] font-semibold"
              paintOrder="stroke"
              stroke="var(--panel)"
              strokeWidth="3"
              strokeLinejoin="round"
            >
              {q.text}
            </text>
          ))}
        </svg>
      )}
    </div>
  );
}
