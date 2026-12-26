# Commands

`rrtisan COMMAND --help` lists every option. A map is a file, `-` for the standard input, or the name of an example:
`rrtisan map examples` lists these. Results go to the standard output, and what is wrong to the standard error.

```bash
rrtisan run city                                   # one path
rrtisan bench city -p rrt-star,taut-rrt-star -r 20       # two planners, twenty seeds each
rrtisan map random forest my.rrtmap --seed 7       # a map of your own
```

- [serve](#serve)
- [run](#run)
- [bench](#bench)
- [fly](#fly)
- [wind](#wind)
- [map](#map)
- [planners](#planners)
- [What a command ends with](#what-a-command-ends-with)
- [JSON](#json)

## serve

What `rrtisan` does without a command: it starts the pages and opens them in the browser.

```bash
rrtisan serve --port 9000 --no-open
```

| Option | Meaning |
| :--- | :--- |
| `--port` | The port, 8797 by default. If that one is taken, a free one is used, and the address is printed. One that you name is used or refused, and `0` takes a free one. |
| `--no-open` | Only print the address. |
| `--listen` | An address of this machine at which others may reach the pages and the [API](api.md), or `0.0.0.0` for all it has. Without it they answer this machine only. |
| `--name` | A name under which others reach it. Requests under a name that it does not know are refused; addresses in numbers always work. |

[On another machine](install.md#on-another-machine) has examples.

## run

Plans one path and prints the result.

```console
$ rrtisan run city -p taut-rrt-star --all-samples --fly --wind 6
planner     Taut-RRT*
length      253.3268
action      2673.9369
bound       2482.3333
clearance   0.8000
check       passed
time        3.936 ms, first path after 1.816 ms
effort      5000 samples, 833 nodes, 6091 collision checks
note        2 rounds, 2 paths pulled tight
flight      12.00 s, up to 5.5471 off the path, clearance 0.5080 at 11.07 s
            tilted by up to 80.4 degrees, 15.9 kJ
            arrived, 0 contacts
run         e2fa29d0c9b09855
```

| Line | What it says |
| :--- | :--- |
| `length` | Of the path, in the unit of the map. |
| `action` | Only where something moves: [the cost](planners.md#what-they-look-for) that is lowered there. |
| `bound` | What no path on this map can cost less than. |
| `clearance` | The least distance between the vehicle and an obstacle. |
| `check` | Whether the path holds when it is measured against the shapes as they were drawn. |
| `time` | For the whole search, and until the first path. It depends on the machine. |
| `effort` | The work of the search. It does not. |
| `note` | What the planner has to say, such as how large its cells were. |
| `flight` | What became of a vehicle with mass that followed the path. |
| `run` | A hash of the path and the counts. It is the same on every machine for the same map and settings, as long as no time limit ends the search. |

The wind comes from behind here, since `--wind-to` is 0, the direction of the x axis. In still air the same flight takes
40.3 kJ. `--json` prints everything, with the path.

The options that `run`, `bench`, `fly` and `wind` share:

| Option | What it sets |
| :--- | :--- |
| `--samples N`, `--time-ms T` | The end of the search. Without them it is 5000 samples, and no limit of time. |
| `--all-samples` | Goes on after the first path. |
| `--step L`, `--margin D` | The greatest length of a branch, and the distance to the obstacles in place of the one in the map. |
| `--post NAME` | [The improvement of the finished path](planners.md#improving-a-finished-path). In `fly` that of every new plan. |
| `--set NAME=VALUE` | [Any other setting](planners.md#settings), as often as needed. |

An option that would change nothing is refused, such as a step length for planners that have none.

## bench

Runs every planner with many seeds and prints medians and quarters.

```console
$ rrtisan bench clutter -p rrt-star,taut-rrt-star -r 10 --time-ms 100 --all-samples --samples 1000000
clutter, 10 seeds, 16 at a time
                            solved        cost     quarter    three q.   first ms    time ms    checks
RRT*                         10/10     897.761     897.457     897.923      0.768    100.181     77304
Taut-RRT*                    10/10     894.921     894.921     894.921      0.683    100.298    284141
```

Half of the runs cost less than `cost`, a quarter of them less than `quarter` and three quarters less than `three q.`

```bash
rrtisan bench clutter city -r 50 --time-ms 200 --all-samples --samples 20000000
rrtisan bench city -p rrt-star,taut-rrt-star --csv > city.csv
rrtisan bench clutter --spread -r 100
rrtisan bench clutter --ompl-log logs
```

Each run has one thread. `-j` says how many run at the same time; without it these are half of the logical processors,
because two runs on one core would slow each other down. [Measuring](measuring.md) explains the columns.

A path that fails the check is counted as `wrong` in its row.

`--csv` prints one line for each run instead: `map`, `planner`, `seed`, `solved`, `cost`, `length`, `clearance`,
`first_ms`, `plan_ms`, `post_ms`, `samples`, `nodes`, `checks`, `hash`, `settings`. The last column has every setting
that is not the usual one, in the form that `--set` takes. `--json` has the quarters of each planner and all its runs
with their paths.

`--spread` prints the least, the average and the greatest cost, number of samples and time of each planner instead.

`--ompl-log` writes a log for each map. OMPL's `ompl_benchmark_statistics.py`, which comes with `pip install ompl`,
turns it into the database that [Planner Arena](https://plannerarena.org) reads.

`--plug` adds [a planner of your own](api.md#a-planner-of-your-own). If one gives no usable answer to any seed, the
command ends with 2. After ten seconds without an answer and without `--time-ms`, it says that it is waiting.

## fly

Flies a map whose obstacles change their course, and plans again at every cycle.

```console
$ rrtisan fly lanes -r 10 --samples 3000
planner                        cost % over best   ms/cycle   longest ms    rewired   arrived
contact                     2316.61        0.28       2.19        10.22       74 %     10/10
contact:again               2338.45        0.87       0.91         6.92          -     10/10
rrt-connect                 4217.96       84.16       0.02         0.28          -     10/10
```

`% over best` compares with [the best path in hindsight](flight.md#replanning). `ms/cycle` is the median time to plan in
a cycle and `longest ms` the longest one. `rewired` is the share of the corners of the kept paths that a change reached
and that were set anew.

`--every` sets the seconds between changes, `--share` how many of the moving obstacles change, and `--change` by how
much. [Replanning](flight.md#replanning) explains the three ways.

`--csv` prints one line for each flight: `planner`, `seed`, `changes`, `arrived`, `cost`, `hindsight`, `clearance`,
`cycles`, `cycle_ms`, `longest_ms`, `rewired`, `corners`, `settings`. `changes` is the seed of the changes. `--json` has
every cycle with its path.

## wind

Flies the paths of planners in stronger and stronger wind.

```bash
rrtisan wind city -p taut-rrt-star,informed-rrt-star --speeds 0,4,8,12 --margins 0.8,1.6
```

Every seed has a path, a direction of the wind and gusts of its own, the same ones for every planner. All samples are
used. [Flight](flight.md#what-is-measured) has an example and explains the columns.

`--csv` prints one line for each flight: `planner`, `margin`, `seed`, `wind`, `wind_to`, `gusts`, `arrived`, `touched`,
`crashed_at`, `clearance`, `off`, `tilt`, `energy_j`, `seconds`, `settings`. A path that was not found is a line as
well, with `false` for `arrived`.

## map

```bash
rrtisan map examples                                       # the names that every command takes for a map
rrtisan map check city.rrtmap                              # what is in it, or what is wrong with it
rrtisan map random city new.rrtmap --seed 7 --count 60 --moving 0.25
rrtisan map convert old.jgk new.rrtmap                     # maps of the JGK RRT Simulator
rrtisan map picture plan.pgm plan.rrtmap --tolerance 2     # dark areas become obstacles
```

`map check` also names what has no effect, such as a duration where nothing moves, and an end that is blocked or too far
away for the top speed.

`-` for the file to write prints the map, and `-` for the file to read takes the standard input, also for a picture. So
the commands can follow each other:

```bash
rrtisan map random forest - --seed 3 | rrtisan run - -p taut-rrt-star --all-samples
```

## planners

Lists the planners, the maps that each one works on, and its settings. `--json` prints it for programs. In `-p` the names
may be written as they are shown, `RRT*` for `rrt-star`, in small or capital letters.

## What a command ends with

| | 0 | 1 |
| :--- | :--- | :--- |
| `run` | The path passed the check. | There is no path, or the check failed. |
| `bench` | Every path that was found passed the check. | One failed. |
| `fly` | At least one flight arrived. | None did. |
| `map check` | Start and goal are free, and the goal is near enough. | Otherwise. |

Every command ends with 2 if the request was wrong, with the reason on the standard error, and with 130 after Ctrl C.

## JSON

With `--json` the answer is one object, and that of the first four has the `version` of the program.

| Command | What is in it |
| :--- | :--- |
| `run` | `run`, and with `--fly` the `flight` |
| `bench` | `jobs`, how many ran at a time, and `rows`: `map`, `planner`, `runs`, `solved`, `wrong`, the quarters of `cost`, `first_ms`, `time_ms`, `samples` and `checks`, and every run in `all` |
| `fly` | `flights`: the `name` that was asked for, such as `taut-rrt-star:again`, and `flown` with its `steps` |
| `wind` | `flights`: `planner`, `margin`, `seed`, `wind` and `flight` |
| `map check` | `ok`, `dim`, `obstacles`, `moving`, `edges`, `blocked`, `too_far`, `open`, as [`inspect`](api.md#what-an-answer-has) has them, and `without_effect` |
| `planners` | A list with the `id`, `name`, `source` and `idea` of each, the maps that it takes, and `uses`, its settings |

[What an answer has](api.md#what-an-answer-has) lists the fields of a run and a flight.
