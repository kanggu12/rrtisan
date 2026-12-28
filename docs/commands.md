# Commands

`rrtisan COMMAND --help` lists every option. A map is a file, `-` for the standard input, or the name of an example:
`rrtisan map examples` lists these. Results go to the standard output, and what is wrong to the standard error.

```bash
rrtisan run city                                    # one path
rrtisan bench city -p rrt-star,apex-rrt-star -r 20  # two planners, twenty seeds each
rrtisan map random forest my.rrtmap --seed 7        # a map of your own
```

- [serve](#serve)
- [run](#run)
- [bench](#bench)
- [path](#path)
- [fly](#fly)
- [wind](#wind)
- [study](#study)
- [map](#map)
- [planners](#planners)
- [machine](#machine)
- [page](#page)
- [mcp](#mcp)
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
| `--agents` | Serves [agents](agents.md#over-http) at `/mcp` and lets them and scripts see and change the open pages, also with `--listen` or `--name`. Without those two they are let in anyway, unless it is `--agents=false`. |

[On another machine](install.md#on-another-machine) has examples.

## run

Plans one path and prints the result.

```console
$ rrtisan run city -p apex-rrt-star --all-samples --fly --wind 6
planner     ApexRRT*
length      253.1384
action      2669.9603
bound       2482.3333
clearance   0.8000
check       passed
time        19.257 ms, first path after 0.074 ms
effort      5000 samples, 473 nodes, 7470 collision checks
note        4 rounds, 2 paths pulled tight
flight      12.00 s, up to 1.8640 off the path, clearance 0.5455 at 11.06 s
            tilted by up to 79.1 degrees, 17.0 kJ
            arrived, 0 contacts
run         a2977340afb14dfd
```

| Line | What it says |
| :--- | :--- |
| `length` | Of the path, in the unit of the map. |
| `action` | Only where something moves: [the cost](planners.md#what-they-look-for) that is lowered there. |
| `bound` | What no path on this map can cost less than. |
| `clearance` | The least distance between the vehicle and an obstacle. |
| `turns` | Only with `--set turn=true`: how sharp [the arcs at the corners](turns.md) are. |
| `check` | Whether the path holds when it is measured against the shapes as they were drawn. |
| `time` | For the whole search, and until the first path. It depends on the machine. |
| `effort` | The work of the search. It does not. |
| `note` | What the planner has to say, such as how large its cells were. |
| `flight` | What became of a vehicle with mass that followed the path. |
| `run` | A hash of the path and the counts. It is the same on every machine for the same map and settings, as long as no time limit ends the search. |

The wind comes from behind here, since `--wind-to` is 0, the direction of the x axis. In still air the same flight takes
37.9 kJ. `--json` prints everything, with the path.

`--steps` prints the search instead, as CSV with one line for each step, the same steps that the pages [go
through](guide.md#step-by-step):

```console
$ rrtisan run rocks -p apex-rrt-star --steps > steps.csv
$ head -5 steps.csv
step,x,y,samples,tested,blocked,grown,rewired,gone,again,candidate,tight,best
0,,,0,0,0,0,0,0,0,,,
1,318.51013,76.092545,1,3,1,2,0,0,0,,,
2,137.12216,263.17166,1,1,1,0,0,0,0,,,
3,392.41806,291.428,1,1,1,0,0,0,0,,,
```

| Column | What it is |
| :--- | :--- |
| `x`, `y`, and `z` and `t` if the map has them | The sample that was drawn. |
| `samples` | How many were drawn in this step. |
| `tested`, `blocked` | Lines tested in this step, and those among them that something blocks. |
| `grown`, `rewired`, `gone` | Branches to new nodes, nodes that got another parent, and branches that were taken away. |
| `again` | 1 where the planner begins anew, as at every restart. |
| `candidate`, `tight` | The cost of a path that was found, or that is being pulled tight. |
| `best` | The cost of the best path so far, where it gets better. |

The options that `run`, `bench`, `fly` and `wind` share:

| Option | What it sets |
| :--- | :--- |
| `--samples N`, `--time-ms T` | The end of the search. Without them it is 5000 samples, and no limit of time. With a time alone it goes on until that is over. |
| `--all-samples` | Goes on after the first path. |
| `--step L`, `--margin D` | The greatest length of a branch, and the distance to the obstacles in place of the one in the map. |
| `--post NAME` | [The improvement of the finished path](planners.md#improving-a-finished-path). In `fly` that of every new plan. |
| `--set NAME=VALUE` | [Any other setting](planners.md#settings), as often as needed. |

An option that would change nothing is refused, such as a step length for planners that have none. Commands and
[API](api.md) stop at the first path unless they are told otherwise; the [defaults of the
pages](planners.md#where-the-pages-differ) are others.

## bench

Runs every planner with many seeds and prints medians and quarters.

```console
$ rrtisan bench clutter -p rrt-star,apex-rrt-star -r 10 --time-ms 100 --all-samples --samples 1000000
clutter, 10 seeds, 16 at a time
                            solved        cost     quarter    three q.   first ms    time ms    checks
RRT*                         10/10     897.685     897.445     897.880      0.800    100.271     78772
ApexRRT*                     10/10     894.921     894.921     894.921      0.079    100.649     55921
```

Half of the runs cost less than `cost`, a quarter of them less than `quarter` and three quarters less than `three q.`

```bash
rrtisan bench clutter city -r 50 --time-ms 200 --all-samples
rrtisan bench city -p rrt-star,apex-rrt-star --csv > city.csv
rrtisan bench clutter --spread -r 100
rrtisan bench clutter --ompl-log logs
```

`-p all` takes every planner that suits the map, which is also what happens without `-p`.

### One planner with several settings

Settings of one planner alone stand behind its name, with a `+` between them. They go before those for all planners:

```console
$ rrtisan bench clutter -p rrt-star,rrt-star:gamma=390+reach=72,rrt-star:mutual=true -r 50 -j 8 --all-samples --duels
clutter, 50 seeds, 8 at a time
                            solved        cost     quarter    three q.   first ms    time ms    checks
RRT*                         50/50     902.649     901.116     903.536      0.097      8.286     14176
RRT* gamma=390 reach=72      50/50     944.047     935.050     956.200      0.087      5.770     10340
RRT* mutual=true             50/50     899.162     898.393     899.750      0.121     23.108     45828
% of seeds won against          1      2      3
1 RRT*                          -    100      0
2 RRT* gamma=390 reach=72       0      -      0
3 RRT* mutual=true            100    100      -
```

`--duels` adds the lower part: on how many of the same seeds the planner of the row finds a better path than the one
with the number of the column. A seed on which both cost the same counts half for each, and one on which neither has a
path is left out.

### Several maps

After several maps comes what they have in common. `papers` stands for [the ten maps of two
papers](maps.md#maps-of-two-papers), `papers-3d` for the same ten in 3D and `papers-moving` for those [among
drones](maps.md#among-drones), unless a file has that name:

```console
$ rrtisan bench papers -p rrt,rrt-connect,tri-rrt,tri-rrt-connect -r 50 --step 30 --set goal_bias=0 --samples 200000
[…]
all 10 maps
                              maps      solved % over best
RRT                             10     500/500       38.12
RRT-Connect                     10     500/500       21.72
Triangular RRT                  10     500/500        8.57
Triangular RRT-Connect          10     500/500        6.18
```

For `% over best` the median cost of a planner on a map is compared with the best run that anyone had there, and the
median of that over the maps is printed. With `--spread` it is the average cost. `maps` counts those that the planner
could take.

### Tables for a paper

`--table latex` or `--table markdown` prints a table in place of the text: of the planners if there is one map, and of
maps and planners if there are several. The best cost of each map is bold. With `--spread` it has averages in place of
medians, and on one map the least and the greatest in place of the quartiles. The LaTeX needs the package `booktabs`.

```console
$ rrtisan bench clutter forest city -p rrt-connect,rrt-star,apex-rrt-star -r 20 -j 8 \
    --time-ms 100 --all-samples --table markdown
| Map | RRT-Connect | RRT\* | ApexRRT\* |
| :--- | ---: | ---: | ---: |
| clutter | 1,021.98 | 897.43 | **894.92** |
| forest | 179.59 | 153.38 | **148.51** |
| city | 3,556.36 | 2,989.34 | **2,669.96** |
| Solved | 100.0 % | 100.0 % | 100.0 % |
| Over the best | 20.9 % | 3.3 % | 0.0 % |
```

### Files and speed

Each run has one thread. `-j` says how many run at the same time; without it these are half of the logical processors,
because two runs on one core would slow each other down. [Measuring](measuring.md) explains the columns.

In a terminal a comparison that takes longer than two seconds says on the standard error which map and planner is done.

A path that fails the check is counted as `wrong` in its row.

`--csv` prints one line for each run instead: `map`, `planner`, `seed`, `solved`, `cost`, `length`, `clearance`,
`first_ms`, `plan_ms`, `post_ms`, `samples`, `nodes`, `checks`, `hash`, `settings`. A run without a path has no `cost`
and no `length`. The last column has every setting that is not the usual one and that the planner looks at, in the form
that `--set` takes. The CSV that the pages save has the same columns. `--json` has the quarters of each planner and all
its runs with their paths.

`--spread` prints the least, the average and the greatest cost, number of samples and time of each planner instead.

`--ompl-log` writes a log for each map. OMPL's `ompl_benchmark_statistics.py`, which comes with `pip install ompl`,
turns it into the database that [Planner Arena](https://plannerarena.org) reads.

`--plug` adds [a planner of your own](api.md#a-planner-of-your-own), which takes part whether `-p` names it or not; `-p
Mine` runs it alone. What it does not tell of its search is `-` in the table and empty in the CSV. If one gives no
usable answer to any seed, the command ends with 2. After ten seconds without an answer and without `--time-ms`, it says
that it is waiting.

## path

Takes a path from a file, checks and measures it, and prints what `run` prints of one of its own.

```console
$ rrtisan run spiral -p rrt --step 30 --samples 200000 --json > spiral.json
$ rrtisan path spiral spiral.json --post contact
planner     RRT
length      1225.1030
bound       329.9470
clearance   0.0000
check       passed
time        9.682 ms, first path after 9.116 ms
note        taut: every corner obeys the contact law
run         69e80f14a7c1e72b
```

The file is what `run --json` prints, [the answer of a planner of your own](api.md#a-planner-of-your-own), a list of
points as JSON, or a table with a point in each line, with commas, semicolons or blanks between its numbers. `-` reads
it from the standard input. A point is `x, y`, on maps in space `x, y, z`, and where obstacles move `x, y, z, t`.

`--post` improves it, with `--set post_mode=…` and `--set epsilon=…`; a path that fails the check stays as it is.
`--set turn=true` puts [an arc at every corner](turns.md) before the check. The file of a run with arcs has them already.
`--margin`, `--fly`, the wind and `--json` are those of `run`.

## fly

Flies a map whose obstacles change their course, and plans again at every cycle.

```console
$ rrtisan fly lanes -r 10 --samples 3000
planner                        cost % over best   ms/cycle   longest ms    rewired   arrived
ApexRRT*                    2333.05        0.60       0.27         0.92       76 %     10/10
ApexRRT*:again              2357.53        0.38       0.31         1.32          -     10/10
RRT-Connect                 4217.96       84.16       0.01         0.17          -     10/10
```

`% over best` compares with [the best path in hindsight](flight.md#replanning). `ms/cycle` is the median time to plan in
a cycle and `longest ms` the longest one. `rewired` is the share of the corners of the kept paths that a change reached
and that were set anew.

`--every` sets the seconds between changes, `--share` how many of the moving obstacles change, and `--change` by how
much. [Replanning](flight.md#replanning) explains `:again`, `:once` and what RRTX does.

`--csv` prints one line for each flight: `planner`, `seed`, `changes`, `arrived`, `cost`, `hindsight`, `clearance`,
`cycles`, `cycle_ms`, `longest_ms`, `rewired`, `corners`, `settings`. `changes` is the seed of the changes. `--json` has
every cycle with its path.

## wind

Flies the paths of planners in stronger and stronger wind.

```bash
rrtisan wind city -p apex-rrt-star,informed-rrt-star --speeds 0,4,8,12 --margins 0.8,1.6
```

Every seed has a path, a direction of the wind and gusts of its own, the same ones for every planner. All samples are
used. [Flight](flight.md#what-is-measured) has an example and explains the columns.

`--csv` prints one line for each flight: `planner`, `margin`, `seed`, `wind`, `wind_to`, `gusts`, `arrived`, `touched`,
`crashed_at`, `clearance`, `off`, `tilt`, `energy_j`, `seconds`, `settings`. A path that was not found is a line as
well, with `false` for `arrived`.

## study

Eight experiments that take ApexRRT\* apart, on any map. [Studies](studies.md) explains each of them with an example.

```bash
rrtisan study contacts city                            # the law at every contact of the best path
rrtisan study rules city -r 500 --csv > rules.csv      # what each rule leaves of the length
rrtisan study search city --only 3,14 --bare           # the size of the proof for these two obstacles
rrtisan study change lanes --by 0,0.4                  # one obstacle turns
rrtisan study samples city --most 1000000              # how many samples it takes to hit a contact
```

| Experiment | Options of its own |
| :--- | :--- |
| `contacts` | |
| `rules` | `--runs` (200), `--tries` of the shortcuts (4000) |
| `search` | `--only` names or numbers of obstacles, `--bare`, `--most` problems (1000000) |
| `action` | `--contact` |
| `change` | `--contact`, `--by` a change of velocity, `--from` a time |
| `samples` | `--contact`, `--most` points (100000), `--repeats` (100) |
| `steps` | `--most` steps of the finest grid (1000) |
| `ways` | |

All of them take the settings of `run`, `--csv` and `--json`. `--path` gives those that look at one path another one
than the best that the planner finds.

## map

```bash
rrtisan map examples                                       # the names that every command takes for a map
rrtisan map check city.rrtmap                              # what is in it, or what is wrong with it
rrtisan map random city new.rrtmap --seed 7 --count 60 --moving 0.25
rrtisan map convert old.jgk new.rrtmap                     # maps of the JGK RRT Simulator
rrtisan map picture plan.pgm plan.rrtmap --tolerance 2     # dark areas become obstacles
rrtisan map free clutter < lines.json                      # which lines are free
```

`map check` also names what has no effect, such as a duration where nothing moves, and an end that is blocked or too far
away for the top speed.

`map free` is a collision test for a program of your own. What only touches is free, as for the check of a path. Each line of its input is a JSON
list, and the answer to it comes at once, so one process can be asked again and again. An entry is a point at which the
vehicle would be, or a line or a whole path that it would take:

```console
$ echo '[[[60, 300], [940, 300]], [[60, 300], [60, 200]], [[500, 300]]]' | rrtisan map free clutter
[false,true,false]
```

Where obstacles move, every point needs its time as the last of four numbers.

`-` for the file to write prints the map, and `-` for the file to read takes the standard input, also for a picture. So
the commands can follow each other:

```bash
rrtisan map random forest - --seed 3 | rrtisan run - -p apex-rrt-star --all-samples
```

## planners

Lists the planners, the maps that each one works on, and its settings. `only moving` stands for those that need
obstacles that move. `--json` prints it for programs. In `-p` the names may be written as they are shown, `RRT*` for
`rrt-star`, in small or capital letters.

## machine

Tells how many threads runs have, and [which graphics card](install.md#with-a-graphics-card) ApexRRT\* uses or why there
is none. `--json` prints it for programs.

```text
threads     32
graphics    NVIDIA GeForce RTX 4090
```

## page

Sees and changes the page that is open in the browser. Of several it is the one that was in front last.

```bash
rrtisan page see --picture page.png                                      # what is there, as JSON, and the map as a picture
rrtisan page see --map > mine.rrtmap                                     # only its map, as a file
rrtisan page show --map city --planner bit-star --set samples=20000 --plan
rrtisan page show --map maze --path run.json --time 2.5               # a path on it, at a moment of its flight
```

`show` takes any of `--map`, `--path` (a file as [`path`](#path) reads it), `--page`, `--planner`, `--set`, `--plan`, `--time`
and `--view` (`2D`, `3D` or `whole`). A path is shown on the page `plan`. A map that takes the place of another one can be undone on the page. `--picture` writes a
new file and leaves one that is there alone. `--at` names the server if it is not `http://localhost:8797`.

## mcp

Serves an AI agent over the standard input and output, which starts this command by itself: [Agents](agents.md) has how to set
it up. `--at` names the server whose page the agent sees, if it is not `http://localhost:8797`.

## What a command ends with

| | 0 | 1 |
| :--- | :--- | :--- |
| `run` | The path passed the check. | There is no path, or the check failed. |
| `path` | The path passed the check. | It failed. |
| `bench` | Every path that was found passed the check. | One failed. |
| `fly` | At least one flight arrived. | None did. |
| `map check` | Start and goal are free, and the goal is near enough. | Otherwise. |

Every command ends with 2 if the request was wrong, with the reason on the standard error, and with 130 after Ctrl C.

## JSON

With `--json` the answer is one object, and those of `run`, `path`, `bench`, `fly`, `wind` and `study` have the
`version` of the program.

| Command | What is in it |
| :--- | :--- |
| `run`, `path` | `run`, and with `--fly` the `flight` |
| `bench` | `jobs`, how many ran at a time; `rows`, `duels` and `over`, see below |
| `fly` | `flights`: the `name` that was asked for, such as `apex-rrt-star:again`, and `flown` with its `steps` |
| `wind` | `flights`: `planner`, `margin`, `seed`, `wind` and `flight` |
| `study` | `study`: the [answer of the experiment](api.md#studies) |
| `map check` | `ok`, `dim`, `obstacles`, `moving`, `edges`, `blocked`, `too_far`, `open`, as [`inspect`](api.md#what-an-answer-has) has them, and `without_effect` |
| `planners` | A list with the `id`, `name`, `source` and `idea` of each, the maps that it takes, and `uses`, its settings |

In `bench`:

- A row has the `map`, the `planner`, its `name` in the table, `runs`, `solved` and `wrong`, and every run in `all`.
  `cost`, `first_ms`, `time_ms`, `samples` and `checks` have `min`, `q1`, `median`, `q3`, `max` and `mean`, which are
  `null` if there is nothing to count.
- An entry of `duels` has the `map`, the `names` of its planners, and as `share` a row for each of them: on which part
  of the seeds it beats each of the others.
- An entry of `over` has the `name`, `maps`, `runs`, `solved` and `over_best`, the share by which the costs lie over the
  best ones.

The JSON that the page **Compare** saves has the same `rows` and `duels`.

[What an answer has](api.md#what-an-answer-has) lists the fields of a run and a flight.
