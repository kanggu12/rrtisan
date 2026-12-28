import assert from "node:assert/strict";
import test from "node:test";
import { joined } from "../../web/src/words/ko.ts";
import { density, duel, labels, quantile, reading, rings, smooth, spaced, thin, ticks } from "../../web/src/state/stats.ts";
import { Steps } from "../../web/src/state/steps.ts";

const runs = (...c) => c.map((cost, i) => ({ seed: i + 1, cost }));

test("a run with a path beats a run without one", () => {
  assert.equal(duel(runs(1, 1, 1, 1), runs(null, null, null, 5)), 1);
  assert.equal(duel(runs(null, null, null, 5), runs(1, 1, 1, 1)), 0);
});
test("the two sides of a duel add up to one", () => {
  const [a, b] = [runs(1, null, 3, 4), runs(2, 7, 3 + 1e-9, null)];
  assert.equal(duel(a, b) + duel(b, a), 1);
  assert.equal(duel(a, b), (1 + 0 + 0.5 + 1) / 4);
});
test("a planner takes no points where neither has a path", () => {
  assert.equal(duel(runs(null, null, null), runs(5, null, null)), 0);
  assert.equal(duel(runs(null, null), runs(null, null)), null);
});
test("only common seeds count, and a planner without a seed meets them all", () => {
  assert.equal(duel([{ seed: 1, cost: 1 }], [{ seed: 2, cost: 5 }]), null);
  assert.equal(duel(runs(2), runs(1, 3, 3, 3), { a: true, b: false }), 0.75);
  assert.equal(duel(runs(1, 3, 3, 3), runs(2), { a: false, b: true }), 0.25);
});
test("quantiles lie between the values", () => {
  assert.equal(quantile([4, 1, 3, 2], 0.5), 2.5);
  assert.ok(Number.isNaN(quantile([], 0.5)));
});
test("an axis has two ticks at least", () => {
  for (let hi = 0.013; hi < 1e5; hi *= 1.07) for (const n of [2, 3, 5]) assert.ok(ticks(0, hi, n).length >= 2, `${hi} ${n}`);
});
test("values that differ by rounding only are one tick, and it is found at once", () => {
  assert.deepEqual(ticks(2673.936865, 2673.936865 + 5e-13, 5), [2673.936865]);
  assert.equal(ticks(0, 1e-15, 5).length > 1, true);
});
test("so does an axis in powers of ten, however short it is", () => {
  for (const [lo, hi] of [
    [2.1, 4.9],
    [1000, 1003],
    [0.03, 900],
    [1, 10],
  ]) {
    const v = ticks(lo, hi, 5, true);
    assert.ok(v.length >= 2, `${lo} ${hi}: ${v}`);
    for (const x of v) assert.ok(x >= lo * 0.99 && x <= hi * 1.01, `${x} lies outside of ${lo} to ${hi}`);
  }
});
test("numbers at an axis tell neighbors apart", () => {
  for (const [lo, hi, log] of [
    [895.68, 895.71],
    [0, 1e6],
    [10_000, 10_004],
    [-0.02, 0.03],
    [0.004, 700, true],
  ]) {
    const said = labels(ticks(lo, hi, 5, log), log);
    assert.equal(new Set(said).size, said.length, said.join(" "));
  }
  assert.deepEqual(
    labels([0, 2.5, 5]),
    ["0.0", "2.5", "5.0"].map((x) => (x === "0.0" ? "0" : x)),
  );
  assert.deepEqual(labels([10_000, 20_000]), ["10K", "20K"]);
});
test("a value is read as finely as its axis shows it", () => {
  assert.equal(reading(895.6913, 895.68, 895.71), "895.6913");
  assert.equal(reading(2673.94, 2000, 4000), "2,674");
  assert.equal(reading(0.012345, 0.001, 100, true), "0.01235");
  assert.equal(reading(-1e-9, 0, 100), "0");
});
test("a line with more points than pixels keeps its peaks", () => {
  const p = [...Array(10_000)].map((_, i) => [i / 100, i === 4321 ? 50 : i === 777 ? -50 : Math.sin(i / 300)]);
  const q = thin(p);
  assert.ok(q.length <= 4 * 100, `${q.length}`);
  assert.deepEqual([Math.min(...q.map((x) => x[1])), Math.max(...q.map((x) => x[1]))], [-50, 50]);
  assert.deepEqual([q[0], q.at(-1)], [p[0], p.at(-1)]);
  for (let i = 1; i < q.length; i++) assert.ok(q[i][0] >= q[i - 1][0]);
});

