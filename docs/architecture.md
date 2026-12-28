# Architecture

How rrtisan is built, where each thing is, and why it is done that way. For a change, start with [the
files](#where-things-are) and [where new things go](#where-new-things-go).

- [The parts](#the-parts)
- [The way of a run](#the-way-of-a-run)
- [Where things are](#where-things-are)
- [The world](#the-world)
- [Collisions](#collisions)
- [Neighbors](#neighbors)
- [The check](#the-check)
- [Threads](#threads)
- [Why runs repeat](#why-runs-repeat)
- [The record of a search](#the-record-of-a-search)
- [The pages](#the-pages)
- [The flight](#the-flight)
- [Trust](#trust)
- [Speed](#speed)
- [Where new things go](#where-new-things-go)
- [Tests and releases](#tests-and-releases)

## The parts

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/architecture-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="assets/architecture-light.webp">
    <img alt="Four ways in: the pages in the browser, which post requests to /api, scripts and agents, which do so there or at /mcp, the commands, and a planner of your own, which speaks JSON over its standard input and output. All lead to the program, crates/cli, which is one file with a server, comparisons over many seeds on all cores, and the pages, fonts, example maps and notices built in. It hands one request, with the map, the planner and the seed, to the engine, crates/engine, and gets one answer with the record of the search. In the engine a map becomes convex parts, these a world with exact tests in space and time, one of eighteen planners searches it, other code checks the path against the drawn shapes, and a body with rotors and drag flies it in wind. Below the planner is the graphics card, crates/gpu, a process of its own that gets the map once and then makes one graph after the other, for ApexRRT* on large maps with a limit of time." src="assets/architecture-dark.webp" width="100%">
  </picture>
</p>

| Part | What it is | What it leaves to others |
| :--- | :--- | :--- |
| `crates/engine` | A Rust library: maps, collisions, planners, the check, the flight, and the tables of a comparison | Files and connections. Even the clock comes from outside, as a function. |
| `crates/cli` | The program `rrtisan`: the commands, and a small HTTP server with the pages built in | Everything that is computed about a map, a path or a comparison. |
| `crates/gpu` | What asks an NVIDIA graphics card for graphs, in [a process of its own](apex-rrt-star.md#on-a-graphics-card) | Which map, which states are worth it, and what becomes of the paths. |
| `web` | The pages: React for the panes, three.js for the map | The same, up to the points of its charts: quarters, who beats whom and the curves over time are drawn from the runs in `stats.ts`, since they change with every run that comes in. |

The pages and scripts reach the engine through `api.rs`, where one function takes a request as JSON. The commands call
the functions behind it. Equal maps and settings give equal runs both ways.

Four small rules stand in two places, and a change of one has to reach the other:

| Rule | In Rust | On the pages |
| :--- | :--- | :--- |
| Quarters, and who beats whom | `table.rs` | `stats.ts` |
| Which settings a table names | `Settings::idle` in `planner/mod.rs` | `told` in `pages/shared.tsx` |
| The direction of the wind for a seed | `wind.rs` in `crates/cli` | `around` in `store.ts` |
| The usual change of course, 0.06 of the top speed | `planner/cycle.rs` | `defaultChange` in `store.ts` |

## The way of a run

What happens after a press on **Plan**:

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/request-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="assets/request-light.webp">
    <img alt="Three lanes: page, program and engine. The page posts the map and the settings under a name. The program takes the request with a thread of its own and calls the engine, which prepares the world and searches. Meanwhile the page asks for the progress four times a second and can stop the run, and the engine asks the program after every 64 samples whether it may go on. At the end the engine improves and checks the path, and the answer goes back to the page, which plays the record." src="assets/request-dark.webp" width="100%">
  </picture>
</p>

Inside the engine, `planner::run` does this:

1. `refuses` says why a planner cannot take the map, and `Settings::check` what is wrong with the settings.
2. `Values::of` fills the gaps: a step, a radius and a cell that suit the map.
3. `start` calls the planner. It draws samples and offers paths, and every better one is noted with its time and
   samples.
4. `post::improve` shortens the path if that was asked for, on a clock of its own.
5. `judge` checks it, and the hash of the path and the counts is made.

The caller hands in two functions: the clock, and `go`, which hears how many samples there are and what the best path
costs, and answers whether the run may continue. The server uses it to keep the progress, to end a run that was stopped,
and to end one whose client has gone. It looks at the connection at most every 200 ms.

## Where things are

| Folder | What it has |
| :--- | :--- |
| `crates` | The program in Rust, as a workspace with its settings beside it: `engine` is the library, `cli` the commands and the server, `gpu` what talks to a graphics card |
| `web` | The pages, with their settings |
| `examples` | The example maps, and a planner from outside |
| `docs` | What you are reading, with its pictures in `assets` |
| `test` | Tests of the whole: `server` and `ui`. Those of the parts are beside the parts |
| `deploy` | The file for Docker Compose, and the Helm chart |
| `scripts` | What `make` and CI call: at the top what a change needs, in `release` the archives, installers, the image and the chart, in `docs` the pictures, links and notices |
| `research` | What the program does not need: the comparison with OMPL, and the training of the network for weaving |

`cargo` is run in `crates`, where `rust-toolchain.toml` names the version of Rust. What it builds lies in `target` at the
top.

In `crates/engine/src`, in the order in which a map goes through them:

| File | What it has |
| :--- | :--- |
| `api.rs` | The one entry for requests |
| `map/scene.rs` | The map file, its limits, what is wrong with one, and the reader for `.jgk` |
| `map/world.rs` | The map prepared for one vehicle, with its tree of boxes and the exact tests |
| `map/examples.rs`, `map/random.rs`, `map/image.rs`, `map/open.rs` | The example maps, which are compiled in, and the names for ten of them; maps by chance; outlines from a picture; how open a map is |
| `geometry/polygon.rs`, `geometry/hull.rs`, `geometry/kd.rs` | Outlines that are joined, cut and made larger; convex hulls; the nearest of many points |
| `planner/mod.rs` | `PLANNERS`, `Settings`, `Values`, and `Ctx`, which all planners share: samples, tests, the best path |
| `planner/rrt.rs` | The planners with one or two trees, and ST-RRT\* |
| `planner/batch.rs`, `planner/graph.rs` | BIT\*; the visibility graph, A\*, Theta\* and SIPP |
| `planner/si.rs`, `planner/rrtx.rs` | SI-RRT; RRTX, whose graph a flight keeps from cycle to cycle |
| `planner/bulk.rs` | The graph that all cores grow together on a crowded map |
| `planner/apex_rrt.rs` | ApexRRT\*, with the graph of `planner/batch.rs` and what is in `rewire` |
| `planner/cycle.rs`, `planner/post.rs` | Planning again in flight; improving a finished path |
| `rewire/taut.rs`, `rewire/exact.rs`, `rewire/corridor.rs` | A path pulled tight; the proof that none is better; the best path of a corridor |
| `rewire/arcs.rs`, `rewire/swing.rs`, `planner/ways.rs` | Arcs at the corners: their shape, their cost and the exact test; the best arcs near a path; a graph whose states are lines |
| `rewire/rails.rs`, `rewire/weave.rs`, `rewire/loom.rs`, `rewire/sides.rs` | Weaving: the parts of the edges that can be touched; one try, draft by draft; the pool of paths and the length of the tries; the network, whose weights are in `sides.bin` |
| `check.rs` | The check of a finished path |
| `flight/physics.rs`, `flight/fly.rs` | The vehicle with mass, and its flight along a path |
| `record/trace.rs`, `record/table.rs`, `record/log.rs` | The record of a search; what many runs have in common, and tables of it for a paper; the log for OMPL |
| `study.rs` | The eight experiments of [Studies](studies.md) |

In `crates/gpu/src`, for [graphs on the graphics card](apex-rrt-star.md#on-a-graphics-card):

| File | What it has |
| :--- | :--- |
| `card.rs` | The side of the program: starts the helper, asks it with a limit of time, and gives it up when it fails |
| `worker.rs` | The helper: holds the map on the card and makes a graph for each question |
| `wire.rs` | What goes over the pipe between the two |
| `cuda.rs` | The functions of the NVIDIA driver that are used, looked up when the helper starts |
| `graph.cu`, `graph.ptx` | What runs on the card, and the same translated by `scripts/gpu.sh`, for every card since 2018 |

In `crates/cli/src`:

| File | What it has |
| :--- | :--- |
| `main.rs` | The commands, and those that look at one run or one map |
| `bench.rs`, `wind.rs`, `drill.rs` | The commands with many runs: `bench`, `wind` and `fly` |
| `study.rs`, `path.rs` | The tables of the experiments; a path from a file |
| `plug.rs` | Planners from outside |
| `serve.rs`, `http.rs`, `socket.rs`, `base64.rs` | What the server answers, and how it speaks; the lasting connection of a page; pictures as text |
| `page.rs` | The pages that are open, for the command `page`, for `/api/page` and for agents |
| `mcp/mod.rs`, `mcp/desk.rs`, `mcp/tools.rs` | The protocol of agents; the maps and runs that have a name there; the tools |
| `lessons.rs` | What the network of ApexRRT\* is trained on |

In `web/src`:

| File | What it has |
| :--- | :--- |
| `state/store.ts`, `engine/client.ts` | What the pages share, and every run that they start; the requests for it |
| `state/study.ts`, `state/steps.ts`, `state/race.ts`, `state/stats.ts` | The experiments, what a step of a search did, the clock of a race, and quarters and duels of many runs |
| `state/figures.ts`, `state/files.ts` | The figure that is being put together; maps and results as files |
| `state/agent.ts` | What the page tells and changes when somebody asks from outside |
| `words` | What the pages say, in English in the code and in Korean in `ko.ts` |
| `pages` | The panes, one file for each, and `Sheet.tsx` for the window **Figure** |
| `parts` | Their controls and charts: `Chart.tsx` the curves, columns and clouds, `Rows.tsx` a mark for each run, `Heat.tsx` fields and cells, `Bends.tsx` the law at a contact |
| `parts/paper.ts`, `parts/press.ts` | A chart as a drawing; a drawing as PNG, PDF or on the clipboard |
| `view` | The map: `stage.ts` the scene, `sketch.ts` the same scene without WebGL, `means.ts` which of the two draws, `marks.ts` lines and dots, `mass.ts` the bodies of large maps, `scales.ts` the rulers, `shots.ts` pictures of it, `Hands.tsx` the handles of the editor |

## The world

Before planning, the obstacles are grown by the radius and the margin of the vehicle, and the vehicle becomes a point.
Outlines are cut into convex parts, and every body keeps the list of its edges, at which a path can bend. A body that
follows waypoints becomes one body for each piece of uniform motion.

The parts are held in a tree of boxes over space and time. A node has four boxes, which the processor compares at once,
and who looks for the first obstacle in the way leaves out all boxes behind the nearest one so far.

Two obstacles that touch have a gap without width between them. A line in it meets neither, and nothing fits through.
The world closes such gaps with thin sheets, which belong to both bodies.

## Collisions

A line of a path is a uniform motion, and so is that of an obstacle. Seen from the obstacle the line is a straight
segment, and whether it enters a convex part follows from its planes. The answer is exact: no sampling along the line,
no step size, and no thin wall that a path could slip through.

Four small lengths keep rounding from deciding anything. They are in the unit of the map:

| Name | Length | What it is for |
| :--- | ---: | :--- |
| `TOUCH` | 6e-7 | A path that is pulled tight may be this deep in the grown body that it touches. |
| `MARGIN` | 1e-6 | While planning, bodies are larger by this, so that no path ends up inside one. |
| `NEAR` | 2e-6 | Bodies that touch when each grows by this have no gap between them. |
| `TOL` | 2e-6 | What the check forgives. |

`TOUCH` is less than `MARGIN`, so a path that leans on a grown body still has room to the obstacle that was drawn.

## Neighbors

A tree planner asks for the nearest node with every sample, and an optimal one for all nodes within a radius. Both
answers come from a k-d tree whose leaves hold sixteen points side by side in memory. Up to there comparing all of them
is quicker than another level of the tree. A leaf that is full is parted in the middle of its longest side. What the
tree answers does not depend on its shape, so it never changes a path. Against a tree with one point in each node, runs
with 5000 samples take about two thirds of the time, and runs with 200,000 samples a half to a quarter.

## The check

`check.rs` has a distance measurement of its own. With the planners it shares only the reading of the shapes: outlines,
convex hulls and motions. It measures the distance of every segment to the outlines, rims and faces as they were drawn,
and also looks at the ends, the times and the top speed. A path counts as solved only if both agree.
A planner whose path fails here is wrong, and `rrtisan bench` says so and ends with 1.

## Threads

| Where | How many |
| :--- | :--- |
| The server | One for each connection, 256 at most. |
| One run | One. ApexRRT\* takes all cores for a round of restarts if its first round took longer than 2 ms, and for the proof. With a limit of time it makes one search on each of up to 16, or one graph on all of them where no search finds a way. A large map is prepared on up to 16. |
| The graphics card | One run at a time, from a process beside the program, and one thread of the run that asks it. A second run at the same time has only the cores. |
| Many runs | One for each run, on half of the logical processors: two runs on one core would slow each other down. |

None of this changes a result that does not depend on a limit of time. Restarts have seeds of their own, and what they
find is taken in the order of the seeds, whichever thread is done first.

## Why runs repeat

Equal maps and settings give the same path to the last bit, on every machine:

- Only operations whose result IEEE 754 fixes are used. Sine, logarithm and the like come from the library `libm`, which
  is compiled in, and not from the system.
- The random numbers are the program's own.
- Threads never decide anything, unless a run has a limit of time.
- Rapier runs in double precision with its feature for determinism.

Every run has a hash of its path and counts, FNV-1a over their bits. The tests compare those of every planner on ten of
the examples with fixed ones, on Linux, macOS and Windows.

A time limit ends a search after another number of samples on every machine, and with it the number of cores says how many
searches there are, so the results then differ. Where all cores grow one graph, or a graphics card takes part, even two
runs on the same machine do.

## The record of a search

With `trace` a run comes with everything that the pages play: arrays of 32-bit floats after the JSON, in [the packed
form](api.md#the-packed-form). `arrays` in the JSON names them in order. A moment is a number of samples.

| Array | Numbers for each entry |
| :--- | :--- |
| `ends` | 8: x, y, z, t of both ends of a branch |
| `life` | 3: the moment at which it comes, the one at which it goes (1e9 for never), and its tree, 0 or 1 |
| `samples`, `sampled` | 4: x, y, z, t of a sample; 1: its moment |
| `checks`, `checked` | 8: both ends of a line that was tested; 2: the moment, and whether it was free |
| `rings`, `ringed` | 4: where neighbors were looked for; 2: the moment and the radius |
| `points` | 4: x, y, z, t. `paths` in the JSON has a row for each path: first point, number of points, moment, cost, kind |
| `clocked` | 3: moment, milliseconds, samples |
| `sights` | 8: both ends of a line of the visibility graph; empty for the other planners |

At most four million branches and one million tests are kept.

## The pages

The map fills the window, and the panes lie over it. A picture is drawn only when something changes.

What the pages share is in small cells outside of the components, all in `store.ts`. A pane reads the ones that it needs
and is drawn again when one of them changes.

Every branch of a tree has the moments at which it comes and goes. The graphics card compares them with the moment that
is shown, so the time bar moves through a hundred thousand samples without a number being written. The bodies of a large
map that stand still are one object, and only what is chosen or moves is drawn on its own.

A comparison has several runs going at once, each on one thread and without a record.

**Without WebGL** `view/sketch.ts` takes the place of the renderer of three.js. It has the few functions of it that the
scene calls, reads the same objects, camera and lights, and paints them on a flat canvas: the ground with its shadows, then
the bodies from the farthest to the nearest, then lines and marks. Two bodies are put in order by a plane between them. A
coarse grid of distances hides what lies behind a body. So `stage.ts`, the editor and the figures do not know which of the
two draws. `means.ts` looks once at what the browser gives. A graphics card gets WebGL. A program that takes the place of a
card does not, since the canvas is two to four times as fast as WebGL on the processor.

**Before the page** two small scripts in the oldest JavaScript run on their own. `public/theme.js` sets the theme and the
language, and `public/able.js` says what is missing where the browser is too old or a part of the page did not come.

**The charts** are drawings in SVG, written here and not taken from a library. All of them have one look:

- What is measured is ice blue. What the chart is about is gold and drawn last, on top of the rest.
- ApexRRT\* is gold in every chart. The other planners have six colors that also differ for those who see red and green
  alike, and from the seventh on another style of line. The colors stand at the top of `styles/app.css`, for the dark and
  for white.
- A name stands at the end of its curve, where there is room, and not in a key over the chart. `state/stats.ts` moves the
  names apart that would lie on each other.
- Many runs of a planner are a hill, high where many of them lie, with a ring at the median. A ring is always a number
  that was measured, and what runs between two rings is only drawn.
- A dotted line stands at each number of a scale, and a solid one only on the ground.

A chart that is saved is drawn once more, without what answers the pointer, and `parts/paper.ts` writes that drawing down
with plain colors. This is why it can be on white while the pages are dark. The map is taken in both sets of colors for a
figure, with its words as letters over the picture.

The words of the pages stand in English in the code, and `web/src/words/ko.ts` has them in Korean.

**From outside** a page can be seen and changed. `state/agent.ts` keeps one WebSocket to the server, as a browser allows only
six plain connections for all tabs together. A question goes to the page that was in front last, and comes back as an answer
with the same number. What it changes goes through the same functions as the buttons, so a map can be undone and a planner
that cannot take the map is refused in the same words.

## The flight

`fly.rs` turns the corners of a path into arcs that the vehicle can fly, or takes those that it was planned with.
`physics.rs` flies them in 500 steps for each second: rotors that push, air that resists, gusts, and
[Rapier](https://rapier.rs) for what happens at a contact. An obstacle that is too far away to matter within the next
tenth of a second takes no part in it. [Flight](flight.md) has the model and its numbers.

## Trust

- The server listens on this machine only, at `127.0.0.1` and `::1`, unless `--listen` names another address. It refuses
  requests with a `Host` or `Origin` that is not its own, so a web page from elsewhere cannot use it.
- Maps are read with [limits](maps.md#the-map) on obstacles and corners. A file with names that the format does not have
  is refused. A fault in the engine ends the request that met it, and the server stays.
- A page keeps a connection to its server, over which [agents and scripts](agents.md) see and change what is on it. Where
  other computers are let in, that and `/mcp` stay closed without `--agents`. Agents over HTTP have no access to files.
- Nothing is sent anywhere. The program makes no connections of its own, except that `rrtisan page` and `rrtisan mcp` go to
  the server of the page that they are told, and the pages load nothing from other sites.
- The driver of a graphics card is code from elsewhere. It is loaded only into the helper process, from where the system
  keeps it, and only the helper falls if it fails.
- `--plug` runs the command that you give it, with your rights. What that command starts ends with it.

## Speed

- The first path in the city takes between one and two tenths of a millisecond, with RRT-Connect as with ApexRRT\*.
- 20,000 samples of RRT\* in the city take 0.13 s, those of BIT\* 0.2 s. A node looks only at parents that are cheaper
  than its nearest one, and only at neighbors that have something to gain from it.
- A comparison of 1000 seeds and five planners takes 12 s in the browser with 32 threads. The page shows new results for
  at most a fifth of the time, however many come in.
- A picture with the tree of 100,000 samples takes 3.6 ms at 3840 × 2160 on an RTX 4090.
- A picture of a city with 1000 obstacles takes 218 calls to the graphics card. One object for each body and one for its
  edges would take 2000.
- Without a graphics card the city turns with 60 pictures a second at 1440 × 900, a map of 300 obstacles with 40, and one
  of 1000 with 12. WebGL on the processor gives 24, 9 and 3.

## Where new things go

**A tool for agents** is an entry of the list in `crates/cli/src/mcp/tools.rs`, with its words, its arguments and its function.
The tests go by the list. It should answer in few words, and with a name for what it made.

**A planner** is a function `plan(c: &mut Ctx)` in `crates/engine/src/planner`. `c.another()` counts a sample and says
whether to go on, `c.sample()` draws one, and `c.offer(path, cost)` hands over a better path. `rrt.rs` shows all three.
It also needs:

1. A line in `PLANNERS` in `mod.rs`: its name, source and idea, the maps that it can take, and the settings that it
   uses. The commands, the API and the tests go by this list.
2. An arm in `start`, below the list, that calls it.
3. Its place in `kinds` in `web/src/state/store.ts`, from which the pages make their lists, and its idea in
   `web/src/words/ko.ts`.
   One that needs obstacles that move also stands in `early` there.
4. Its row in [planners.md](planners.md), the number of planners in the README, and `make hashes` for its fixed runs.

If its search radius is wider than that of RRT\* or follows another bound, `Values::of` in `mod.rs` names it.

**A setting** is a field of `Settings` with its default, a check of its range, and its name in `uses` of the planners
that look at it. `--set` then takes it, and tables name it. It also needs:

1. A line in `Settings::idle` in `planner/mod.rs` if it counts for all planners, or only together with another setting,
   and the same in `told` in `web/src/pages/shared.tsx`.
2. On the pages its type in `engine/types.ts`, its field in `pages/Settings.tsx`, its name in `knobs` in
   `pages/shared.tsx`, and its first value in `fresh` in `store.ts`. The usual values come from the engine, with the
   list of planners.
3. Its row in the table of planners.md.

**An example** is a file in `examples`. The commands, the API and the pages find it there when the program is built. Its
name goes into `titles` in `web/src/state/files.ts`, or into `papers` for the three maps that belong to one of a paper, and into
`ko.ts`; the names behind `papers`, `papers-3d` and `papers-moving` are in `examples.rs`. [maps.md](maps.md#the-examples) has its row.

**An operation of the API** is a variant of `Ask` and an arm in `call`, both in `api.rs`, with a row in [api.md](api.md)
and a command for people who work in the shell.

**An experiment** is a variant of `Study` and its function in `study.rs` of the engine, and an arm that prints it in that
of `crates/cli`. On the pages it stands in `studies` in `pages/Study.tsx` with its charts, and `study.ts` has its question
and its answer. [studies.md](studies.md) explains it, with a figure.

**A name in the map file** goes into `scene.rs`, with a check that says in words what is wrong, and into
[maps.md](maps.md).

## Tests and releases

| Where | What it looks at |
| :--- | :--- |
| `crates/engine/src`, in each file | Small things, one at a time |
| `crates/engine/tests` | Whole runs: every planner on every kind of map, corners and seams, the physics, the fixed hashes |
| `crates/gpu/tests` | The graphics card: its answers against those of the cores, and a run whose helper dies. The machines of CI have no card, and these tests pass there without looking; `RRTISAN_CARD=1` makes a missing one an error |
| `crates/cli/tests` | The finished program: its commands, what it refuses, planners from outside |
| `test/server` | The server, asked in ways in which a browser never would |
| `test/ui` | The pages in Chromium, Firefox and WebKit: what a person does on them, nothing cut off in any size, and what comes without WebGL, in an old browser and when the graphics end |

Vite builds the pages into `web/dist`, and the program takes them in when it is compiled, together with the examples.
One file is therefore all there is to install. A tag starts the workflow that builds it for five systems and as a
container image with a Helm chart, signs where each came from, and then installs them as people would.
[CONTRIBUTING](../.github/CONTRIBUTING.md) has the commands.
