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
