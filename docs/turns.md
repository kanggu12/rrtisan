# Turns

A path with sharp corners is the shortest one, and only a vehicle that turns on the spot can follow it. A car, a wing or a
drone that keeps its speed needs room. With **In arcs** on the page **Plan**, or `--set turn=true`, every corner of a path
is an arc that the vehicle can fly, and the planners look for the best path of that kind.

<img alt="The same maze twice. At the left the path has a sharp corner at each wall that it passes. At the right it swings around the same walls in arcs, and stays farther away from them." src="assets/turns-dark.webp" width="100%">

- [What an arc is](#what-an-arc-is)
- [How the planners heed it](#how-the-planners-heed-it)
- [ApexRRT\* with arcs](#apexrrt-with-arcs)
- [What it brings in flight](#what-it-brings-in-flight)
- [Results](#results)
- [Limits](#limits)

```console
$ rrtisan run maze -p apex-rrt-star --all-samples --set turn=true
planner     ApexRRT*
length      1209.5302
bound       888.8800
clearance   3.0761
turns       in arcs with a radius of 100 or more
check       passed
time        23.992 ms, first path after 9.835 ms
effort      5000 samples, 1433 nodes, 24404 collision checks
note        5 rounds, 1 path pulled tight
run         571c70a664bdc6b1
```

## What an arc is

| Map | An arc | Setting | Without it |
| :--- | :--- | :--- | :--- |
| Nothing moves | Part of a circle with this radius. | `turn_radius` | the radius at top speed, speed² / acceleration |
| Obstacles move | The velocity changes evenly from that of one side to that of the next, at this acceleration. | `turn_accel` | the acceleration of the vehicle |

- A corner that turns by the angle θ needs ρ tan(θ/2) of each of its two sides, with ρ for the radius. Where obstacles
  move, a corner at which the velocity changes by Δv needs half of |Δv| / a of the time of each side. Two arcs on one side
  must have room beside each other, so a path can have corners that are too close for its vehicle.
- An arc cuts its corner. The path is shorter by 2ρ tan(θ/2) − ρθ there, and its action is lower by |Δv|³ / (12a).
  `cost`, `length` and `action` count the arcs as they are flown.
- An arc is tested against the obstacles as the curve that it is, not as a chain of short lines. So is it in the
  [check](api.md#what-an-answer-has) after the run, which does this by a method of its own.

A run with arcs has `path` with the corners, as always, and `curve` with points along the way that is flown. `turn` says how
sharp the arcs are.

## How the planners heed it

With arcs it matters from where one comes to a place, because the arc there needs room on both sides. The planners do what
their method allows:

- **RRT, RRT-Connect and the triangular ones** take a branch only if the vehicle can turn into it. An arc may use half of
  each side, so that whatever grows from there later has room too.
- **RRT\* and its relatives, BIT\* and ST-RRT\*** also look for a parent from which the new node can be flown to, and
  rewire a node only if everything below it can still be flown. Their promise to come to the best path is one for corners
  that are points. With arcs a tree keeps one way to each node, and the best path may come there from another side.
- **ApexRRT\*** plans with the arcs from the beginning, see below.
- **A\*, Theta\*, SIPP and the Visibility Graph** have no arcs. They say so, and the pages do not offer them.

[Improving a finished path](planners.md#improving-a-finished-path) keeps the arcs as well: `shortcut`, `midpoint` and `bisect`
take a step only if the vehicle can still turn, and `contact` gives the best arcs to a path.

## ApexRRT\* with arcs

A tight path touches an obstacle with its corner. With arcs it touches with the middle of the arc, and the corner lies farther
out. The [law at a contact](apex-rrt-star.md#the-law-at-a-contact) stays the same there: what the corner gains by moving
along the edge is lost again by the arc, to the last digit. So the planner uses the same parts as without arcs:

1. **The ways** come from weaving and from restarts, tight and with sharp corners. Such a path costs more than the same way
   with arcs only by what the arcs cut off. A way whose sharp path already costs more than the best path with arcs is left
   out.
2. **The arcs** are set for all corners at once, by a sequence of quadratic problems whose variables are the corners. The
   conditions are that the curve passes outside of the edges that it touches, that two arcs have room beside each other,
   and that no part is faster than the vehicle. If the curve runs into something else, that becomes a condition too. Two
   corners that are too close become one. Where this does not work at once, the arcs begin small and grow.
3. **Ways that only exist with arcs.** A tight path may lead through gaps that are too narrow to turn in. So half of the
   restarts heed the turns while their trees grow, and the graph does not search from node to node but from line to line:
   how one arrives is part of where one is. Its lines are longer than those of other graphs, because an arc needs a side to
   be on: with n samples they shrink like (log n / n)^(1/(2d − 1)) in d dimensions, and not like (log n / n)^(1/d). So
   with ever more samples it finds a way with arcs wherever there is one with some room to spare. Paths of both kinds are
   then made better step by step without ever leaving what can be flown.
4. **Long ways.** The work of the second step grows with the cube of the number of corners. A path with more than sixty is
   done in pieces of sixteen at most, and then again in pieces that lie across the places where those were cut. A corridor
   with forty pillars, which has 80 corners, takes 40 ms so, and its path costs 0.03 % more than the one with sharp corners.

There is no [proof](apex-rrt-star.md#the-proof) for paths with arcs.

## What it brings in flight

The simulated vehicle has mass, so without arcs it has to round the corners by itself: it slows down before them, or misses
them. With arcs it passes the obstacles at a greater distance on all of these maps, and stays closer to its path on four of
the five. The best path of ApexRRT\* on each, sharp and with arcs:

| Map | Costs more by | Farthest off the path | Closest to an obstacle | Time of the flight |
| :--- | ---: | ---: | ---: | ---: |
| City crossing | 0.3 % | 1.61 → 0.36 m | 0.60 → 0.95 m | 12 s, given by the map |
| Winding pass in 3D | 2.4 % | 0.22 → 0.11 m | 0.19 → 0.37 m | 20.2 → 17.7 s |
| Hooks in 3D | 1.1 % | 0.12 → 0.12 m | 0.28 → 0.35 m | 20.2 → 15.7 s |
| Trap | 1.0 % | 1.09 → 0.38 | touches → 0.02 | 5.3 → 5.8 s |
| Slit | 0.1 % | 1.31 → 0.52 | touches → 0.06 | 5.2 → 5.1 s |

In the last two maps the vehicle is a point without any margin, and a sharp path runs along the walls themselves. `rrtisan run
city -p apex-rrt-star --all-samples --samples 20000 --set turn=true --fly` shows the first row.

## Results

Every planner has 50 ms and thirty seeds. The turns are the usual ones, as sharp as the vehicle can fly at its top speed.
The numbers say how far the median path lies above the best path with sharp corners, which no path with arcs can reach. In
brackets is how many of the thirty runs found a path, where not all did.

| Map | ApexRRT\* | BIT\* | Quick-RRT\*-Connect | Informed RRT\* | RRT\* |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Clutter | **0.07 %** | 0.31 % | 0.32 % | 0.16 % | 1.19 % |
| Maze | **1.43 %** | 3.72 % (17) | 2.35 % | 3.61 % (11) | 3.43 % (10) |
| Trap | **1.00 %** | 3.93 % (22) | 1.61 % | 2.30 % (3) | 2.82 % (3) |
| City crossing | **0.32 %** | 4.89 % | 5.03 % | 6.76 % | 14.00 % |
| Eight lanes | **0.14 %** | 3.28 % | 5.20 % | 3.69 % | 7.51 % |
| Low-altitude traffic | **0.11 %** | 4.46 % | 16.24 % | 6.12 % | 23.01 % |
| Drifting clutter | **1.19 %** | 5.04 % | 9.74 % | 6.01 % | 11.12 % |
| Hooks in 3D | **1.12 %** (20) | 10.65 % (26) | 8.26 % (18) | (0) | (0) |
| Winding pass in 3D | **2.59 %** (25) | 7.97 % | 9.43 % (27) | 20.64 % (4) | 20.75 % (4) |
| Rubble in 3D | **0.55 %** | 1.32 % | 1.35 % | 2.67 % (29) | 10.42 % (29) |
| Slit in 3D | **16.20 %** | 17.68 % | 24.49 % | 59.03 % (28) | 45.20 % (28) |

```bash
rrtisan bench maze -p apex-rrt-star,bit-star,quick-rrt-star-connect,informed-rrt-star,rrt-star \
  -r 30 -j 2 --time-ms 50 --all-samples --samples 10000000 --set turn=true
```

- ApexRRT\* has the best path of every map here. On the hooks and the winding pass BIT\* finds a path in more of its runs,
  so where any path will do it is the safer choice there.
- The slit in 3D shows what a wide turn takes away: the short way through the slit has no room for it.
- With arcs a run of ApexRRT\* takes a few times as long as without them. A thousand samples are done in 2 to 60 ms on most
  maps.

## Limits

- The path may begin and end in any direction. A heading at the start or the goal is not a setting.
- Where nothing moves the radius is the same everywhere, also where the vehicle is slow. The curvature jumps where an arc
  begins, and the vehicle needs a moment to follow that.
- A run that finds no path with arcs does not say that there is none. It may lie in a gap that is hard to hit, and more
  samples help. On five flat maps of the papers, the spiral, the rooms, the cobblestones, the hooks and the winding pass, the
  turn at top speed is wider than the gaps, and no planner finds a path there. With a smaller radius they do.
- [Replanning in flight](flight.md#replanning) and the [studies](studies.md) take corners as points.
