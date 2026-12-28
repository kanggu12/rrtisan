# Planners

All planners run on the same engine: the same map, the same exact collision checks, the same random numbers and the same
clock. `rrtisan planners` prints this list with the settings of each.

- [What they look for](#what-they-look-for)
- [Trees](#trees)
- [Trees in space-time](#trees-in-space-time)
- [Graphs and grids](#graphs-and-grids)
- [ApexRRT\*](#apexrrt)
- [Settings](#settings)
- [Improving a finished path](#improving-a-finished-path)
- [References](#references)

## What they look for

On a map where nothing moves, the cost of a path is its length.

On a map with moving obstacles a path has a time at every point, from 0 at the start to the duration of the map at the
goal, and its cost is the action, ½ ∫ |velocity|² dt. It is lowest for a straight way at constant speed, and grows with
detours and with changes of speed. No part of the path may be faster than the top speed of the vehicle.

The **bound** is the cost of the straight way without obstacles. No path of the map can cost less, and the pages show
how far above it a path is.

ST-RRT\* and SIPP are made to arrive as early as possible, which is another aim. They are held to the same cost here, so
their numbers say what an early arrival costs in action, and nothing about how early they arrive.

## Trees

| Planner | Works on | How | Source |
| :--- | :--- | :--- | :--- |
| RRT | 2D, 3D, moving | Grows a tree from the start toward random samples. | LaValle 1998 |
| RRT-Connect | 2D, 3D, moving | Grows two trees, from start and goal, that run toward each other. | Kuffner and LaValle 2000 |
| Triangular RRT | 2D, 3D, moving | Hangs a new node from the farthest ancestor it can see. | after Kang et al. 2021 |
| Triangular RRT-Connect | 2D, 3D, moving | The same with two trees. | Kang et al. 2021 |
| RRT\* | 2D, 3D, moving | Picks the best parent nearby and rewires the neighbors of a new node. | Karaman and Frazzoli 2011 |
| RRT\*-Connect | 2D, 3D, moving | Two RRT\* trees that run toward each other. | Klemm et al. 2015 |
| Quick-RRT\* | 2D, 3D, moving | RRT\* that also tries the ancestors of the neighbors as parents. | Jeong, Lee and Kim 2019 |
| Quick-RRT\*-Connect | 2D, 3D, moving | The same with two trees. | Jeong, Lee and Kim 2019; Klemm et al. 2015 |
| Informed RRT\* | 2D, 3D, moving | RRT\* that samples only where a better path can pass. | Gammell et al. 2014 |
| RRTX | 2D, 3D, moving | Hangs a graph from the goal, and repairs it where obstacles change instead of building it again. | Otte and Frazzoli 2016 |
| BIT\* | 2D, 3D, moving | Draws samples in batches and checks their lines in the order of the cost they promise. | Gammell et al. 2015 |

Most of these were published for spaces without time. Here a node is an event, a place with a time, and a line is
allowed if it goes forward in time, keeps the top speed and stays clear of the obstacles where they are at that moment.
The nearest node is found in a k-d tree over place and time, in which one second counts as a fifth of the way that the
vehicle makes in it at top speed, or at three times the speed of the straight way if that is less. The setting `pace`
changes that.

RRTX was made for obstacles that change while the vehicle is on its way. In [a flight with changes of
course](flight.md#replanning) it keeps its graph from cycle to cycle: the lines that a change blocks lose what hangs from
them, those that it opens come back, and only the nodes for which the news matters hear of it. On a map that stays as it is
it works much like RRT\*. `--set informed=true` lets it draw only samples that can shorten the best path, which helps it a
lot where obstacles move.

## Trees in space-time

| Planner | Works on | How | Source |
| :--- | :--- | :--- | :--- |
| ST-RRT\* | moving | Two trees in space-time that look for the earliest arrival. | Grothe et al. 2022 |
| SI-RRT | moving | RRT-Connect over the periods in which places stay free, from one after the other. | Kerimov et al. 2024 |

A node of SI-RRT is a place with a period in which nothing passes over it, so it stands for all moments of that period at
once. The vehicle flies at one speed and waits where it has to. The published planner ends with its first path. Here it
begins again with new trees as long as samples and time are left, each time at another speed, since a slower flight costs
less action, and the best path of all counts. `speed` holds it to one speed.

## Graphs and grids

| Planner | Works on | How | Source |
| :--- | :--- | :--- | :--- |
| Visibility Graph | 2D | Searches the lines between corners that see each other. The shortest path of a flat map. | Lozano-Pérez and Wesley 1979 |
| A\* | 2D, 3D | Searches a grid with straight and diagonal steps. | Hart et al. 1968 |
| Theta\* | 2D, 3D | A\* whose nodes hang from any ancestor in sight. | Nash et al. 2007 |
| SIPP | moving | A\* over the periods in which the cells of a grid stay free. | Phillips and Likhachev 2011 |

These have no random numbers: one run is enough.

## ApexRRT\*

| Planner | Works on | How | Source |
| :--- | :--- | :--- | :--- |
| ApexRRT\* | 2D, 3D, moving | Weaves paths that bend exactly where they touch, and pulls those of RRT-Connect and of a growing graph tight. | Kang 2026, introduced here |

It has [a page of its own](apex-rrt-star.md).

## Settings

What is left empty is chosen from the map, and the pages show the chosen value in gray. On the command line `--set
NAME=VALUE` takes any of these, and refuses one that none of the chosen planners uses. `rrtisan planners` lists which
planner uses which.

| Name | Meaning | Without it |
| :--- | :--- | :--- |
| `seed` | Start of the random numbers. | 1 |
| `samples` | The search ends after this many samples. | 5000; on the command line and for agents 20,000,000 with a limit of time, so that this one ends it |
| `time_ms` | The search ends after this time. | no limit |
| `stop_at_goal` | Ends at the first path. | yes; `--all-samples` turns it off |
| `step` | Greatest length of a new branch. | 5 % of the longer side of the map |
| `gamma` | Factor of the search radius γ (log n / n)^(1/d). | 1.1 times the published bound; twice that for five planners where obstacles move, see below |
| `reach` | Upper limit of that radius. | twice `step`; four times for the same planners |
| `unlimited` | Branches reach all the way to their sample, and every node counts as a neighbor. `step`, `gamma` and `reach` then have no effect. | no |
| `mutual` | After every new node the neighbors also try each other as parents, in RRT\* and its relatives. Paths get shorter and collision checks more. | no |
| `depth` | Generations of ancestors that Quick-RRT\* tries; 0 tries all. | 1 |
| `goal_bias` | Share of samples that are the goal itself. | 0.05 |
| `pace` | Length that counts as much as one second when a planner looks for the events nearby. On the pages it is called **1 s counts as**. | a fifth of the way at top speed, or at three times the speed of the straight way if that is less |
| `skip_blocked` | Draws again if a sample falls into an obstacle. | no |
| `informed` | Draws only samples that can shorten the best path. | no; always on in Informed RRT\*, BIT\* and ApexRRT\* |
| `per_batch` | Samples per batch of BIT\*. | 100 |
| `cell` | Size of a cell for A\*, Theta\* and SIPP. | an 80th of the longer side, in space a 40th |
| `speed` | Speed of the vehicle on the grid of SIPP and in the trees of SI-RRT. | enough for a detour of a third of the way; from the second pair of trees on SI-RRT draws it |
| `batch` | Restarts of ApexRRT\* in one round, at most, and twice as many where the vehicle needs room to turn. | 4 |
| `weave` | Share of its work that goes into [weaving](apex-rrt-star.md#the-planner-around-it), as long as that brings more than the rest. | 0.8 |
| `guess` | Share of the tries at weaving in which [the network](apex-rrt-star.md#which-way-first) says which way comes first. | 0.5 |
| `graph` | Share of the rest that goes into [a graph beside the restarts](apex-rrt-star.md#the-planner-around-it), as long as that brings less. | 0.1 |
| `gpu` | With a limit of time, [graphs on an NVIDIA graphics card](apex-rrt-star.md#on-a-graphics-card) beside the searches of ApexRRT\*, if there is one, the map has 300 convex parts or more, and the vehicle turns on the spot. | yes |
| `edges` | Share of the restarts that sample beside the edges at which a better path can bend. | 0.5 |
| `prove` | Then searches for a proof that no better path exists. | no |
| `threads` | Threads for one run; 0 takes all. With a limit of time ApexRRT\* makes [one search on each](apex-rrt-star.md#the-planner-around-it), up to 16. Otherwise the path does not depend on it. | 0; 1 in comparisons |
| `turn` | Every corner of a path is [an arc that the vehicle can fly](turns.md). The visibility graph, A\*, Theta\* and SIPP have none and refuse. | no |
| `turn_radius` | With `turn`, where nothing moves: the least radius of an arc. | that of the vehicle at top speed, speed² / acceleration |
| `turn_accel` | With `turn`, where obstacles move: the greatest acceleration in an arc. | that of the vehicle |
| `epsilon` | `midpoint` and `bisect` below stop when the triangle at a corner is lower than this. | a third of `step` |
| `post`, `post_mode` | [The improvement of a finished path](#improving-a-finished-path). | `none`, `repeat` |

In the radius, n is the number of nodes and d the number of dimensions, with time as one of them where obstacles move.
The bound is that of Karaman and Frazzoli for RRT\* and that of Gammell et al. for BIT\*, which counts only the part of
the map in which a better path can pass.

- Solovey et al. (2020) found a gap in the proof of 2011 and show that the exponent should be 1/(d + 1); rrtisan keeps
  the published 1/d.
- Both bounds were proven for the length of a path in a space without time. For the action among moving obstacles
  nothing is proven of them, and there RRT\*, RRT\*-Connect, Informed RRT\*, BIT\* and RRTX find much better paths with twice
  the radius, so that is what they have. Quick-RRT\* looks at ancestors as well and gains nothing from it.
  [Measuring](measuring.md#the-search-radius) has the numbers.

### Where the pages differ

The table has what the commands and the [API](api.md) do without being told. The pages are for looking on, so three of
their defaults are others:

| | Pages | Commands and API |
| :--- | :--- | :--- |
| After the first path | The search goes on, so that one sees the path get better. | It ends, unless `--all-samples` is given. |
| `samples` in a comparison | 2000: with thirty seeds and several planners the result is there at once. | 5000 |
| Seeds in a comparison | 30 | 50 |

`rrtisan bench MAP -r 30 --samples 2000 --all-samples` repeats a comparison of the pages, for the same planners.

## Improving a finished path

`post` improves the path of any planner after the search. The time it takes is counted apart.

| Value | What it does |
| :--- | :--- |
| `shortcut` | Leaves out corners from which one can see past the next one (Kang and Jung 2021). |
| `midpoint` | Also cuts the corners that remain, at the middle of their sides, a quarter, and so on (Kang, Choi and Jung 2021). |
| `bisect` | Goes on in both directions until the cut is as wide as `epsilon` allows (Kang, Kang and Jung 2021). |
| `contact` | Pulls the path tight, as ApexRRT\* does. |

`post_mode` is `repeat` until nothing gets shorter, which is the usual one, `once`, or `fine` to repeat also after every
new corner. For [a vehicle that needs room to turn](turns.md) all four of them keep the arcs. A path that was pulled tight once can still have a corner that a longer straight line goes past, so `repeat`
is worth it for `contact` too. The path of a planner from outside is improved like any other, and so is [one from a
file](commands.md#path).

## References

- Gammell, Srinivasa and Barfoot 2014. Informed RRT\*: optimal sampling-based path planning focused via direct sampling
  of an admissible ellipsoidal heuristic. IROS.
  [doi:10.1109/IROS.2014.6942976](https://doi.org/10.1109/IROS.2014.6942976)
- Gammell, Srinivasa and Barfoot 2015. Batch Informed Trees (BIT\*): sampling-based optimal planning via the
  heuristically guided search of implicit random geometric graphs. ICRA.
  [doi:10.1109/ICRA.2015.7139620](https://doi.org/10.1109/ICRA.2015.7139620)
- Grothe, Hartmann, Orthey and Toussaint 2022. ST-RRT\*: asymptotically-optimal bidirectional motion planning through
  space-time. ICRA. [doi:10.1109/ICRA46639.2022.9811814](https://doi.org/10.1109/ICRA46639.2022.9811814)
- Hart, Nilsson and Raphael 1968. A formal basis for the heuristic determination of minimum cost paths. IEEE
  Transactions on Systems Science and Cybernetics 4(2).
  [doi:10.1109/TSSC.1968.300136](https://doi.org/10.1109/TSSC.1968.300136)
- Jeong, Lee and Kim 2019. Quick-RRT\*: triangular inequality-based implementation of RRT\* with improved initial
  solution and convergence rate. Expert Systems with Applications 123.
  [doi:10.1016/j.eswa.2019.01.032](https://doi.org/10.1016/j.eswa.2019.01.032)
- Kang, Lim, Choi, Jang and Jung 2021. Improved RRT-Connect algorithm based on triangular inequality for robot path
  planning. Sensors 21(2), 333. [doi:10.3390/s21020333](https://doi.org/10.3390/s21020333)
- Kang, Choi and Jung 2021. A method of enhancing rapidly-exploring random tree robot path planning using midpoint
  interpolation. Applied Sciences 11(18), 8483. [doi:10.3390/app11188483](https://doi.org/10.3390/app11188483)
- Kang, Kang and Jung 2021. A bidirectional interpolation method for post-processing in sampling-based robot path
  planning. Sensors 21(21), 7425. [doi:10.3390/s21217425](https://doi.org/10.3390/s21217425)
- Kang and Jung 2021. Post triangular rewiring method for shorter RRT robot path planning. International Journal of
  Fuzzy Logic and Intelligent Systems 21(3).
  [doi:10.5391/IJFIS.2021.21.3.213](https://doi.org/10.5391/IJFIS.2021.21.3.213)
- Kang 2026. ApexRRT\* and Interval Rewiring, introduced with rrtisan. [Their page](apex-rrt-star.md) has the
  method, the law at a contact and the proof.
- Karaman and Frazzoli 2011. Sampling-based algorithms for optimal motion planning. The International Journal of
  Robotics Research 30(7). [doi:10.1177/0278364911406761](https://doi.org/10.1177/0278364911406761)
- Kerimov, Onegin and Yakovlev 2024. Safe interval randomized path planning for manipulators.
  [arXiv:2412.19567](https://arxiv.org/abs/2412.19567)
- Klemm et al. 2015. RRT\*-Connect: faster, asymptotically optimal motion planning. ROBIO.
  [doi:10.1109/ROBIO.2015.7419012](https://doi.org/10.1109/ROBIO.2015.7419012)
- Kuffner and LaValle 2000. RRT-Connect: an efficient approach to single-query path planning. ICRA.
  [doi:10.1109/ROBOT.2000.844730](https://doi.org/10.1109/ROBOT.2000.844730)
- LaValle 1998. Rapidly-exploring random trees: a new tool for path planning. TR 98-11, Iowa State University.
- Lozano-Pérez and Wesley 1979. An algorithm for planning collision-free paths among polyhedral obstacles.
  Communications of the ACM 22(10). [doi:10.1145/359156.359164](https://doi.org/10.1145/359156.359164)
- Luby, Sinclair and Zuckerman 1993. Optimal speedup of Las Vegas algorithms. Information Processing Letters 47(4).
  [doi:10.1016/0020-0190(93)90029-9](https://doi.org/10.1016/0020-0190%2893%2990029-9)
- Nash, Daniel, Koenig and Felner 2007. Theta\*: any-angle path planning on grids. AAAI.
- Otte and Frazzoli 2016. RRTX: asymptotically optimal single-query sampling-based motion planning with quick
  replanning. International Journal of Robotics Research 35(7).
  [doi:10.1177/0278364915594679](https://doi.org/10.1177/0278364915594679)
- Phillips and Likhachev 2011. SIPP: safe interval path planning for dynamic environments. ICRA.
  [doi:10.1109/ICRA.2011.5980306](https://doi.org/10.1109/ICRA.2011.5980306)
- Solovey, Janson, Schmerling, Frazzoli and Pavone 2020. Revisiting the asymptotic optimality of RRT\*. ICRA.
  [doi:10.1109/ICRA40945.2020.9196553](https://doi.org/10.1109/ICRA40945.2020.9196553)
