# Maps

A map is a text file with the ending `.rrtmap`: JSON with one obstacle per line, so that a change to a map is a change to
a line.

- [An example](#an-example)
- [The map](#the-map)
- [The vehicle](#the-vehicle)
- [Obstacles](#obstacles)
- [Motion](#motion)
- [What is exact](#what-is-exact)
- [Reading other files](#reading-other-files)
- [Random maps](#random-maps)
- [The examples](#the-examples)

## An example

```json
{
  "format": "rrtmap",
  "version": 1,
  "name": "Two buildings",
  "dim": 3,
  "area": [
    [0, 0, 0],
    [100, 60, 40]
  ],
  "duration": 8,
  "vehicle": { "radius": 0.5, "margin": 0.5, "speed": 25, "accel": 20 },
  "start": [5, 30, 10],
  "goal": [95, 30, 10],
  "obstacles": [
    {
      "kind": "building",
      "outline": [
        [30, 20],
        [45, 20],
        [45, 45],
        [30, 45]
      ],
      "z": [0, 25]
    },
    {
      "kind": "drone",
      "points": [
        [70, 10, 8],
        [73, 10, 8],
        [73, 13, 8],
        [70, 13, 8],
        [71, 11, 12]
      ],
      "motion": { "velocity": [0, 4, 0] }
    }
  ]
}
```

`rrtisan map check FILE` says what is in a map, or what is wrong with it and where. A name that the format does not know
is an error, so that a typing mistake does not pass in silence.

## The map

| Name                | Meaning                                                       |
| :------------------ | :------------------------------------------------------------ |
| `format`, `version` | `"rrtmap"` and `1`.                                           |
| `name`, `note`      | Free text.                                                    |
| `dim`               | `2` for a flat map, `3` for space.                            |
| `area`              | Two opposite corners of the box that the path must not leave. |
| `duration`          | Time from start to goal in seconds. Needed if anything moves. |
| `start`, `goal`     | Points with as many numbers as `dim`.                         |

A map can have 20,000 obstacles with 400,000 corners together.

## The vehicle

| Name     | Meaning                                                                                    | Without it |
| :------- | :----------------------------------------------------------------------------------------- | ---------: |
| `radius` | Of the ball that must stay clear of every obstacle.                                        |          0 |
| `margin` | Further distance that a planned path keeps, as room for the arcs in which a vehicle turns. |          0 |
| `speed`  | Greatest speed.                                                                            |         20 |
| `accel`  | Greatest acceleration, for the flight.                                                     |         20 |

## Obstacles

An obstacle has either an outline or points.

| Name      | Meaning                                                                                                        |
| :-------- | :------------------------------------------------------------------------------------------------------------- |
| `outline` | Corners seen from above. In space it is the ground plan of an upright body. The outline must not cross itself. |
| `holes`   | Outlines cut out of it.                                                                                        |
| `z`       | Lower and upper end of an upright body. Without it the body has no end.                                        |
| `points`  | Points in space whose convex hull is the body.                                                                 |
| `name`    | Free text.                                                                                                     |
| `kind`    | `building`, `drone`, `airship`, `car`, `trunk`, `crown`. Only the picture depends on it.                       |
| `motion`  | See below.                                                                                                     |

## Motion

An obstacle is drawn where it is at time 0. It moves without turning, in one of two ways:

- `{ "velocity": [x, y, z] }`: the same velocity all the time.
- `{ "path": [{ "t": 1, "by": [0, 0, 0] }, { "t": 3, "by": [10, 0, 0] }] }`: offsets from the drawn place at given times.
  Between them it moves uniformly, and before the first and after the last it rests.

## What is exact

The obstacles are grown by the radius and the margin before planning, and the vehicle becomes a point. A grown corner is
round. rrtisan takes a polygon or a polytope around the round shape, so a path keeps at least the radius and the margin
everywhere, and a little more than that at some corners.

A finished path is then measured against the shapes as they were drawn.

## Reading other files

Open them in the page, drop them onto it, or use a command:

| File                                                    | What becomes of it                                                                                                                                                        |
| :------------------------------------------------------ | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Maps of the JGK RRT Simulator (`.jgk`)                  | A flat map. `rrtisan map convert old.jgk new.rrtmap` writes it.                                                                                                           |
| A picture                                               | Dark areas become obstacles, in the page from any picture that the browser can show. `rrtisan map picture plan.pgm plan.rrtmap` reads PGM, the format of occupancy grids. |
| A table of numbers (`.csv`, `.txt`) or JSON with a path | A path for the map that is open. It is checked and measured like the path of a planner.                                                                                   |

## Random maps

**Random map** in the list of maps, or `rrtisan map random KIND FILE`. The same kind, seed and number always give the
same map.

| Kind      | What it is                                                                                       |
| :-------- | :----------------------------------------------------------------------------------------------- |
| `clutter` | A flat map with irregular obstacles, some of them moving if you like.                            |
| `maze`    | A flat map of corridors.                                                                         |
| `traffic` | A flat map with eight lanes of vehicles, each lane at its own speed, that the path has to cross. |
| `city`    | Buildings of several forms along streets, with aircraft between them if you like.                |
| `forest`  | Trunks and crowns.                                                                               |

Start and goal are always free. Whether a way leads from one to the other is for the planners to find out.

## The examples

| Map                  |     | Obstacles | Moving | Blocked | Mean free way |
| :------------------- | :-- | --------: | -----: | ------: | ------------: |
| Clutter              | 2D  |        46 |      0 |  20.3 % |        27.1 % |
| Maze                 | 2D  |         7 |      0 |  15.3 % |        26.8 % |
| Forest               | 3D  |       130 |      0 |  10.2 % |        62.3 % |
| City crossing        | 3D  |        48 |     14 |  19.4 % |        66.6 % |
| Low-altitude traffic | 3D  |        15 |     12 |   0.3 % |        98.2 % |
| Eight lanes          | 2D  |        44 |     44 |  14.4 % |        42.0 % |
| Drifting clutter     | 2D  |        46 |     10 |  18.6 % |        31.4 % |

**Blocked** is the share of the area in which the vehicle cannot be, with its radius and margin. **Mean free way** is how
far one gets from a free place in a random direction, as a share of the same in an empty map. It is the traversability of
Nous et al. (2016), and says how open a map is.
