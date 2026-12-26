# Measuring

What a comparison in rrtisan says, how it is made, and results on the example maps.

- [The rules](#the-rules)
- [The numbers](#the-numbers)
- [The charts](#the-charts)
- [Results](#results)
- [Maps of two papers](#maps-of-two-papers)
- [The search radius](#the-search-radius)
- [What the results do not say](#what-the-results-do-not-say)

## The rules

- All planners have the same map, the same exact collision checks and the same data structures.
- Every run has one thread. Several runs can go on at the same time.
- Seeds follow each other, and the same seeds go to every planner. Planners without random numbers run once.
- No record of the search is kept while it is timed.
- A path counts only if [the check](architecture.md#the-check) has passed it.
- Where the time is limited, the result depends on the machine. Where only the samples are limited, it is the same
  everywhere.

## The numbers

| Column | Meaning |
| :--- | :--- |
| solved | Runs with a path that passed the check, of all runs. |
| cost | Median over the solved runs: [length, or action where obstacles move](planners.md#what-they-look-for). |
| quarter, three q. | A quarter of the solved runs cost no more than the first, three quarters no more than the second. |
| first ms | Median time to the first path, over the runs that found one. |
| time ms | Median time of the whole run, with the improvement of the path. |
| checks | Median number of lines and points that were tested against the obstacles. |

## The charts

| Chart | Question |
| :--- | :--- |
| Every run as a mark, by planner | How good are the runs, and how much do they differ? |
| Time and cost | What does a better path cost? |
| Cost over time or samples | How does a path get better? The median, with the middle half as a band. The curve begins where half of the runs have a path. |
| Share of runs with a path | How likely is a planner to have a path after a given time? |
| Who beats whom | On how many of the same seeds does one planner find the better path? A draw counts half, and a seed on which neither has a path does not count. |

Each chart can be saved as SVG, the table goes to the clipboard for LaTeX or Markdown, and all runs are saved as CSV,
JSON or a log for OMPL's statistics.

## Results

50 seeds, 200 ms for each run on one thread, eight runs at a time, on a Ryzen 9 9950X. Every planner has its default
settings. Each cell has the median cost, and the median time to the first path in milliseconds.

```bash
rrtisan bench clutter maze forest city low-altitude-traffic lanes drifting-clutter \
  -r 50 -j 8 --time-ms 200 --all-samples --samples 20000000
```

**Nothing moves.** The cost is the length.

| | Clutter (2D) | Maze (2D) | Forest (3D) |
|:---|---:|---:|---:|
| RRT | 1,133.1 / 0.056 | 1,539.7 / 0.103 | 207.0 / 0.082 |
| RRT-Connect | 1,021.7 / 0.023 | 1,497.6 / 0.119 | 178.1 / 0.031 |
| Triangular RRT | 1,007.0 / 0.070 | 1,342.5 / 0.126 | 163.5 / 0.142 |
| Triangular RRT-Connect | 926.3 / 0.030 | 1,271.0 / 0.133 | 155.5 / 0.052 |
| RRT\* | 897.0 / 0.080 | 1,198.7 / 0.178 | 152.5 / 0.129 |
| RRT\*-Connect | 897.4 / 0.030 | 1,201.9 / 0.210 | 152.7 / 0.042 |
| Quick-RRT\* | 896.0 / 0.104 | 1,197.4 / 0.190 | 149.0 / 0.204 |
| Quick-RRT\*-Connect | 896.4 / 0.035 | 1,200.8 / 0.259 | 149.1 / 0.062 |
| Informed RRT\* | 895.5 / 0.074 | 1,198.3 / 0.163 | 148.9 / 0.162 |
| BIT\* | 895.8 / 0.091 | 1,197.0 / 0.102 | 149.3 / 0.128 |
| A\* | 962.8 / 0.283 | 1,258.9 / 0.245 | 153.9 / 0.880 |
| Theta\* | 904.4 / 0.243 | 1,206.3 / 0.216 | 149.6 / 0.885 |
| Visibility Graph | **894.9** / 0.327 | **1,192.5** / 0.060 | |
| Taut-RRT\* | **894.9** / 0.418 | **1,192.5** / 1.453 | **148.5** / 2.139 |

**Obstacles move.** The cost is the action.

| | City crossing (3D) | Low-altitude traffic (3D) | Eight lanes (2D) | Drifting clutter (2D) |
|:---|---:|---:|---:|---:|
| RRT | 3,911.8 / 1.715 | 1,022.8 / 0.450 | 4,019.5 / 0.558 | 72,024.2 / 0.489 |
| RRT-Connect | 3,553.8 / 0.084 | 830.7 / 0.021 | 3,695.9 / 0.113 | 64,356.6 / 0.062 |
| Triangular RRT | 3,061.6 / 2.119 | 663.1 / 0.501 | 3,048.4 / 0.660 | 54,202.3 / 0.539 |
| Triangular RRT-Connect | 2,828.4 / 0.135 | 554.8 / 0.026 | 2,730.4 / 0.144 | 46,533.2 / 0.080 |
| RRT\* | 2,955.8 / 4.536 | 552.5 / 0.869 | 2,532.5 / 1.351 | 44,118.7 / 1.097 |
| RRT\*-Connect | 2,885.7 / 0.144 | 546.5 / 0.029 | 2,541.3 / 0.162 | 44,031.9 / 0.117 |
| Quick-RRT\* | 2,828.4 / 3.190 | 538.2 / 0.729 | 2,499.9 / 1.250 | 43,744.0 / 0.920 |
| Quick-RRT\*-Connect | 2,802.1 / 0.130 | 529.4 / 0.031 | 2,504.0 / 0.163 | 43,895.8 / 0.117 |
| Informed RRT\* | 2,767.8 / 4.476 | 490.5 / 0.887 | 2,467.8 / 1.607 | 42,224.5 / 1.043 |
| BIT\* | 2,757.5 / 0.344 | 487.3 / 0.054 | 2,464.8 / 0.421 | 42,238.1 / 0.438 |
| ST-RRT\* | 4,102.9 / 0.051 | 1,045.8 / 0.027 | 4,911.1 / 0.110 | 89,305.1 / 0.070 |
| SIPP | 3,554.3 / 1.200 | 626.4 / 0.811 | 3,328.3 / 4.300 | 55,440.7 / 0.930 |
| Taut-RRT\* | **2,670.0** / 1.404 | **471.2** / 0.837 | **2,405.3** / 1.935 | **40,728.5** / 1.306 |

Every planner solved all its runs.

Taut-RRT\* ends at the same cost with every one of the 50 seeds on six of the maps. In the forest 49 end at 148.515
and one within a hundredth of a percent of it. On the two flat maps without motion the cost is that of the visibility
graph, which is the best there is. The planners with two trees have a path sooner.

The number of samples matters here too. On the city map 28 of the 50 seeds end at 2,670.0 with 5000 samples, 47 with
100,000 and all with 400,000. Seed 1, which the pages start with, is one of the last: it shows 2,673.9 until then.

## Maps of two papers

The same for [the ten maps of two papers](maps.md#maps-of-two-papers), flat and in 3D: the median length of 50 seeds
after 200 ms. The first paper introduced the triangular RRT-Connect.

```bash
rrtisan bench spiral spiral-3d -r 50 -j 8 --time-ms 200 --all-samples --samples 20000000
```

**Flat, as in the papers**, in pixels.

| | RRT | RRT-Connect | Tri. RRT | Tri. RRT-Connect | RRT\* | Informed RRT\* | BIT\* | Taut-RRT\* |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Winding pass | 1,277.0 | 1,279.5 | 1,199.5 | 1,174.9 | 1,120.8 | 1,121.0 | 1,121.7 | **1,116.8** |
| Box trap | 568.9 | 545.5 | 479.1 | 451.4 | 437.4 | 436.1 | 436.2 | **435.5** |
| Hooked walls | 1,928.9 | 1,768.4 | 1,511.3 | 1,414.7 | 1,190.3 | 1,191.3 | 1,197.6 | **1,172.1** |
| Scattered rocks | 655.0 | 549.0 | 505.0 | 490.9 | 490.7 | **490.0** | 490.2 | **490.0** |
| Cobblestones | 518.5 | 440.6 | 485.3 | 403.4 | 379.1 | 377.6 | 377.8 | **377.1** |
| Rubble | 807.1 | 623.2 | 695.8 | 588.4 | 577.8 | 576.2 | 576.4 | **575.8** |
| Narrow slit | 860.5 | 570.2 | 737.7 | 484.5 | 482.1 | 481.3 | 481.3 | **481.0** |
| Spiral | 1,582.7 | 1,507.4 | 1,353.8 | 1,305.9 | 1,235.6 | 1,235.4 | 1,236.2 | **1,225.1** |
| Rooms | 953.0 | 945.5 | 792.5 | 768.8 | 718.0 | 717.5 | 717.5 | **714.2** |
| Round columns | 568.9 | 553.6 | 506.7 | 489.8 | 471.1 | 470.4 | 470.6 | **470.0** |

**In 3D**, in meters.

| | RRT | RRT-Connect | Tri. RRT | Tri. RRT-Connect | RRT\* | Informed RRT\* | BIT\* | Taut-RRT\* |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Winding pass | 266.1 | 252.3 | 210.3 | 196.3 | 176.6 | 176.3 | 175.4 | **173.8** |
| Box trap | 145.5 | 127.5 | 102.7 | 92.2 | 87.6 | 84.7 | 84.7 | **84.0** |
| Hooked walls | 350.9 | 255.5 | 254.7 | 180.3 | 168.9 | 168.8 | 167.1 | **162.4** |
| Scattered rocks | 139.1 | 116.6 | 102.5 | 99.7 | 101.4 | 99.0 | 99.5 | **98.9** |
| Cobblestones | 122.8 | 105.4 | 110.1 | 91.6 | 78.4 | 75.1 | 75.2 | **74.4** |
| Rubble | 174.7 | 155.1 | 138.3 | 119.1 | 119.9 | 117.1 | 117.2 | **116.3** |
| Narrow slit | 187.2 | 185.0 | 144.9 | 125.8 | 116.3 | 99.6 | 99.0 | **97.6** |
| Spiral | 466.1 | 338.1 | 331.5 | 268.5 | 210.3 | 210.6 | **205.2** | 241.8 |
| Rooms | 213.1 | 189.7 | 168.7 | 155.8 | 93.3 | 90.5 | 90.5 | **89.6** |
| Round columns | 130.3 | 116.4 | 107.2 | 101.7 | 97.0 | 95.3 | 95.4 | **94.5** |

Every planner solved all its runs. On the flat maps Taut-RRT\* ends at the length of the visibility graph with
every seed, which is the shortest there is. In 3D its median is the shortest on nine maps, and on seven of them at least
three quarters of the seeds end at the same path.

**On the spiral in 3D it loses.** Two corridors lead out from under the bars. The shorter way takes the narrow one, which
its short restarts seldom find; they find the wide one and pull that path tight, to 241.8 m. BIT\* and RRT\* sample on
until they have the narrow one too. Pulled tight afterwards, their paths are the best of all:

```bash
rrtisan bench spiral-3d -p bit-star -r 50 -j 8 --time-ms 200 --all-samples --samples 20000000 --post contact
```

This gives 196.2 m on the spiral, and 172.1 m on the winding pass, where Taut-RRT\* alone has 173.8 m.

## The search radius

RRT\* and its relatives rewire within a radius whose published bound was proven for lengths. Where obstacles move, the
cost is the action, and nobody has proven a bound for it. Each cell says how many percent the median of 50 seeds after
200 ms lies above the cost of Taut-RRT\*, with 1.1 times the published bound, and with 1.5, 2 and 3 times as much.
The upper limit `reach` grows with it.

| | City crossing | Low-altitude traffic | Eight lanes | Drifting clutter |
| :--- | ---: | ---: | ---: | ---: |
| RRT\* | 23.7 / 13.8 / 10.9 / 9.3 | 36.2 / 22.0 / 18.9 / 17.4 | 15.4 / 7.3 / 5.3 / 4.3 | 17.3 / 9.7 / 7.6 / 7.7 |
| RRT\*-Connect | 15.8 / 10.3 / 8.1 / 6.7 | 28.9 / 19.5 / 16.2 / 15.9 | 12.6 / 6.7 / 5.3 / 4.7 | 15.4 / 9.8 / 8.0 / 8.7 |
| Informed RRT\* | 11.6 / 4.7 / 3.9 / 3.8 | 4.7 / 4.1 / 4.2 / 4.4 | 4.3 / 2.4 / 2.4 / 2.5 | 4.7 / 3.3 / 3.6 / 4.3 |
| BIT\* | 7.7 / 4.2 / 3.4 / 3.1 | 8.1 / 4.6 / 3.6 / 3.4 | 5.6 / 2.9 / 2.3 / 2.2 | 6.8 / 4.0 / 3.7 / 3.6 |
| Quick-RRT\* | 6.4 / 6.4 / 7.5 / 8.7 | 14.3 / 15.3 / 17.7 / 18.6 | 4.0 / 3.8 / 4.2 / 4.9 | 6.7 / 7.2 / 8.1 / 9.6 |
| Quick-RRT\*-Connect | 5.0 / 5.5 / 5.7 / 6.1 | 13.0 / 14.8 / 16.1 / 18.2 | 3.9 / 4.2 / 4.7 / 5.8 | 7.5 / 7.4 / 8.7 / 9.6 |

Twice as much is close to the best for the first four, with 2000 to 20,000 samples and with 20 ms to 1 s as well, so it
is what they have by default on such maps. The two kinds of Quick-RRT\* look at the ancestors of a neighbor too, which
reaches as far with fewer checks, and keep the narrow one. No radius closes the gap to Taut-RRT\*.

The last number of RRT\* on Eight lanes, with three times the bound:

```bash
rrtisan bench lanes -p rrt-star -r 50 --time-ms 200 --all-samples --samples 20000000 --set gamma=390 --set reach=72
```

## What the results do not say

- They describe the implementations in rrtisan, with settings that suit many maps. Tuned for one map, each planner can do
  better, and other implementations have other times.
- Twenty-eight maps are few, and all but the ten flat ones of the papers were made for this program. `rrtisan map random`
  makes as many as you like.
- ST-RRT\* and SIPP look for the earliest arrival. The action is not what they lower.
- After 200 ms the planners that improve with time are still improving. With more time the differences shrink on flat
  maps.
- A lower cost is not a better flight in every wind. [Flight](flight.md#what-is-measured) measures that.
