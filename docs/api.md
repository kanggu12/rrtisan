# API

The pages do everything through one address, and so can a script. `rrtisan serve --no-open` starts the program without
opening the browser.

- [Requests](#requests)
- [Operations](#operations)
- [Stopping a run](#stopping-a-run)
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

city = ask(op="read", text=open("examples/city.rrtmap").read())["map"]
run = ask(op="run", map=city, settings={"planner": "contact", "samples": 5000, "stop_at_goal": False})["run"]
print(run["cost"], run["verdict"]["ok"], len(run["path"]))
flight = ask(op="fly", map=city, path=run["path"], wind={"speed": 6}, brief=True)["flight"]
print(flight["arrived"], flight["clearance"])
```

The program listens on this machine only, and answers pages from no other address. A request may have up to 80 MB.

## Operations

`map` is a map in the form of [its file](maps.md), and `path` a list of points `[x, y]`, `[x, y, z]` or `[x, y, z, t]`.

| `op`       | Takes                                                                                                                 | Gives                                                                                                                                    |
| :--------- | :-------------------------------------------------------------------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------- |
| `planners` |                                                                                                                       | `planners`: the list with the settings of each.                                                                                          |
| `read`     | `text` of a map file                                                                                                  | `map`                                                                                                                                    |
| `write`    | `map`                                                                                                                 | `text` of its file                                                                                                                       |
| `random`   | `kind`, `seed`, `count`, `moving`                                                                                     | `map`                                                                                                                                    |
| `picture`  | `width`, `height`, `level`, `tolerance`, and the gray values after the request in [the packed form](#the-packed-form) | `obstacles`                                                                                                                              |
| `inspect`  | `map`, `settings`                                                                                                     | Which end lies in an obstacle, the settings that suit the map, which planners cannot take it and why, and how open it is.                |
| `run`      | `map`, `settings`, `trace`                                                                                            | `run`: the path, its cost, the bound, the cost over time, the counts, the verdict of the check, and a hash that is equal for equal runs. |
| `judge`    | `map`, `path`                                                                                                         | `verdict` on a path from anywhere.                                                                                                       |
| `adopt`    | `map`, `path`, `name`, `ms`                                                                                           | `run` made of a path from anywhere.                                                                                                      |
| `tighten`  | `map`, `path`                                                                                                         | `path` pulled tight, its `cost`, and whether it is `taut`.                                                                               |
| `fly`      | `map`, `path`, `wind` (`speed`, `to`, `gusts`, `seed`), `brief`                                                       | `flight`; with `brief` without its course.                                                                                               |
| `drill`    | `map`, `settings`, `drill` (`how`, `every`, `change`, `share`, `seed`)                                                | `flown`: a flight with planning again.                                                                                                   |
| `union`    | `obstacles`                                                                                                           | `obstacles` joined into one where they overlap.                                                                                          |
| `subtract` | `from`, `cut`                                                                                                         | `obstacles`: the first ones without the area of the others.                                                                              |
| `hull`     | `points`                                                                                                              | `corners` and `faces` of their convex hull.                                                                                              |
| `ompl_log` | `name`, `date`, `seed`, `samples`, `setup`, `planners`                                                                | `text` of a benchmark log of OMPL.                                                                                                       |

[Settings](planners.md#settings) lists what `settings` can have. A name that is not known is an error.

### The packed form

The pages send `Content-Type: application/octet-stream`: four bytes with the length of the JSON, the JSON, and what
follows it. Answers have the same form, with the JSON filled up to a multiple of four bytes and then each array of
32-bit floats with its length in front. `arrays` in the JSON names them in order. With `trace` this is the record of a
search, which would be large as text.

## Stopping a run

Give the request a name in the header `X-Run`, and post to `/api/stop?NAME` to end it. The answer then has the best path
so far.

## A planner of your own

Any program can take part in a comparison:

```bash
rrtisan bench examples/clutter.rrtmap -p bit-star,contact --plug "Mine=python3 my_planner.py" --time-ms 1000 -r 10
```

It is started once per run. One line of JSON comes on its standard input:

```json
{ "map": { "format": "rrtmap", "…": "…" }, "seed": 1, "samples": 5000, "time_ms": 1000, "stop_at_goal": false }
```

It prints its answer as JSON:

```json
{
  "path": [
    [60, 300],
    [410.5, 212],
    [940, 300]
  ],
  "ms": 12.5
}
```

The points have a height on maps in space, and the time as the last of four numbers where obstacles move. An empty path
says that none was found. `ms` is how long the search took; without it the whole life of the program counts, with its
start. What it prints on its standard error is shown if it fails.

The path is checked and measured like those of the planners inside. One that cuts an obstacle does not count as solved.

[examples/plugs/ompl_planner.py](../examples/plugs/ompl_planner.py) runs the planners of OMPL this way on flat maps. Its
collision checks are written in Python, so its times say nothing about OMPL.

A single path from elsewhere can also be dropped onto the page as CSV or JSON.
