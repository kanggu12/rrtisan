<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/logo-light.svg">
    <img alt="rrtisan" src="docs/assets/logo.svg" width="380">
  </picture>
</p>

<p align="center">
  <b>Draw a map, and watch eighteen planners find their way through it.</b><br>
  A path planning simulator for RRT and its relatives, in the plane, in space, and among obstacles that move.
</p>

<p align="center">
  <a href="https://github.com/kanggu12/rrtisan/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kanggu12/rrtisan/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/kanggu12/rrtisan/releases"><img alt="Release v0.13.0" src="docs/assets/badges/release.svg"></a>
  <a href="LICENSE"><img alt="License: MIT" src="docs/assets/badges/license.svg"></a>
  <img alt="Runs on Linux, macOS and Windows" src="docs/assets/badges/runs-on.svg">
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> |
  <a href="#what-it-does">What it does</a> |
  <a href="#the-new-planner">The new planner</a> |
  <a href="#results">Results</a> |
  <a href="#how-it-works">How it works</a> |
  <a href="#how-it-compares">How it compares</a> |
  <a href="#what-it-runs-on">What it runs on</a> |
  <a href="#documentation">Documentation</a> |
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/hero-still-dark.webp">
    <img alt="A city of 34 buildings with drones and airships in blue between them. Two trees grow toward each other from the start and the goal until a golden path joins them, a press on another run shows a shorter path, and then a drone flies along it, first seen from above and then from right behind it between the walls." src="docs/assets/hero-dark.webp" width="100%">
  </picture>
</p>

rrtisan plans the path of a drone through a map that you draw, plays back how each planner searched, compares them over
many seeds, and flies the result with a vehicle that has mass. All planners run on one engine under the same rules, so
what differs in the result is the planner.

## Quick start

Paste the line for your system. It installs rrtisan and opens it in your browser.

```bash
# Linux and macOS
curl -fsSL https://github.com/kanggu12/rrtisan/releases/download/v0.13.0/rrtisan-0.13.0-installer.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://github.com/kanggu12/rrtisan/releases/download/v0.13.0/rrtisan-0.13.0-installer.ps1 | iex
```

```bash
# Docker, at http://localhost:8797
docker run --rm -p 8797:8797 ghcr.io/kanggu12/rrtisan

# Docker Compose, at the same address, to keep it running
curl -fsSLO https://raw.githubusercontent.com/kanggu12/rrtisan/main/deploy/compose.yaml && docker compose up -d

# Kubernetes; it says how to open it
helm install rrtisan oci://ghcr.io/kanggu12/charts/rrtisan
```

A city with a path through it is there from the start: choose another planner and press **Plan**. The next time,
`rrtisan` opens it again. [The first hour](docs/guide.md) goes on from there, and [Installing](docs/install.md) has the
other ways, and how to remove it.

## What it does

<table>
<tr>
<td width="50%" valign="top">
<img alt="A flat map with 46 gray obstacles, the tree of RRT* over all of it, the golden path from the start to the goal, and blue circles for the radius in which its nodes looked for neighbors." src="docs/assets/screen-search-dark.webp" width="100%"><br>
<b>Watch the search</b><br>
Every sample, branch and rewiring, played as slowly as you like.
</td>
<td width="50%" valign="top">
<img alt="One step of a search in a forest: a line of numbers over the bar says which sample it is, how many lines were tested and blocked, and that one node was rewired." src="docs/assets/screen-steps-dark.webp" width="100%"><br>
<b>Go step by step</b><br>
One sample forward or back, with what it changed in the tree.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img alt="The map editor with a building chosen: its corners as handles, its place and size as numbers, and the path that is planned again after each change." src="docs/assets/screen-map-dark.webp" width="100%"><br>
<b>Draw the map</b><br>
Obstacles with height and motion, and the path follows while you edit.
</td>
<td width="50%" valign="top">
<img alt="Statistics of several planners over many seeds: the costs of the runs as a hill for each planner with a ring at the median, the share of runs with a path, and the cost over time, with the names at the ends of the curves." src="docs/assets/screen-compare-dark.webp" width="100%"><br>
<b>Compare planners</b><br>
Many seeds of each, as distributions, curves and who beats whom.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img alt="A golden path that touches an airship, with the contact circled on the map, and at the right a circle for each contact in which the path bends around the obstacle and both ends lie on the circle." src="docs/assets/screen-study-dark.webp" width="100%"><br>
<b>Take the method apart</b><br>
Eight experiments show why a path is best, and what others lose.
</td>
<td width="50%" valign="top">
<img alt="Flights in stronger and stronger wind: the share that arrives for five planners, and where in the city the others crashed." src="docs/assets/screen-wind-dark.webp" width="100%"><br>
<b>Fly it in wind</b><br>
Rotors, drag, gusts and collisions show which paths a vehicle can follow.
</td>
</tr>
</table>

