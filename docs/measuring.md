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
| Contact Rewiring | **894.9** / 0.418 | **1,192.5** / 1.453 | **148.5** / 2.139 |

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
| Contact Rewiring | **2,670.0** / 1.404 | **471.2** / 0.837 | **2,405.3** / 1.935 | **40,728.5** / 1.306 |

Every planner solved all its runs.

Contact Rewiring ends at the same cost with every one of the 50 seeds on six of the maps. In the forest 49 end at 148.515
and one within a hundredth of a percent of it. On the two flat maps without motion the cost is that of the visibility
graph, which is the best there is. The planners with two trees have a path sooner.

The number of samples matters here too. On the city map 28 of the 50 seeds end at 2,670.0 with 5000 samples, 47 with
100,000 and all with 400,000. Seed 1, which the pages start with, is one of the last: it shows 2,673.9 until then.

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

The third number of RRT\* on Eight lanes, with three times the bound:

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
