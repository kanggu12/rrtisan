# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
versions follow [semantic versioning](https://semver.org/). Each release's section here is its release notes, and its
heading gets the date when the release is tagged.

## [Unreleased]

## [0.2.0] - 2026-12-25

Maps are lit now, flat ones have some depth, scales and readings stand beside the picture, and the editor and the results
do all that the JGK RRT Simulator did.

### Added

- Light on every map: a lamp over one corner, shadows, darker feet of the walls, and a glow around the start and the goal.
  On a flat map the obstacles stand a little above the ground, seen from above as well.
- Scales beside the picture: rulers along the map that mark the place of the pointer, the names and places of the start
  and the goal, the directions of the axes, the size of the map, and the speed and the height at the vehicle. **Layers**
  switches them off.
- In the editor: a raster on the ground that corners snap to, the place of the pointer, Ctrl J to join an obstacle with
  everything that it touches, Ctrl C, X and V to take obstacles to another map, and Alt with W, A, S or D to lay them flush
  against an edge of the map.
- Polygons may cross themselves when they are drawn, and maps of the JGK RRT Simulator that have such outlines can be
  opened. They become plain shapes with their holes. `untangle` does it over the API.
- `unlimited`: branches without a greatest length, and every node as a neighbor.
- `mutual`: neighbors that rewire each other after every new node, for RRT\* and its relatives.
- All lines of sight of the planner Visibility Graph, as a layer of the map and as an array of the API.
- The settings of the shown run beside its result, a button that copies both as text, and for several runs the least, the
  average and the greatest cost, number of samples and time. `rrtisan bench --spread` prints the same.

### Changed

- Z makes an obstacle wider and X narrower, N makes it larger and M smaller. It was the other way around.
- The start and the goal are hoops of light in the color of the path. The start is empty, and the goal has the light in
  it. Bends are small rings.
- When the light of a new path arrives, a ring goes out from the goal. The time bars have a scale and a needle.
- In perspective the circles of a flat map lie on the ground.

### Fixed

- The path is one line while the camera goes with the vehicle; it fell into dashes near the camera.
- **Whole map** also ends going with the vehicle.
- A press on an obstacle that lies within another one chooses the smaller of the two.
- A double click on the button that cuts one obstacle out of others took another obstacle away as well.
- A client that is held up while it sends a request that is refused gets to know the reason, and not a broken connection.
- What `union` and `subtract` give never touches itself in a point any more, which the check refuses.

## [0.1.0] - 2026-12-25

The first release: a path planning simulator for RRT and its relatives, in the plane, in space, and among obstacles that
move.

### Added

- Sixteen planners on one engine with exact collision checks, among them Contact Rewiring, which pulls a path tight until
  it bends only where it touches an obstacle. [Planners](docs/planners.md) has all of them.
- A second check of every path, by separate code that measures its distance to the shapes as they were drawn.
- A map editor for flat maps and for space, with obstacles that move; seven example maps, random maps, and imports of
  pictures and of maps of the JGK RRT Simulator.
- Playback of the search, sample by sample, with charts of each run.
- Comparisons over many seeds, and races side by side.
- Flights with a simulated quadrotor in still air and in wind, and flights in which the obstacles change their course.
- All of it as commands and as an HTTP API, planners from outside, and exports as CSV, JSON, SVG, LaTeX, Markdown and
  OMPL logs.
- The pages in English and Korean, dark and light.

[Unreleased]: https://github.com/kanggu12/rrtisan/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/kanggu12/rrtisan/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/kanggu12/rrtisan/releases/tag/v0.1.0
