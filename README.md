<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/logo-light.svg">
    <img alt="rrtisan" src="docs/assets/logo.svg" width="380">
  </picture>
</p>

<p align="center">
  <b>Draw a map, and watch sixteen planners find their way through it.</b><br>
  A path planning simulator for RRT and its relatives, in the plane, in space, and among obstacles that move.
</p>

<p align="center">
  <a href="https://github.com/kanggu12/rrtisan/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kanggu12/rrtisan/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/kanggu12/rrtisan/releases"><img alt="Release v0.5.0" src="docs/assets/badges/release.svg"></a>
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
curl -fsSL https://github.com/kanggu12/rrtisan/releases/download/v0.5.0/rrtisan-0.5.0-installer.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://github.com/kanggu12/rrtisan/releases/download/v0.5.0/rrtisan-0.5.0-installer.ps1 | iex
```

```bash
# Docker, at http://localhost:8797
docker run --rm -p 8797:8797 ghcr.io/kanggu12/rrtisan
```

A city with a path through it is there from the start: choose another planner and press **Plan**. The next time,
`rrtisan` opens it again. [The first hour](docs/guide.md) goes on from there, and [Installing](docs/install.md) has the
other ways, and how to remove it.

## What it does

<table>
<tr>
<td width="50%" valign="top">
<img alt="A flat map with 46 gray obstacles, the tree of RRT* over all of it, the golden path from the start to the goal, and blue circles for the radius in which its nodes looked for neighbors." src="docs/assets/readme-search-dark.webp" width="100%"><br>
<b>Watch the search</b><br>
Every sample, branch and rewiring, played as slowly as you like.
</td>
<td width="50%" valign="top">
<img alt="One step of a search in a forest: a line of numbers over the bar says which sample it is, how many lines were tested and blocked, and that one node was rewired." src="docs/assets/readme-steps-dark.webp" width="100%"><br>
<b>Go step by step</b><br>
One sample forward or back, with what it changed in the tree.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img alt="The map editor with a building chosen: its corners as handles, its place and size as numbers, and the path that is planned again after each change." src="docs/assets/readme-map-dark.webp" width="100%"><br>
<b>Draw the map</b><br>
Obstacles with height and motion, and the path follows while you edit.
</td>
<td width="50%" valign="top">
<img alt="Statistics of several planners over many seeds: costs as one mark per run, solved runs, and the cost over time with the middle half as a band." src="docs/assets/readme-compare-dark.webp" width="100%"><br>
<b>Compare planners</b><br>
Many seeds of each, as distributions, curves and who beats whom.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img alt="Five planners side by side on the same map at the same moment, each with its tree and its cost, and a chart of their costs over time." src="docs/assets/readme-race-dark.webp" width="100%"><br>
<b>Race them</b><br>
Side by side, at the same moment or after the same number of samples.
</td>
<td width="50%" valign="top">
<img alt="A golden path that touches an airship, with the contact circled on the map, and at the right a circle for each contact in which the path bends around the obstacle and both ends lie on the circle." src="docs/assets/readme-study-dark.webp" width="100%"><br>
<b>Take the method apart</b><br>
Eight experiments show why a path is best, and what others lose.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img alt="A flight in which obstacles change their course each second: the cost of the whole way after each cycle for four ways of replanning." src="docs/assets/readme-flight-dark.webp" width="100%"><br>
<b>Plan again in flight</b><br>
Obstacles change their course, and the vehicle answers at every cycle.
</td>
<td width="50%" valign="top">
<img alt="Flights in stronger and stronger wind: the share that arrives for five planners, and where in the city the others crashed." src="docs/assets/readme-wind-dark.webp" width="100%"><br>
<b>Fly it in wind</b><br>
Rotors, drag, gusts and collisions show which paths a vehicle can follow.
</td>
</tr>
</table>

- **Sixteen planners.** RRT, RRT-Connect, RRT\*, Quick-RRT\*, Informed RRT\*, BIT\*, ST-RRT\*, SIPP, A\*, Theta\*, the
  visibility graph and more, [each with its source](docs/planners.md).
- **One of them is new.** [Taut-RRT\*](#the-new-planner) pulls a path tight until it bends only where it touches an
  obstacle, and can prove that no path is better.
- **Yours too.** Any program that reads and writes JSON [takes part in a comparison](docs/api.md#a-planner-of-your-own)
  and is checked like the others.
- **Maps to begin with.** A city, a forest, traffic and a maze, and [the ten maps of two
  papers](docs/maps.md#maps-of-two-papers), each flat as it was published and in 3D on the same ground plan.
- **Checked twice.** Separate code measures every path against the shapes as they were drawn.
- **Runs that repeat.** The same seed gives the same path on every system, to the last bit, unless a time limit ends
  the search.
- **From the shell as well.** `rrtisan run city -p taut-rrt-star` plans once, `rrtisan bench city` compares all planners
  over 50 seeds, and `rrtisan wind city` flies their paths: [every command](docs/commands.md).
- **Results for a paper.** Every chart is copied or saved as PNG or SVG, and [a
  figure](docs/guide.md#figures-for-a-paper) puts several together with pictures of the map, as wide as a column and in
  its letters. Tables for LaTeX, all runs as CSV or JSON, and logs for OMPL's statistics and Planner Arena come with
  them.
- **An [HTTP API](docs/api.md)** on your own machine, pages in English and Korean, dark and light.

## The new planner

<p align="center">
  <img alt="Four pictures of one search among 46 obstacles. First two trees join, and the path between them has many corners. Then the corners at its left are gone. Then it is straight between the places where it touches an obstacle. In the last one a shorter path goes another way, with the graph around it and the ellipse in which a better one could still be." src="docs/assets/taut-dark.webp" width="100%">
</p>

RRT\* and its relatives shorten a path by connecting samples in a better way, so its corners lie where samples happened
to fall. **Taut-RRT\*** puts them where they belong: on the edges of the obstacles, at the place and the time that cost
least. Restarts find new ways around the obstacles, and a graph beside them forgets none. The star stands for the same
promise as in RRT\*: with ever more samples the cost goes to that of the best path.

[Its page](docs/taut-rrt-star.md) has the law behind it and the proof, and [Studies](docs/studies.md) take it apart, on
any map that you draw.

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
| Taut-RRT\* | **894.9** | **2,670.0** | **471.2** | **2,405.3** |

Taut-RRT\* ends at the lowest cost with every one of the seeds. [Measuring](docs/measuring.md#results) has all 28 maps,
the other planners, the commands behind the numbers, and what the numbers do not say.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/how-it-works-light.webp">
    <img alt="A map, a planner with its settings and a seed, or a planner of your own go into one engine written in Rust. It grows the obstacles by the size of the vehicle, searches, checks the path against the drawn shapes, and flies it. Out come pages in the browser, commands, files and an API." src="docs/assets/how-it-works-dark.webp" width="100%">
  </picture>
</p>

Every planner gets the same map, the same collision tests and the same random numbers, and its path goes through the
same check. The search is recorded on the way, which is what the pages play back.

### Architecture

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/architecture-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/architecture-light.webp">
    <img alt="Four ways in: the pages in the browser and scripts, which post requests to /api, the commands, and a planner of your own, which speaks JSON over its standard input and output. All lead to the program, crates/cli, which is one file with a server, comparisons over many seeds on all cores, and the pages, fonts, example maps and notices built in. It hands one request, with the map, the planner and the seed, to the engine, crates/engine, and gets one answer with the record of the search. In the engine a map becomes convex parts, these a world with exact tests in space and time, one of sixteen planners searches it, other code checks the path against the drawn shapes, and a body with rotors and drag flies it in wind." src="docs/assets/architecture-dark.webp" width="100%">
  </picture>
</p>

- **One engine, in Rust.** Pages, commands and API ask it the same way and get the same results. It opens no file and no
  connection, and reads no clock of its own.
- **Exact collisions.** A line and an obstacle are tested as a whole, also while both move, and never at points along
  the way. There is no resolution to choose, and no wall too thin to be seen.
- **Threads do not change a result.** Every restart has a seed of its own, and results are taken in the order of these.
- **It stays on your machine.** The server answers this machine only, unless you [tell it
  otherwise](docs/install.md#on-another-machine), and the program makes no connections.

[Architecture](docs/architecture.md) goes deeper: how a request travels, how the world and the tests work, where the
code is, and how to add a planner.

## How it compares

| | rrtisan | [OMPL](https://ompl.kavrakilab.org) | [RotorPy](https://github.com/spencerfolk/rotorpy) |
| :--- | :--- | :--- | :--- |
| What it is | A program with pages, commands and an API | A library for C++ and Python | A library for Python |
| Planners | 16, for a vehicle with a radius | Over 40, for arms and cars as well | None; it flies the trajectory you give it |
| Map | An editor, imports, random maps | Comes from the program around it | Blocks from a file |
| Obstacles that move | Tested exactly, in time | Up to your collision check | No |
| The search | Played back sample by sample | Its tree as data | None |
| Many seeds | Statistics and races in the pages | Logs for [Planner Arena](https://plannerarena.org) | A script of yours |
| Flight | Rotors, drag, gusts, collisions | No | In more depth, with sensors |

## Documentation

- [The first hour](docs/guide.md): the pages one after the other, and all keys
- [Planners](docs/planners.md): how each one works, where it comes from, and its settings
- [Taut-RRT\*](docs/taut-rrt-star.md): the idea, the law at a contact, and the proof of the optimum
- [Studies](docs/studies.md): eight experiments with it, for every map
- [Flight](docs/flight.md): the vehicle, the wind and replanning
- [Measuring](docs/measuring.md): what is compared and how, with results
- [Maps](docs/maps.md): the file format, imports and random maps
- [Commands](docs/commands.md) and [API](docs/api.md): everything without the pages
- [Installing](docs/install.md): other ways, building it, and removing it
- [Architecture](docs/architecture.md): how it is built, and why runs repeat

## Citing

[CITATION.cff](CITATION.cff) has what a reference needs, and GitHub offers it as BibTeX beside the files. Results repeat
if you also give the version, the map, the settings and the seeds.

## Contributing

[CONTRIBUTING.md](.github/CONTRIBUTING.md) has the setup, the tests and how a change goes in. Bugs go to
[Issues](https://github.com/kanggu12/rrtisan/issues/new/choose), security problems as [SECURITY.md](.github/SECURITY.md)
says. [CHANGELOG.md](CHANGELOG.md) lists what changed.

## License

MIT ([LICENSE](LICENSE)). The libraries rrtisan is built from and the fonts in its pages are listed with their licenses
in [THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md).