- **Eighteen planners.** RRT, RRT-Connect, RRT\*, Quick-RRT\*, Informed RRT\*, RRTX, BIT\*, ST-RRT\*, SI-RRT, SIPP, A\*,
  Theta\*, the visibility graph and more, [each with its source](docs/planners.md). A program of yours that speaks JSON
  [takes part like them](docs/api.md#a-planner-of-your-own).
- **A race.** The planners search side by side, at the same moment or after the same number of samples.
- **Obstacles that move.** They can change their course in flight, and the vehicle plans again at every cycle.
- **Vehicles that need room to turn.** Twelve of the planners give a path [an arc at every corner](docs/turns.md), no
  tighter than the vehicle can fly.
- **Maps to begin with.** A city, a forest, traffic and a maze, and [the ten maps of two
  papers](docs/maps.md#maps-of-two-papers), flat as they were published, in 3D, and in 3D among drones.
- **Checked twice.** Separate code measures every path against the shapes as they were drawn.
- **Runs that repeat.** The same seed gives the same path on every system, to the last bit, unless a time limit ends
  the search.
- **Results for a paper.** Every chart is saved as a picture, and [a figure](docs/guide.md#figures-for-a-paper) sets
  several of them beside pictures of the map, on white or dark. Tables go to LaTeX, CSV and JSON.
- **From the shell as well.** `rrtisan run city` plans once, `rrtisan bench city` compares all planners over 50 seeds:
  [every command](docs/commands.md), and an [HTTP API](docs/api.md) on your own machine.
- **With an AI agent.** [Seventeen tools](docs/agents.md) for Claude Code, Codex, Gemini CLI, VS Code and others that speak
  MCP. The agent plans, compares and flies, and sees and changes the page that you have open.

## The new planner

<p align="center">
  <img alt="Four pictures of one search among 46 obstacles. First two trees join, and the path between them has many corners. Then the corners at its left are gone. Then it is straight between the places where it touches an obstacle. In the last one a shorter path goes another way, with the graph around it and the ellipse in which a better one could still be." src="docs/assets/apex-dark.webp" width="100%">
</p>

RRT\* and its relatives shorten a path by connecting samples in a better way, so its corners lie where samples happened
to fall. **ApexRRT\*** puts them where they belong: on the edges of the obstacles, at the place and the time that cost
least. It weaves whole paths from such contacts, and a small Transformer inside the engine says which way around an
obstacle to try first. Restarts and a growing graph find what that misses. With a limit of time every core makes a search
of its own, and the best path of all counts. On maps with thousands of obstacles [an NVIDIA graphics
card](docs/apex-rrt-star.md#on-a-graphics-card) takes part, if there is one. Among 5000 of them the first path then comes
after 21 ms instead of 57, and after a tenth of a second it is within 1 % of the shortest.

The star stands for the same promise as in RRT\*: with ever more samples the cost goes to that of the best path. This
planner goes further and reaches it after a finite number, also where obstacles move.

A vehicle that cannot turn on the spot gets paths with [arcs at their corners](docs/turns.md), from this planner and from
eleven others.

[Its page](docs/apex-rrt-star.md) has the law behind it and the reasons, and [Studies](docs/studies.md) take it apart,
on any map that you draw.

## Results

The median cost of 50 seeds with 200 ms on one thread each. It is the length on the first map, and [the
action](docs/planners.md#what-they-look-for) on the others, where obstacles move.

| | Clutter (2D) | City crossing (3D) | Low-altitude traffic (3D) | Eight lanes (2D) |
| :--- | ---: | ---: | ---: | ---: |
| RRT-Connect | 1,021.7 | 3,553.7 | 815.1 | 3,690.1 |
| RRT\* | 897.1 | 2,966.4 | 553.0 | 2,535.2 |
| Quick-RRT\*-Connect | 896.7 | 2,801.6 | 536.3 | 2,500.0 |
| Informed RRT\* | 895.6 | 2,780.4 | 490.5 | 2,467.1 |
| BIT\* | 895.9 | 2,766.4 | 488.5 | 2,464.7 |
| ApexRRT\* | **894.9** | **2,670.0** | **471.2** | **2,405.3** |

ApexRRT\* ends at the lowest cost with every one of the seeds. Its median time until it is there is under a millisecond on
these and 24 more maps, and 53 ms on eleven where [drones cross the way](docs/measuring.md#among-drones).
[Measuring](docs/measuring.md#results) has the other maps and planners, those of OMPL among them, the commands behind the
numbers, and what the numbers do not say.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/how-it-works-light.webp">
    <img alt="A map, a planner with its settings and a seed, or a planner of your own go into one engine written in Rust. It grows the obstacles by the size of the vehicle, searches, checks the path against the drawn shapes, and flies it. Out come pages in the browser, commands, files, an API, and tools for AI agents." src="docs/assets/how-it-works-dark.webp" width="100%">
  </picture>
</p>

Every planner gets the same map, the same collision tests and the same random numbers, and its path goes through the
same check. The search is recorded on the way, which is what the pages play back.

A line and an obstacle are tested as a whole, also while both move, so no wall is too thin to be seen. Work is spread
over all cores without changing a result. The server answers this machine only, unless you [tell it
otherwise](docs/install.md#on-another-machine), and the program sends nothing to others.
[Architecture](docs/architecture.md) has the parts, the way of a request, where the code is, and how to add a planner.

## How it compares

| | rrtisan | [OMPL](https://ompl.kavrakilab.org) | [RotorPy](https://github.com/spencerfolk/rotorpy) |
| :--- | :--- | :--- | :--- |
| What it is | A program with pages, commands and an API | A library for C++ and Python | A library for Python |
| Planners | 16, for a vehicle with a radius that turns on the spot or in arcs | Over 40, for arms and cars as well | None; it flies the trajectory you give it |
| Map | An editor, imports, random maps | Comes from the program around it | Blocks from a file |
| Obstacles that move | Tested exactly, in time | Up to your collision check | No |
| The search | Played back sample by sample | Its tree as data | None |
| Many seeds | Statistics and races in the pages | Logs for [Planner Arena](https://plannerarena.org) | A script of yours |
| Flight | Rotors, drag, gusts, collisions | No | In more depth, with sensors |

## What it runs on

Linux and macOS on x64 or arm64, Windows on x64, or a container. It is one file that needs nothing else but a browser
for the pages: Chrome or Edge from version 111 on, Firefox from 115, Safari from 16.4. A graphics card draws large maps
faster, and nothing needs one. In a virtual machine or on a remote desktop, where browsers often have no WebGL, the pages
[draw the map without it](docs/install.md#browsers).

## Documentation

- [The first hour](docs/guide.md): the pages one after the other, and all keys
- [Planners](docs/planners.md): how each one works, where it comes from, and its settings
- [ApexRRT\*](docs/apex-rrt-star.md): the idea, the law at a contact, and the proof of the optimum
- [Turns](docs/turns.md): paths with arcs, for a vehicle that needs room to turn
- [Studies](docs/studies.md): eight experiments with it, for every map
- [Flight](docs/flight.md): the vehicle, the wind and replanning
- [Measuring](docs/measuring.md): what is compared and how, with results
- [Maps](docs/maps.md): the file format, imports and random maps
- [Commands](docs/commands.md) and [API](docs/api.md): everything without the pages
- [Agents](docs/agents.md): the same for an AI agent, by the Model Context Protocol
- [Installing](docs/install.md): other ways, building it, and removing it
- [Architecture](docs/architecture.md): the parts and their files, how a run goes, and why runs repeat

## Citing

[CITATION.cff](CITATION.cff) has what a reference needs, and GitHub offers it as BibTeX beside the files. Results repeat
if you also give the version, the map, the settings and the seeds.

## Contributing

[CONTRIBUTING.md](.github/CONTRIBUTING.md) has how the pieces fit, how to build and test, and what a change needs.
Report a problem in [Issues](https://github.com/kanggu12/rrtisan/issues/new/choose), which asks for what helps to find
it; see what changed in [CHANGELOG.md](CHANGELOG.md), and report security problems as [SECURITY.md](.github/SECURITY.md)
says.

## License

MIT ([LICENSE](LICENSE)). The libraries rrtisan is built from and the fonts in its pages are listed with their licenses
in [THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md).
