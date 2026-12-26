# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
versions follow [semantic versioning](https://semver.org/). Each release's section here is its release notes, and its
heading gets the date when the release is tagged.

## [Unreleased]

## [0.4.0] - 2026-12-26

The maps of two papers are among the examples, each of them flat as it was published and in 3D as a place built on the
same ground plan.

### Added

- Ten maps from the papers on the triangular RRT-Connect and on bidirectional interpolation, and ten in 3D on the same
  ground plans: cliffs with a saddle, a hall with a barred roof, walls with windows, a dam, tanks with walkways and more.
  The list of maps has a button for either, and the commands know them by names such as `spiral` and `spiral-3d`.
  [Maps](docs/maps.md#maps-of-two-papers) shows all of them, with the settings of the papers.
- [Results](docs/measuring.md#maps-of-two-papers) of the planners on these twenty maps.
- The sources of the two kinds of midpoint interpolation in [the planners](docs/planners.md#improving-a-finished-path).

## [0.3.0] - 2026-12-26

One line installs rrtisan and opens it, there is an image for containers, large maps and large comparisons are several
times faster, and mistakes in the engine, the commands and the pages are corrected.

### Added

- An image for containers, `ghcr.io/kanggu12/rrtisan`, for x64 and arm64: the program of the release in 11 MB. It opens the
  pages, and takes every other command as well.
- The install scripts add the program to your `PATH` and start it, so that [one line](README.md#quick-start) is enough.
- `rrtisan serve --listen` and `--name` open the pages to other machines.
- A long plan says how far it is and what its best path costs so far. **Stop** keeps that path, and in a comparison the runs
  that are done.
- The map and the page are there again after a reload.
- `rrtisan map check` names what has no effect in a map and an end that is out of reach, `-` reads a map or a picture from
  the standard input, and names of planners may be written as they are shown.
- The pages on [the architecture](docs/architecture.md), [the first hour](docs/guide.md), [the commands](docs/commands.md)
  and [the API](docs/api.md) are written anew or have grown: pictures of the parts and of the way of a request, a first path
  step by step, the exit codes, and every field of an answer.

### Changed

- RRT\*, Informed RRT\* and BIT\* find their neighbors in 40 to 65 % of the time, with the same paths and counts.
- A flight over a large map is computed two and a half to three times as fast.
- A picture of a map with 1000 obstacles takes a tenth of the calls to the graphics card.
- A comparison of 1000 seeds and five planners takes 12 seconds; it took over five minutes, as the page drew its whole
  result again after every run. Hundreds of runs in a row are one line of marks.
- The tools of the editor and of the view have names beside their symbols where there is room.
- Options of a command that would change nothing are refused, such as a step length for planners that have none.
- `fly --json` and `wind --json` give an object with the version, like the other commands, and no bare list.
- Undo works only on the page where the map is changed.
- The vehicle of the example Low-altitude traffic keeps 0.7 m from the obstacles, and so arrives without a collision.

### Fixed

- Obstacles of a few centimeters in the coordinates of a web map had no area after rounding, and paths went through them.
- A picture with a wall around it, such as a floor plan, lost everything that stands free inside. Pictures of 500 × 500
  pixels with much detail are also traced in a quarter of a second and not in four.
- An obstacle with several holes could lose a piece or fill a hole, for about one in two hundred of such shapes.
- With a top speed far above what the way needs, most searches among moving obstacles found nothing.
- Pulling a path tight could ask for more speed than the vehicle has, and a sound path was given away for it.
- Contact Rewiring could exceed its time limit many times over, and **Stop** did not reach the improvement of a path.
- A planner from outside that was ended at its time limit left its child processes running, and one that hung was waited for
  without a word.
- `fly --post` had no effect, `bench --ompl-log` wrote over its own files, and `map random` changed a number that was too
  large without saying so.
- In a flight the air threw a vehicle of a tenth of a millimeter back and forth ever faster, which took many seconds to
  compute. The depth in obstacles that overlap is that of the one that reaches deepest.
- The pages went white when the charts of a very long flight were opened.
- A body with waypoints can be dragged by its middle, and Escape keeps the steps that can be redone.
- "0,5" in a field was read as 5.
- Enter in a field did nothing while a plan was still going on. It now plans with the new number.
- The page Plan said "Loading" for ever after a map was drawn from nothing.
- Maps less than 0.1 across are refused with a reason. On these the check failed for sound paths.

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

[Unreleased]: https://github.com/kanggu12/rrtisan/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/kanggu12/rrtisan/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/kanggu12/rrtisan/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/kanggu12/rrtisan/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/kanggu12/rrtisan/releases/tag/v0.1.0
