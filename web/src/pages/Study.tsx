// Experiments with the planner of this program: how a path becomes tight, how good it is, and what other ways of choosing
// its corners lose. Each has a question at the left and its charts at the right, and the map shows what they are about.
import {
  ChevronLeft,
  ChevronRight,
  CornerUpRight,
  Dices,
  Images,
  type LucideIcon,
  Mountain,
  Network,
  Play,
  Scissors,
  ShieldCheck,
  Square,
  Timer,
  Waypoints,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import type { Map } from "../engine/types";
import { save } from "../state/files";
import { Bends, Unfolded, type Bend } from "../parts/Bends";
import { Curves, Figure, Scatter, type Curve, type Key } from "../parts/Chart";
import { Columns, reveal } from "../parts/Columns";
import { NumberField, Segments, Switch } from "../parts/controls";
import { Land } from "../parts/Heat";
import { About } from "../parts/paper";
import { quantile } from "../state/stats";
import { alike, changing, clock, map, mode, moment, say, shown, state, use } from "../state/store";
import {
  asking,
  dropStudy,
  gripped,
  grips,
  found,
  ground,
  lab,
  labOf,
  labs,
  mine,
  near,
  provenOf,
  put,
  scene,
  stage_,
  stopStudy,
  study,
  taking,
  timed,
  visit,
  type Answers,
  type Choice,
  type What,
} from "../state/study";
import { fixed, full, int, lang, meters, ms, num, per, t } from "../words/words";
import { version } from "../version";
import { addContacts } from "../view/shots";
import { Saves } from "./Compare";
import { Playback } from "./Playback";
import { Hurdle, Row, Shared, headOf, title, useHurdle } from "./shared";
import { View } from "./View";

const studies: { id: What; icon: LucideIcon; name: string; tip: string }[] = [
  { id: "contacts", icon: Waypoints, name: "Contacts", tip: "Where the tight path touches, and how fast it goes as the obstacle sees it." },
  {
    id: "rules",
    icon: Scissors,
    name: "Rules of improvement",
    tip: "The first paths of many seeds, improved by three rules, and what each rule leaves to gain.",
  },
  { id: "search", icon: ShieldCheck, name: "Size of the proof", tip: "How many orders of contacts the proof opens as obstacles are added." },
  { id: "action", icon: Mountain, name: "Cost of a contact", tip: "The cost over the place of one contact on its edge and its time." },
  {
    id: "change",
    icon: CornerUpRight,
    name: "Change of course",
    tip: "One obstacle changes its velocity: how far the contacts move, and how many have to be rewired.",
  },
  { id: "samples", icon: Dices, name: "Random samples", tip: "What is lost if a contact is the best of many random points." },
  { id: "steps", icon: Timer, name: "Steps of time", tip: "What is lost if the path can bend only at the times of a grid." },
  {
    id: "ways",
    icon: Network,
    name: "How a path is woven",
    tip: "Each better path that weaving comes to, and which way around every obstacle was the right one.",
  },
];

export function StudyPage() {
  const m = use(map);
  const all = use(found);
  use(lab);
  const what = labOf(m);
  // The map shows what the open study is about, and nothing of it once another map is open.
  const got = all[what];
  const here = !!got && alike(got.of, m);
  useEffect(() => void stage_(what), [what, got, here]);
  // Where one part of the page has room at a time, it begins with the questions until there is an answer.
  useEffect(() => void (found.get()[labOf(map.get())] || reveal("left")), []);
  return (
    <Columns
      names={[t("Study"), t("Result")]}
      left={<Setup what={what} />}
      // Every answer starts with its own choice of rows: those of the last one may not be there any more.
      right={got && <Report key={`${what} ${got.n}`} what={what} />}
      width="w-[clamp(400px,40vw,680px)] flex-none"
      cover={1200}
      tools={
        <>
          <Tour />
          <View trace={false} />
        </>
      }
      below={<Playback />}
    />
  );
}

// From contact to contact along the path on the map.
export function Tour() {
  use(scene);
  use(grips);
  use(mode);
  use(moment);
  use(map);
  const s = gripped();
  const k = use(near);
  const n = s?.touches.length ?? 0;
  if (!n) return null;
  const go = (by: number) => visit(k === null ? (by > 0 ? 0 : n - 1) : (k + by + n) % n);
  const c = k === null ? null : s!.touches[k]!;
  return (
    <div className="pane !flex-row items-center p-1" role="toolbar" aria-label={t("Contacts")}>
      <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Contact before")} data-tip={t("Contact before")} onClick={() => go(-1)}>
        <ChevronLeft />
      </button>
      <button
        type="button"
        className="btn btn-quiet !px-2"
        aria-pressed={k !== null}
        data-tip={k === null ? t("Go to a contact") : t("Whole map")}
        onClick={() => visit(k === null ? 0 : null)}
      >
        <span className="mono">{k === null ? t("{0} contacts", n) : `${k + 1} / ${n}`}</span>
        {/* On this page the table says so, and the tools have no room for more. */}
        {c && mode.get() !== "study" && <span className="max-w-32 truncate font-normal text-ink-2">{title(s!.map.obstacles[c.obstacle]!, c.obstacle)}</span>}
      </button>
      <button type="button" className="btn btn-quiet btn-icon" aria-label={t("Next contact")} data-tip={t("Next contact")} onClick={() => go(1)}>
        <ChevronRight />
      </button>
    </div>
  );
}

function Setup({ what }: { what: What }) {
  const c = use(labs);
  const m = use(map);
  const all = use(found);
  const st = use(state);
  const now = use(asking);
  const hurdle = useHurdle();
  const moving = changing(m);
  use(shown);
  // With a path that is there already nothing is searched for.
  const own_ = taking.has(what) && !!mine(m);
  const given = own_ && c.mine;
  const set = (x: Partial<typeof c>) => labs.set({ ...labs.get(), ...x });
  const contact = (
    <NumberField
      label={t("Contact")}
      value={c.contact}
      free
      onChange={(x) => set({ contact: x })}
      min={1}
      max={200}
      whole
      tip={t("Counted from the start. Without one it is the contact at which the velocity changes most.")}
    />
  );
  const own: Record<What, ReactNode> = {
    contacts: null,
    ways: null,
    rules: (
      <>
        <NumberField label={t("First paths")} value={c.runs} onChange={(x) => set({ runs: x! })} min={1} max={5000} whole step={50} />
        <NumberField
          label={t("Shortcuts per path")}
          value={c.tries}
          onChange={(x) => set({ tries: x! })}
          min={0}
          max={100_000}
          whole
          step={1000}
          tip={t("Attempts to join two random points of a path by a straight line.")}
        />
      </>
    ),
    search: (
      <>
        <NumberField
          label={t("At most")}
          value={c.most}
          onChange={(x) => set({ most: x! })}
          min={1000}
          max={20_000_000}
          whole
          step={100_000}
          tip={t("Orders of contacts after which a search is given up.")}
        />
        <div className="col-span-2">
          <Switch
            label={t("Search without the rule as well")}
            on={c.bare}
            onChange={(bare) => set({ bare })}
            tip={t("The rule: seen from the contact before it and from the one after it, a contact has to lie on a corner of its obstacle.")}
          />
        </div>
      </>
    ),
    action: contact,
    change: (
      <>
        {contact}
        <NumberField
          label={t("Known from")}
          value={c.from}
          free
          onChange={(x) => set({ from: x })}
          min={0}
          unit={moving ? "s" : undefined}
          step={0.5}
          tip={t("The moment at which the change begins and the vehicle learns of it.")}
        />
        <NumberField label={t("Change of velocity")} value={c.speed} free onChange={(x) => set({ speed: x })} min={0} unit={per(m)} step={0.1} />
        <NumberField
          label={t("Direction")}
          value={c.turn}
          free
          onChange={(x) => set({ turn: x })}
          min={-360}
          max={360}
          unit="°"
          step={15}
          tip={t("Counterclockwise from the right side of the map.")}
        />
        {m.dim === 3 && (
          <NumberField
            label={t("Upward")}
            value={c.up}
            free
            onChange={(x) => set({ up: x })}
            unit={per(m)}
            step={0.1}
            tip={t("Part of the change that points up, or down below zero.")}
          />
        )}
      </>
    ),
    samples: (
      <>
        {contact}
        <NumberField label={t("Most samples")} value={c.points} onChange={(x) => set({ points: x! })} min={100} max={1_000_000} whole step={10_000} />
        <NumberField label={t("Repeats")} value={c.repeats} onChange={(x) => set({ repeats: x! })} min={1} max={10_000} whole step={10} />
      </>
    ),
    steps: <NumberField label={t("Most steps")} value={c.finest} onChange={(x) => set({ finest: x! })} min={10} max={20_000} whole step={100} />,
  };
  return (
    <section className="pane" aria-label={t("Study")}>
      <div className="pane-head">
        <h2>{t("Study")}</h2>
      </div>
      <div className="pane-body">
        <div className="-mx-4" role="radiogroup" aria-label={t("Study")}>
          {studies.map(({ id, icon: Icon, name, tip }) => (
            <button
              key={id}
              type="button"
              role="radio"
              className="row !px-4"
              aria-checked={id === what}
              aria-selected={id === what}
              disabled={timed.has(id) && !moving}
              data-tip={timed.has(id) && !moving ? t("Only where obstacles move.") : t(tip)}
              onClick={() => lab.set({ what: id })}
            >
              <Icon size={15} />
              <span className="flex-1">{t(name)}</span>
              {all[id] && alike(all[id]!.of, m) && <span className="size-1.5 rounded-full bg-[var(--accent)]" role="img" aria-label={t("has a result")} />}
            </button>
          ))}
        </div>
        <div className="part grid grid-cols-2 gap-3">
          {/* Under the pointer every row says this of itself. Here it stands for the chosen one, where fingers find it as well. */}
          <p className="col-span-2 text-xs text-ink-2">{t(studies.find((s) => s.id === what)!.tip)}</p>
          {own[what]}
        </div>
        <div className="part grid grid-cols-2 gap-3">
          {own_ && (
            <div className="col-span-2">
              <Switch
                label={t("Use the path of the Plan page")}
                on={c.mine}
                onChange={(on) => set({ mine: on })}
                tip={t("In place of the best one of a search. It is pulled tight first, and can come from a file.")}
              />
            </div>
          )}
          {!given && (
            <NumberField
              label={t("Samples")}
              value={c.samples}
              onChange={(x) => set({ samples: x! })}
              min={1}
              max={5_000_000}
              whole
              step={10_000}
              tip={t("For the best path, which the study is about.")}
            />
          )}
          <NumberField
            label={t("Margin")}
            value={c.margin}
            auto={m.vehicle.margin}
            onChange={(x) => set({ margin: x })}
            min={0}
            step={0.1}
            unit={meters(m)}
            tip={t("Distance to keep beyond the radius of the vehicle.")}
          />
          {!given && <NumberField label={t("First seed")} value={c.seed} onChange={(x) => set({ seed: x! })} min={0} whole />}
        </div>
        <Shared ids={["apex-rrt-star"]} improve={false} arcs={false} />
      </div>
      <div className="pane-foot flex-col">
        {!now && <Hurdle />}
        {now ? (
          <button type="button" className="btn btn-stop w-full" onClick={stopStudy}>
            <Square />
            {t("Stop")}
          </button>
        ) : (
          <button type="button" className="btn btn-main w-full" disabled={!st?.ok || !!hurdle} onClick={() => (reveal("right"), void study(what))}>
            <Play />
            {t("Run")}
          </button>
        )}
      </div>
    </section>
  );
}

// ---- what came out

function Report({ what }: { what: What }) {
  const r = use(found)[what]!;
  const now = use(map);
  use(lang);
  const m = ground(r.of);
  const name = t(studies.find((s) => s.id === what)!.name);
  const file = `${r.of.name || "map"}, ${name.toLowerCase()}`;
  const parts: Record<What, () => ReactNode> = {
    contacts: () => <Contacts r={r.got as Answers["contacts"]} m={m} />,
    rules: () => <Rules r={r.got as Answers["rules"]} m={m} />,
    search: () => <Proof r={r.got as Answers["search"]} m={m} />,
    action: () => <Action r={r.got as Answers["action"]} m={m} />,
    change: () => <Change r={r.got as Answers["change"]} />,
    samples: () => <Samples r={r.got as Answers["samples"]} m={m} />,
    steps: () => <Steps r={r.got as Answers["steps"]} />,
    ways: () => <Ways r={r.got as Answers["ways"]} m={m} />,
  };
  return (
    <About value={r.of.name || ""}>
      <section className="pane" aria-label={t("Result")}>
        <div className="pane-head">
          <h2 className="flex-1 truncate">{alike(r.of, now) ? name : headOf(r.of, now)}</h2>
          <Saves
            items={[
              [t("Numbers as CSV"), () => save(`${file}.csv`, csv(what, r.got), "text/csv")],
              [t("Everything as JSON"), () => save(`${file}.json`, JSON.stringify({ version, study: r.got }, null, 1), "application/json")],
            ]}
          />
          <button
            type="button"
            className="btn btn-quiet btn-icon"
            aria-label={t("Remove the result")}
            data-tip={t("Remove the result")}
            onClick={() => dropStudy(what)}
          >
            <X />
          </button>
        </div>
        <div className="pane-body @container">
          <div className="grid gap-y-5">{parts[what]()}</div>
          <p className="mono mt-4 text-right text-xs text-ink-3">{ms(r.ms)}</p>
        </div>
      </section>
    </About>
  );
}

// A table whose rows can be put on the map. The first column names the row.
function Grid({
  head,
  first,
  rows,
  on,
  pick,
}: {
  head: string[];
  first: (i: number) => ReactNode;
  rows: string[][];
  on?: number | null;
  pick?: (i: number) => void;
}) {
  return (
    <div className="-mx-4 overflow-x-auto">
      <table className="w-full">
        <thead>
          <tr className="text-xs text-ink-3">
            {head.map((h, i) => (
              <th key={h} className={`pb-1 align-bottom font-normal ${i ? "pl-3 text-right" : "pl-4 text-left"} ${i === head.length - 1 ? "pr-4" : ""}`}>
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr
              key={i}
              className={`${pick ? "cursor-pointer hover:bg-[var(--hover)]" : ""} ${on === i ? "bg-[var(--accent-soft)]" : ""}`}
              onClick={() => pick?.(i)}
            >
              <td className="h-[26px] whitespace-nowrap pl-4 text-left">
                {pick ? (
                  <button type="button" className="text-left" aria-pressed={on === i} onClick={(e) => (e.stopPropagation(), pick(i))}>
                    {first(i)}
                  </button>
                ) : (
                  first(i)
                )}
              </td>
              {r.map((v, k) => (
                <td key={k} className={`mono h-[26px] whitespace-nowrap pl-3 text-right ${k === r.length - 1 ? "pr-4" : ""}`}>
                  {v}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

// The number of a row and what it stands for.
const Nth = ({ n, children }: { n: number; children?: ReactNode }) => (
  <>
    <span className="mono inline-block w-6 text-ink-3">{n}</span>
    {children}
  </>
);

const Facts = ({ of }: { of: [string, string, string?][] }) => (
  <dl className="grid gap-x-7 gap-y-1 @[520px]:grid-cols-2">
    {of.map(([k, v, tip]) => (
      <Row key={k} k={k} v={v} tip={tip} />
    ))}
  </dl>
);
const long = (m: Map, x: number, d = 4) => (m.dim === 3 ? `${num(x, d)} m` : num(x, d));
const who = (m: Map, k: number) => title(m.obstacles[k] ?? {}, k);

function Contacts({ r, m }: { r: Answers["contacts"]; m: Map }) {
  const at = use(near);
  const now = use(clock);
  const moving = changing(m);
  const p = r.path;
  // On a flat map the edges stand upright, and there is nothing to unfold.
  const [flat, setFlat] = useState(false);
  const open = flat && m.dim === 3;
  // The speed on every line of the path.
  const speed: Curve[] = useMemo(
    () => [
      {
        key: "v",
        name: t("speed"),
        color: "var(--data)",
        step: true,
        p: p.slice(1).map((e, i): [number, number] => [p[i]![3], Math.hypot(...[0, 1, 2].map((k) => e[k]! - p[i]![k]!)) / (e[3] - p[i]![3])]),
      },
    ],
    [p],
  );
  const bends: Bend[] = useMemo(() => r.contacts.map((c) => ({ ...c.section, name: who(m, c.obstacle), blue: !!m.obstacles[c.obstacle]?.motion })), [r, m]);
  return (
    <>
      <Facts
        of={[
          [t("Cost"), full(r.cost, 9)],
          [t("Before (dashed)"), full(r.first_cost, 9)],
          [t("Contacts"), int(r.contacts.length)],
        ]}
      />
      {r.contacts.length > 0 && (
        <button
          type="button"
          className="btn justify-self-start"
          data-tip={t("The whole path and the contacts at which it bends most, each from close by.")}
          onClick={() => void addContacts().catch((e: Error) => say(e.message, true))}
        >
          <Images />
          {t("Picture with close-ups")}
        </button>
      )}
      {moving && (
        <Figure title={t("Speed along the path")} note={t("It changes only at a contact.")}>
          <Curves
            name={t("Speed along the path")}
            curves={speed}
            ax={{ label: t("time"), unit: "s", from: p[0]![3], to: p.at(-1)![3] }}
            ay={{ label: t("speed"), unit: per(m) }}
            at={now}
            onPick={(x) => clock.set(x)}
          />
        </Figure>
      )}
      <Figure
        title={open ? t("Bends, unfolded at the edge") : t("Bends, seen along the edge")}
        note={
          open
            ? t("The way after the contact is turned about the edge into the plane of the way before it. A tight path is one straight line there.")
            : t("The obstacle lies below and stands still in this view. Both ends lie on one circle: the path is equally fast before and after.")
        }
        keys={
          open
            ? [{ key: "path", name: t("Path"), color: "var(--gold)" }]
            : [
                { key: "path", name: t("Path"), color: "var(--gold)" },
                { key: "straight", name: t("Straight on"), color: "var(--ink-3)", dash: true },
                { key: "change", name: t("Change of velocity"), color: "var(--p2)" },
              ]
        }
        tools={
          m.dim === 3 && (
            <Segments
              label={t("Bends")}
              value={open ? "flat" : "along"}
              onChange={(v) => setFlat(v === "flat")}
              options={[
                { value: "along", label: t("Along") },
                { value: "flat", label: t("Unfolded") },
              ]}
            />
          )
        }
      >
        {open ? (
          <Unfolded name={t("Bends, unfolded at the edge")} of={bends} on={at} pick={(i) => visit(at === i ? null : i)} />
        ) : (
          <Bends name={t("Bends, seen along the edge")} of={bends} on={at} pick={(i) => visit(at === i ? null : i)} />
        )}
      </Figure>
      <Grid
        head={[
          t("Contact"),
          moving ? t("Time") : t("Length until there"),
          ...(moving ? [t("Speed before"), t("Speed after")] : []),
          ...(m.dim === 3 || moving ? [t("Along the edge before"), t("Along the edge after")] : []),
          t("Change"),
        ]}
        on={at}
        pick={(i) => visit(at === i ? null : i)}
        first={(i) => <Nth n={i + 1}>{who(m, r.contacts[i]!.obstacle)}</Nth>}
        rows={r.contacts.map((c) => [
          fixed(c.at[3], 3),
          // How fast it goes as the obstacle sees it. Where nothing moves this is always one.
          ...(moving ? [fixed(c.before, 4), fixed(c.after, 4)] : []),
          // An edge of a flat map is a point.
          ...(m.dim === 3 || moving ? [fixed(c.along[0], 4), fixed(c.along[1], 4)] : []),
          fixed(c.jump, 3),
        ])}
      />
    </>
  );
}

const rules = [
  { key: "first", name: "First path", color: "var(--ink-3)" },
  { key: "shortcut", name: "Random shortcuts", color: "var(--p2)" },
  { key: "contracted", name: "Contraction", color: "var(--p3)" },
  { key: "tight", name: "Contact rewiring", color: "var(--data)" },
] as const;
// Below this a loss is none: the chart has no place for zero.
const NONE = 0.01;

function Rules({ r, m }: { r: Answers["rules"]; m: Map }) {
  const [key, setKey] = useState<string | null>(null);
  const [on, setOn] = useState(0);
  const loss = (x: number) => (x / r.best - 1) * 100;
  const keys: Key[] = rules.map((q) => ({ key: q.key, name: t(q.name), color: q.color }));
  const all = rules.map((q) => ({ ...q, v: r.runs.map((x) => loss(x[q.key])).sort((a, b) => a - b) }));
  const top = Math.max(...all[0]!.v, 1);
  const curves: Curve[] = all.map((q) => {
    const n = q.v.length;
    const p: [number, number][] = [[NONE, (q.v.filter((x) => x <= NONE).length / n) * 100]];
    q.v.forEach((x, i) => x > NONE && p.push([x, ((i + 1) / n) * 100]));
    return { key: q.key, name: t(q.name), color: q.color, step: true, p };
  });
  return (
    <>
      <Figure
        title={t("Paths within a loss")}
        note={t("Share of the first paths that are no further over the best one, for each rule.")}
        keys={keys}
        on={key}
        onKey={setKey}
      >
        <Curves
          name={t("Paths within a loss")}
          height={240}
          curves={curves}
          on={key}
          ax={{ label: t("over the best path"), unit: "%", log: true, from: NONE, to: top }}
          ay={{ label: t("paths"), unit: "%", from: 0, to: 100 }}
        />
      </Figure>
      <Grid
        head={[t("Rule"), t("Median loss"), t("Upper quartile"), t("Best path found")]}
        first={(i) => (
          <span className="flex items-center gap-1.5">
            <span className="size-2" style={{ background: all[i]!.color }} />
            {t(all[i]!.name)}
          </span>
        )}
        rows={all.map((q) => [
          `${fixed(quantile(q.v, 0.5), 2)} %`,
          `${fixed(quantile(q.v, 0.75), 2)} %`,
          `${fixed((q.v.filter((x) => x < 1e-4).length / q.v.length) * 100, 1)} %`,
        ])}
      />
      <div>
        <h3 className="mb-1.5">{t("Where contact rewiring ends")}</h3>
        <Grid
          head={[t("Order of contacts"), t("Contacts"), t("Paths"), t("Cost"), t("Loss")]}
          on={on}
          pick={(i) => (setOn(i), void put(m, r.orders[i]!.path))}
          first={(i) => <Nth n={i + 1} />}
          rows={r.orders.slice(0, 40).map((o) => [int(o.contacts.length), int(o.runs), fixed(o.cost, 3), `${fixed(loss(o.cost), 2)} %`])}
        />
      </div>
    </>
  );
}

function Proof({ r, m }: { r: Answers["search"]; m: Map }) {
  // The largest one whose proof came to its end.
  const [on, setOn] = useState(() => provenOf(r));
  const s = r.sets[on]!;
  const over = (v: number[]) => v.map((n, i): [number, number] => [i + 1, n]).filter((p) => p[1] > 0);
  const curves: Curve[] = [
    { key: "ruled", name: t("open"), color: "var(--data)", p: over(s.ruled.open), form: "columns", hot: s.contacts },
    ...(s.bare ? [{ key: "bare", name: t("open without the rule"), color: "var(--p2)", p: over(s.bare.open), dots: true }] : []),
    { key: "all", name: t("that fit into the time"), color: "var(--ink-3)", p: over(s.fitting), dash: true },
  ];
  const keys: Key[] = [
    { ...curves[0]!, box: true },
    ...(s.ruled.open[s.contacts - 1] ? [{ key: "best", name: t("as long as the best one"), color: "var(--gold)", box: true }] : []),
    ...curves.slice(1).map(({ key, name, color, dash }) => ({ key, name, color, dash })),
  ];
  const longest = Math.max(...curves.map((c) => c.p.at(-1)?.[0] ?? 1));
  // Of all orders that there are the chart shows where they begin. They run out of it soon, and the ones to compare have the room.
  const most = 60 * Math.max(...curves.slice(0, -1).flatMap((c) => c.p.map((q) => q[1])));
  const say = (q: { done: boolean; problems: number }) => `${q.done ? "" : "> "}${int(q.problems)}`;
  return (
    <>
      <Figure
        title={t("Orders of contacts, {0} obstacles", s.obstacles.length)}
        note={t("How many orders of each length the proof has to look into, of all that there are.")}
        keys={keys}
      >
        <Curves
          name={t("Orders of contacts")}
          height={240}
          curves={curves}
          ax={{ label: t("contacts in the order"), whole: true, from: 0.4, to: longest + 0.6 }}
          ay={{ label: t("orders"), log: true, from: 0.7, to: most, say: tens }}
        />
      </Figure>
      <Grid
        head={[t("Obstacles"), t("Edges"), t("Contacts"), t("Shortest cost"), t("Cases"), ...(r.sets.some((q) => q.bare) ? [t("without the rule")] : [])]}
        on={on}
        pick={(i) => (setOn(i), void put(m, r.sets[i]!.path))}
        first={(i) => <Nth n={r.sets[i]!.obstacles.length}>{`${i ? "+ " : ""}${who(m, r.sets[i]!.obstacles.at(-1)!)}`}</Nth>}
        rows={r.sets.map((q) => [int(q.edges), int(q.contacts), fixed(q.cost, 3), say(q.ruled), ...(q.bare ? [say(q.bare)] : [])])}
      />
    </>
  );
}
// Large numbers as powers of ten.
const tens = (x: number) => {
  const e = Math.log10(x);
  if (x < 10_000) return int(x);
  return Math.abs(e - Math.round(e)) < 1e-9 ? `10${[...String(Math.round(e))].map((d) => "⁰¹²³⁴⁵⁶⁷⁸⁹"[+d]).join("")}` : num(x, 3);
};

function Action({ r, m }: { r: Answers["action"]; m: Map }) {
  const moving = changing(m);
  const time = moving ? { label: t("time"), unit: "s" } : { label: t("length until there"), unit: meters(m) };
  const title_ = t("Cost over the place of contact {0}", r.contact);
  const flat = r.s.length < 2;
  return (
    <>
      <Figure title={title_} note={t("How much more it costs than at the best place. The path before and after it stays.")}>
        {flat ? (
          <Curves
            name={title_}
            height={240}
            curves={[{ key: "c", name: t("more cost"), color: "var(--data)", p: r.t.map((x, i): [number, number] => [x, r.more[i]![0]!]) }]}
            ax={time}
            ay={{ label: t("more cost") }}
          />
        ) : (
          <Land
            name={title_}
            height={320}
            x={r.s}
            y={r.t}
            z={r.more}
            ax={{ label: t("place on the edge"), unit: meters(m) }}
            ay={time}
            az={{ label: t("more cost") }}
            spots={[
              ...(r.start ? [{ x: r.start[0], y: r.start[1], name: t("after contraction") }] : []),
              { x: r.best[0], y: r.best[1], name: t("best place"), goal: true },
            ]}
          />
        )}
      </Figure>
      <Facts
        of={[
          [t("Touches"), who(m, r.obstacle)],
          [t("Contact"), t("number {0} of {1}", r.contact, r.contacts)],
          ...(flat ? [] : [[t("Length of the edge"), long(m, r.length)] as [string, string]]),
          [t("Cost of the two lines"), num(r.least, 6)],
        ]}
      />
    </>
  );
}

function Change({ r }: { r: Answers["change"] }) {
  const at = use(near);
  const m = r.map;
  const spots = (k: "moved" | "bound") => r.contacts.map((c, i): [number, number] => [i + 1, Math.max(c[k], 1e-6)]);
  const curves: Curve[] = [
    { key: "bound", name: t("at most"), color: "var(--ink-3)", p: spots("bound"), dash: true },
    { key: "moved", name: t("moved"), color: "var(--data)", p: spots("moved"), form: "stems", hot: r.contact },
  ];
  const n = r.contacts.length;
  const whole = { label: t("number of the contact"), from: 0.4, to: n + 0.6, whole: true };
  // The fewest contacts whose rewiring brings nearly all of the gain.
  const wide = r.intervals.findIndex((q) => q.share >= 95);
  const part = wide < 0 ? undefined : r.intervals[wide]!.contacts;
  return (
    <>
      <Facts
        of={[
          [t("Changes its course"), who(m, r.obstacle)],
          [t("Change of velocity"), `${num(Math.hypot(...r.by), 3)} ${per(m)}`],
          [t("Known from"), changing(m) ? `${num(r.from, 4)} s` : num(r.from, 4)],
          [t("Gain by rewiring"), num(r.gain, 4), t("Against the path whose contacts stay on their places of the edges.")],
        ]}
      />
      <div className="grid gap-x-7 gap-y-5 @[560px]:grid-cols-2">
        <Figure
          title={t("How far each contact moves")}
          note={t("It falls off to both sides of the contact whose obstacle has changed.")}
          keys={[
            { key: "moved", name: t("moved"), color: "var(--data)", box: true },
            { key: "hot", name: t("the changed obstacle"), color: "var(--gold)", box: true },
            { key: "bound", name: t("at most"), color: "var(--ink-3)", dash: true },
          ]}
        >
          <Curves
            name={t("How far each contact moves")}
            height={220}
            curves={curves}
            ax={whole}
            ay={{ label: t("moved"), unit: meters(m), log: true }}
            // The interval goes as far to both sides, and ends with the path.
            span={
              part && part < n
                ? {
                    from: Math.max(1, r.contact - wide) - 0.5,
                    to: Math.min(n, r.contact + wide) + 0.5,
                    label: t("{0} % of the gain", fixed(r.intervals[wide]!.share, 0)),
                  }
                : undefined
            }
            at={at === null ? undefined : at + 1}
            onPick={(x) => visit(Math.round(x) - 1)}
          />
        </Figure>
        <Figure title={t("Gain that rewiring a part brings")} note={t("Only so many contacts around the changed one are rewired, and all others stay.")}>
          <Curves
            name={t("Gain that rewiring a part brings")}
            height={220}
            curves={[
              {
                key: "s",
                name: t("share of the gain"),
                color: "var(--data)",
                form: "columns",
                hot: part,
                p: r.intervals.map((q): [number, number] => [q.contacts, q.share]),
              },
            ]}
            ax={{ ...whole, label: t("contacts rewired"), on: r.intervals.map((q) => q.contacts) }}
            ay={{ label: t("share of the gain"), unit: "%", from: 0, to: 105 }}
            lines={[{ y: 100, label: "" }]}
          />
        </Figure>
      </div>
      <Grid
        head={[t("Contact"), t("Moved"), t("At most")]}
        on={at}
        pick={(i) => visit(at === i ? null : i)}
        first={(i) => (
          <Nth n={i + 1}>
            <span className={i + 1 === r.contact ? "font-semibold" : ""}>{who(m, r.contacts[i]!.obstacle)}</span>
          </Nth>
        )}
        rows={r.contacts.map((c) => [fixed(c.moved, 4), num(c.bound, 4)])}
      />
    </>
  );
}

function Samples({ r, m }: { r: Answers["samples"]; m: Map }) {
  const rows = r.rows;
  // Those that have a place in the chart.
  const good = rows.flatMap((q) => (q.low === null || q.middle === null || q.high === null ? [] : [{ ...q, low: q.low, middle: q.middle, high: q.high }]));
  const last = good[good.length - 1] ?? { samples: rows[rows.length - 1]!.samples, middle: 1 };
  const law = rows.map((q): [number, number] => [q.samples, last.middle * (q.samples / last.samples) ** r.slope]);
  const slope = r.slope < -0.4 ? "−1/2" : "−1/3";
  const curves: Curve[] = [
    { key: "law", name: t("slope {0}", slope), color: "var(--ink-3)", p: law, dash: true },
    {
      key: "mid",
      name: t("median"),
      color: "var(--data)",
      form: "dots",
      p: good.map((q): [number, number] => [q.samples, q.middle]),
      band: good.map((q): [number, number, number] => [q.samples, q.low, q.high]),
    },
  ];
  return (
    <>
      <Figure
        title={t("Loss of the best sample, contact {0}", r.contact)}
        note={t("Over what the best place of the contact costs. The whisker is the middle half of the repeats.")}
        keys={curves}
      >
        <Curves
          name={t("Loss of the best sample")}
          height={260}
          curves={curves}
          ax={{ label: t("random points"), log: true, from: rows[0]!.samples / 1.6, to: last.samples * 1.6, say: tens }}
          ay={{ label: t("loss"), log: true }}
        />
      </Figure>
      <Grid
        head={[t("Random points"), t("Median loss"), t("Middle half")]}
        first={(i) => <span className="mono">{int(rows[i]!.samples)}</span>}
        // With few points there may be none from which both lines are free, and then there is nothing to say.
        rows={rows.map((q) => [
          q.middle === null ? "–" : full(q.middle, 4),
          q.low === null || q.high === null ? "–" : `${full(q.low, 4)} – ${full(q.high, 4)}`,
        ])}
      />
      <Facts
        of={[
          [t("Touches"), who(m, r.obstacle)],
          [t("Contact"), t("number {0} of {1}", r.contact, r.contacts)],
        ]}
      />
    </>
  );
}

function Steps({ r }: { r: Answers["steps"] }) {
  const rows = r.rows.filter((q) => q.loss > 0);
  const free = rows.filter((q) => q.free).length;
  const curves: Curve[] = [
    { key: "bound", name: t("at most"), color: "var(--ink-3)", p: r.rows.map((q): [number, number] => [q.steps, q.bound]), dash: true },
    { key: "loss", name: t("loss"), color: "var(--data)", form: "dots", p: rows.map((q): [number, number] => [q.steps, q.loss]) },
  ];
  return (
    <>
      <Figure
        title={t("Loss by the number of steps")}
        note={t("The path bends only at the times of a grid, each contact at the best one for all of them.")}
        keys={curves}
      >
        <Curves
          name={t("Loss by the number of steps")}
          height={260}
          curves={curves}
          ax={{ label: t("steps"), log: true, say: tens }}
          ay={{ label: t("loss"), log: true }}
        />
      </Figure>
      <Facts
        of={[
          [t("Cost without a grid"), num(r.cost, 7)],
          [t("Loss at most"), `${num(r.trace / 8, 4)} · h²`, t("h is the length of a step in seconds.")],
          [t("Grids whose path is free"), t("{0} of {1}", free, rows.length)],
        ]}
      />
    </>
  );
}

// The way that a rule takes first: the one with the lowest cost, or the one that the network finds most likely.
const firstOf = (q: Choice, by: (w: Choice["ways"][number]) => number) => q.ways.reduce((b, w, i) => (by(w) < by(q.ways[b]!) ? i : b), 0);
const cheapest = (q: Choice) => firstOf(q, (w) => w.cost);
const likeliest = (q: Choice) => firstOf(q, (w) => -w.share);

function Ways({ r, m }: { r: Answers["ways"]; m: Map }) {
  const [at, setAt] = useState(r.turns.length - 1);
  const [on, setOn] = useState<number | null>(null);
  const turn = r.turns[at]!;
  // What is left of rounding is none.
  const over = (c: number) => (c / r.cost - 1 < 1e-8 ? 0 : (c / r.cost - 1) * 100);
  const most = Math.max(...r.turns.map((q) => over(q.cost)));
  // Where there is one way only, nobody has to choose.
  const all = r.turns.flatMap((q) => q.rows.filter((c) => c.ways.length > 1));
  const hits = (rows: Choice[], rule: (q: Choice) => number) => t("{0} of {1}", rows.filter((q) => rule(q) === q.right).length, rows.length);
  // A path that was better than all before, with those that came before it.
  const open = (i: number) => (setAt(i), setOn(null), void put(m, r.turns[i]!.path, { many: r.turns.slice(0, i).map((q) => q.path) }));
  // A draft on the way to it, with all ways around what is in its way.
  const show = (k: number) => {
    if (k === on) return open(at);
    const q = turn.rows[k]!;
    setOn(k);
    void put(m, turn.path, { before: q.draft, many: q.ways.map((w) => w.path) });
  };
  const say = (k: number, i: number) => `${t("choice {0}", k + 1)}, ${t("way {0}", i + 1)}`;
  const dots = (right: boolean) =>
    turn.rows.flatMap((q, k) =>
      q.ways.flatMap((w, i) => ((i === q.right) === right ? [{ x: k + 1, y: w.share * 100, say: say(k, i), pick: () => show(k) }] : [])),
    );
  const last = r.turns[r.turns.length - 1]!;
  const far = last.tries > 20 * r.turns[0]!.tries;
  return (
    <>
      <div className="grid gap-x-7 gap-y-5 @[560px]:grid-cols-2">
        <Figure title={t("Cost after each try")} note={t("A try weaves a whole path or a stretch of one anew. Press on a point to see its path.")}>
          <Curves
            name={t("Cost after each try")}
            height={240}
            curves={[
              {
                key: "cost",
                name: t("over the best"),
                color: "var(--data)",
                step: true,
                dots: true,
                p: r.turns.map((q): [number, number] => [q.tries, over(q.cost)]),
              },
            ]}
            ax={far ? { label: t("tries"), log: true } : { label: t("tries"), from: 0, whole: true }}
            ay={{ label: t("over the best"), unit: "%", from: 0, to: most < 0.1 ? 0.1 : undefined }}
            at={turn.tries}
            onPick={(x) => open(r.turns.reduce((b, q, i) => (Math.abs(q.tries - x) < Math.abs(r.turns[b]!.tries - x) ? i : b), 0))}
          />
        </Figure>
        <Figure
          title={t("Which way was the right one")}
          note={t("The chance that the network gives to every way around what is in the path. Press on one to see all ways of its choice.")}
        >
          <Scatter
            name={t("Which way was the right one")}
            height={240}
            ax={{ label: t("choice"), whole: true, from: 0, to: Math.max(2, turn.rows.length) + 0.5 }}
            // The legend stands over the most that a chance can be.
            ay={{ label: t("chance"), unit: "%", from: 0, to: 112 }}
            clouds={[
              { key: "no", name: t("other ways"), color: "var(--data)", p: dots(false) },
              { key: "yes", name: t("led to the path"), color: "var(--gold)", p: dots(true) },
            ]}
          />
        </Figure>
      </div>
      <Facts
        of={[
          [t("Tries"), int(r.tries)],
          [t("Drafts"), int(r.drafts), t("Paths that were looked at on the way, each with one obstacle more.")],
          [t("Cheapest way was right"), hits(all, cheapest), t("Of the choices that have more than one way.")],
          [t("Network was right"), hits(all, likeliest), t("Of the choices that have more than one way.")],
        ]}
      />
      <Grid
        head={[t("Try"), t("Drafts"), t("Woven"), t("Choices"), t("Cost"), t("Over the best")]}
        on={at}
        pick={open}
        first={(i) => <span className="mono">{int(r.turns[i]!.tries)}</span>}
        // A try from nothing begins with the straight way.
        rows={r.turns.map((q) => [
          int(q.drafts),
          q.rows[0]?.draft.length === 2 ? t("whole") : t("stretch"),
          int(q.rows.length),
          fixed(q.cost, 3),
          `${fixed(over(q.cost), 3)} %`,
        ])}
      />
      {turn.rows.length > 0 && (
        <Grid
          head={[t("Choice"), t("Ways"), t("Cheapest"), t("Network"), t("Right")]}
          on={on}
          pick={show}
          first={(k) => <Nth n={k + 1}>{turn.rows[k]!.obstacle !== null && who(m, turn.rows[k]!.obstacle!)}</Nth>}
          rows={turn.rows.map((q) => [int(q.ways.length), String(cheapest(q) + 1), String(likeliest(q) + 1), String(q.right + 1)])}
        />
      )}
    </>
  );
}

// ---- files

// The numbers of the charts, with a line for each point.
function csv(what: What, got: Answers[What]): string {
  const table = (head: string, rows: (string | number | boolean | null | undefined)[][]) =>
    `${[head, ...rows.map((r) => r.map((x) => x ?? "").join(","))].join("\n")}\n`;
  switch (what) {
    case "contacts":
      return table(
        "contact,obstacle,edge,x,y,z,t,before,after,along_before,along_after,jump",
        (got as Answers["contacts"]).contacts.map((c, i) => [i + 1, c.obstacle + 1, c.edge, ...c.at, c.before, c.after, ...c.along, c.jump]),
      );
    case "rules":
      return table(
        "seed,first,shortcut,contracted,tight,order,taut",
        (got as Answers["rules"]).runs.map((r) => [r.seed, r.first, r.shortcut, r.contracted, r.tight, r.order === null ? "" : r.order + 1, r.taut]),
      );
    case "search":
      return table(
        "obstacles,edges,contacts,cost,length,fitting,open,open_without_rule",
        (got as Answers["search"]).sets.flatMap((s) =>
          s.fitting.map((n, i) => [s.obstacles.length, s.edges, s.contacts, s.cost, i + 1, n, s.ruled.open[i] ?? 0, s.bare ? (s.bare.open[i] ?? 0) : ""]),
        ),
      );
    case "action": {
      const g = got as Answers["action"];
      return table(
        "place,time,more",
        g.t.flatMap((y, j) => g.s.map((x, i) => [x, y, g.more[j]![i]])),
      );
    }
    case "change":
      return table(
        "contact,obstacle,moved,bound",
        (got as Answers["change"]).contacts.map((c, i) => [i + 1, c.obstacle + 1, c.moved, c.bound]),
      );
    case "samples":
      return table(
        "samples,low,median,high",
        (got as Answers["samples"]).rows.map((r) => [r.samples, r.low, r.middle, r.high]),
      );
    case "steps":
      return table(
        "steps,loss,bound,free",
        (got as Answers["steps"]).rows.map((r) => [r.steps, r.loss, r.bound, r.free]),
      );
    case "ways":
      return table(
        "try,choice,obstacle,way,cost,share,right",
        (got as Answers["ways"]).turns.flatMap((q) =>
          q.rows.flatMap((c, k) => c.ways.map((w, i) => [q.tries, k + 1, c.obstacle === null ? "" : c.obstacle + 1, i + 1, w.cost, w.share, i === c.right])),
        ),
      );
  }
}
