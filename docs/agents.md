# Agents

An AI agent can do with rrtisan what you do on the pages: make maps, plan, compare planners over many seeds, fly the
result, and see and change what is open in your browser. It does so through the [Model Context
Protocol](https://modelcontextprotocol.io), which most agents speak, and rrtisan has the server for it built in.

- [Setting it up](#setting-it-up)
- [What you can ask for](#what-you-can-ask-for)
- [The tools](#the-tools)
- [Maps and runs have names](#maps-and-runs-have-names)
- [The page that is open](#the-page-that-is-open)
- [Over HTTP](#over-http)
- [Without an agent](#without-an-agent)
- [What it can and cannot reach](#what-it-can-and-cannot-reach)

## Setting it up

An agent starts `rrtisan mcp` by itself and talks to it. It has to be told once that this command is there:

| Agent | How |
| :--- | :--- |
| Claude Code | `claude mcp add rrtisan -- rrtisan mcp` |
| Codex | `codex mcp add rrtisan -- rrtisan mcp` |
| Gemini CLI | `gemini mcp add rrtisan rrtisan mcp` |
| VS Code | `code --add-mcp '{"name":"rrtisan","command":"rrtisan","args":["mcp"]}'` |
| Cursor and others with a file | The lines below, in `.cursor/mcp.json` for Cursor |

```json
{
  "mcpServers": {
    "rrtisan": { "command": "rrtisan", "args": ["mcp"] }
  }
}
```

If the agent does not find the command, give it the whole path, which `command -v rrtisan` tells (`where rrtisan` on
Windows). From the container the command is `docker` with the arguments `run --rm -i ghcr.io/kanggu12/rrtisan mcp`. There the
agent has all planners and examples, but neither the files of your machine nor the page in your browser. For those two use
the program itself, or [HTTP](#over-http) for the page of a container.

## What you can ask for

- "Compare all planners on the maze with 50 seeds, and tell me which ones find the short way."
- "Make a map with three walls and a narrow gap, and show me the path of RRT\* through it."
- "Look at my page. Why does the path go around the tower and not between the two buildings?"
- "Which margin does my map need so that nine of ten flights arrive in a wind of 10 m/s?"
- "Move the second wall until there is no way through any more."

## The tools

| Tool | What it does |
| :--- | :--- |
| `list_maps` | Lists the examples, and the maps and runs that were made. |
| `describe_map` | Area, start, goal, vehicle and obstacles of a map, how open it is, and what is wrong with it. |
| `make_map` | Makes a random map, or one from an object in the [format of the files](maps.md), or the text of a file. |
| `change_map` | Makes a new map out of another one: obstacles added, moved, changed or taken away, another start, goal or vehicle. |
| `save_map` | Writes a map to a new file. Not there [over HTTP](#over-http). |
| `list_planners` | The planners, how they work, what each setting means, and the threads and the graphics card that runs have. With a map it says which ones cannot take it. |
| `plan` | Plans one path and checks it. |
| `describe_run` | The points of a path, or of its arcs, and its better paths over time. |
| `check_path` | Checks and measures a path from anywhere, or a run on another map, and improves it if asked to. |
| `are_free` | Whether the vehicle can be at places or take lines, and which obstacle is in the way first. |
| `compare` | Many seeds of several planners on one map or more: how often each finds the best path, and the medians. |
| `fly` | Flies a path with the [simulated vehicle](flight.md), in wind if there is any. |
| `fly_in_wind` | Counts the flights that arrive, crash or are late in stronger and stronger wind, for one margin or several. |
| `replan` | Flies while obstacles change their course, and plans again at every cycle. |
| `study` | One of the eight [experiments](studies.md) with ApexRRT\*. |
| `see_page` | What is open in the browser, with a picture. |
| `show_on_page` | Changes what is open in the browser. |

They stand on the same functions as the pages and the commands, so equal maps, seeds and settings give equal runs. Without
settings a run has 5000 samples and uses all of them, as on the pages, while `rrtisan run` ends at the first path. Settings
go by their [usual names](planners.md#settings), and one that would change nothing for the planner is refused with the
reason.

Answers are short. A run comes as its numbers, and its points only when the agent asks for them:

```json
{ "run": "r1", "map": "city", "planner": "ApexRRT*", "found": true, "check": "passed", "cost": 2669.96, "length": 253.138,
  "above_bound_percent": 7.55849, "clearance": 0.8, "corners": 3, "samples": 5000, "seed": 1, "time_ms": 12.8187,
  "first_path_ms": 0.119234, "note": "5 rounds, 3 paths pulled tight" }
```

## Maps and runs have names

A map that was made gets a name such as `m1`, and a run one such as `r1`. The other tools take these names, so an agent
never has to write a list of points a second time. Examples have [their own names](maps.md#the-examples), an agent on this
machine can also name a file, and `page` is the map or the run on the page that is open. Obstacles have an index, counted
from 0, and the name that they have on the page, such as `Building 5`; both can be given.

A map with a name does not change: `change_map` gives a new one, and the one before is still there. The last 200 maps and
runs stay until the program ends, or fewer maps if they have many thousands of obstacles.

## The page that is open

`see_page` tells what is on the page: the map, the planner and its settings, the run that is shown, and a picture of the
map as you see it. Where several are open it is the one that was in front last.

`show_on_page` shows a map, a run, another page, other settings or a moment of the flight. A run comes with its map and
with the record of its search, so it can be played like one of your own. A map takes the place of the one that is there
as one step, which **Undo** on the Map page takes back, and a word on the page says that it came from outside.

The page belongs to a server, `rrtisan` or `rrtisan serve`, which you start and end. `rrtisan mcp` looks for it at
`http://localhost:8797`; for another address add `--at`, as in `rrtisan mcp --at http://localhost:9000`. Without a page
all other tools work.

## Over HTTP

The server of the pages takes the same messages at `/mcp`, for agents that connect to an address:

```bash
rrtisan serve --no-open
claude mcp add --transport http rrtisan http://localhost:8797/mcp
```

There the tools have no access to files. An agent in a container beside it reaches it with a [name that you
allow](install.md#on-another-machine).

Where [other computers are let in](install.md#on-another-machine) with `--listen` or `--name`, `/mcp` and the way to the
open pages are closed until you add `--agents`: there are no accounts, and everybody who reaches the server would share
the maps and runs of all agents, and see and change each other's pages. `--agents=false` closes them on your own machine
as well.

| | In Compose | In the Helm chart |
| :--- | :--- | :--- |
| Open them | `RRTISAN_AGENTS=true` | `--set agents=true` |

The server speaks the revision `2026-07-28` of the protocol, which has no handshake, and the earlier ones from `2024-11-05`
on, which begin with `initialize`.

## Without an agent

The page can be reached from the shell and from scripts in the same way:

```bash
rrtisan page see --picture page.png        # what is open, as JSON, and the map as a picture
rrtisan page see --map > mine.rrtmap       # the map of the page as a file
rrtisan page show --map city --planner bit-star --set samples=20000 --plan
rrtisan page show --map maze --path run.json --view whole
```

[The API](api.md#the-page-that-is-open) has it for programs. Everything else an agent does has been there before, as
[commands](commands.md) with `--json` and as [operations](api.md#operations).

## What it can and cannot reach

- Planning, comparing and flying happen on this machine, and the program sends nothing anywhere. What a tool answers goes
  to the agent, and from there to wherever its model runs.
- The one tool that writes is `save_map`. It makes new files and leaves alone what is there.
- An agent on this machine can read maps from files, by their path. For a file that is no map it gets an error. Over HTTP no
  file is read.
- Names and notes in a map come from whoever wrote it. The server tells the agent that they are data and not instructions.
