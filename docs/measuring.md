# Measuring

What a comparison in rrtisan says, how it is made, and results on the example maps.

- [The rules](#the-rules)
- [The numbers](#the-numbers)
- [The charts](#the-charts)
- [Results](#results)
- [What the results do not say](#what-the-results-do-not-say)

## The rules

- All planners have the same map, the same exact collision checks and the same data structures.
- Every run has one thread. Runs may go on beside each other, on different cores.
- Seeds follow each other, and the same seeds go to every planner. Planners without random numbers run once.
- No record of the search is kept while it is timed.
- A path counts only if [the check](architecture.md#the-check) has passed it.
- Where the time is limited, the result depends on the machine. Where only the samples are limited, it is the same
  everywhere.

## The numbers

| Column            | Meaning                                                                                                |
| :---------------- | :----------------------------------------------------------------------------------------------------- |
| solved            | Runs with a path that passed the check, of all runs.                                                   |
| cost              | Median over the solved runs: [length, or action where obstacles move](planners.md#what-they-look-for). |
| quarter, three q. | A quarter of the solved runs cost no more than the first, three quarters no more than the second.      |
| first ms          | Median time to the first path.                                                                         |
| time ms           | Median time of the whole run, with the improvement of the path.                                        |
| checks            | Median number of lines and points that were tested against the obstacles.                              |

## The charts

| Chart                           | Question                                                                                                                     |
| :------------------------------ | :--------------------------------------------------------------------------------------------------------------------------- |
| Every run as a mark, by planner | How good are the runs, and how much do they differ?                                                                          |
| Time and cost                   | What does a better path cost?                                                                                                |
| Cost over time or samples       | How does a path get better? The median, with the middle half as a band. The curve begins where half of the runs have a path. |
| Share of runs with a path       | How likely does a planner have a path by then?                                                                               |
| Who beats whom                  | On how many of the same seeds does one planner find the better path? A draw counts half.                                     |

Each chart can be saved as SVG, the table goes to the clipboard for LaTeX or Markdown, and all runs are saved as CSV,
JSON or a log for OMPL's statistics.

## Results

50 seeds, 200 ms for each run on one thread, eight runs at a time, on a Ryzen 9 9950X. Every planner has its default
settings. Each cell has the median cost, and the median time to the first path in milliseconds.

```bash
rrtisan bench examples/*.rrtmap -r 50 -j 8 --time-ms 200 --all-samples --samples 20000000
```

**Nothing moves.** The cost is the length.

|                        |      Clutter (2D) |           Maze (2D) |       Forest (3D) |
| :--------------------- | ----------------: | ------------------: | ----------------: |
| RRT                    |   1,135.7 / 0.065 |     1,542.8 / 0.113 |     207.0 / 0.091 |
| RRT-Connect            |   1,025.6 / 0.025 |     1,509.0 / 0.133 |     178.1 / 0.038 |
| Triangular RRT         |   1,016.7 / 0.081 |     1,342.6 / 0.127 |     163.5 / 0.169 |
| Triangular RRT-Connect |     927.6 / 0.034 |     1,264.2 / 0.148 |     155.6 / 0.058 |
| RRT\*                  |     897.9 / 0.121 |     1,201.3 / 0.171 |     153.2 / 0.145 |
| RRT\*-Connect          |     898.4 / 0.038 |     1,203.5 / 0.190 |     153.2 / 0.050 |
| Quick-RRT\*            |     896.8 / 0.160 |     1,199.8 / 0.218 |     149.1 / 0.226 |
| Quick-RRT\*-Connect    |     897.2 / 0.053 |     1,202.2 / 0.232 |     149.2 / 0.063 |
| Informed RRT\*         |     896.3 / 0.111 |     1,201.0 / 0.184 |     149.0 / 0.151 |
| BIT\*                  |     896.5 / 0.120 |     1,199.9 / 0.163 |     149.4 / 0.163 |
| A\*                    |     962.8 / 0.258 |     1,258.9 / 0.240 |     153.9 / 0.726 |
| Theta\*                |     905.9 / 0.222 |     1,206.3 / 0.234 |     149.6 / 0.760 |
| Visibility Graph       | **895.7** / 0.264 | **1,194.3** / 0.040 |                   |
| Contact Rewiring       | **895.7** / 0.486 | **1,194.3** / 1.596 | **148.5** / 1.506 |

**Obstacles move.** The cost is the action.

|                        |  City crossing (3D) | Low-altitude traffic (3D) |    Eight lanes (2D) | Drifting clutter (2D) |
| :--------------------- | ------------------: | ------------------------: | ------------------: | --------------------: |
| RRT                    |     3,952.7 / 2.371 |             956.5 / 0.207 |     4,278.3 / 0.670 |      71,878.9 / 0.411 |
| RRT-Connect            |     3,534.0 / 0.105 |             828.4 / 0.022 |     3,796.8 / 0.096 |      63,407.0 / 0.071 |
| Triangular RRT         |     3,163.1 / 2.609 |             633.5 / 0.257 |     3,246.3 / 0.893 |      55,166.1 / 0.580 |
| Triangular RRT-Connect |     2,852.5 / 0.148 |             541.7 / 0.024 |     2,825.3 / 0.129 |      46,115.1 / 0.080 |
| RRT\*                  |     3,413.8 / 5.350 |             650.3 / 0.393 |     3,024.8 / 1.644 |      50,815.1 / 0.888 |
| RRT\*-Connect          |     3,138.4 / 0.177 |             604.4 / 0.026 |     2,885.9 / 0.146 |      48,807.5 / 0.101 |
| Quick-RRT\*            |     2,918.9 / 7.480 |             533.0 / 0.524 |     2,549.8 / 2.171 |      44,764.0 / 1.207 |
| Quick-RRT\*-Connect    |     2,839.3 / 0.214 |             520.1 / 0.034 |     2,554.7 / 0.177 |      44,429.0 / 0.123 |
| Informed RRT\*         |     3,201.4 / 5.676 |             483.0 / 0.395 |     2,700.3 / 1.671 |      44,864.4 / 0.893 |
| BIT\*                  |    3,436.3 / 85.293 |             510.9 / 0.242 |     2,711.7 / 2.538 |      46,424.3 / 2.072 |
| ST-RRT\*               |     4,130.4 / 0.061 |           1,034.6 / 0.026 |     4,929.0 / 0.107 |      89,336.1 / 0.061 |
| SIPP                   |     3,554.3 / 1.522 |             626.4 / 0.883 |     3,353.4 / 3.907 |      55,440.7 / 0.513 |
| Contact Rewiring       | **2,676.8** / 1.679 |         **456.4** / 0.682 | **2,432.0** / 1.507 |  **40,812.0** / 0.903 |

Every planner solved all its runs, except BIT\* with 42 of 50 in the city.

Contact Rewiring ends at the same cost with every one of the 50 seeds on all seven maps. On the two flat maps without
motion that is the cost of the visibility graph, which is the best there is. The planners with two trees have a path
sooner.

## What the results do not say

- They are of the implementations in rrtisan, with settings that suit many maps. Tuned for one map, each planner can do
  better, and other implementations have other times.
- Seven maps are few, and they were made for this program. `rrtisan map random` makes as many as you like.
- ST-RRT\* and SIPP look for the earliest arrival. The action is not what they lower.
- After 200 ms the planners that keep getting better still do. With more time the differences shrink on flat maps.
- A lower cost is not a better flight in every wind. [Flight](flight.md#what-is-measured) has that.
