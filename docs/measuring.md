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
| RRT | 1,133.1 / 0.074 | 1,539.7 / 0.125 | 207.0 / 0.092 |
| RRT-Connect | 1,021.7 / 0.032 | 1,497.6 / 0.125 | 178.1 / 0.039 |
| Triangular RRT | 1,007.0 / 0.083 | 1,342.5 / 0.123 | 163.5 / 0.168 |
| Triangular RRT-Connect | 926.4 / 0.042 | 1,271.0 / 0.169 | 155.7 / 0.067 |
| RRT\* | 897.5 / 0.137 | 1,199.0 / 0.189 | 153.1 / 0.203 |
| RRT\*-Connect | 898.1 / 0.049 | 1,201.8 / 0.210 | 153.1 / 0.054 |
| Quick-RRT\* | 896.4 / 0.152 | 1,198.5 / 0.254 | 149.1 / 0.261 |
| Quick-RRT\*-Connect | 896.9 / 0.059 | 1,201.1 / 0.238 | 149.2 / 0.081 |
| Informed RRT\* | 895.8 / 0.163 | 1,199.6 / 0.192 | 148.9 / 0.162 |
| BIT\* | 896.0 / 0.177 | 1,199.0 / 0.166 | 149.3 / 0.154 |
| A\* | 962.8 / 0.342 | 1,258.9 / 0.303 | 153.9 / 0.709 |
| Theta\* | 904.4 / 0.309 | 1,206.3 / 0.317 | 149.6 / 1.027 |
| Visibility Graph | **894.9** / 0.386 | **1,192.5** / 0.075 | |
| Contact Rewiring | **894.9** / 0.700 | **1,192.5** / 2.156 | **148.5** / 1.981 |

**Obstacles move.** The cost is the action.

| | City crossing (3D) | Low-altitude traffic (3D) | Eight lanes (2D) | Drifting clutter (2D) |
|:---|---:|---:|---:|---:|
| RRT | 3,916.4 / 1.899 | 983.4 / 0.331 | 4,019.5 / 0.521 | 72,024.2 / 0.505 |
| RRT-Connect | 3,553.8 / 0.097 | 825.6 / 0.021 | 3,695.9 / 0.121 | 64,356.6 / 0.069 |
| Triangular RRT | 3,159.8 / 2.665 | 619.8 / 0.376 | 3,048.4 / 0.740 | 54,202.3 / 0.574 |
| Triangular RRT-Connect | 2,832.0 / 0.130 | 539.6 / 0.035 | 2,733.4 / 0.130 | 46,533.2 / 0.099 |
| RRT\* | 2,999.8 / 7.628 | 542.4 / 1.053 | 2,547.4 / 2.324 | 44,668.7 / 1.432 |
| RRT\*-Connect | 2,910.5 / 0.183 | 539.0 / 0.037 | 2,552.1 / 0.221 | 44,621.4 / 0.156 |
| Quick-RRT\* | 2,855.5 / 5.548 | 519.4 / 0.705 | 2,507.1 / 1.841 | 43,895.7 / 1.210 |
| Quick-RRT\*-Connect | 2,810.0 / 0.186 | 519.5 / 0.034 | 2,507.7 / 0.205 | 44,312.3 / 0.130 |
| Informed RRT\* | 2,797.4 / 8.929 | 476.5 / 0.873 | 2,477.7 / 2.282 | 42,641.7 / 1.513 |
| BIT\* | 2,786.4 / 0.731 | 476.6 / 0.155 | 2,474.7 / 0.585 | 42,630.9 / 0.688 |
| ST-RRT\* | 4,107.9 / 0.068 | 1,035.1 / 0.037 | 4,911.1 / 0.115 | 89,301.5 / 0.074 |
| SIPP | 3,554.3 / 2.136 | 626.4 / 0.997 | 3,328.3 / 4.474 | 55,440.7 / 0.541 |
| Contact Rewiring | **2,670.0** / 2.321 | **456.4** / 0.840 | **2,405.3** / 1.825 | **40,728.5** / 1.091 |

Every planner solved all its runs.

Contact Rewiring ends at the same cost with every one of the 50 seeds on six of the maps. In the forest 48 end at 148.515
and two within a hundredth of a percent of it. On the two flat maps without motion the cost is that of the visibility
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
