import assert from "node:assert/strict";
import test from "node:test";
import { duel, quantile, ticks } from "../../web/src/stats.ts";

const runs = (...c) => c.map((cost, i) => ({ seed: i + 1, cost }));

test("a run with a path beats a run without one", () => {
  assert.equal(duel(runs(1, 1, 1, 1), runs(null, null, null, 5)), 1);
  assert.equal(duel(runs(null, null, null, 5), runs(1, 1, 1, 1)), 0);
});
test("the two sides of a duel add up to one", () => {
  const [a, b] = [runs(1, null, 3, 4, null), runs(2, 7, 3 + 1e-9, null, null)];
  assert.equal(duel(a, b) + duel(b, a), 1);
  assert.equal(duel(a, b), (1 + 0 + 0.5 + 1 + 0.5) / 5);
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

// ---- the clock of a race
const { clocked, columns, lapOf, latest, middling, placed, reached, timed } = await import("../../web/src/race.ts");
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
test("boxes are laid out so that the map is large", () => {
  assert.equal(columns(1, 1000, 700, 1.6, 12, 60), 1);
  assert.equal(columns(5, 1100, 700, 1.6, 12, 60), 3);
  assert.equal(columns(4, 1100, 700, 1.6, 12, 60), 2);
  assert.equal(columns(6, 1500, 700, 1, 12, 60), 3);
});
