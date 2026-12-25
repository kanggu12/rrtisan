# Architecture

- [One engine, two programs](#one-engine-two-programs)
- [The world](#the-world)
- [Collisions](#collisions)
- [Neighbors](#neighbors)
- [The check](#the-check)
- [Why runs repeat](#why-runs-repeat)
- [The pages](#the-pages)
- [Trust](#trust)
- [Speed](#speed)

## One engine, two programs

`crates/engine` is a Rust library without files, network or clock. It takes a request as JSON and gives an answer. Two
programs are built around it:

- `crates/cli`, the program `rrtisan`: the commands, and a small HTTP server with the pages built in.
- `crates/wasm`, the same library as WebAssembly, for browsers.

The pages ask the program that serves them, which has all threads of the machine. Without one behind them, as in the
demo, they compute in the browser, in Web Workers. The results are the same.

## The world

Before planning, the obstacles are grown by the radius and the margin of the vehicle, and the vehicle becomes a point.
Outlines are cut into convex parts, and every body keeps the list of its edges, at which a path can bend. A body that
follows waypoints becomes one body for each piece of uniform motion.

The parts are held in a tree of boxes over space and time.

Two obstacles that touch have a gap without width between them. A line in it meets neither, and nothing fits through. The
world closes such gaps with thin sheets, which belong to both bodies.

## Collisions

A line of a path is a uniform motion, and so is that of an obstacle. Seen from the obstacle the line is a straight
segment, and whether it enters a convex part follows from its planes. The answer is exact: no sampling along the line,
no step size, and no thin wall that a path could slip through.

While planning, bodies are taken larger by a millionth of a unit, so that rounding never puts a path inside one.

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

## Why runs repeat

Equal maps and settings give the same path to the last bit, on every machine and in the browser:

- Only operations whose result IEEE 754 fixes are used. Sine, logarithm and the like come from the library `libm`, which
  is compiled in, and not from the system.
- The random numbers are the program's own.
- Threads never decide anything. Restarts have seeds of their own, and their results are taken in the order of these.
- Rapier runs in double precision with its feature for determinism.

Every run has a hash of its path and counts. The tests compare the hashes of the program and of WebAssembly for every
planner on every example, and CI compares fixed hashes on Linux, macOS and Windows.

A time limit ends a search after another number of samples on every machine, and the results then differ.

## The pages

`web` has React for the panes and three.js for the map. The map fills the window, and the panes lie over it. A picture is
drawn only when something changes.

The record of a search comes with the run as plain arrays of numbers, and the pages play it from there. A comparison has
several runs going at once, each on one thread and without a record.

The words of the pages stand in English in the code, and `web/src/ko.ts` has them in Korean.

## Trust

- The server listens on `127.0.0.1` only, and refuses requests with another `Host` or `Origin`. A web page from elsewhere
  cannot use it.
- Maps are read with limits on obstacles and corners. A file with names that the format does not have is refused.
- Nothing is sent anywhere. The program makes no connections of its own, and the pages load nothing from other sites.
- `--plug` runs the command that you give it, with your rights.

## Speed

- The first path in the city takes about a tenth of a millisecond with two trees, and under two with Contact Rewiring.
- The program uses all cores for a round of restarts if the first round took longer than 2 ms. In the browser each run
  has one thread.
- WebAssembly takes about a third longer than the program for the same run on one thread: from no difference to 1.9 times
  over four planners on four of the example maps.
- A tree is drawn as one object. A picture with that of 100,000 samples takes 3.6 ms at 3840 × 2160 on an RTX 4090.
