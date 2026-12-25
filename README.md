<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/logo-light.svg">
    <img alt="rrtisan" src="docs/assets/logo.svg" width="380">
  </picture>
</p>

<p align="center">
  <b>A path planning simulator for RRT and its relatives.</b><br>
  In the plane, in space, and among obstacles that move.
</p>

<p align="center">
  <a href="https://github.com/kanggu12/rrtisan/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kanggu12/rrtisan/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/kanggu12/rrtisan/releases"><img alt="Release v0.1.0" src="docs/assets/badges/release.svg"></a>
  <a href="LICENSE"><img alt="License: MIT" src="docs/assets/badges/license.svg"></a>
  <img alt="Runs on Linux, macOS and Windows" src="docs/assets/badges/runs-on.svg">
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> |
  <a href="#what-it-does">What it does</a> |
  <a href="#what-it-finds">What it finds</a> |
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

<p align="center">
  <a href="https://kanggu12.github.io/rrtisan/"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/badges/demo-dark.svg">
    <img alt="Try it in the browser" src="docs/assets/badges/demo-light.svg">
  </picture></a>
</p>

rrtisan plans paths for a vehicle through maps that you draw, shows how each planner searched, and flies the result with
a vehicle that has mass. Sixteen planners run on one engine under the same rules, and every path is checked a second time
by separate code that measures its distance to the shapes as they were drawn. Equal seeds give equal runs on every
machine, as long as no time limit ends the search.

## Quick start

Linux and macOS:

```bash
curl -fsSL https://github.com/kanggu12/rrtisan/releases/download/v0.1.0/rrtisan-0.1.0-installer.sh | sh
export PATH="$HOME/.local/bin:$PATH"
rrtisan
```

Windows, in PowerShell:

```powershell
irm https://github.com/kanggu12/rrtisan/releases/download/v0.1.0/rrtisan-0.1.0-installer.ps1 | iex
rrtisan
```

It opens in the browser with a city to fly through. [The first hour](docs/guide.md) goes on from there. The
[same pages without an installation](https://kanggu12.github.io/rrtisan/) run entirely in the browser.

## What it does

<table>
<tr>
<td width="50%" valign="top">
<img alt="A flat map with 46 gray obstacles, the tree of RRT* over all of it, the golden path from the start to the goal, and blue circles for the radius in which its nodes looked for neighbors." src="docs/assets/readme-search-dark.webp" width="100%"><br>
<b>Watch the search</b><br>
Every sample, branch and rewiring, played, paused and stepped through.
</td>
<td width="50%" valign="top">
<img alt="The map editor with a building chosen: its corners as handles, its place and size as numbers, and the path that is planned again after each change." src="docs/assets/readme-map-dark.webp" width="100%"><br>
<b>Draw the map</b><br>
Obstacles with height and motion, and the path follows while you edit.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img alt="Statistics of several planners over many seeds: costs as one mark per run, solved runs, and the cost over time with the middle half as a band." src="docs/assets/readme-compare-dark.webp" width="100%"><br>
<b>Compare planners</b><br>
Many seeds of each, as distributions, curves and who beats whom.
</td>
<td width="50%" valign="top">
<img alt="Five planners side by side on the same map at the same moment, each with its tree and its cost, and a chart of their costs over time." src="docs/assets/readme-race-dark.webp" width="100%"><br>
<b>Race them</b><br>
Side by side, at the same moment or after the same number of samples.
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
- **One of them is new.** [Contact Rewiring](docs/contact-rewiring.md) pulls a path tight until it bends only where it
  touches an obstacle, and can prove that no path is better.
- **Yours too.** Any program that reads and writes JSON [takes part in a comparison](docs/api.md#a-planner-of-your-own)
  and is checked like the others.
- **Results for a paper.** Charts as SVG, tables for LaTeX, all runs as CSV or JSON, and logs for OMPL's statistics and
  Planner Arena.
- **All of it as commands**, and as an [HTTP API](docs/api.md) on your own machine.
- **English and Korean**, dark and light.

## What it finds

The median cost of 50 seeds with 200 ms on one thread each. It is the length on the first map, and [the
action](docs/planners.md#what-they-look-for) on the others, where obstacles move.

| | Clutter (2D) | City crossing (3D) | Low-altitude traffic (3D) | Eight lanes (2D) |
| :--- | ---: | ---: | ---: | ---: |
| RRT-Connect | 1,021.7 | 3,553.8 | 825.6 | 3,695.9 |
| RRT\* | 897.5 | 2,999.8 | 542.4 | 2,547.4 |
| Quick-RRT\*-Connect | 896.9 | 2,810.0 | 519.5 | 2,507.7 |
| Informed RRT\* | 895.8 | 2,797.4 | 476.5 | 2,477.7 |
| BIT\* | 896.0 | 2,786.4 | 476.6 | 2,474.7 |
| Contact Rewiring | **894.9** | **2,670.0** | **456.4** | **2,405.3** |

Contact Rewiring ends at the lowest cost with every one of the seeds. [Measuring](docs/measuring.md#results) has all
seven maps and planners, the commands behind the numbers, and what they do not say.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/how-it-works-light.webp">
    <img alt="A map, a planner with its settings and a seed, or a planner of your own go into one engine written in Rust. It grows the obstacles by the size of the vehicle, searches, checks the path against the drawn shapes, and flies it. Out come pages in the browser, commands, files and an API." src="docs/assets/how-it-works-dark.webp" width="100%">
  </picture>
</p>

The engine is one Rust library. The program has it with the pages built in, and a browser runs the same code as
WebAssembly, so both give the same path to the last bit. Collisions are tested exactly along each line, also in time,
and never at points along the way. [Architecture](docs/architecture.md) has the rest.

## How it compares

[OMPL](https://ompl.kavrakilab.org) has far more planners, for arms and cars as well as drones. It leaves the map and the
picture to the program around it, and the collision check to that program or to a library such as VAMP.
[RotorPy](https://github.com/spencerfolk/rotorpy) simulates a rotorcraft in more depth, and leaves the search for a path
to you. rrtisan has fewer planners than the one and a simpler flight than the other, and puts a map editor, playback and
statistics around them.

## What it runs on

Linux and macOS on x64 or arm64, and Windows on x64, with a browser that has WebGL 2. The demo needs only the browser.

## Documentation

- [The first hour](docs/guide.md): the pages one after the other, and all keys
- [Planners](docs/planners.md): how each one works, where it comes from, and its settings
- [Contact Rewiring](docs/contact-rewiring.md): the idea, the law at a contact, and the proof of the optimum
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

[CONTRIBUTING.md](.github/CONTRIBUTING.md) explains how the pieces fit, how to build and test, and what a change needs.
Report a problem in [Issues](https://github.com/kanggu12/rrtisan/issues/new/choose); the form asks for what helps to find
it. [CHANGELOG.md](CHANGELOG.md) lists what changed. Report security problems as [SECURITY.md](.github/SECURITY.md) says.

## License

MIT ([LICENSE](LICENSE)). The libraries rrtisan is built from and the fonts in its pages are listed with their licenses
in [THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md).
