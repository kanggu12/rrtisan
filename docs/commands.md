# Commands

`rrtisan COMMAND --help` lists every option. A map is a file, `-` for the standard input, or the name of an example:
`rrtisan map examples` lists these.

- [serve](#serve)
- [run](#run)
- [bench](#bench)
- [fly](#fly)
- [wind](#wind)
- [map](#map)
- [planners](#planners)

## serve

What `rrtisan` does without a command: it starts the pages and opens them in the browser.

```bash
rrtisan serve --port 9000 --no-open
```

The usual port is 8797. If it is taken, another free one is used, and the address is printed.

## run

Plans one path and prints the result.

```console
$ rrtisan run city -p contact --all-samples --fly --wind 6
planner     Contact Rewiring
length      253.4607
action      2676.7626
bound       2482.3333
clearance   0.8000
check       passed
time        4.516 ms, first path after 2.452 ms
effort      5857 samples, 692 nodes, 6059 collision checks
note        2 rounds, 2 paths pulled tight
flight      12.00 s, up to 5.5480 off the path, clearance 0.6961 at 11.06 s
            tilted by up to 80.9 degrees, 13.8 kJ
            arrived, 0 contacts
run         9f637ee0af8251bb
```

The last line is a hash of the path and the counts. It is the same on every machine for the same map and settings, as
long as no time limit ends the search.

`--json` prints everything, with the path. The command ends with 1 if no path was found or the check failed, and with 2 if
the request was wrong.

## bench

Runs every planner with many seeds and prints medians and quarters.

```bash
rrtisan bench clutter city -r 50 --time-ms 200 --all-samples --samples 20000000
rrtisan bench city -p rrt-star,contact --csv > city.csv
rrtisan bench clutter --ompl-log logs
```

Each run has one thread. `-j` says how many run at the same time; without it these are half of the logical processors,
because two runs on one core would slow each other down. [Measuring](measuring.md) explains the columns.

A path that fails the check is counted as `wrong` in its row, and the command then ends with 1.

`--csv` prints one line for each run instead: `map`, `planner`, `seed`, `solved`, `cost`, `length`, `clearance`,
`first_ms`, `plan_ms`, `post_ms`, `samples`, `nodes`, `checks`, `hash`.

`--ompl-log` writes a log for each map. OMPL's `ompl_benchmark_statistics.py`, which comes with `pip install ompl`, turns it
into the database that [Planner Arena](https://plannerarena.org) reads.

`--plug` adds [a planner of your own](api.md#a-planner-of-your-own).

## fly

Flies a map whose obstacles change their course, and plans again at every cycle.

```console
$ rrtisan fly city -r 5 --time-ms 100
planner                        cost over best   ms/cycle   longest ms    rewired   arrived
contact                     2677.69     0.03%       4.22        15.89        0 %       5/5
contact:again               2677.69     0.03%       0.82        14.26          -       5/5
rrt-connect                 4144.99    54.85%       0.06         6.49          -       5/5
```

`over best` compares with the best path in hindsight. `ms/cycle` is the median time to plan in a cycle and `longest ms` the
longest one. `rewired` is the share of the corners of the kept paths that a change reached and that were set anew.

`--every` sets the seconds between changes, `--share` how many of the moving obstacles change, and `--change` by how much.
[Planning again](flight.md#planning-again) explains the three ways.

## wind

Flies the paths of planners in stronger and stronger wind.

```bash
rrtisan wind city -p contact,informed-rrt-star --speeds 0,4,8,12 --margins 0.8,1.6
```

## map

```bash
rrtisan map check city.rrtmap                              # what is in it, or what is wrong with it
rrtisan map random city new.rrtmap --seed 7 --count 60 --moving 0.25
rrtisan map convert old.jgk new.rrtmap                     # maps of the JGK RRT Simulator
rrtisan map picture plan.pgm plan.rrtmap --tolerance 2     # dark areas become obstacles
```

## planners

Lists the planners, the maps that each one works on, and its settings. `--json` prints it for programs.
