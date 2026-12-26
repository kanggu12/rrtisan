# Measuring

What a comparison in rrtisan says, how it is made, and results on the example maps.

- [The rules](#the-rules)
- [The numbers](#the-numbers)
- [The charts](#the-charts)
- [Results](#results)
- [Maps of two papers](#maps-of-two-papers)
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
| Every run as a mark, by planner | How good are the runs, and how much do they differ? |
| Time and cost | What does a better path cost? |
| Cost over time or samples | How does a path get better? The median, with the middle half as a band. The curve begins where half of the runs have a path. |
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
  -r 50 -j 8 --time-ms 200 --all-samples --samples 20000000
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
| BIT\* | 895.9 / 0.105 | 1,197.2 / 0.112 | 149.2 / 0.113 |
| A\* | 962.8 / 0.316 | 1,258.9 / 0.199 | 153.9 / 0.764 |
| Theta\* | 904.4 / 0.416 | 1,206.3 / 0.213 | 149.6 / 0.814 |
| Visibility Graph | **894.9** / 0.431 | **1,192.5** / 0.060 | |
| Taut-RRT\* | **894.9** / 0.024 | **1,192.5** / 0.159 | **148.5** / 0.042 |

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
| BIT\* | 2,766.4 / 0.425 | 488.5 / 0.069 | 306.3 / 0.083 | 2,464.7 / 0.383 | 42,262.9 / 0.442 |
| ST-RRT\* | 4,106.5 / 0.055 | 1,047.1 / 0.028 | 732.8 / 0.028 | 4,911.0 / 0.112 | 89,308.4 / 0.071 |
| SIPP | 3,554.3 / 1.971 | 626.4 / 0.772 | 416.7 / 2.391 | 3,328.3 / 5.660 | 55,440.7 / 0.508 |
| Taut-RRT\* | **2,670.0** / 0.093 | **471.2** / 0.022 | **299.8** / 0.022 | **2,405.3** / 0.084 | **40,728.5** / 0.069 |

Every planner solved all its runs.

Taut-RRT\* ends at the same cost with every one of the 50 seeds, on all eight maps. On the two flat maps without motion
that is the cost of the visibility graph, which is the best there is. In the forest, in the city and on the eight lanes
[the proof](taut-rrt-star.md#the-proof) says the same, and it takes a second or less:

```bash
rrtisan run city -p taut-rrt-star --all-samples --samples 100000 --set prove=true
```

Its first path comes as soon as that of
RRT-Connect, since the first restart is one.

The number of samples matters too. On the city map 27 of the 50 seeds end at 2,670.0 with 5000 samples, 49 with 100,000
and all with 400,000. Seed 1, which the pages start with, shows 2,673.9 with 5000.

## Maps of two papers

The same for [the ten maps of two papers](maps.md#maps-of-two-papers), flat and in 3D: the median length of 50 seeds
after 200 ms. The first paper introduced the triangular RRT-Connect.

```bash
rrtisan bench spiral spiral-3d -r 50 -j 8 --time-ms 200 --all-samples --samples 20000000
```

**Flat, as in the papers**, in pixels.

| | RRT | RRT-Connect | Tri. RRT | Tri. RRT-Connect | RRT\* | Informed RRT\* | BIT\* | Taut-RRT\* |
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

| | RRT | RRT-Connect | Tri. RRT | Tri. RRT-Connect | RRT\* | Informed RRT\* | BIT\* | Taut-RRT\* |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Winding pass | 266.1 | 251.4 | 209.3 | 196.7 | 176.8 | 176.7 | 175.9 | **172.1** |
| Box trap | 140.8 | 128.5 | 100.8 | 92.8 | 88.2 | 84.9 | 84.8 | **84.0** |
| Hooked walls | 352.5 | 257.7 | 255.4 | 181.9 | 169.4 | 169.7 | 167.0 | **162.4** |
| Scattered rocks | 139.1 | 116.6 | 102.4 | 99.9 | 101.5 | 99.0 | 99.5 | **98.9** |
| Cobblestones | 117.8 | 106.6 | 104.9 | 91.4 | 78.5 | 75.1 | 75.3 | **74.4** |
| Rubble | 174.5 | 156.1 | 137.1 | 119.6 | 120.1 | 117.2 | 117.3 | **116.3** |
| Narrow slit | 187.1 | 186.6 | 141.6 | 126.3 | 116.5 | 99.4 | 99.1 | **97.6** |
| Spiral | 463.9 | 339.3 | 332.0 | 268.1 | 211.4 | 213.8 | 206.1 | **196.2** |
| Rooms | 208.4 | 157.7 | 168.2 | 111.7 | 93.6 | 90.5 | 90.5 | **89.6** |
| Round columns | 131.1 | 116.4 | 108.3 | 100.9 | 97.1 | 95.3 | 95.4 | **94.5** |

Every planner solved all its runs. On the flat maps Taut-RRT\* ends at the length of the visibility graph with every
seed, which is the shortest there is. In 3D it ends at the same length with nearly every seed on nine maps, and
on seven of them that length is proven to be the shortest: all but the winding pass, the cobblestones and the spiral.

**The spiral in 3D is the hardest for it.** The shortest way takes a narrow corridor under the bars, which short
restarts seldom find. The [graph beside them](taut-rrt-star.md#the-planner-around-it) finds it: without the graph, with
`--set graph=0`, the median stays at 241.2 m. With it the median is 196.17 m, a tenth of a percent over the best path.

## Against other programs

The planners above are those of rrtisan. [OMPL](https://ompl.kavrakilab.org), a library that many robots plan with, has
newer ones too: ABIT\*, AIT\*, EIT\* and AORRTC. Here both plan on the 23 example maps on which nothing moves. OMPL
2.0.3 asks the same function as rrtisan whether a line is free, has the same time on one thread, and keeps its default
settings. Each cell is of 368 runs, 16 seeds on each map: the share that found a path, and how many percent the length
lies above the best one that anyone has found, as the median over the maps.

| | 30 ms | 100 ms | 1 s |
| :--- | ---: | ---: | ---: |
| Taut-RRT\* | 100 % / 0.00 % | 100 % / 0.00 % | 100 % / 0.00 % |
| BIT\* of rrtisan | 100 % / 1.09 % | 100 % / 0.73 % | 100 % / 0.54 % |
| RRT\* of OMPL | 80 % / 5.80 % | 88 % / 2.49 % | 100 % / 0.68 % |
| Informed RRT\* of OMPL | 80 % / 2.84 % | 88 % / 1.67 % | 100 % / 0.66 % |
| BIT\* of OMPL | 100 % / 4.95 % | 100 % / 3.47 % | 100 % / 2.22 % |
| ABIT\* of OMPL | 100 % / 4.75 % | 100 % / 3.23 % | 100 % / 2.20 % |
| AIT\* of OMPL | 57 % / 34.21 % | 72 % / 15.03 % | 92 % / 3.89 % |
| EIT\* of OMPL | 91 % / 6.35 % | 98 % / 4.77 % | 100 % / 3.11 % |
| AORRTC of OMPL | 91 % / 2.50 % | 98 % / 1.82 % | 100 % / 1.03 % |

- Taut-RRT\* has the shortest median on every one of the 23 maps, at all three limits. It ends within a millionth of the
  best length in 82 % of the runs after 30 ms, in 92 % after 100 ms and in 98 % after a second. No other planner does so
  in a single run, because their corners lie where samples fell.
- The others come closest where few corners are in the way. In the forest AORRTC is 0.10 % over the best after 30 ms and
  Taut-RRT\* 0.04 %.
- It is weakest where the best way is narrow: on the spiral in 3D it is 9.5 % over the best after 30 ms, 0.13 % after
  100 ms and 0.04 % after a second. The next one there is BIT\* of rrtisan with 10.6, 6.5 and 3.2 %.
- Pulling a path tight helps the others as well. With it 80 % of the runs of Informed RRT\* of OMPL end at the best
  length after a second, and 67 % of those of AORRTC.

```bash
tar c Cargo.toml Cargo.lock crates examples scripts/ompl | docker build -t rrtisan-ompl -f scripts/ompl/Dockerfile -
docker run --rm rrtisan-ompl spiral-3d taut-rrt-star,bit-star,AORRTC,EITstar 30,100,1000 16
```

Each line has the map, the planner, the limit, the seed, the length, the length after it was pulled tight, and the time
which that took. EIT\* gets a small patch, without which it tests points along a line instead of the line.

## The search radius

RRT\* and its relatives rewire within a radius whose published bound was proven for lengths. Where obstacles move, the
cost is the action, and nobody has proven a bound for it. Each cell says how many percent the median of 50 seeds after
200 ms lies above the cost of Taut-RRT\*, with 1.1 times the published bound, and with 1.5, 2 and 3 times as much.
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
reaches as far with fewer checks, and keep the narrow one. No radius closes the gap to Taut-RRT\*.

The last number of RRT\* on Eight lanes, with three times the bound:

```bash
rrtisan bench lanes -p rrt-star -r 50 --time-ms 200 --all-samples --samples 20000000 --set gamma=390 --set reach=72
```

## What the results do not say

- They describe these implementations with settings that suit many maps. Tuned for one map, each planner can do better,
  and other implementations have other times.
- They are about a round vehicle that can change its course at once, in the plane and in space. Arms with many joints
  and vehicles that cannot stop or turn at once are other problems, and Taut-RRT\* does not solve them.
- Planners that test many lines at once, on a graphics card or with vector instructions, are not among them.
- Twenty-eight maps are few, and all but the ten flat ones of the papers were made for this program. `rrtisan map
  random` makes as many as you like.
- ST-RRT\* and SIPP look for the earliest arrival. The action is not what they lower.
- After 200 ms the planners that improve with time are still improving. With more time the differences shrink on flat
  maps.
- A lower cost is not a better flight in every wind. [Flight](flight.md#what-is-measured) measures that.
