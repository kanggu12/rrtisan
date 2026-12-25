# API

The pages do everything through one address, and so can a script. `rrtisan serve --no-open` starts the program without
opening the browser.

- [Requests](#requests)
- [Operations](#operations)
- [Watching and stopping a run](#watching-and-stopping-a-run)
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

# A file is read with ask(op="read", text=open("my.rrtmap").read())["map"].
city = ask(op="random", kind="city", seed=2, count=40, moving=0.25)["map"]
run = ask(op="run", map=city, settings={"planner": "contact", "samples": 5000, "stop_at_goal": False})["run"]
print(run["cost"], run["verdict"]["ok"], len(run["path"]))
flight = ask(op="fly", map=city, path=run["path"], wind={"speed": 6}, brief=True)["flight"]
print(flight["arrived"], flight["clearance"])
```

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
| `planners` | | `planners`: the list with the settings of each. |
| `read` | `text` of a map file | `map` |
| `write` | `map` | `text` of its file |
| `random` | `kind`, `seed`, `count`, `moving` | `map` |
| `picture` | `width`, `height`, `level`, `tolerance`, and the gray values after the request in [the packed form](#the-packed-form) | `obstacles` |
| `inspect` | `map`, `settings` | Which end lies in an obstacle, the settings that suit the map, which planners cannot take it and why, and how open it is. |
| `run` | `map`, `settings`, `trace` | `run`: the path, its cost, the bound, the cost over time, the counts, the verdict of the check, and a hash that is equal for equal runs. |
| `judge` | `map`, `path` | `verdict` on a path from anywhere. |
| `adopt` | `map`, `path`, `name`, `ms` | `run` made of a path from anywhere. |
| `tighten` | `map`, `path` | `path` pulled tight until nothing gets shorter, its `cost` and `verdict`, whether it is `taut`, and the `gradient` that is left. |
| `fly` | `map`, `path`, `wind` (`speed`, `to`, `gusts`, `seed`), `brief` | `flight`; with `brief` without its course. |
| `drill` | `map`, `settings`, `drill` (`how`, `every`, `change`, `share`, `seed`) | `flown`: a flight with replanning. |
| `union` | `obstacles` | `obstacles` joined into one where they overlap. |
| `untangle` | `obstacles` | `obstacles` whose outlines do not cross themselves. What is enclosed an even number of times is a hole. |
| `subtract` | `from`, `cut` | `obstacles`: the first ones without the area of the others. |
| `hull` | `points` | `corners` and `faces` of their convex hull. |
| `ompl_log` | `name`, `date`, `seed`, `samples`, `setup`, `planners` | `text` of a benchmark log of OMPL. |

[Settings](planners.md#settings) lists what `settings` can have. A name that is not known is an error, and one that the
planner does not use has no effect.

`wind.speed` is in units of the map per second, and `wind.to` the direction in which it blows, in degrees
counterclockwise from the x axis. `drill.how` is `again` for a new plan at every cycle, `once` for the first path to the
end, or `cycle` for Contact Rewiring that keeps its paths. The planner is the one in `settings`.

`planners` of `ompl_log` is a list of pairs, the name of a planner and its runs. A run has `ok`, `cost`, `length`,
`clearance`, `plan_ms`, `post_ms`, `first_ms`, `samples`, `nodes`, `checks`, `segments`, and `gains`, a list of
`samples`, `ms` and `cost` for each better path. The engine has no calendar, so `date` is a text such as `2026-12-25
14:03:00`.

### The packed form

The pages send `Content-Type: application/octet-stream`: four bytes with the length of the JSON, the JSON, and what
follows it. Answers have the same form, with the JSON filled up to a multiple of four bytes and then each array of
32-bit floats with its length in front. `arrays` in the JSON names them in order. With `trace` this is the record of a
search, which would be large as text.

## Watching and stopping a run

Give the request a name of up to 63 characters in the header `X-Run`:

```bash
curl -s http://localhost:8797/api -H 'X-Run: long' -d @request.json > answer.json &
curl -s 'http://localhost:8797/api/progress?long'                # {"samples":183000,"best":2669.96}
curl -s -X POST 'http://localhost:8797/api/stop?long'
```

- `/api/progress?NAME` says how many samples the run has and what its best path costs, or `null` while there is none.
  Without a run of that name the answer is empty, with the status 204.
- `/api/stop?NAME` ends it. The answer of a `run` then has the best path so far, and that of a `drill` is
  `{"error": "stopped"}`.
- A name should be used once at a time: of two runs with the same one, only the later can be stopped.

## A planner of your own

Any program can take part in a comparison:

```bash
rrtisan bench clutter -p bit-star,contact --plug "Mine=python3 my_planner.py" --time-ms 1000 --all-samples -r 10
```

It is started once per run. One line of JSON comes on its standard input:

```json
{ "map": { "format": "rrtmap", "…": "…" }, "seed": 1, "samples": 5000, "time_ms": 1000, "stop_at_goal": false }
```

It prints its answer as JSON:

```json
{ "path": [[60, 300], [410.5, 212], [940, 300]], "ms": 12.5 }
```

The points have a height on maps in space, and the time as the last of four numbers where obstacles move. An empty path
says that none was found. `ms` is how long the search took; without it the whole life of the program counts, with its
start. What it prints on its standard error is shown if it fails. With a limit of time it is ended after three times
that and ten seconds more.

The path is checked and measured like those of the planners inside. One that cuts an obstacle does not count as solved.

[examples/plugs/ompl_planner.py](../examples/plugs/ompl_planner.py) runs the planners of OMPL this way on flat maps. Its
collision checks are written in Python, so its times say nothing about OMPL.

A single path from elsewhere can also be dropped onto the page as CSV or JSON.
