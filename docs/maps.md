# Maps

A map is a text file with the ending `.rrtmap`: JSON with one obstacle per line, so that a change to a map is a change
to a line.

- [An example](#an-example)
- [The map](#the-map)
- [The vehicle](#the-vehicle)
- [Obstacles](#obstacles)
- [Motion](#motion)
- [What is exact](#what-is-exact)
- [Reading other files](#reading-other-files)
- [Random maps](#random-maps)
- [The examples](#the-examples)
- [Maps of two papers](#maps-of-two-papers)

## An example

```json
{
  "format": "rrtmap",
  "version": 1,
  "name": "Two buildings",
  "dim": 3,
  "area": [[0, 0, 0], [100, 60, 40]],
  "duration": 8,
  "vehicle": { "radius": 0.5, "margin": 0.5, "speed": 25, "accel": 20 },
  "start": [5, 30, 10],
  "goal": [95, 30, 10],
  "obstacles": [
    { "kind": "building", "outline": [[30, 20], [45, 20], [45, 45], [30, 45]], "z": [0, 25] },
    { "kind": "drone", "points": [[70, 10, 8], [73, 10, 8], [73, 13, 8], [70, 13, 8], [71, 11, 12]], "motion": { "velocity": [0, 4, 0] } }
  ]
}
```

`rrtisan map check FILE` says what is in a map, or what is wrong with it and where. A name that the format does not know
is an error, so that a typing mistake does not pass in silence. What is allowed and has no effect is named as well.

## The map

| Name | Meaning |
| :--- | :--- |
| `format`, `version` | `"rrtmap"` and `1`. |
| `name`, `note` | Free text. |
| `dim` | `2` for a flat map, `3` for space. |
| `area` | Two opposite corners of the box that the path must not leave, at least 0.1 apart. For a smaller world take a smaller unit. |
| `duration` | Time from start to goal in seconds. Needed if anything moves. |
| `start`, `goal` | Points with as many numbers as `dim`. In space a missing height is 0. |

A map can have 20,000 obstacles with 400,000 corners together, and one outline 5000.

## The vehicle

| Name | Meaning | Without it |
| :--- | :--- | ---: |
| `radius` | Of the ball that must stay clear of every obstacle. | 0 |
| `margin` | Further distance that a planned path keeps, as room for the arcs in which a vehicle turns. | 0 |
| `speed` | Greatest speed. | 20 |
| `accel` | Greatest acceleration, for the flight. | 20 |

## Obstacles

An obstacle has either an outline or points.

| Name | Meaning |
| :--- | :--- |
| `outline` | Corners seen from above. In space it is the ground plan of an upright body. The outline must not cross itself. |
| `holes` | Outlines cut out of it. |
| `z` | Lower and upper end of an upright body. Without it the body has no end. |
| `points` | Points in space whose convex hull is the body. |
| `name` | Free text. |
| `kind` | `building`, `drone`, `airship`, `car`, `trunk`, `crown`. Only the picture depends on it. |
| `motion` | See below. |

## Motion

An obstacle is drawn where it is at time 0. It moves without turning, in one of two ways:

- `{ "velocity": [x, y, z] }`: the same velocity all the time.
- `{ "path": [{ "t": 1, "by": [0, 0, 0] }, { "t": 3, "by": [10, 0, 0] }] }`: offsets from the drawn place at given
  times. Between them it moves uniformly, and before the first and after the last it rests.

## What is exact

The obstacles are grown by the radius and the margin before planning, and the vehicle becomes a point. A grown corner is
round. rrtisan takes a polygon or a polytope around the round shape, so a path keeps at least the radius and the margin
everywhere, and a little more at some corners:

| Where | A path stays away by at most |
| :--- | :--- |
| Along a wall or a face | the radius and the margin, r |
| Around a corner of an outline, and an upright edge of a building | 1.1 r |
| Around the rim of a roof, where it meets the wall | 1.41 r |
| Around the corner of a roof | 1.49 r |
| Around the edges and corners of a body from `points` | 1.5 r |

A finished path is then measured against the shapes as they were drawn, without any of this.

- In space the middle of the vehicle stays above the lower face of the area by the radius and the margin, unless the
  start or the goal is lower.
- Two obstacles that touch leave no way between them, not even for a point. If they move toward each other, the way is
  open until the moment in which they meet.
- A wall without `z` has no end, also while it rises or sinks.
- On a flat map there is no height: numbers for it are left out.

## Reading other files

Open them in the page, drop them onto it, or use a command:

| File | What becomes of it |
| :--- | :--- |
| Maps of the JGK RRT Simulator (`.jgk`) | A flat map. `rrtisan map convert old.jgk new.rrtmap` writes it. An outline that crosses itself becomes plain ones that enclose the same. |
| A picture | Dark areas become obstacles, in the page from any picture that the browser can show. `rrtisan map picture plan.pgm plan.rrtmap` reads PGM, the format of occupancy grids. |
| A table of numbers (`.csv`, `.txt`) or JSON with a path | A path for the map that is open. It is checked and measured like the path of a planner, as by [`rrtisan path`](commands.md#path). |

## Random maps

**Random map** in the list of maps, or `rrtisan map random KIND FILE`. The same kind, seed and number always give the
same map.

| Kind | What it is |
| :--- | :--- |
| `clutter` | A flat map with irregular obstacles, some of them moving if you like. |
| `maze` | A flat map of corridors. |
| `traffic` | A flat map with eight lanes of vehicles, each lane at its own speed, that the path has to cross. |
| `city` | Buildings of several forms along streets, with aircraft between them if you like. |
| `forest` | Trunks and crowns. |

Start and goal are always free. Whether a way leads from one to the other is for the planners to find out.

## The examples

| Map | | Obstacles | Moving | Blocked | Mean free way |
| :--- | :-- | ---: | ---: | ---: | ---: |
| Clutter | 2D | 46 | 0 | 20.3 % | 27.4 % |
| Maze | 2D | 7 | 0 | 15.3 % | 27.0 % |
| Forest | 3D | 130 | 0 | 10.6 % | 63.3 % |
| Drones in a forest | 3D | 145 | 15 | 10.1 % | 64.1 % |
| City crossing | 3D | 48 | 14 | 18.5 % | 67.6 % |
| Low-altitude traffic | 3D | 15 | 12 | 0.4 % | 97.8 % |
| Air corridor | 3D | 28 | 13 | 3.7 % | 91.4 % |
| Eight lanes | 2D | 44 | 44 | 14.1 % | 43.2 % |
| Drifting clutter | 2D | 46 | 10 | 18.6 % | 31.6 % |

**Blocked** is the share of the area in which the vehicle cannot be, with its radius and margin. **Mean free way** is
how far one gets from a free place in a random direction, as a share of the same in an empty map. It says how open a map
is, and is the traversability of [Nous et al. (2016)](https://doi.org/10.1109/IROS.2016.7759532), given as a share as in
AvoidBench ([Yu, de Croon and De Wagter 2023](https://arxiv.org/abs/2301.07430)).

## Maps of two papers

Ten more of the examples are the maps of two papers, each of them three times: flat as in the paper, in 3D as a place that
was built for rrtisan on the same ground plan, and in 3D [among drones](#among-drones). In the list of the pages every one
has a button for each. The commands take the names in the second column, with `-3d` for the one with height and `-moving`
for the one with drones, such as `spiral`, `spiral-3d` and `spiral-moving`.

<img alt="Ten pairs of maps, each flat and in 3D with the same ground plan and a golden path through both: a winding pass with cliffs in steps, a box as a hall with a barred roof, walls with hooks and windows, rocks, cobblestones, rubble, a narrow slit in a dam, a spiral under bars, rooms, and round columns as tanks." src="assets/maps-of-the-papers-dark.webp" width="100%">

| Map | Name | From | Obstacles | Blocked, % | Mean free way, % | What the height adds |
| :--- | :--- | :-- | ---: | ---: | ---: | :--- |
| Winding pass | `pass` | A 1 | 2 / 13 | 73.1 / 64.5 | 29.0 / 50.2 | Cliffs in steps that open upward, a saddle to cross, rock and arches in the way. |
| Box trap | `trap` | A 2 | 1 / 41 | 8.6 / 6.9 | 54.9 / 79.1 | A hall with a low door and a barred roof, which has one opening. |
| Hooked walls | `hooks` | A 3 | 4 / 16 | 9.0 / 11.7 | 41.1 / 62.2 | Walls up to the ceiling with windows, each at another height. |
| Scattered rocks | `rocks` | A 4 | 25 / 33 | 15.2 / 9.7 | 38.2 / 67.2 | Rocks that taper, some low enough to fly over. The goal is 14 m up. |
| Cobblestones | `cobbles` | A 5 | 60 / 180 | 35.6 / 36.5 | 20.3 / 37.8 | Stones in three layers, from the ground to a goal at the top. |
| Rubble | `rubble` | A 6 | 47 / 54 | 21.5 / 12.5 | 29.6 / 71.7 | A heap that is highest along its ridge, with plates leaning over the gaps. |
| Narrow slit | `slit` | A 7 | 2 / 15 | 16.5 / 15.1 | 50.8 / 72.0 | A dam: over the top, or past the sills and beams in the slit. |
| Spiral | `spiral` | A 8 | 3 / 34 | 25.1 / 17.7 | 28.9 / 62.8 | The inner turns lie under bars, and the outer wall is low. |
| Rooms | `rooms` | B 3 | 6 / 17 | 17.7 / 22.4 | 33.0 / 58.2 | A low ceiling, a high window in the slanting wall, ducts and cupboards. |
| Round columns | `columns` | B 4 | 27 / 43 | 56.7 / 44.1 | 15.8 / 43.6 | Tanks of different heights with walkways between them. |

Where a cell has two numbers, the first is of the flat map and the second of the one in 3D. **From** is the paper and
the number of the map in it:

- **A**: Kang, Lim, Choi, Jang and Jung 2021. Improved RRT-Connect algorithm based on triangular inequality for robot
  path planning. Sensors 21(2), 333. [doi:10.3390/s21020333](https://doi.org/10.3390/s21020333)
- **B**: Kang, Kang and Jung 2021. A bidirectional interpolation method for post-processing in sampling-based robot path
  planning. Sensors 21(21), 7425. [doi:10.3390/s21217425](https://doi.org/10.3390/s21217425)

The flat maps measure 600 × 600 pixels, and the robot is a point. The papers plan with steps of 30, draw no samples at
the goal, and stop at the first path. As one command, in which `papers` stands for all ten flat maps, `papers-3d` for
those in 3D and `papers-moving` for those with drones:

```bash
rrtisan bench papers -p rrt,tri-rrt,rrt-connect,tri-rrt-connect -r 50 --step 30 --set goal_bias=0 --samples 200000
```

It ends with [what the ten maps have in common](commands.md#several-maps), and `--table latex` makes a table of them.

In 3D a pixel is 0.2 m, which makes 120 × 120 m under a ceiling of 14 to 34 m. The vehicle has a radius of 0.4 m and a
margin of 0.3 m, and wherever a gap is too narrow for it, as between the bars of the roofs, it has to find another way.
[Measuring](measuring.md#maps-of-two-papers) has the results of the planners on all twenty.

### Among drones

A map with `-moving` at its name is the one in 3D with up to sixteen drones in it, which fly straight on at a steady speed.
They are where it hurts: each one was put into the best way that ApexRRT\* had found among those before it, so that this way
is blocked and a new one has to be found. None of them ever comes near the start or the goal, another drone, or anything
that stands.

| Map | Name | Obstacles | Moving | Time | Blocked | Mean free way |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| Winding pass | `pass-moving` | 29 | 16 | 25.5 s | 63.0 % | 48.5 % |
| Box trap | `trap-moving` | 57 | 16 | 12.5 s | 6.8 % | 79.3 % |
| Hooked walls | `hooks-moving` | 32 | 16 | 24 s | 12.4 % | 61.7 % |
| Scattered rocks | `rocks-moving` | 49 | 16 | 14.5 s | 8.3 % | 67.5 % |
| Cobblestones | `cobbles-moving` | 189 | 9 | 11 s | 38.3 % | 36.0 % |
| Rubble | `rubble-moving` | 70 | 16 | 17 s | 11.7 % | 69.6 % |
| Narrow slit | `slit-moving` | 31 | 16 | 14.5 s | 16.4 % | 70.7 % |
| Spiral | `spiral-moving` | 44 | 10 | 29 s | 17.9 % | 63.2 % |
| Rooms | `rooms-moving` | 33 | 16 | 13.5 s | 21.7 % | 57.3 % |
| Round columns | `columns-moving` | 56 | 13 | 14 s | 43.7 % | 45.6 % |

**Time** is what the vehicle has from start to goal, enough for a flight at a little less than half of its top speed. In the
spiral, between the hooked walls and in the rooms a first path takes ApexRRT\* some thousand samples, and the other planners
more. When such a map is opened from the list of the pages, a run has 40,000 samples unless you have set a number.
