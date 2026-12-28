# API

The pages do everything through one address, and so can a script. `rrtisan serve --no-open` starts the program without
opening the browser. An AI agent gets to the same functions through [the tools made for it](agents.md).

- [Requests](#requests)
- [Operations](#operations)
- [What an answer has](#what-an-answer-has)
- [Watching and stopping a run](#watching-and-stopping-a-run)
- [The page that is open](#the-page-that-is-open)
- [A planner of your own](#a-planner-of-your-own)

## Requests

A request is a `POST` to `/api` with a JSON object that names the operation in `op`. The answer is JSON too, and
`{"error": "…"}` if something was wrong.

```bash
curl -s http://localhost:8797/api -d '{"op": "random", "kind": "forest", "seed": 3, "count": 50}'
```

In Python, with nothing to install:

```python
import json, urllib.request

def ask(**request):
    r = urllib.request.Request("http://localhost:8797/api", json.dumps(request).encode())
    answer = json.load(urllib.request.urlopen(r))
    if "error" in answer:
        raise ValueError(answer["error"])
    return answer

# An example is ask(op="examples", id="clutter")["map"], and a file is read with
# ask(op="read", text=open("my.rrtmap").read())["map"].
city = ask(op="random", kind="city", seed=2, count=40, moving=0.25)["map"]
run = ask(op="run", map=city, settings={"planner": "apex-rrt-star", "samples": 5000, "stop_at_goal": False})["run"]
print(run["cost"], run["verdict"]["ok"], len(run["path"]))
flight = ask(op="fly", map=city, path=run["path"], wind={"speed": 6}, brief=True)["flight"]
print(flight["arrived"], flight["clearance"])
```

It prints `2482.6612321387643 True 3`, and then what became of the flight.

The server keeps to these limits:

| What | Limit |
| :--- | :--- |
| Address | `127.0.0.1` and `[::1]`. A request with another `Host` or `Origin` gets 403. |
| Size of a request | 80 MB |
| Connections at once | 256. One that says nothing for a minute is closed. |

The status is 200 for every answer, also for one with an `error`; 413 for a request that is too large, 400 for one that
is none, and 500 if the engine failed. A run ends when the one who asked for it goes away.

## Operations

`map` is a map in the form of [its file](maps.md), and `path` a list of points `[x, y]`, `[x, y, z]` or `[x, y, z, t]`.
On a map with moving obstacles every point needs its time, for a path that is flown or pulled tight. On a flat map the
height is left out of account.

| `op` | Takes | Gives |
| :--- | :--- | :--- |
| `planners` | | `planners`: the list with the settings that each one looks at, and `settings`: the usual value of every setting. |
| `machine` | | `threads`: how many there are. `gpu`: the name of [the graphics card](install.md#with-a-graphics-card), or `null`, and then `why` there is none. |
| `examples` | `id` or nothing | `map`: the example of that name. Without `id` `examples`: the `id`, `name`, `dim` and `obstacles` of each, and whether anything is `moving`. |
| `read` | `text` of a map file | `map` |
| `write` | `map` | `text` of its file |
| `random` | `kind`, `seed`, `count` (40), `moving` (0) | `map` |
| `picture` | `width`, `height`, `level` (128), `tolerance` (1), and the gray values after the request in [the packed form](#the-packed-form) | `obstacles` |
| `inspect` | `map`, `settings` | Which end lies in an obstacle, the settings that suit the map, which planners cannot take it and why, and how open it is. |
| `run` | `map`, `settings`, `trace` | `run`: the path, its cost, the bound, the cost over time, the counts, the verdict of the check, and a hash that is equal for equal runs. |
| `judge` | `map`, `path`, `turn` (none) | `verdict` on a path from anywhere. |
| `free` | `map`, `lines` | `free`: for each of the `lines` whether the vehicle can take it. What only touches is free, as for the check of a path. A line is a list of points: one for a place, two for a line, more for a whole path. |
| `adopt` | `map`, `path`, `name` (empty), `ms` (0), `samples`, `nodes`, `checks` (0, which stands for not told), `gains` (none), `settings` | `run` made of a path from anywhere. Of the settings `post`, `post_mode`, `epsilon` and those of [turns](turns.md) count: the path is improved if it passes the check. |
| `tighten` | `map`, `path` | `path` pulled tight until nothing gets shorter, its `cost` and `verdict`, whether it is `taut`, and the `gradient` that is left. |
| `fly` | `map`, `path`, `turn` (none), `wind` (`speed` (0), `to` (0), `gusts` (1), `seed` (1)), `brief` (no) | `flight`; with `brief` without its course. |
| `drill` | `map`, `settings`, `drill` (`how`, `every` (1), `change`, `share` (0.3), `seed` (1)) | `flown`: a flight with replanning. |
| `study` | `map`, `settings`, `study` (`what`, and [what that takes](#studies)) | `study`: the numbers of one of [eight experiments](studies.md). |
| `union` | `obstacles` | `obstacles` joined into one where they overlap. |
| `untangle` | `obstacles` | `obstacles` whose outlines do not cross themselves. What is enclosed an even number of times is a hole. |
| `subtract` | `from`, `cut` | `obstacles`: the first ones without the area of the others. `common`: the area that both have, which is what stays over and under a window. |
| `hull` | `points` | `corners` and `faces` of their convex hull. |
| `table` | `maps`, `form` (`markdown`, or `latex`), `mean` (averages in place of medians) | `text`: the table that `rrtisan bench --table` prints. `maps`: for each one the `rows` and `duels` of [`bench --json`](commands.md#json). `over`: the same as there. |
| `ompl_log` | `name`, `date`, `seed`, `samples`, `setup`, `planners` | `text` of a benchmark log of OMPL. |

What stands in brackets is taken if it is left out. `union`, `untangle` and `subtract` look at the outlines alone: their
answers have `outline` and `holes`, without name, height or motion.

`moving` of `random` is a share, and counts for `clutter` and `city` only.

[Settings](planners.md#settings) lists what `settings` can have. A name that is not known is an error, and one that the
planner does not use has no effect.

`wind.speed` is in units of the map per second, and `wind.to` the direction in which it blows, in degrees
counterclockwise from the x axis. `drill.how` is `again` for a new plan at every cycle, `once` for the first path to the
end, or `cycle` for ApexRRT\* that keeps its paths and RRTX that keeps its graph; left out it is `cycle` for these two
and `again` for the others. `drill.change` is six hundredths of the top speed. The planner is the one in `settings`.

`planners` of `ompl_log` is a list of pairs, the name of a planner and its runs. A run has `ok`, `cost`, `length`,
`clearance`, `plan_ms`, `post_ms`, `first_ms`, `samples`, `nodes`, `checks`, `segments`, and `gains`, a list of
`samples`, `ms` and `cost` for each better path. `maps` of `table` is a list of pairs as well, the name of a map and
such a list of planners: `[["clutter", [["RRT*", [{…}, {…}]]]]]`. The engine has no calendar, so `date` is a text such
as `2026-12-25 14:03:00`.

## What an answer has

A `run`:

| Field | What it is |
| :--- | :--- |
| `path` | Points `[x, y, z, t]`, the corners of the path |
| `turn`, `curve` | Only with [arcs](turns.md): how sharp they are, as `{"radius": 100}` or `{"accel": 9}`, and points along the way that is flown. `judge` and `fly` take this `turn` together with `path`. |
| `cost`, `bound` | What the path costs, and what no path can cost less than |
| `verdict` | The check, see below |
| `gains` | Each better path, with its `samples`, `ms` and `cost` |
| `counts` | `samples`, `nodes`, `checks`, `first_samples`, `first_ms`, `plan_ms`, `post_ms`. In the run of a planner from outside a 0 for one of the first three says that it was not told. |
| `settings`, `values` | What was asked for, and what was chosen where nothing was given |
| `raw` | The path before it was improved, with `post` |
| `hash`, `map`, `note` | Of the path and the counts, of the map, and a word of the planner |

A `verdict`: `ok`, or `fault` with the reason in words, and `fault_by`, the index of the obstacle that it is about, counted
from 0 (the words count from 1, as the pages do); `clearance`, where it is least (`at`, the number of the segment
with the share of it) and to which obstacle (`nearest`, counted from 0); `length`, and where something moves `action`,
`duration` and `top_speed`.

A `flight`: `arrived`, `hit`, `broken` (when it crashed), `clearance` and `closest_at`, `off` (how far it was from the
path), `seconds`, `top_speed`, `top_accel`, `top_tilt`, `energy` in joules, `jerk` and `contacts`. Without `brief` it
has `track` as well, with `[t, x, y, z, vx, vy, vz, qx, qy, qz, qw]` about fifty times per second, and beside it
`accel`, `near`, `apart`, `thrust` and `air`.

What `inspect` gives:

| Field | What it is |
| :--- | :--- |
| `blocked` | `start`, `goal` or both, if they lie in an obstacle or too close to one |
| `too_far` | The seconds that the way takes at top speed, if that is more than the map gives; otherwise `null` |
| `refused` | For each planner that cannot take the map, or the turns if the settings ask for them, why |
| `values` | The settings that suit the map |
| `moving`, `bodies`, `parts`, `edges` | Whether anything moves, and what the obstacles have become |
| `floor`, `open` | The bound, and [how open the map is](maps.md#the-examples) |

### Studies

`study` in a request says which experiment, and has what [`rrtisan study`](commands.md#study) takes as options:

```python
rules = ask(op="study", map=city, settings={"samples": 20000}, study={"what": "rules", "runs": 500})["study"]
print(rules["best"], sorted(r["tight"] for r in rules["runs"])[250])
```

| `what` | Takes | Gives |
| :--- | :--- | :--- |
| `contacts` | `path` | `cost`, `path`, and `contacts`: for each one the `obstacle`, the `edge`, the event `at`, the `line` of the edge, the speeds `before` and `after` as the obstacle sees them, the velocities `along` the edge, the `jump`, and the `section` across the edge: the relative velocities `before` and `after` and the directions of the two `faces`, each as a part to the right, one upward and one along the edge, with the obstacle below. |
| `rules` | `runs`, `tries` | `best`, `floor`, and `runs` with the costs `first`, `shortcut`, `contracted` and `tight`. `orders`: how many `runs` end in each order of `contacts`, at what `cost`, and a `path`. |
| `search` | `sets` of names, `bare`, `most` | `sets`: for each one the `edges`, `contacts`, `cost` and `path`, and as `ruled` and `bare` the `problems` with the rule about neighbors and without it, how many were `open` at each length, and whether the search is `done`. |
| `action` | `path`, `contact` | `least` and `more`, the cost over that for every time in `t` and every place in `s`; `start` and `best`, the place and time after contraction and in the end. |
| `change` | `path`, `contact`, `by`, `from` | The path `before` and `after`, how far each of the `contacts` `moved` and the `bound` for it, and `intervals`: the `share` of the `gain` that rewiring so many `contacts` brings. `map` is the changed one. |
| `samples` | `path`, `contact`, `most`, `repeats` | `rows` with the `low`, `middle` and `high` quarter of the loss for each number of `samples`, and the `slope`. |
| `steps` | `path`, `most` | `rows` with the `loss` and its `bound` for each number of `steps`. |
| `ways` | `path` | `cost` and `path`, the best one that is known, how many `tries` and `drafts` it took to come to it, and `turns`: each path that was better than all before, with its `tries`, `drafts`, `cost` and `path`, and as `rows` the choices that led to it. Such a row has the `draft`, its `cost`, the `obstacle` in its way, the `ways` around it with the `cost`, the `share` that the network gives, the twelve numbers that it `sees` and the `path` of each, and as `right` the number of the one that was taken, counted from 0. |

Contacts count from 1 along the path, and obstacles from 0. What stands after **Takes** can be left out.

### The packed form

The pages send `Content-Type: application/octet-stream`: four bytes with the length of the JSON, the JSON, and what
follows it. Answers have the same form, with the JSON filled up to a multiple of four bytes and then each array of
32-bit floats with its length in front. All lengths are 32-bit integers, with the lowest byte first. `arrays` in the
JSON names the arrays in order. With `trace` this is [the record of a search](architecture.md#the-record-of-a-search),
which would be large as text: an answer in plain JSON only names the arrays.

## Watching and stopping a run

Give the request a name of up to 64 characters in the header `X-Run`:

```bash
{ printf '{"op": "run", "settings": {"planner": "rrt-star", "samples": 5000000, "stop_at_goal": false}, "map": '
  rrtisan map random clutter - --seed 3
  printf '}'; } > request.json
curl -s http://localhost:8797/api -H 'X-Run: long' -d @request.json > answer.json &
curl -s 'http://localhost:8797/api/progress?long'                # {"samples":183040,"best":931.8}
curl -s -X POST 'http://localhost:8797/api/stop?long'
```

- `/api/progress?NAME` says how many samples the run has and what its best path costs, or `null` while there is none.
  Without a run of that name the answer is empty, with the status 204.
- `/api/stop?NAME` ends it. The answer of a `run` then has the best path so far, and that of a `drill` is
  `{"error": "stopped"}`, and so is that of a `study`.
- A name should be used once at a time: of two runs with the same one, only the later can be stopped.

## The page that is open

A `POST` to `/api/page` asks the page that is open in the browser; of several it is the one that was in front last.

```bash
curl -s http://localhost:8797/api/page -d '{"do": "see"}'
curl -s http://localhost:8797/api/page -d '{"do": "show", "planner": "bit-star", "settings": {"samples": 20000}, "plan": true}'
```

`see` gives what is there. `show` changes what the request names, waits until it is planned, and gives the same.

| Of `see` | What it is |
| :--- | :--- |
| `page` | `plan`, `map`, `compare`, `flight` or `study` |
| `map`, `saved` | The map, and whether it is as it was opened or saved |
| `planner`, `seed`, `settings` | What the next run is planned with; of the settings those that are not as usual |
| `run` | The run that is shown, or `null`: its `map` and `path`, the name of its planner in `by`, its `turn` and `ms`, and unless it came from a file its `settings`, `hash`, `samples` and `first_ms` |
| `planning`, `time`, `view` | Whether a run goes on, the moment of the flight in seconds, and `2D` or `3D` |
| `cannot_plan` | Why the chosen planner cannot take the map, or why nothing came of `plan` |
| `fault` | What is wrong with the map, if anything is |
| `picture` | The map as it is seen, as a PNG file in base64, if the request has `"picture": true` |

| Of `show` | What it does |
| :--- | :--- |
| `map` | Puts a map in the place of the one that is there. It can be undone on the Map page. |
| `run` | Shows a path on the map, on the page `plan`: an object with `path`, and `by`, `ms` and `turn` if they are known. With the `settings` and the `hash` of a run it is made again, so that its search can be played |
| `page` | Goes to a page |
| `planner`, `seed`, `settings` | Sets them; `null` in place of a setting makes it the usual one |
| `plan` | With `true`, plans |
| `time`, `view` | Goes to a moment of the flight, or to its end if that is earlier, and looks from above (`2D`), in perspective (`3D`) or at the `whole` map |

Where other computers can reach the server the answer is 403 [until agents are let in](agents.md#over-http).

## A planner of your own

Any program can take part in a comparison:

```bash
rrtisan bench clutter -p bit-star,apex-rrt-star --plug "Mine=python3 my_planner.py" --time-ms 1000 --all-samples -r 10
```

It is started once per run. One line of JSON comes on its standard input:

```json
{ "map": { "format": "rrtmap", "…": "…" }, "seed": 1, "samples": 5000, "time_ms": 1000, "stop_at_goal": false, "turn": null }
```

It prints its answer as JSON:

```json
{ "path": [[60, 300], [410.5, 212], [940, 300]], "ms": 12.5, "samples": 830, "checks": 2100 }
```

`time_ms` is `null` without a limit of time. `turn` is `null` for a vehicle that turns on the spot. With `--set turn=true` it
says how sharp the arcs may be, as `{"radius": 100}` or `{"accel": 9}`, and the points of the path are the corners that get
these arcs.

The points have a height on maps in space, and the time as the last of four numbers where obstacles move. An empty path
says that none was found.

Everything but the path may be left out:

| Name | What it is |
| :--- | :--- |
| `ms` | How long the search took. Without it the whole life of the program counts, with its start. |
| `samples`, `nodes`, `checks` | The work of the search. What is not told is `-` in the table and empty in the CSV. |
| `gains` | Each better path on the way, as a list of `samples`, `ms` and `cost`. The first one gives the time of the first path, and the others the course of the cost in the log for OMPL. |

Nothing but the answer may come on the standard output. What it prints on its standard error is shown if it fails. With
a limit of time it is ended after three times that and ten seconds more, and with it everything that it has started.
Without a limit it may take as long as it likes.

The path is checked and measured like those of the planners inside, and `--post` improves it. One that cuts an obstacle
does not count as solved. For the collisions of a search the operation `free` and [`rrtisan map free`](commands.md#map)
have a test with the shapes of the planners inside.

[examples/plugs/ompl_planner.py](../examples/plugs/ompl_planner.py) runs the planners of OMPL this way on flat maps. Its
collision checks are written in Python, so its times say nothing about OMPL.

A single path from elsewhere can also be dropped onto the page as CSV or JSON, or given to [`rrtisan
path`](commands.md#path).