// ---- the clock of a race
const { clocked, columns, lapOf, latest, middling, placed, reached, timed } = await import("../../web/src/state/race.ts");
// Ten moments; the record says that each took 2 ms, the run without a record had its path after 5 ms and ended at 8.
const record = {
  moments: 10,
  paths: [
    [0, 3, 5, 100, 0],
    [3, 3, 7, 0, 2],
    [6, 3, 8, 90, 0],
  ],
  clocked: Float32Array.from([...Array(11)].flatMap((_, i) => [i, i * 2, Math.min(i, 9)])),
};
test("a record is laid over the times of the run without one", () => {
  const c = clocked(record, [{ ms: 5 }, { ms: 6 }], 8);
  const at = (m) => c.find((t) => t[0] === m)[1];
  assert.deepEqual([at(0), at(5), at(8), at(10)], [0, 5, 6, 8]);
  assert.ok(Math.abs(at(1) - 1) < 1e-9 && Math.abs(at(9) - 7) < 1e-9);
  for (let i = 1; i < c.length; i++) assert.ok(c[i][1] >= c[i - 1][1]);
});
test("a run is at its moment by time and by samples, and ends", () => {
  const c = clocked(record, [{ ms: 5 }, { ms: 6 }], 8);
  assert.equal(reached(c, 0, "ms"), 0);
  assert.equal(reached(c, 5, "ms"), 5);
  assert.equal(reached(c, 7.999, "ms"), 9);
  assert.equal(reached(c, 8, "ms"), Infinity);
  assert.equal(reached(c, 4, "samples"), 4);
  assert.equal(reached(c, 9, "samples"), Infinity);
});
test("several timings become one between the slow and the fast ones", () => {
  const r = (ms, first, samples = 9) => ({ gains: [{ ms: first, samples: 2, cost: 7 }], counts: { plan_ms: ms, post_ms: 0, samples, first_ms: first } });
  const one = middling([r(50, 40), r(0.2, 0), r(0.3, 0.1), r(0.2, 0.1), r(0.3, 0), r(0.1, 0), r(0.2, 0.1), r(0.3, 0.1)]);
  // The slowest two and the fastest two are left out.
  assert.ok(Math.abs(one.counts.plan_ms - 0.25) < 1e-9, String(one.counts.plan_ms));
  assert.equal(one.gains[0].ms, one.counts.first_ms);
  assert.ok(one.gains[0].ms > 0 && one.gains[0].ms < 0.1);
  assert.equal(middling([r(3, 1)]).counts.plan_ms, 3);
});
test("the path of a moment is the last one that was known by then", () => {
  assert.deepEqual(latest(record.paths, 4), { best: -1, shown: -1 });
  assert.deepEqual(latest(record.paths, 5), { best: 0, shown: 0 });
  assert.deepEqual(latest(record.paths, 7), { best: 0, shown: 1 });
  assert.deepEqual(latest(record.paths, Infinity), { best: 2, shown: 2 });
});
test("a planner without samples or gains still has a clock", () => {
  const c = clocked({ moments: 0, paths: [], clocked: new Float32Array(0) }, [], 0.4);
  assert.equal(reached(c, 0.39, "ms"), 0);
  assert.equal(reached(c, 0.4, "ms"), Infinity);
  assert.equal(reached(c, 0, "samples"), Infinity);
});
test("the bar goes from the first path to the last end, and back", () => {
  const span = lapOf([
    { first: 0.4, end: 3 },
    { first: null, end: 200 },
  ]);
  assert.deepEqual(span, [0.1, 200]);
  for (const x of [0.11, 1, 33, 200]) assert.ok(Math.abs(timed(span, placed(span, x)) - x) < 1e-9 * x);
  assert.equal(timed(span, 0), 0);
});
test("a unit behind a number has the particle of the word that it is read as", () => {
  assert.equal(joined("여유 거리 0.48 m(으)로"), "여유 거리 0.48 m로");
  assert.equal(joined("RRT-Connect 3(으)로, 지도 8은(는)"), "RRT-Connect 3으로, 지도 8은");
  assert.equal(joined("Rooms을(를), Tom은(는)"), "Rooms를, Tom은");
});
test("boxes are laid out so that the map is large", () => {
  assert.equal(columns(1, 1000, 700, 1.6, 12, 60), 1);
  assert.equal(columns(5, 1100, 700, 1.6, 12, 60), 3);
  assert.equal(columns(4, 1100, 700, 1.6, 12, 60), 2);
  assert.equal(columns(6, 1500, 700, 1, 12, 60), 3);
});

