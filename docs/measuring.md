# Measuring

What a comparison in rrtisan says, how it is made, and results on the example maps.

- [The rules](#the-rules)
- [The numbers](#the-numbers)
- [The charts](#the-charts)
- [Results](#results)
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
| Who beats whom | On how many of the same seeds does one planner find the better path? A draw counts half. |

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
| RRT | 1,135.7 / 0.073 | 1,542.8 / 0.129 | 207.0 / 0.107 |
| RRT-Connect | 1,025.6 / 0.026 | 1,509.0 / 0.141 | 178.1 / 0.037 |
| Triangular RRT | 1,016.7 / 0.084 | 1,342.6 / 0.139 | 163.5 / 0.168 |
| Triangular RRT-Connect | 927.6 / 0.034 | 1,264.2 / 0.175 | 155.6 / 0.057 |
| RRT\* | 897.8 / 0.110 | 1,201.3 / 0.204 | 153.3 / 0.162 |
| RRT\*-Connect | 898.4 / 0.039 | 1,203.6 / 0.199 | 153.3 / 0.053 |
| Quick-RRT\* | 896.8 / 0.134 | 1,199.9 / 0.220 | 149.1 / 0.231 |
| Quick-RRT\*-Connect | 897.2 / 0.048 | 1,202.3 / 0.254 | 149.2 / 0.070 |
| Informed RRT\* | 896.2 / 0.114 | 1,201.7 / 0.180 | 149.0 / 0.166 |
| BIT\* | 896.5 / 0.120 | 1,200.3 / 0.156 | 149.4 / 0.165 |
| A\* | 962.8 / 0.264 | 1,258.9 / 0.189 | 153.9 / 0.741 |
| Theta\* | 905.9 / 0.222 | 1,206.3 / 0.200 | 149.6 / 0.804 |
| Visibility Graph | **895.7** / 0.264 | **1,194.3** / 0.048 | |
| Contact Rewiring | **895.7** / 0.445 | **1,194.3** / 1.540 | **148.5** / 1.576 |

**Obstacles move.** The cost is the action.

| | City crossing (3D) | Low-altitude traffic (3D) | Eight lanes (2D) | Drifting clutter (2D) |
|:---|---:|---:|---:|---:|
| RRT | 3,952.7 / 2.538 | 956.5 / 0.283 | 4,278.3 / 0.799 | 71,878.9 / 0.576 |
| RRT-Connect | 3,534.0 / 0.122 | 828.4 / 0.020 | 3,796.8 / 0.105 | 63,407.0 / 0.075 |
| Triangular RRT | 3,163.1 / 2.811 | 633.5 / 0.261 | 3,248.5 / 0.995 | 55,166.1 / 0.517 |
| Triangular RRT-Connect | 2,852.9 / 0.161 | 543.2 / 0.027 | 2,828.0 / 0.151 | 46,124.6 / 0.089 |
| RRT\* | 3,413.8 / 6.151 | 650.3 / 0.481 | 3,035.4 / 2.001 | 51,019.2 / 1.057 |
| RRT\*-Connect | 3,138.4 / 0.171 | 606.9 / 0.031 | 2,885.9 / 0.172 | 48,856.9 / 0.106 |
| Quick-RRT\* | 2,918.9 / 6.972 | 534.2 / 0.596 | 2,569.4 / 2.610 | 44,768.3 / 1.365 |
| Quick-RRT\*-Connect | 2,841.5 / 0.252 | 520.2 / 0.037 | 2,557.7 / 0.244 | 44,644.3 / 0.146 |
| Informed RRT\* | 3,201.4 / 5.038 | 483.5 / 0.476 | 2,712.8 / 2.142 | 44,903.7 / 0.889 |
| BIT\* | 3,448.8 / 85.738 | 512.9 / 0.268 | 2,730.0 / 3.704 | 46,331.7 / 2.188 |
| ST-RRT\* | 4,127.9 / 0.068 | 1,035.1 / 0.032 | 4,927.8 / 0.115 | 89,413.1 / 0.083 |
| SIPP | 3,554.3 / 1.337 | 626.4 / 0.969 | 3,353.4 / 4.701 | 55,440.7 / 0.470 |
| Contact Rewiring | **2,676.8** / 1.583 | **456.4** / 0.703 | **2,432.0** / 1.909 | **40,812.0** / 0.942 |

Every planner solved all its runs.

Contact Rewiring ends at the same cost with every one of the 50 seeds on six of the maps. In the forest 48 end at 148.515
and two within a hundredth of a percent of it. On the two flat maps without motion the cost is that of the visibility
graph, which is the best there is. The planners with two trees have a path sooner.

## The search radius

RRT\* and its relatives rewire within a radius whose published bound was proven for lengths. Where obstacles move, the
cost is the action, and nobody has proven a bound for it. Each cell says how many percent the median of 50 seeds after
200 ms lies above the cost of Contact Rewiring, with 1.1 times the published bound, and with 1.5, 2 and 3 times as much.
The upper limit `reach` grows with it.

| | City crossing | Low-altitude traffic | Eight lanes | Drifting clutter |
| :--- | ---: | ---: | ---: | ---: |
| RRT\* | 24.5 / 15.1 / 12.8 / 10.6 | 36.6 / 21.0 / 18.8 / 16.8 | 16.2 / 8.1 / 5.7 / 5.5 | 18.8 / 11.8 / 9.2 / 9.5 |
| RRT\*-Connect | 16.1 / 11.2 / 9.1 / 7.2 | 29.8 / 19.3 / 17.9 / 17.3 | 13.0 / 7.4 / 6.1 / 5.9 | 16.9 / 11.2 / 9.3 / 9.8 |
| Informed RRT\* | 13.7 / 5.8 / 4.9 / 4.7 | 5.1 / 4.3 / 4.4 / 4.6 | 5.1 / 3.4 / 3.0 / 3.1 | 6.3 / 4.5 / 4.7 / 5.3 |
| BIT\* | 9.6 / 5.3 / 4.7 / 4.1 | 9.0 / 5.5 / 4.4 / 4.2 | 6.3 / 3.5 / 3.0 / 2.8 | 7.9 / 5.0 / 4.6 / 4.8 |
| Quick-RRT\* | 6.8 / 7.7 / 8.5 / 10.2 | 14.5 / 14.4 / 15.6 / 17.4 | 4.3 / 4.2 / 4.8 / 5.9 | 7.6 / 8.2 / 8.8 / 10.9 |
| Quick-RRT\*-Connect | 5.2 / 5.8 / 5.8 / 6.3 | 13.3 / 15.0 / 16.7 / 17.6 | 4.2 / 4.5 / 5.4 / 6.4 | 8.4 / 8.5 / 9.2 / 10.1 |

Twice as much is close to the best for the first four, with 2000 to 20,000 samples and with 20 ms to 1 s as well, so it
is what they have by default on such maps. The two kinds of Quick-RRT\* look at the ancestors of a neighbor too, which
reaches as far with fewer checks, and keep the narrow one. No radius closes the gap to Contact Rewiring.

```bash
rrtisan bench lanes -p rrt-star -r 50 --time-ms 200 --all-samples --samples 20000000 --set gamma=390 --set reach=72
```

## What the results do not say

- They describe the implementations in rrtisan, with settings that suit many maps. Tuned for one map, each planner can do
  better, and other implementations have other times.
- Seven maps are few, and they were made for this program. `rrtisan map random` makes as many as you like.
- ST-RRT\* and SIPP look for the earliest arrival. The action is not what they lower.
- After 200 ms the planners that improve with time are still improving. With more time the differences shrink on flat
  maps.
- A lower cost is not a better flight in every wind. [Flight](flight.md#what-is-measured) measures that.
