# Planners

All planners run on the same engine: the same map, the same exact collision checks, the same random numbers and the same
clock. `rrtisan planners` prints this list with the settings of each.

- [What they look for](#what-they-look-for)
- [Trees](#trees)
- [Trees in space-time](#trees-in-space-time)
- [Graphs and grids](#graphs-and-grids)
- [Contact Rewiring](#contact-rewiring)
- [Settings](#settings)
- [Improving a finished path](#improving-a-finished-path)

## What they look for

On a map where nothing moves, the cost of a path is its length.

On a map with moving obstacles a path has a time at every point, from 0 at the start to the duration of the map at the
goal, and its cost is the action, ½ ∫ |velocity|² dt. It is lowest for a straight way at constant speed, and grows with
detours and with changes of speed. No part of the path may be faster than the top speed of the vehicle.

The **bound** is the cost of the straight way without obstacles. No path of the map can cost less, and the pages show how
far above it a path is.

ST-RRT\* and SIPP are made to arrive as early as possible, which is another aim. They are held to the same cost here, so
their numbers say how well an early arrival does by it, and not how well they do what they were made for.

## Trees

| Planner                | Works on       | How                                                                                    | Source                                     |
| :--------------------- | :------------- | :------------------------------------------------------------------------------------- | :----------------------------------------- |
| RRT                    | 2D, 3D, moving | Grows a tree from the start toward random samples.                                     | LaValle 1998                               |
| RRT-Connect            | 2D, 3D, moving | Grows two trees, from start and goal, that run toward each other.                      | Kuffner and LaValle 2000                   |
| Triangular RRT         | 2D, 3D, moving | Hangs a new node from the farthest ancestor it can see.                                | Kang et al. 2021                           |
| Triangular RRT-Connect | 2D, 3D, moving | The same with two trees.                                                               | Kang et al. 2021                           |
| RRT\*                  | 2D, 3D, moving | Picks the best parent nearby and rewires the neighbors of a new node.                  | Karaman and Frazzoli 2011                  |
| RRT\*-Connect          | 2D, 3D, moving | Two RRT\* trees that run toward each other.                                            | Klemm et al. 2015                          |
| Quick-RRT\*            | 2D, 3D, moving | RRT\* that also tries the ancestors of the neighbors as parents.                       | Jeong, Lee and Kim 2019                    |
| Quick-RRT\*-Connect    | 2D, 3D, moving | The same with two trees.                                                               | Jeong, Lee and Kim 2019; Klemm et al. 2015 |
| Informed RRT\*         | 2D, 3D, moving | RRT\* that samples only where a better path can pass.                                  | Gammell et al. 2014                        |
| BIT\*                  | 2D, 3D, moving | Draws samples in batches and checks their lines in the order of the cost they promise. | Gammell et al. 2015                        |

Most of these were published for spaces without time. Here a node is an event, a place with a time, and a line is allowed
if it goes forward in time, keeps the top speed and stays clear of the obstacles where they are at that moment. The
nearest node is found in a k-d tree over place and time, in which one second counts as a tenth of the way that the
vehicle makes in it at top speed.

## Trees in space-time

| Planner  | Works on | How                                                         | Source             |
| :------- | :------- | :---------------------------------------------------------- | :----------------- |
| ST-RRT\* | moving   | Two trees in space-time that look for the earliest arrival. | Grothe et al. 2022 |

## Graphs and grids

| Planner          | Works on | How                                                                                      | Source                       |
| :--------------- | :------- | :--------------------------------------------------------------------------------------- | :--------------------------- |
| Visibility Graph | 2D       | Searches the lines between corners that see each other. The shortest path of a flat map. | Lozano-Pérez and Wesley 1979 |
| A\*              | 2D, 3D   | Searches a grid with straight and diagonal steps.                                        | Hart et al. 1968             |
| Theta\*          | 2D, 3D   | A\* whose nodes hang from any ancestor in sight.                                         | Nash et al. 2007             |
| SIPP             | moving   | A\* over the periods in which the cells of a grid stay free.                             | Phillips and Likhachev 2011  |

These have no random numbers: one run says all.

## Contact Rewiring

| Planner          | Works on       | How                                                                          | Source    |
| :--------------- | :------------- | :--------------------------------------------------------------------------- | :-------- |
| Contact Rewiring | 2D, 3D, moving | Pulls paths from RRT-Connect tight until they bend exactly where they touch. | Kang 2026 |

It has [a page of its own](contact-rewiring.md).

## Settings

What is left empty is chosen from the map, and the pages show the chosen value in gray. On the command line `--set
NAME=VALUE` takes any of these.

| Name           | Meaning                                                                             | Without it                                           |
| :------------- | :---------------------------------------------------------------------------------- | :--------------------------------------------------- |
| `seed`         | Start of the random numbers.                                                        | 1                                                    |
| `samples`      | The search ends after this many samples.                                            | 5000                                                 |
| `time_ms`      | The search ends after this time.                                                    | no limit                                             |
| `stop_at_goal` | Ends at the first path.                                                             | yes; `--all-samples` turns it off                    |
| `step`         | Greatest length of a new branch.                                                    | 5 % of the longer side of the map                    |
| `gamma`        | Factor of the search radius γ (log n / n)^(1/d).                                    | 1.1 times the least that keeps RRT\* optimal         |
| `reach`        | Upper limit of that radius.                                                         | twice `step`                                         |
| `depth`        | Generations of ancestors that Quick-RRT\* tries; 0 tries all.                       | 1                                                    |
| `goal_bias`    | Share of samples that are the goal itself.                                          | 0.05                                                 |
| `skip_blocked` | Draws again if a sample falls into an obstacle.                                     | no                                                   |
| `informed`     | Draws only samples that can shorten the best path.                                  | no; always on in Informed RRT\* and Contact Rewiring |
| `per_batch`    | Samples per batch of BIT\*.                                                         | 100                                                  |
| `cell`         | Size of a cell for A\*, Theta\* and SIPP.                                           | an 80th of the longer side, in space a 40th          |
| `speed`        | Speed of the vehicle on the grid of SIPP.                                           | enough for a detour of a third of the way            |
| `batch`        | Restarts per round of Contact Rewiring.                                             | 8                                                    |
| `ranking`      | How it picks the one to pull tight: `cost`, `network` or `random`.                  | `cost`                                               |
| `mix`          | How often `network` gives way to a random choice.                                   | 0.1                                                  |
| `edges`        | Share of the restarts that sample beside the edges at which a better path can bend. | 0.5                                                  |
| `prove`        | Then searches for a proof that no better path exists.                               | no                                                   |
| `threads`      | Threads for one run; 0 takes all. The path does not depend on it.                   | 0; 1 in comparisons                                  |

## Improving a finished path

`post` improves the path of any planner after the search. The time it takes is counted apart.

| Value      | What it does                                                                           |
| :--------- | :------------------------------------------------------------------------------------- |
| `shortcut` | Leaves out corners from which one can see past the next one.                           |
| `midpoint` | Also cuts the corners that remain, at the middle of their sides, a quarter, and so on. |
| `bisect`   | Goes on in both directions until the cut is as wide as `epsilon` allows.               |
| `contact`  | Pulls the path tight, as Contact Rewiring does.                                        |

`post_mode` is `once`, `repeat` until nothing gets shorter, or `fine` to repeat also after every new corner.