test("a ring runs around what lies above its level, also at the rim", () => {
  // One high point in the middle of a field of three by three: a ring of four corners around it.
  const v = [
    [0, 0, 0],
    [0, 2, 0],
    [0, 0, 0],
  ];
  const all = rings(v, 1);
  assert.equal(all.length, 1);
  for (const [x, y] of all[0]) assert.ok(Math.abs(Math.abs(x - 1) + Math.abs(y - 1) - 0.5) < 1e-9, `${x} ${y}`);
  // Everything above: one ring around the whole field.
  assert.equal(
    rings(
      v.map((r) => r.map(() => 5)),
      1,
    ).length,
    1,
  );
  assert.equal(rings(v, 9).length, 0);
});

test("a search is told step by step", () => {
  // The same search as in the test of the engine: two branches, another parent, and a new beginning beside a graph.
  const at = (x) => [x, 0, 0, 0];
  const EVER = 1e9;
  const links = [
    [0, 1, 1, 3, 0],
    [0, 2, 2, 4, 0],
    [2, 1, 3, 4, 0],
    [0, 7, 3, EVER, 2],
    [0, 4, 4, EVER, 0],
  ];
  const s = new Steps({
    moments: 4,
    ends: new Float32Array(links.flatMap(([a, b]) => [...at(a), ...at(b)])),
    life: new Float32Array(links.flatMap((l) => l.slice(2))),
    samples: new Float32Array([...at(1), ...at(2)]),
    sampled: new Float32Array([1, 2]),
    checked: new Float32Array([2, 0, 2, 1]),
    paths: [[0, 2, 3, 5, 0]],
  });
  assert.deepEqual(s.events, { paths: [3], rewired: [3], again: [4] });
  const { sample, ...one } = s.at(2);
  assert.deepEqual([...sample], at(2));
  assert.deepEqual(one, { samples: 1, tested: 2, blocked: 1, grown: 1, rewired: 0, gone: 0, best: null, candidate: null, tight: null });
  assert.deepEqual([s.at(3).grown, s.at(3).rewired, s.at(3).gone, s.at(3).best], [1, 1, 0, 5]);
  assert.deepEqual([s.at(4).grown, s.at(4).gone], [1, 2]);
  assert.deepEqual([s.next("paths", 0), s.next("paths", 3), s.begun(3), s.begun(4)], [3, null, 0, 1]);
});

test("a smooth line goes through its points and nowhere beyond them", () => {
  const p = [
    [0, 90],
    [10, 40],
    [20, 40],
    [35, 12],
    [60, 11],
    [100, 80],
  ];
  // The points of the pieces: where one ends, and the two that bend it.
  const v = smooth(p)
    .slice(1)
    .split("C")
    .map((q) => q.split(" ").map(Number));
  assert.deepEqual(
    v.map((q) => q.slice(-2)),
    p,
  );
  // A piece lies between the heights of what bends it, so no value is made up.
  v.slice(1).forEach((q, i) => {
    const [lo, hi] = [Math.min(p[i][1], p[i + 1][1]), Math.max(p[i][1], p[i + 1][1])];
    for (const y of [q[1], q[3]]) assert.ok(y >= lo - 0.05 && y <= hi + 0.05, `${y} is not from ${lo} to ${hi}`);
  });
  assert.equal(smooth([[1, 2]]), "M1.0 2.0");
  assert.equal(smooth([]), "");
});
test("a density is highest where most values are, and reaches the ground at both sides", () => {
  const d = density([10, 11, 12, 11, 50], [3, 20]);
  const top = d.find((q) => q[1] === 1);
  assert.ok(Math.abs(top[0] - 11) < 2, top);
  assert.ok(d[0][1] < 0.02 && d.at(-1)[1] < 0.02);
  assert.ok(d[0][0] < 10 && d.at(-1)[0] > 50);
  assert.ok(density([5, 5, 5], [3, 20]).some((q) => q[1] === 1));
  assert.deepEqual(density([], [3, 20]), []);
});
test("words keep their order and their distance, each as near to its own height as it can be", () => {
  assert.deepEqual(spaced([10, 50, 90], 15, 0, 100), [10, 50, 90]);
  assert.deepEqual(spaced([50, 50, 50], 10, 0, 100), [40, 50, 60]);
  assert.deepEqual(spaced([98, 99, 100], 10, 0, 100), [80, 90, 100]);
  assert.deepEqual(spaced([0, 1, 60], 10, 0, 100), [0, 10, 60]);
  assert.deepEqual(spaced([], 10, 0, 100), []);
});
