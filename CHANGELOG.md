# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
versions follow [semantic versioning](https://semver.org/). Each release's section here is its release notes, and its
heading gets the date when the release is tagged.

## [Unreleased]

## [0.13.1] - 2026-12-31

The charts have clear keys again. What the planners do has not changed: equal seeds give the same paths as with 0.12.

### Changed

- **Every chart with several curves has its key over it again**: the line of each planner with its dot, and
  ApexRRT\* in bold. The names at the ends of the curves, each on a line that led to its curve, are gone.
- **Cost against planning time** has a key of dots, and no names and lines among its own.
- In a figure for a paper the key is what you get first. **Names at the curves** still puts each name beside its curve,
  without a line.
- A curve that lies under another one shows over it in short strokes, so every name in the key has a line in the chart.

## [0.13.0] - 2026-12-29

The charts are drawn anew. What the planners do has not changed: equal seeds give the same paths as with 0.12.

### Changed

- **Names stand at the ends of the curves**, each with a line to its curve, and none lies on another. A key over the chart
  remains for columns, and where the window is too narrow.
- **ApexRRT\* is gold in every chart**, like the path on the map, and is drawn on top of the others. The six colors of the
  other planners are calmer, and those who see red and green alike can still tell them apart.
- **[Many runs are a hill](docs/measuring.md#the-charts)**, high where many of them lie, with a ring at the median and a
  mark for every run below. **Loss after each rule** on the page **Study** shows its four rules in the same way, in place
  of four curves.
- Curves through few points are smooth, with a ring at every number that was measured. Steps remain where a value stays
  until the next change.
- **Cost over time** and **Share of runs with a path** take all planners at the same moments. The middle half is a band
  for one planner at a time, the one that you point at, and ApexRRT\* before that.
- In **Cost against planning time** the names keep off the dots and off each other.
- Columns and bars have round ends, and a surface under a curve fades to the ground. Pictures saved as PNG, SVG and PDF
  have all of this.

### Fixed

- The boxes of a race no longer jump for a moment when the last planner is done and the clock comes.
- Names inside a chart that is saved as SVG are seen in every program. Some draw the edge of a letter over it, and there the
  names were gone.

## [0.12.0] - 2026-12-28

A faster ApexRRT\* among moving obstacles, two more planners for them, the maps of the papers with drones, and a lighter
program.

### Added

- **SI-RRT and RRTX.** [SI-RRT](docs/planners.md#trees-in-space-time) of 2024 grows two trees over the periods in which a
  place stays free. [RRTX](docs/planners.md#trees) hangs a graph from the goal and, in [a flight with changes of
  course](docs/flight.md#replanning), repairs it from cycle to cycle instead of building it again. That makes eighteen
  planners.
- **[Maps among drones](docs/maps.md#among-drones).** The ten maps of the papers in 3D and the forest, with up to sixteen
  drones, each in the best way that there was before it. The list of maps has a button **3D+t** for them, and
  `papers-moving` stands for the ten in `rrtisan bench`. Opened from that list, they are searched with 40,000 samples, as
  many ways there are long and narrow.

### Changed

- **ApexRRT\* reaches the best path among moving obstacles sooner**: in 35 ms instead of 44 in the middle of the runs on
  [fourteen maps](docs/measuring.md#among-drones), and nine runs in ten do in 0.21 s instead of 0.40, on one thread. A try
  that weaves a stretch of a path anew no longer wanders off into the rest of it, some tries join two paths, and the shares
  of the work [follow what each part brings](docs/apex-rrt-star.md#the-planner-around-it). The settings `weave`, `graph` and
  `batch` have new defaults. On flat maps with a thousand obstacles and more it is [somewhat slower than
  before](docs/measuring.md#maps-with-thousands-of-obstacles).
- **The first path of ApexRRT\* comes sooner where obstacles move**, in 0.7 ms instead of 1.4 in the middle of the runs on
  the same maps. Its first pair of trees goes on until it has a path, instead of making room for new ones, and gives every
  sample a time at which the vehicle can be there and still arrive. In the spiral among drones that takes a third of the
  time.
- Equal seeds give other runs of ApexRRT\* than before, and the same number of samples takes it up to three times as long,
  since more of its work needs none. With all other planners nothing changes.
- In the list of maps **3D+t** and **2D+t** tell where something moves.
- **The program is a quarter smaller, and the pages come with half the data.** For Linux on x64 the archive has 5.8 MB
  instead of 8.1 and the program in it 11.3 MB instead of 14.7. The first visit of the pages takes 1.5 MB instead of 3.0.
  Scripts and styles are kept packed and sent that way, the example maps are no longer in the pages a second time, and of
  the Korean font the program has the files with letters that the pages write.
- **The server gives memory back.** Two seconds after the last request it has about 20 MB again. It used to keep the 100 MB
  and more that a large run takes.
- The [comparison with OMPL](docs/measuring.md#against-other-programs) pulls the paths of all planners tight, also those of
  rrtisan, and prints twelve digits.

### Fixed

- **ApexRRT\* could end in an error in a flight with changes of course**, when an obstacle had covered the edge that one of
  its kept paths touched. The other kept paths could be woven on at a wrong part of their edge.
- In a flight every planner but ApexRRT\* gave up with "stopped" as soon as the limit of time ended a cycle.
- With a limit of time the kept paths of a cycle could take several times as long as the whole cycle has. Now they have
  half of it at most.
- A flight through long and narrow ways had no best path in hindsight to compare with. It is now searched with more samples
  if the usual number finds none.
- Pulling a finished path tight could take minutes where a corner between two bodies kept moving by next to nothing. It now
  ends there after some hundredths of a second, with a path at most 0.3% longer in nearly all of 226 such cases.
- In a race with many planners the boxes no longer change their places when the last planner is done.

## [0.11.0] - 2026-12-28

ApexRRT\* finds good paths several times sooner among thousands of moving obstacles.

### Changed

- **Samples at an even speed.** Among moving obstacles most samples of ApexRRT\* now have [the time at which a good way
  would come by](docs/apex-rrt-star.md#where-a-better-path-can-be), and not just any time. One in five at least keeps a
  time drawn from all of it, so no way is lost and the proof holds as before. The graphs on the graphics card do the same.
  In a city with 5000 obstacles the first path comes after 4 ms instead of 27, and after 0.1 s [it is 6 % above the best
  one known](docs/measuring.md#maps-with-thousands-of-obstacles) instead of 13, on one thread. On a flat map with 3000
  obstacles, of which three in ten move, a path comes after 0.2 s, where there was none after a second.
- Weaving takes out those stretches of a path more often that cost much, and the graph draws some of its states near the
  best path.
- Finding out where the edges of an obstacle are open takes a third of the time in 3D, and the searches of a run share
  what they find. Fewer obstacles are looked at when a corner is pulled tight.
- The program that [compares with OMPL](docs/measuring.md#against-other-programs) prints the paths as well, if asked to.
- Runs of ApexRRT\* give other paths than those of 0.10.0 for the same seed. Those of all other planners are the same.

## [0.10.0] - 2026-12-28

ApexRRT\* uses an NVIDIA graphics card beside the cores on large maps, and a search on the pages can end after a time.

### Added

- **Graphs on the graphics card.** With a limit of time and on maps with 300 convex parts or more, [an NVIDIA
  card](docs/apex-rrt-star.md#on-a-graphics-card) from 2018 or newer makes one graph after the other while the cores
  search. Among 5000 obstacles on a flat map the first path comes after 15 ms, where eight cores alone take 78. After 0.1 s
  it is within 1 % of the shortest one, where it was 29 % above it. [Measuring](docs/measuring.md#on-eight-cores-and-a-graphics-card)
  has the numbers for six maps.
- There is [nothing to install](docs/install.md#with-a-graphics-card) but the driver. The archives for Linux and Windows
  and the container image have all it takes, Compose takes the card with `RRTISAN_RUNTIME=nvidia`, and the Helm chart has
  `runtimeClassName`. Without a card everything works as before.
- `rrtisan machine` tells how many threads there are, and which graphics card or why none. The API has the operation
  `machine`, and agents see the same in `list_planners`. The setting `gpu=false` leaves the card out.
- **A search that ends after a time**, on the page **Plan** and while a map is drawn. ApexRRT\* then searches on all cores
  and on the card, and the result says how many searches there were.

### Changed

- `--time-ms` alone, without `--samples`, goes on until the time is over. Before, a search ended after 5000 samples also
  then. The same goes for agents.
- The container image has the C library of Debian in it, which the driver needs. To get it is a download of 14 MB instead
  of 8.

### Fixed

- ApexRRT\* keeps to its limit of time among thousands of obstacles too. In a city with 5000 buildings a search of 0.1 s
  could go on for twice as long; now it is over within 0.02 s after the limit.
- The [comparison with OMPL](docs/measuring.md#against-other-programs) can be built again. That had failed since 0.9.0.

## [0.9.0] - 2026-12-27

ApexRRT\* uses all cores for one graph on crowded maps, and finds its way there in about half the time.

### Added

- **One graph on all cores.** On a map with a limit of time where no search finds a way, the cores no longer look each on
  their own but grow [one graph together](docs/apex-rrt-star.md#the-planner-around-it). On eight cores the first path
  among 3000 obstacles comes after 15 ms instead of 24, among 5000 after 74 instead of 124, and through a maze of 2500
  cells after 25 instead of 43.
- After 0.3 s the path among 5000 obstacles is 15 % shorter than in 0.8.1. Among 3000 it is within 1 % of the best there
  is, and in the maze it is the best one after 0.1 s.
- [Measuring](docs/measuring.md#on-eight-cores-and-a-graphics-card) has the numbers for eight cores.

### Changed

- Nothing changes for runs without a limit of time, with fewer than four threads, or where obstacles move: with the same
  seed and samples they find the same paths as in 0.8.1.

## [0.8.1] - 2026-12-27

ApexRRT\* is quick on maps with thousands of obstacles as well, however closely they are packed.

### Changed

- **Closely packed maps.** Among 5000 obstacles on a flat map ApexRRT\* has its first path after 0.2 s, where it had none
  after a second. Among 3000 it comes after 37 ms, where it took 355. Where restarts keep failing, the graph beside them
  now does most of the work. After a second the path is as good as that of BIT\* or better.
- **Large cities.** With 1000 to 5000 obstacles ApexRRT\* has its first path sooner, up to seven times, and after
  0.1 s the path costs up to 4 % less. On the example maps it is as fast as before.
- With the same seed ApexRRT\* can find another path than in 0.8.0. The other planners find the same ones.
- [Measuring](docs/measuring.md#maps-with-thousands-of-obstacles) has results for six maps with 1000 to 5000 obstacles.

### Fixed

- Among thousands of obstacles the search for the corridor of a path took a fifth of the time of a run and often came to
  nothing. It keeps to its twentieth now, and needs half of the memory.

## [0.8.0] - 2026-12-27

An AI agent can use rrtisan: it plans, compares and flies, and sees and changes the page that is open in the browser.

### Added

- **Agents.** `rrtisan mcp` serves seventeen tools by the Model Context Protocol, and the server of the pages serves them at
  `/mcp`, without the one that writes files. Maps and runs have short names, and answers are short.
  [Agents](docs/agents.md) has how to set up Claude Code, Codex, Gemini CLI, VS Code and others.
- **The open page from outside.** `rrtisan page see` tells what is on the page that is open, with a picture, and
  `rrtisan page show` puts a map, a path, settings or another page there. `POST /api/page` does the same for scripts. A map
  that comes in this way can be undone.
- `--agents` for `rrtisan serve`, `RRTISAN_AGENTS` in the Compose file and `agents` in the Helm chart let agents in where
  other computers reach the server. Without them they stay out there.
- A failed check has `fault_by`, the index of the obstacle that it is about.

### Changed

- **Large maps.** Every planner finds the same paths in less time. ApexRRT\* needs half as long on city maps with 3000
  obstacles and more, two thirds with 1000, and a few percent less on small ones. The others are up to a fifth faster.
- A path from a file is shown with its flight at once, since it has no search to play. The bar said "Loading" there.
- Undo shows the whole map if the one from before had another size.

### Fixed

- The Map page names the planner that made the path that it shows, not the one that is chosen now.
- The same path opened twice is one entry in the list of runs.

## [0.7.0] - 2026-12-27

Paths for vehicles that need room to turn: every corner can be an arc that the vehicle can fly.

### Added

- **Turns.** With **In arcs** on the pages or `--set turn=true` every corner of a path is an arc: a part of a circle with
  at least the turning radius, and where obstacles move a stretch of even acceleration. Twelve planners plan this way, the
  improvement of finished paths keeps the arcs, and the check, the cost and the flight take them as they are.
  [Turns](docs/turns.md) has how it works and results.
- ApexRRT\* finds the best arcs for a path all at once, and ways that only exist with arcs. With 50 ms and the usual turns it
  has the lowest cost on all eleven maps that were compared.
- A run with arcs has them in the API as `turn` and `curve`, and `judge` and `fly` take `turn` beside a path. A planner from
  outside is told how sharp the vehicle turns.

### Fixed

- The drawings of the documents have their logo, their letters and their dark background again.
- The program sends its answer to a request that is too large before it closes the connection, also on a slow machine. There
  the answer could be lost.

## [0.6.1] - 2026-12-27

The pages work in browsers without a graphics card, and say what is missing where one cannot show them.

### Added

- **Maps without WebGL.** Virtual machines, remote desktops and browsers without hardware acceleration often have no WebGL,
  and the page had no map there. It now draws the same map itself, with its light, shadows, path and flight, the editor and the
  figures. On a processor this is two to four times as fast as WebGL.
- A chip at the top right says when no graphics card draws, and shows the way to the switch in Chrome, Edge and Firefox.
- When the graphics end while a page is open, the map stays, and WebGL draws again once it is back.
- A browser that is too old says so and names the [versions that open the pages](docs/install.md#browsers), and so does
  one that did not get all of the page or has JavaScript switched off. Before, the page stayed empty.

### Fixed

- Numbers stopped the page in Firefox before version 116. It opens from 115 on.
- A line that began behind the eye had its times and its fading in the wrong places, as in the view that follows the
  vehicle.
- Figures got wrong colors in a browser that changes what pages read from a canvas, and a saved picture was noise. The
  colors are right now, and the page says when the browser does not let it save a picture.

## [0.6.0] - 2026-12-27

A new ApexRRT\*, which puts a path together from the places where it touches. It is at the best path of an example map after
a millisecond, as the median, and after 74 ms with every one of 50 seeds. It reaches the best one after a finite number of
samples, also where obstacles move.

### Added

- **Weaving.** ApexRRT\* puts paths together from the places where they touch, one obstacle after the other and without
  samples, and weaves stretches of a path anew. `--set weave` is its share of the work.
- A small Transformer in the engine says which way around an obstacle to try first. `--set guess` is the share of the
  tries in which it does, and `research/sides` trains it.
- **Corridors.** Paths of the graph and of some restarts are made the best ones of their corridors by one convex
  problem. [Why it reaches the best path](docs/apex-rrt-star.md#why-it-reaches-the-best-path) tells what follows from
  that.
- **Every core searches.** With a limit of time, ApexRRT\* makes up to sixteen searches side by side and gives the best
  path of all. With eight cores the slowest run on the example maps is at the best path after 14 ms. Runs that end with
  their samples or their first path stay the same on any number of cores.
- The experiment [How a path is woven](docs/studies.md#how-a-path-is-woven) on **Study**, in `rrtisan study ways` and in
  the API. It takes the place of **Candidates of a round**.
- [The comparison with OMPL](docs/measuring.md#against-other-programs) on 29 maps with moving obstacles, with ST-RRT\*
  among its planners.

### Changed

- The graph of ApexRRT\* always finds the best path that it contains, and its radius no longer depends on a constant
  that has to be large enough. It begins sooner where restarts find no path, such as in a maze.
- The first restart of ApexRRT\* is a short one, and its path is told before it is mended.
- When it plans again, ApexRRT\* begins the search with the paths of the last cycle. A cycle takes less than half
  the time that it took in 0.5.1.
- ApexRRT\* gives different paths for the same seed than 0.5.1 does.
- On **Study** the chosen experiment says what it shows, in the history two runs of one planner say what was set in another
  way, and in a narrow window a comparison and a flight can be stopped where their result comes in.
- A picture of the map keeps its form in a figure, and a figure of one picture fills the width.

### Removed

- The settings `ranking` and `mix`, and the experiment `candidates`, with the network that ranked paths.

### Fixed

- **Study**: opening another map and running an experiment again could take the page away, and the map of the experiment
  before stayed in the picture.
- **Study**: *Cost of a contact* had an empty chart where the best time lies outside of the first guess, *Change of course*
  could take a wrong contact or say that nothing is touched, and *Random samples* drew missing values as zero.
- A comparison, a flight or a race without a single run, such as after the program has ended, no longer leaves an empty
  result.
- The numbers of a scale in powers no longer overlap in a narrow chart.
- `rrtisan study` and the API say what is wrong with a map whose start is its goal, with a path file without points, with a
  picture that has too many outlines, and with a value of the wrong kind. The first of them ended the program before.
- `rrtisan map free` and `free` in the API agree with the check: what only touches is free.
- BIT\* keeps to a limit of time with a large `per_batch` as well.
- A path file that begins with a byte order mark is read with its first point.

## [0.5.1] - 2026-12-27

rrtisan with Docker Compose and on Kubernetes: a Compose file and a Helm chart come out with every release from now on.
The program is the one of 0.5.0.

### Added

- A file for Docker Compose, [deploy/compose.yaml](deploy/compose.yaml), which keeps rrtisan running.
  [With Docker Compose](docs/install.md#with-docker-compose) has its settings.
- The Helm chart `oci://ghcr.io/kanggu12/charts/rrtisan`, with an Ingress or a route of the Gateway API if you like.
  [On Kubernetes](docs/install.md#on-kubernetes) has the commands. It is also among the files of a release, and every
  release is tried on a cluster before it comes out and after.

### Changed

- The repository is sorted: everything of the program in Rust is in `crates` with its settings, the comparison with OMPL
  and the training of the network are in `research`, and the scripts of a release are in `scripts/release`.

## [0.5.0] - 2026-12-26

A release for research: the planner that is new here, now called ApexRRT\*, finds the lowest cost on every example map,
and a page of its own takes it apart in eight experiments. Every search can be gone through one step at a time, charts
and maps become figures for a paper, and a review of the whole program has brought many repairs.

### Added

**Studies and steps**

- The page **Study**, `rrtisan study` and the operation `study`: [eight experiments](docs/studies.md) for any map. They
  show the law at every contact of a tight path, what shortcuts, contraction and contact rewiring leave of the length,
  how large the proof is, what one contact costs at another place or time, how far a change of course reaches, and what
  samples, a grid of times and a small network lose. The experiments take the best path of a search, or one from a file.
- [Step by step](docs/guide.md#step-by-step): one step back as well as on, by the keys `,` and `.` too, with a line that
  says what the step did, and jumps to the next path, rewiring or new beginning. `rrtisan run --steps` prints the steps.
- While a path is pulled tight, the playback shows how its corners go one after the other.
- The contacts of a tight path are marked on the map, and arrows go from one to the next. On **Study** the first path
  lies under it as a dashed line, with its cost.
- The example **Air corridor**, with 13 drones between houses.
- [A comparison with OMPL](docs/measuring.md#against-other-programs) on 23 maps: the planners of both under the same
  collision test, with the program for it in `scripts/ompl`.

**Figures for a paper**

- Every chart has a menu that copies it as a picture or saves it as PNG or SVG, in the colors of the pages.
- [A figure](docs/guide.md#figures-for-a-paper) puts several charts and pictures of the map on one sheet, as wide as a
  column or a page, on white or dark like the pages, in letters of the size and kind of the text around it, and gives it
  as PDF, SVG, PNG or on the clipboard.
- **Picture with close-ups** on the page **Study** shows a tight path with its contacts by number, and the four at which
  it turns most from near.
- Charts of a figure have the names of the curves beside them where there is room.

**Pages**

- A map with height can be seen from the front and from the side, in which heights are read off the scale. The arrow
  keys turn the view, + and - come closer and go farther, and 0 shows the whole map.
- **Cut at** under **Layers** takes off what is above a height, so that the path, the tree and the bodies under a roof
  are seen, can be pressed on the page **Map**, and are in saved pictures.
- A body that is chosen is also drawn where others hide it.
- **Keep** leaves the rows of a comparison beside the next one on the same map. A planner stands there with two
  settings, each row under what it was set to and in a color of its own.
- **Average** beside **Median** over the rows of a comparison: the page and the copied tables take either, and so does
  `rrtisan bench --table` with `--spread`. The number of samples is among the measures and in the tables.
- The result of a comparison ends with the settings that it was made with, and a copied table has them in a line below.
- **Cut out** on a map with height leaves what is under and over the cutter: one press makes a window in a wall. The
  operation `subtract` gives that part as `common`.
- The note of a map, such as the paper that it comes from, stands under its name on the page **Map** and can be written
  there.
- A crash is told with what the vehicle hit and how fast: a body by its name, or the ground.
- The flight in wind that is shown has its words under the table, and opens on the page **Plan** in the same wind.
- A screen reader is told when a plan, a comparison, a race or flights are done, and what a plan has found.

**Commands and API**

- `rrtisan bench` compares [one planner with several settings](docs/commands.md#one-planner-with-several-settings), as
  in `-p "rrt-star,rrt-star:gamma=390+reach=72"`.
- After [several maps](docs/commands.md#several-maps) `rrtisan bench` says how many runs each planner solved on all of
  them and how far it is over the best cost. `papers` and `papers-3d` stand for the ten maps of the papers.
- `rrtisan bench --table latex` and `--table markdown` print [a table for a paper](docs/commands.md#tables-for-a-paper),
  and `--duels` who beats whom.
- [`rrtisan path`](docs/commands.md#path) checks a path from a file, improves it with `--post` and flies it with
  `--fly`.
- [`rrtisan map free`](docs/commands.md#map) and the operation `free` tell a program of your own which lines are free,
  by the exact test of the planners.
- [A planner of your own](docs/api.md#a-planner-of-your-own) can tell its samples, nodes, collision checks and better
  paths. `-p` runs it alone, and `--post` improves its path.
- The API lists the examples and gives them (`examples`), makes tables (`table`), and sends the usual settings with
  `planners`.
- In a terminal a long comparison says which map and planner is done.

### Changed

- **Contact Rewiring is now [ApexRRT\*](docs/apex-rrt-star.md)**, `apex-rrt-star`. The old name `contact` still works
  in commands and requests.
- Beside its restarts grows a graph that forgets nothing, which takes a third of the work (`--set graph=0` leaves it
  out). After 100 ms its paths on 16 maps lie 0.1 % over the best one on average, where they were 1.6 % over it, and on
  the spiral in 3D it no longer loses to BIT\*.
- It tells its first path at once, as soon as RRT-Connect would, where it waited for the end of the first round: after
  0.1 ms in place of 2 in the city.
- Pulling a path tight takes half the time, and a quarter of it on the spiral in 3D. No path is given up on the way any
  more.
- On still maps in 3D a flight takes what the rotors can give into account: 87 of 87 flights arrive where 80 did, and
  the vehicle stays within 0.15 m of the path on average in place of 0.74 m.
- All charts have a new look: one ice blue for what is measured and gold for what a chart is about, dotted lines at the
  numbers over a solid ground, and quieter columns. "Who beats whom" is one ramp of blue.
- `--post` repeats until nothing gets shorter, as on the pages. `--set post_mode=once` does it once, as before.
- Compare takes the number of samples and **Stop at the first path** from the page **Plan**, as it does all other
  settings; it had 2000 samples of its own and the switch the other way round, "Use all samples".
- In the list of maps a press on the name of a paper's map opens it, letters go to a name and the arrows to its map in
  3D. The open map is marked, the examples tell whether they are flat, and that the list goes on below is seen.
- The right button moves a view in perspective, as it does one from above; it turned it before, as the left one does. On
  **Map**, where the left button is a tool, the right one turns, and moves with Shift.
- The heights of the next obstacle are in meters, as in the pane of a body. They were percent of the height of the map.
- The line under **Plan while editing** says what its number is: meters, or the action where obstacles move.
- For a vehicle without a size, such as the robot of the papers, a flight says nothing of touching.
- The CSV of the pages has the name of the map in front, and their JSON the names of `rrtisan bench --json`.
- `rrtisan fly` and `rrtisan wind` print the names of the planners, as `bench` does. Their CSV keeps the short ones.

### Fixed

- A path in 3D could lead so low that half of the vehicle was under the ground, and it broke there in calm air. The
  middle stays above the ground by the radius and the margin now, unless the start or the goal is lower.
- With a limit of time the search used all of it, and the proof after it had none. It gets half now.
- A vehicle without a size could pass through a point in which several bodies meet.
- An obstacle that is put in on another map lies in the same place there; it moved 2 % to the right and down. If the map
  has no time, or no height for a body made of points, a message says what was left out.
- Compare showed two medians of the same runs side by side, one of the solved runs and one of all. Where not every run
  has a path, each says which it is.
- "Who beats whom" gave points for seeds on which neither planner has a path. A planner that never found one beat
  others.
- With nine and more planners the numbers of "Who beats whom" ran into each other on a phone.
- Cost over time is not drawn where every run stops at its first path: the median fell only as more runs had one.
- **Fly** opened whichever flight was done first, another one at each press. It is the first one now.
- The wheel comes closer to the wall or the roof under the pointer. It went for the ground behind it, and through the
  building.
- A proof that gives up or is stopped says so in the result, and while it runs the button says that it is proving.
- A map whose obstacles are let move begins with enough time for the path that it has.
- A message about a fault stood half under the head of the page.
- On a phone the cost of a run that is held in a comparison was cut off.
- The settings in a CSV are those that the planner of the row looks at, so `--set` takes them again. For a planner of
  your own they are the limits that it was given; they were missing.
- A run without a path has no length in the CSV; it had a length of 0. What a planner of your own does not tell of its
  search is empty and no longer 0.
- A wrong path of a planner of your own is counted as wrong and ends the command with 1, also if it has no times where
  obstacles move.
- `rrtisan bench` without `-p` refuses options that change nothing, as it does with `-p`.
- `rrtisan planners` says which ones work only where obstacles move.
- If a planner of your own prints something that is no answer, the message shows how that begins.
- Corners that stood twice are gone from three of the example maps.
- The example in [the API](docs/api.md#requests) says what it really prints.

## [0.4.0] - 2026-12-26

The maps of two papers are among the examples, each of them flat as it was published and in 3D as a place built on the
same ground plan.

### Added

- Ten maps from the papers on the triangular RRT-Connect and on bidirectional interpolation, and ten in 3D on the same
  ground plans: cliffs with a saddle, a hall with a barred roof, walls with windows, a dam, tanks with walkways and
  more. The list of maps has a button for either, and the commands know them by names such as `spiral` and `spiral-3d`.
  [Maps](docs/maps.md#maps-of-two-papers) shows all of them, with the settings of the papers.
- [Results](docs/measuring.md#maps-of-two-papers) of the planners on these twenty maps.
- The sources of the two kinds of midpoint interpolation in [the planners](docs/planners.md#improving-a-finished-path).

## [0.3.0] - 2026-12-26

One line installs rrtisan and opens it, there is an image for containers, large maps and large comparisons are several
times faster, and mistakes in the engine, the commands and the pages are corrected.

### Added

- An image for containers, `ghcr.io/kanggu12/rrtisan`, for x64 and arm64: the program of the release in 11 MB. It opens
  the pages, and takes every other command as well.
- The install scripts add the program to your `PATH` and start it, so that [one line](README.md#quick-start) is enough.
- `rrtisan serve --listen` and `--name` open the pages to other machines.
- A long plan says how far it is and what its best path costs so far. **Stop** keeps that path, and in a comparison the
  runs that are done.
- The map and the page are there again after a reload.
- `rrtisan map check` names what has no effect in a map and an end that is out of reach, `-` reads a map or a picture
  from the standard input, and names of planners may be written as they are shown.
- The pages on [the architecture](docs/architecture.md), [the first hour](docs/guide.md), [the
  commands](docs/commands.md) and [the API](docs/api.md) are written anew or have grown: pictures of the parts and of
  the way of a request, a first path step by step, the exit codes, and every field of an answer.

### Changed

- RRT\*, Informed RRT\* and BIT\* find their neighbors in 40 to 65 % of the time, with the same paths and counts.
- A flight over a large map is computed two and a half to three times as fast.
- A picture of a map with 1000 obstacles takes a tenth of the calls to the graphics card.
- A comparison of 1000 seeds and five planners takes 12 seconds; it took over five minutes, as the page drew its whole
  result again after every run. Hundreds of runs in a row are one line of marks.
- The tools of the editor and of the view have names beside their symbols where there is room.
- Options of a command that would change nothing are refused, such as a step length for planners that have none.
- `fly --json` and `wind --json` give an object with the version, like the other commands, and no bare list.
- Undo works only on the page where the map is changed.
- The vehicle of the example Low-altitude traffic keeps 0.7 m from the obstacles, and so arrives without a collision.

### Fixed

- Obstacles of a few centimeters in the coordinates of a web map had no area after rounding, and paths went through
  them.
- A picture with a wall around it, such as a floor plan, lost everything that stands free inside. Pictures of 500 × 500
  pixels with much detail are also traced in a quarter of a second and not in four.
- An obstacle with several holes could lose a piece or fill a hole, for about one in two hundred of such shapes.
- With a top speed far above what the way needs, most searches among moving obstacles found nothing.
- Pulling a path tight could ask for more speed than the vehicle has, and a sound path was given away for it.
- Contact Rewiring could exceed its time limit many times over, and **Stop** did not reach the improvement of a path.
- A planner from outside that was ended at its time limit left its child processes running, and one that hung was waited
  for without a word.
- `fly --post` had no effect, `bench --ompl-log` wrote over its own files, and `map random` changed a number that was
  too large without saying so.
- In a flight the air threw a vehicle of a tenth of a millimeter back and forth ever faster, which took many seconds to
  compute. The depth in obstacles that overlap is that of the one that reaches deepest.
- The pages went white when the charts of a very long flight were opened.
- A body with waypoints can be dragged by its middle, and Escape keeps the steps that can be redone.
- "0,5" in a field was read as 5.
- Enter in a field did nothing while a plan was still going on. It now plans with the new number.
- The page Plan said "Loading" for ever after a map was drawn from nothing.
- Maps less than 0.1 across are refused with a reason. On these the check failed for sound paths.

## [0.2.0] - 2026-12-25

Maps are lit now, flat ones have some depth, scales and readings stand beside the picture, and the editor and the
results do all that the JGK RRT Simulator did.

### Added

- Light on every map: a lamp over one corner, shadows, darker feet of the walls, and a glow around the start and the
  goal. On a flat map the obstacles stand a little above the ground, seen from above as well.
- Scales beside the picture: rulers along the map that mark the place of the pointer, the names and places of the start
  and the goal, the directions of the axes, the size of the map, and the speed and the height at the vehicle. **Layers**
  switches them off.
- In the editor: a raster on the ground that corners snap to, the place of the pointer, Ctrl J to join an obstacle with
  everything that it touches, Ctrl C, X and V to take obstacles to another map, and Alt with W, A, S or D to lay them
  flush against an edge of the map.
- Polygons may cross themselves when they are drawn, and maps of the JGK RRT Simulator that have such outlines can be
  opened. They become plain shapes with their holes. `untangle` does it over the API.
- `unlimited`: branches without a greatest length, and every node as a neighbor.
- `mutual`: neighbors that rewire each other after every new node, for RRT\* and its relatives.
- All lines of sight of the planner Visibility Graph, as a layer of the map and as an array of the API.
- The settings of the shown run beside its result, a button that copies both as text, and for several runs the least,
  the average and the greatest cost, number of samples and time. `rrtisan bench --spread` prints the same.

### Changed

- Z makes an obstacle wider and X narrower, N makes it larger and M smaller. It was the other way around.
- The start and the goal are hoops of light in the color of the path. The start is empty, and the goal has the light in
  it. Bends are small rings.
- When the light of a new path arrives, a ring goes out from the goal. The time bars have a scale and a needle.
- In perspective the circles of a flat map lie on the ground.

### Fixed

- The path is one line while the camera goes with the vehicle; it fell into dashes near the camera.
- **Whole map** also ends going with the vehicle.
- A press on an obstacle that lies within another one chooses the smaller of the two.
- A double click on the button that cuts one obstacle out of others took another obstacle away as well.
- A client that is held up while it sends a request that is refused gets to know the reason, and not a broken
  connection.
- What `union` and `subtract` give never touches itself in a point any more, which the check refuses.

## [0.1.0] - 2026-12-25

The first release: a path planning simulator for RRT and its relatives, in the plane, in space, and among obstacles that
move.

### Added

- Sixteen planners on one engine with exact collision checks, among them Contact Rewiring, which pulls a path tight
  until it bends only where it touches an obstacle. [Planners](docs/planners.md) has all of them.
- A second check of every path, by separate code that measures its distance to the shapes as they were drawn.
- A map editor for flat maps and for space, with obstacles that move; seven example maps, random maps, and imports of
  pictures and of maps of the JGK RRT Simulator.
- Playback of the search, sample by sample, with charts of each run.
- Comparisons over many seeds, and races side by side.
- Flights with a simulated quadrotor in still air and in wind, and flights in which the obstacles change their course.
- All of it as commands and as an HTTP API, planners from outside, and exports as CSV, JSON, SVG, LaTeX, Markdown and
  OMPL logs.
- The pages in English and Korean, dark and light.

[Unreleased]: https://github.com/kanggu12/rrtisan/compare/v0.13.1...HEAD
[0.13.1]: https://github.com/kanggu12/rrtisan/compare/v0.13.0...v0.13.1
[0.13.0]: https://github.com/kanggu12/rrtisan/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/kanggu12/rrtisan/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/kanggu12/rrtisan/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/kanggu12/rrtisan/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/kanggu12/rrtisan/compare/v0.8.1...v0.9.0
[0.8.1]: https://github.com/kanggu12/rrtisan/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/kanggu12/rrtisan/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/kanggu12/rrtisan/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/kanggu12/rrtisan/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/kanggu12/rrtisan/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/kanggu12/rrtisan/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/kanggu12/rrtisan/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/kanggu12/rrtisan/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/kanggu12/rrtisan/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/kanggu12/rrtisan/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/kanggu12/rrtisan/releases/tag/v0.1.0
