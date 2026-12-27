// The arcs that the pages draw are those of the engine. arcs.json has paths and points of their curves, as `rrtisan run --json` gives them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { rounded } from "../../web/src/view/arcs.ts";

const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], (a[2] ?? 0) - (b[2] ?? 0));
// How far a point is from a chain of lines.
const off = (q, way) =>
  Math.min(
    ...way.slice(1).map((b, i) => {
      const [a, d] = [way[i], [0, 1, 2].map((k) => (b[k] ?? 0) - (way[i][k] ?? 0))];
      const r = d.reduce((s, x, k) => s + x * ((q[k] ?? 0) - (a[k] ?? 0)), 0) / (d[0] ** 2 + d[1] ** 2 + d[2] ** 2 || 1);
      return apart(
        q,
        [0, 1, 2].map((k) => (a[k] ?? 0) + d[k] * Math.min(1, Math.max(0, r))),
      );
    }),
  );

for (const { name, turn, path, curve } of JSON.parse(readFileSync(new URL("arcs.json", import.meta.url))))
  test(`the page draws the curve of the engine: ${name}`, () => {
    const { way, bends } = rounded(path, turn);
    const size = apart(path[0], path.at(-1));
    // An arc is drawn in pieces, so a little is cut off.
    assert.ok(Math.max(...curve.map((q) => off(q, way))) < 1e-3 * size);
    assert.equal(bends.length, path.length - 2);
    // The place of a corner is on the drawn line.
    assert.ok(Math.max(...bends.map((q) => off(q, way))) < 1e-9 * size);
  });

test("arcs that have no room get smaller until they fit", () => {
  const path = [
    [0, 0],
    [10, 0],
    [10, 4],
    [20, 4],
  ];
  // Each of the two right angles would need 5 of a side of 4: both get 2.
  const { way } = rounded(path, { radius: 5 });
  assert.ok(way.some((q) => apart(q, [10, 2]) < 1e-9));
  assert.ok(way.every((q) => q[0] >= 0 && q[0] <= 20 && q[1] >= 0 && q[1] <= 4));
  // One that turns back on the spot has none.
  assert.deepEqual(
    rounded(
      [
        [0, 0],
        [9, 0],
        [3, 0],
      ],
      { radius: 1 },
    ).way,
    [
      [0, 0],
      [9, 0],
      [3, 0],
    ],
  );
});
