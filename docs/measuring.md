# Measuring

What a comparison in rrtisan says, how it is made, and results on the example maps.

- [The rules](#the-rules)
- [The numbers](#the-numbers)
- [The charts](#the-charts)
- [Results](#results)
- [Maps of two papers](#maps-of-two-papers)
- [Among drones](#among-drones)
- [Against other programs](#against-other-programs)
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
| Every run as a mark under a hill, by planner | How good are the runs, and how much do they differ? The hill is high where many runs lie, the ring is the median, and the bar the middle half. |
| Time and cost | What does a better path cost? A dot for every run, and a ring at the medians. |
| Cost over time or samples | How does a path get better? The median of all runs at the same moments, with the middle half of ApexRRT\* as a band. Point at another planner for its band. The curve begins where half of the runs have a path. |
| Share of runs with a path | How likely is a planner to have a path after a given time? |
| Who beats whom | On how many of the same seeds does one planner find the better path? A draw counts half, and a seed on which neither has a path does not count. |

Each chart is copied or saved as a picture (PNG or SVG), or [put into a figure for a
paper](guide.md#figures-for-a-paper). The table goes to the clipboard for LaTeX or Markdown, and all runs are saved as
CSV, JSON or a log for OMPL's statistics.

## Results

50 seeds, 200 ms for each run on one thread, eight runs at a time, on a Ryzen 9 9950X. Every planner has its default
settings. Each cell has the median cost, and the median time to the first path in milliseconds.

```bash
rrtisan bench clutter maze forest city low-altitude-traffic air-corridor lanes drifting-clutter \
  -r 50 -j 8 --time-ms 200 --all-samples
```

**Nothing moves.** The cost is the length.

| | Clutter (2D) | Maze (2D) | Forest (3D) |
| :--- | ---: | ---: | ---: |
| RRT | 1,133.1 / 0.071 | 1,539.7 / 0.121 | 201.1 / 0.087 |
| RRT-Connect | 1,021.7 / 0.028 | 1,497.6 / 0.150 | 176.0 / 0.036 |
| Triangular RRT | 1,007.0 / 0.088 | 1,342.5 / 0.171 | 164.3 / 0.163 |
| Triangular RRT-Connect | 926.4 / 0.032 | 1,271.0 / 0.174 | 156.1 / 0.063 |
| RRT\* | 897.1 / 0.089 | 1,199.0 / 0.194 | 152.8 / 0.144 |
| RRT\*-Connect | 897.7 / 0.036 | 1,200.9 / 0.191 | 153.1 / 0.050 |
| Quick-RRT\* | 896.2 / 0.110 | 1,197.8 / 0.203 | 149.3 / 0.231 |
| Quick-RRT\*-Connect | 896.7 / 0.049 | 1,199.9 / 0.236 | 149.3 / 0.078 |
| Informed RRT\* | 895.6 / 0.100 | 1,198.5 / 0.159 | 148.8 / 0.147 |
| RRTX | 897.6 / 0.122 | 1,202.8 / 1.079 | 153.0 / 0.172 |
| BIT\* | 895.9 / 0.105 | 1,197.2 / 0.112 | 149.2 / 0.113 |
| A\* | 962.8 / 0.316 | 1,258.9 / 0.199 | 153.9 / 0.764 |
| Theta\* | 904.4 / 0.416 | 1,206.3 / 0.213 | 149.6 / 0.814 |
| Visibility Graph | **894.9** / 0.431 | **1,192.5** / 0.060 | |
| ApexRRT\* | **894.9** / 0.021 | **1,192.5** / 0.389 | **148.5** / 0.033 |

**Obstacles move.** The cost is the action.

| | City crossing (3D) | Low-altitude traffic (3D) | Air corridor (3D) | Eight lanes (2D) | Drifting clutter (2D) |
| :--- | ---: | ---: | ---: | ---: | ---: |
| RRT | 3,932.4 / 2.265 | 1,005.3 / 0.563 | 561.2 / 0.212 | 4,019.5 / 0.648 | 72,024.2 / 0.465 |
| RRT-Connect | 3,553.7 / 0.096 | 815.1 / 0.019 | 447.5 / 0.027 | 3,690.1 / 0.096 | 64,356.6 / 0.064 |
| Triangular RRT | 3,090.9 / 2.268 | 661.1 / 0.633 | 328.2 / 0.313 | 3,048.4 / 0.682 | 54,202.3 / 0.593 |
| Triangular RRT-Connect | 2,826.0 / 0.135 | 556.2 / 0.032 | 313.1 / 0.045 | 2,735.6 / 0.129 | 46,533.2 / 0.093 |
| RRT\* | 2,966.4 / 6.004 | 553.0 / 1.162 | 319.9 / 0.564 | 2,535.2 / 1.513 | 44,057.4 / 1.152 |
| RRT\*-Connect | 2,889.8 / 0.167 | 548.5 / 0.030 | 319.2 / 0.048 | 2,536.0 / 0.187 | 44,046.1 / 0.110 |
| Quick-RRT\* | 2,836.0 / 4.492 | 546.3 / 0.972 | 311.9 / 0.537 | 2,503.0 / 1.372 | 43,744.0 / 1.093 |
| Quick-RRT\*-Connect | 2,801.6 / 0.161 | 536.3 / 0.036 | 309.7 / 0.050 | 2,500.0 / 0.179 | 43,860.9 / 0.113 |
| Informed RRT\* | 2,780.4 / 5.396 | 490.5 / 1.182 | 304.3 / 0.660 | 2,467.1 / 1.647 | 42,215.1 / 1.150 |
| RRTX | 2,949.6 / 2.789 | 560.8 / 0.138 | 320.1 / 0.342 | 2,544.4 / 0.997 | 44,554.8 / 0.697 |
| BIT\* | 2,766.4 / 0.425 | 488.5 / 0.069 | 306.3 / 0.083 | 2,464.7 / 0.383 | 42,262.9 / 0.442 |
| ST-RRT\* | 4,106.5 / 0.055 | 1,047.1 / 0.028 | 732.8 / 0.028 | 4,911.0 / 0.112 | 89,308.4 / 0.071 |
| SI-RRT | 2,879.1 / 0.125 | 526.3 / 0.078 | 313.2 / 0.406 | 2,689.0 / 1.529 | 45,160.8 / 0.070 |
| SIPP | 3,554.3 / 1.971 | 626.4 / 0.772 | 416.7 / 2.391 | 3,328.3 / 5.660 | 55,440.7 / 0.508 |
| ApexRRT\* | **2,670.0** / 0.039 | **471.2** / 0.018 | **299.8** / 0.016 | **2,405.3** / 0.050 | **40,728.5** / 0.041 |

Every planner solved all its runs.

ApexRRT\* ends at the same cost with every one of the 50 seeds, on all eight maps. On the two flat maps without motion
that is the cost of the visibility graph, which is the best there is. In the forest, in the city and on the eight lanes
[the proof](apex-rrt-star.md#the-proof) says the same, and it takes about a second with 32 logical processors:

```bash
rrtisan run city -p apex-rrt-star --all-samples --samples 100000 --set prove=true
```

Its first path comes as soon as that of RRT-Connect where the way is open. Where it is hard to find it comes up to half a
millisecond later on the flat maps, and one or two milliseconds later in 3D.

### Time to the best path

On most maps 200 ms is more than it needs. This is the time until a run has the best path that anyone has found on the map,
within a millionth of its cost, for 50 seeds on each of the 39 example maps. Every one of the 1950 runs gets there.

| | Median | Nine in ten | All |
| :--- | ---: | ---: | ---: |
| The 28 maps without crossing drones | 0.7 ms | 5.3 ms | 79 ms |
| The five of them with moving obstacles | 1.1 ms | 3.9 ms | 13 ms |
| City crossing | 0.23 ms | 1.2 ms | 2.8 ms |
| Low-altitude traffic | 2.6 ms | 5.3 ms | 13 ms |
| Air corridor | 1.2 ms | 2.9 ms | 7.7 ms |
| Cobblestones in 3D, the slowest of the 28 | 20 ms | 36 ms | 79 ms |
| The eleven maps [among drones](#among-drones) | 53 ms | 220 ms | 1.2 s |
| Round columns among drones, the slowest of all | 280 ms | 830 ms | 1.2 s |

That is one thread for each run, as in every comparison here. With eight threads for one run, `--set threads=8`, the
slowest one takes 12 ms on the 28 maps and 0.23 s [among the drones](apex-rrt-star.md#the-planner-around-it).

`rrtisan bench` with `--json` writes when each run found a better path, and what it cost.

### Maps with thousands of obstacles

The example maps have 180 obstacles at most. These six are random ones with up to 5000, three flat ones without motion
and three cities in which one obstacle in five moves. Each cell has the median cost after 0.1 s and after 1 s, and
the median time to the first path, for 50 seeds on one thread each. A dash means that fewer than half of the runs had a
path.

| Flat, nothing moves | 1000 obstacles | 3000 | 5000 |
| :--- | ---: | ---: | ---: |
| ApexRRT\* | **889** / **886** / **0.9 ms** | **1,260** / **928** / **27 ms** | – / **1,346** / **170 ms** |
| BIT\* | **889** / 887 / 2.7 ms | 1,293 / 938 / 34 ms | – / 1,357 / 199 ms |
| Informed RRT\* | **889** / 887 / 3.9 ms | – / 954 / 677 ms | – / – / – |
| RRT\* | 896 / 890 / 3.5 ms | – / 970 / 703 ms | – / – / – |
| RRT-Connect | 1,109 / 1,109 / **0.9 ms** | – / 1,364 / 168 ms | – / – / – |
| Visibility Graph, the best there is | 886 | 916 | 1,073 |

| City, one in five moves | 1000 obstacles | 3000 | 5000 |
| :--- | ---: | ---: | ---: |
| ApexRRT\* | **3,059** / **3,038** / **0.8 ms** | **3,197** / **3,093** / **1.9 ms** | **3,388** / **3,272** / **3.3 ms** |
| BIT\* | 3,379 / 3,237 / 1.3 ms | 3,538 / 3,351 / 4.7 ms | 3,700 / 3,521 / 11 ms |
| Informed RRT\* | 3,417 / 3,246 / 20 ms | 3,626 / 3,360 / 64 ms | 3,766 / 3,518 / 57 ms |
| RRT\* | 3,553 / 3,406 / 18 ms | 3,733 / 3,483 / 68 ms | 3,890 / 3,654 / 53 ms |
| RRT-Connect | 4,288 / 4,218 / 2.7 ms | 4,370 / 4,257 / 6.5 ms | 4,459 / 4,379 / 9.9 ms |

- In the flat maps with 3000 and 5000 the obstacles are packed so closely that most branches of a tree end after a few
  steps. What a graph of samples has found stays, so the two planners with one are far ahead. Which of the two is ahead
  changes with the time: with 3000 obstacles BIT\* has 998 after 0.3 s and ApexRRT\* 1,076.
- The visibility graph takes 0.05 s, 1.6 s and 7.8 s for the three flat maps, and has the best path then. It is the one to
  take there, but it knows neither motion nor space.
- In the city most samples of ApexRRT\* have [a time that fits an even speed](apex-rrt-star.md#where-a-better-path-can-be),
  and its first path is the earliest of all.
- With 1000 obstacles about a third of the runs have the best path that anyone has found on that map after a second, and
  most others lie 4 to 5 % above it. So the median there is a matter of a few runs, and the next table has more of them.

Such cities and flat maps on which three obstacles in ten move, three of each size with the seeds 1 to 3, and 32 runs on
each. The runs of the two versions took turns. Each cell says how many percent a path lies above the best one that anyone
has found on its map, as the geometric mean over the runs. A dash means that fewer than half of the runs had a path.

| ApexRRT\* on one thread | First path | 10 ms | 30 ms | 100 ms | 300 ms | 1 s |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| City, 1000 obstacles | 1.0 ms | **13** | **5.1** | **2.3** | **1.6** | 1.2 |
| in 0.11.0 | **0.6 ms** | 16 | 5.9 | 2.5 | 1.7 | **1.0** |
| City, 3000 | **1.9 ms** | **20** | **11** | **4.9** | **2.7** | **1.4** |
| in 0.11.0 | 2.5 ms | 21 | 12 | 5.3 | 2.8 | 1.7 |
| City, 5000 | **3.1 ms** | **28** | **15** | **4.8** | **2.4** | 1.3 |
| in 0.11.0 | 3.7 ms | 29 | 19 | 5.4 | **2.4** | **1.1** |
| Flat, 1000 obstacles | **1.2 ms** | 38 | 18 | 3.5 | 0.5 | 0.04 |
| in 0.11.0 | 2.5 ms | **35** | **15** | **2.2** | **0.2** | **0.01** |
| Flat, 3000 | 170 ms | – | – | – | 25 | 11 |
| in 0.11.0 | **140 ms** | – | – | – | **24** | **7.1** |

The changes of 0.12.0 are for ways [among drones](#among-drones). In the cities they help within the first tenth of a second
and make no clear difference later, and on the flat maps they cost something.

```bash
rrtisan map random clutter flat-3000.rrtmap --count 3000 --seed 1
rrtisan map random city city-3000.rrtmap --count 3000 --moving 0.2 --seed 1
rrtisan bench flat-3000.rrtmap city-3000.rrtmap \
  -r 50 -j 8 --time-ms 1000 --all-samples --set threads=1
```

#### On eight cores and a graphics card

With a limit of time ApexRRT\* takes all cores for one run. Where no search finds a way they [grow one graph
together](apex-rrt-star.md#the-planner-around-it), and a card [makes graphs beside
them](apex-rrt-star.md#on-a-graphics-card). Median cost after 0.03, 0.1 and 0.3 s, and the median time to the first path,
for 30 seeds on eight cores each, with and without an RTX 4090.

| | 0.03 s | 0.1 s | 0.3 s | First path | The best there is |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Flat, 3000 obstacles | 1,040 | 930 | 923 | **12 ms** | 916 |
| with the card | **930** | **919** | **917** | **12 ms** | |
| Flat, 5000 obstacles | – | 1,314 | 1,154 | 57 ms | 1,073 |
| with the card | **1,246** | **1,081** | **1,077** | **21 ms** | |
| Maze of 2500 cells | 2,196 | **1,872** | **1,872** | 22 ms | 1,872 |
| with the card | **1,872** | **1,872** | **1,872** | **16 ms** | |
| City, 1000 obstacles, one in five moves | **3,032** | **2,928** | **2,928** | **0.7 ms** | |
| with the card | 3,054 | **2,928** | **2,928** | 0.8 ms | |
| City, 3000 obstacles | 3,258 | **3,141** | **3,102** | **1.5 ms** | |
| with the card | **3,209** | 3,148 | **3,102** | **1.5 ms** | |
| City, 5000 obstacles | 3,434 | 3,328 | 3,272 | **2.3 ms** | |
| with the card | **3,375** | **3,305** | **3,265** | 2.4 ms | |

- In the cities the first path comes from the cores, before the card has made a graph. What the card adds is better paths
  in the first tenth of a second, and the more so the more obstacles there are.
- On maps with fewer than 300 convex parts the card has nothing to do, since the cores have the best path there before it
  has made one graph.
- To bring a map to the card takes less than 20 ms, which come before the time of the run, like the rest of what makes a
  map ready.
- Other programs were running on the computer in most of the measurements on this page, so the times are upper estimates.

```bash
rrtisan map random maze maze-2500.rrtmap --count 2500 --seed 1
rrtisan bench flat-3000.rrtmap maze-2500.rrtmap city-3000.rrtmap -p apex-rrt-star \
  -r 30 -j 1 --time-ms 300 --all-samples --set threads=8
```

`--set gpu=false` leaves the card out.

## Maps of two papers

The same for [the ten maps of two papers](maps.md#maps-of-two-papers), flat and in 3D: the median length of 50 seeds
after 200 ms. The first paper introduced the triangular RRT-Connect.

```bash
rrtisan bench spiral spiral-3d -r 50 -j 8 --time-ms 200 --all-samples
```

**Flat, as in the papers**, in pixels.

| | RRT | RRT-Connect | Tri. RRT | Tri. RRT-Connect | RRT\* | Informed RRT\* | BIT\* | ApexRRT\* |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Winding pass | 1,277.0 | 1,279.5 | 1,199.5 | 1,175.2 | 1,121.7 | 1,122.0 | 1,122.6 | **1,116.8** |
| Box trap | 568.9 | 545.5 | 479.2 | 451.4 | 437.5 | 436.2 | 436.2 | **435.5** |
| Hooked walls | 1,928.9 | 1,768.4 | 1,511.3 | 1,415.6 | 1,194.3 | 1,196.3 | 1,202.8 | **1,172.1** |
| Scattered rocks | 655.0 | 549.0 | 505.1 | 491.0 | 490.7 | 490.0 | 490.2 | **490.0** |
| Cobblestones | 518.5 | 440.6 | 489.8 | 403.4 | 379.4 | 377.8 | 377.9 | **377.1** |
| Rubble | 807.1 | 623.2 | 695.8 | 588.4 | 578.4 | 576.3 | 576.5 | **575.8** |
| Narrow slit | 860.5 | 570.2 | 737.7 | 484.5 | 482.3 | 481.3 | 481.3 | **481.0** |
| Spiral | 1,582.7 | 1,507.4 | 1,353.8 | 1,306.9 | 1,237.0 | 1,237.6 | 1,237.7 | **1,225.1** |
| Rooms | 953.0 | 945.5 | 792.5 | 768.9 | 718.8 | 717.9 | 718.2 | **714.2** |
| Round columns | 568.9 | 553.6 | 506.7 | 489.8 | 471.1 | 470.5 | 470.7 | **470.0** |

**In 3D**, in meters.

| | RRT | RRT-Connect | Tri. RRT | Tri. RRT-Connect | RRT\* | Informed RRT\* | BIT\* | ApexRRT\* |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Winding pass | 266.1 | 251.4 | 209.3 | 196.7 | 176.8 | 176.7 | 175.9 | **172.1** |
| Box trap | 140.8 | 128.5 | 100.8 | 92.8 | 88.2 | 84.9 | 84.8 | **84.0** |
| Hooked walls | 352.5 | 257.7 | 255.4 | 181.9 | 169.4 | 169.7 | 167.0 | **162.4** |
| Scattered rocks | 139.1 | 116.6 | 102.4 | 99.9 | 101.5 | 99.0 | 99.5 | **98.9** |
| Cobblestones | 117.8 | 106.6 | 104.9 | 91.4 | 78.5 | 75.1 | 75.3 | **74.4** |
| Rubble | 174.5 | 156.1 | 137.1 | 119.6 | 120.1 | 117.2 | 117.3 | **116.3** |
| Narrow slit | 187.1 | 186.6 | 141.6 | 126.3 | 116.5 | 99.4 | 99.1 | **97.6** |
| Spiral | 463.9 | 339.3 | 332.0 | 268.1 | 211.4 | 213.8 | 206.1 | **196.0** |
| Rooms | 208.4 | 157.7 | 168.2 | 111.7 | 93.6 | 90.5 | 90.5 | **89.6** |
| Round columns | 131.1 | 116.4 | 108.3 | 100.9 | 97.1 | 95.3 | 95.4 | **94.5** |

Every planner solved all its runs. On the flat maps ApexRRT\* ends at the length of the visibility graph with every
seed, which is the shortest there is. In 3D it ends at the same length with every seed as well, and on seven of the
ten maps that length is proven to be the shortest: all but the winding pass, the cobblestones and the spiral.

**The cobblestones and the spiral in 3D are the hardest for it.** Among the cobblestones there are many ways of nearly the
same length, and the median run has the best one after 20 ms, the slowest after 79 ms. In the spiral the shortest way
takes a narrow corridor under the bars, and that takes 9 ms and 42 ms.

## Among drones

The ten maps in 3D and the forest with [drones that cross the way](maps.md#among-drones): the median action of 50 seeds
after 200 ms. A dash means that fewer than half of the runs found a path. ST-RRT\* and SIPP make the vehicle arrive as
early as it can, so their action says nothing about how good they are at that.

```bash
rrtisan bench papers-moving forest-moving -r 50 -j 8 --time-ms 200 --all-samples
```

| | RRT-Connect | RRT\* | Informed RRT\* | RRTX | BIT\* | SI-RRT | ST-RRT\* | SIPP | ApexRRT\* |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Winding pass | 1,172.8 | 677.4 | 665.8 | 702.6 | 685.3 | 777.9 | 1,397.0 | 860.9 | **584.3** |
| Box trap | 546.2 | 345.7 | 319.1 | 351.1 | 306.2 | 357.3 | 656.3 | 383.7 | **285.8** |
| Hooked walls | 1,047.6 | 665.9 | 644.5 | 684.2 | 661.6 | 725.5 | 1,292.4 | 884.2 | **555.4** |
| Scattered rocks | 559.4 | 368.7 | 345.1 | 373.4 | 348.0 | 358.5 | 744.9 | 497.2 | **340.0** |
| Cobblestones | 462.6 | 310.8 | 281.7 | 328.2 | 276.5 | 316.4 | 580.5 | 366.2 | **255.2** |
| Rubble | 680.4 | 435.6 | 410.6 | 438.6 | 411.3 | 436.9 | 884.1 | 567.0 | **400.0** |
| Narrow slit | 728.6 | 488.9 | 456.5 | 526.1 | 420.6 | 502.3 | 854.2 | 516.2 | **332.6** |
| Spiral | 1,707.9 | – | – | 1,403.6 | 1,014.1 | 1,594.8 | 1,928.6 | 1,138.1 | **663.6** |
| Rooms | 594.5 | 379.0 | 337.0 | 372.4 | 336.0 | 375.9 | 709.8 | 994.1 | **303.8** |
| Round columns | 538.0 | 362.6 | 341.2 | 368.9 | 339.4 | 366.6 | 724.5 | 427.4 | **322.6** |
| Drones in a forest | 665.8 | 447.6 | 407.1 | 450.9 | 408.8 | 436.5 | 894.4 | 559.3 | **402.1** |

- The drones fly where the best way would be without them, one after the other, so going around the walls is only one part
  of the task. In the spiral RRT\* and Informed RRT\* found no path in this time, RRTX found one in 70 % of its runs and
  SI-RRT in 64 %. Everywhere else nine runs in ten or more found one.
- The median time to the first path over all these maps is 0.25 ms for ApexRRT\*, 0.37 ms for ST-RRT\*, 0.52 ms for
  RRT-Connect, 0.58 ms for BIT\*, 1.7 ms for SI-RRT and 2.7 ms for RRTX.
- SI-RRT ends with its first path. Here it begins again until the time is over and keeps the best path.
- RRTX looks at every sample of its map, since it is made for a goal that stays while the map changes. In a comparison of
  single runs `--set informed=true` helps it. [Flights](flight.md) are what it is for.

## Against other programs

The planners above are those of rrtisan. [OMPL](https://ompl.kavrakilab.org), a library that many robots plan with, has
newer ones too: ABIT\*, AIT\*, EIT\* and AORRTC, and ST-RRT\* for moving obstacles. OMPL 2.0.3 asks the same function as
rrtisan whether a line is free, has the same time on one thread, and keeps its default settings. Each cell has the share
of the runs that found a path, and how many percent the median run lies above the best cost that anyone has found.

**Nothing moves.** 23 example maps, 16 seeds on each.

| | 30 ms | 100 ms | 1 s |
| :--- | ---: | ---: | ---: |
| ApexRRT\* | 100 % / 0.00 % | 100 % / 0.00 % | 100 % / 0.00 % |
| BIT\* of rrtisan | 100 % / 1.11 % | 100 % / 0.79 % | 100 % / 0.50 % |
| RRT\* of OMPL | 80 % / 4.76 % | 89 % / 2.47 % | 100 % / 1.02 % |
| Informed RRT\* of OMPL | 81 % / 2.74 % | 90 % / 1.52 % | 100 % / 0.66 % |
| BIT\* of OMPL | 100 % / 4.37 % | 100 % / 3.37 % | 100 % / 2.27 % |
| ABIT\* of OMPL | 100 % / 4.12 % | 100 % / 3.24 % | 100 % / 2.22 % |
| AIT\* of OMPL | 59 % / 25.38 % | 74 % / 13.11 % | 92 % / 4.01 % |
| EIT\* of OMPL | 91 % / 7.38 % | 98 % / 4.65 % | 100 % / 3.37 % |
| AORRTC of OMPL | 92 % / 2.46 % | 98 % / 1.74 % | 100 % / 1.05 % |

**Obstacles move.** The three example maps in 3D with motion, the eleven [among drones](#among-drones) and 16 random cities
with 40 obstacles, 24 of which move: 30 maps, 10 seeds on each. The cost is the action. A dash means that fewer than half
of the runs found a path.

| | 30 ms | 100 ms | 1 s |
| :--- | ---: | ---: | ---: |
| ApexRRT\* | 99 % / 0.00 % | 100 % / 0.00 % | 100 % / 0.00 % |
| BIT\* of rrtisan | 97 % / 4.59 % | 100 % / 3.58 % | 100 % / 2.41 % |
| Informed RRT\* of rrtisan | 89 % / 5.90 % | 94 % / 4.23 % | 97 % / 2.60 % |
| RRTX of rrtisan, `informed=true` | 97 % / 8.17 % | 98 % / 5.42 % | 100 % / 3.29 % |
| SI-RRT of rrtisan | 98 % / 19.48 % | 99 % / 13.90 % | 100 % / 6.77 % |
| Informed RRT\* of OMPL | 62 % / 44.53 % | 61 % / 39.19 % | 75 % / 25.22 % |
| BIT\* of OMPL | 27 % / – | 23 % / – | 32 % / – |
| ABIT\* of OMPL | 24 % / – | 27 % / – | 34 % / – |
| RRT\* of OMPL | 8 % / – | 9 % / – | 8 % / – |
| SIPP of rrtisan | 94 % / 36.56 % | 99 % / 36.56 % | 100 % / 36.56 % |
| ST-RRT\* of OMPL | 94 % / 57.78 % | 96 % / 54.93 % | 100 % / 53.91 % |

- Among moving obstacles 76 % of the runs of ApexRRT\* are within a millionth of the best cost after 30 ms, 90 % after
  100 ms and all of them after a second. No run of another planner is, because their corners lie where samples fell.
- **Two of them look for something else.** ST-RRT\* and SIPP make the vehicle arrive as early as it can, so their action
  says nothing about how good they are at that.
- **The other planners of OMPL are not made for time.** To them it is one more coordinate, and a line that leads back in
  time is as blocked as one through a wall. That is why many of their runs find nothing where obstacles move. AIT\*,
  EIT\* and AORRTC take a line for free in both directions, so they are not in that table.
- Pulling a path tight helps the others as well. With it 81 % of the runs of Informed RRT\* of OMPL end at the best
  length after a second where nothing moves, and 67 % of those of AORRTC. Among moving obstacles it is half of the runs of
  Informed RRT\* and BIT\* of rrtisan, and a quarter at most for the planners of OMPL.

```bash
tar c crates examples research/ompl | docker build -t rrtisan-ompl -f research/ompl/Dockerfile -
docker run --rm rrtisan-ompl spiral-3d apex-rrt-star,bit-star,AORRTC,EITstar 30,100,1000 16
docker run --rm rrtisan-ompl city:1:40:0.6 apex-rrt-star,bit-star,si-rrt,STRRTstar,ABITstar 30,100,1000 10
```

A random map is written as its kind, its seed, the number of obstacles and the share of them that moves: here `city` with
the seeds 1 to 16. A planner of rrtisan has its own name, and `+informed` behind it stands for that setting. Each line of
the output has the map, the planner, the limit, the seed, the cost, the cost after the path was pulled tight, and the time
which that took. With `paths` as a fifth word the corners of the path follow. EIT\* gets a small patch, without which it tests points along a line instead of the line.

## The search radius

RRT\* and its relatives rewire within a radius whose published bound was proven for lengths. Where obstacles move, the
cost is the action, and nobody has proven a bound for it. (The graph of ApexRRT\* [does without
one](apex-rrt-star.md#why-it-reaches-the-best-path).) Each cell says how many percent the median of 50 seeds after
200 ms lies above the cost of ApexRRT\*, with 1.1 times the published bound, and with 1.5, 2 and 3 times as much.
The upper limit `reach` grows with it.

| | City crossing | Low-altitude traffic | Eight lanes | Drifting clutter |
| :--- | ---: | ---: | ---: | ---: |
| RRT\* | 24.8 / 14.8 / 11.0 / 9.4 | 37.3 / 21.1 / 17.4 / 17.6 | 15.3 / 7.7 / 5.6 / 4.4 | 17.7 / 10.3 / 8.2 / 7.6 |
| RRT\*-Connect | 16.3 / 10.4 / 8.0 / 6.9 | 29.1 / 18.2 / 16.5 / 16.5 | 12.9 / 7.1 / 5.7 / 4.8 | 15.7 / 10.0 / 8.1 / 8.6 |
| Informed RRT\* | 12.7 / 4.9 / 4.2 / 3.8 | 4.7 / 3.9 / 4.1 / 4.7 | 4.6 / 2.8 / 2.6 / 2.5 | 4.9 / 3.4 / 3.5 / 4.1 |
| BIT\* | 7.9 / 4.1 / 3.5 / 3.1 | 8.2 / 4.6 / 3.8 / 3.6 | 5.8 / 3.2 / 2.4 / 2.2 | 7.1 / 4.2 / 3.7 / 3.5 |
| Quick-RRT\* | 6.2 / 6.8 / 8.3 / 10.5 | 15.8 / 14.0 / 16.7 / 18.1 | 4.1 / 4.2 / 4.5 / 5.1 | 7.0 / 7.6 / 8.1 / 9.2 |
| Quick-RRT\*-Connect | 5.0 / 5.5 / 5.6 / 6.0 | 13.6 / 15.2 / 16.6 / 18.9 | 4.2 / 4.5 / 4.8 / 5.9 | 7.7 / 7.7 / 8.9 / 9.5 |

Twice as much is close to the best for the first four, with 2000 to 20,000 samples and with 20 ms to 1 s as well, so it
is what they have by default on such maps. The two kinds of Quick-RRT\* look at the ancestors of a neighbor too, which
reaches as far with fewer checks, and keep the narrow one. No radius closes the gap to ApexRRT\*.

The last number of RRT\* on Eight lanes, with three times the bound:

```bash
rrtisan bench lanes -p rrt-star -r 50 --time-ms 200 --all-samples --set gamma=390 --set reach=72
```

## What the results do not say

- They describe these implementations with settings that suit many maps. Tuned for one map, each planner can do better,
  and other implementations have other times.
- They are about a round vehicle that can change its course at once, in the plane and in space.
  [Turns](turns.md#results) has the results for one that needs room to turn. Arms with many joints and vehicles that
  have to arrive with a heading are other problems, and ApexRRT\* does not solve them.
- Planners that test many lines at once, on a graphics card or with vector instructions, are not among them.
- Thirty-nine maps are few, and all but the ten flat ones of the papers were made for this program. `rrtisan map
  random` makes as many as you like.
- ST-RRT\* and SIPP look for the earliest arrival. The action is not what they lower.
- After 200 ms the planners that improve with time are still improving. With more time the differences shrink on flat
  maps.
- A lower cost is not a better flight in every wind. [Flight](flight.md#what-is-measured) measures that.
