# ApexRRT\*

RRT\* and its relatives shorten a path by connecting samples in a better way. A corner of such a path lies where a
sample happened to fall, so the path comes closer to the best one with every sample and never reaches it. ApexRRT\*
puts the corners where they belong. A best path is straight until it touches an obstacle, and it bends there and nowhere
else, like a string that is pulled tight. So the planner looks for the obstacles that a path has to touch, and for the
side on which it passes each of them. Everything else follows from that by calculation.

<img alt="Four pictures of one search among 46 obstacles. First two trees join, and the path between them has many corners. Then the corners at its left are gone. Then it is straight between the places where it touches an obstacle. In the last one a shorter path goes another way, with the graph around it and the ellipse in which a better one could still be." src="assets/apex-dark.webp" width="100%">

- [The name](#the-name)
- [The law at a contact](#the-law-at-a-contact)
- [Pulling a path tight](#pulling-a-path-tight)
- [The planner around it](#the-planner-around-it)
- [Which way first](#which-way-first)
- [Why it reaches the best path](#why-it-reaches-the-best-path)
- [The proof](#the-proof)
- [Where a better path can be](#where-a-better-path-can-be)
- [Replanning](#replanning)
- [Watching it work](#watching-it-work)
- [How good it is](#how-good-it-is)
- [What it does not do](#what-it-does-not-do)

## The name

- An **apex** is the point of a bend at which the ideal line of a racing driver touches the inside. Every corner of the
  path is one: it touches the edge of an obstacle, at the place and the time that cost least. The apex is also the top,
  and that is where the planner is going: to the best path, with [a proof](#the-proof) that there is none better.
- **RRT** is where its paths come from: random trees that grow from both ends.
- The **star** stands for the same promise as in RRT\*: with ever more samples the cost goes to that of the best path.
  It does not say that the trees rewire as those of RRT\* do. What keeps the promise here is [the graph beside
  them](#the-planner-around-it), and the planner goes a step further than RRT\*: it [reaches the best
  path](#why-it-reaches-the-best-path) after a finite number of samples, also where obstacles move.

## The law at a contact

A path among moving obstacles costs ½ ∫ |v|² dt. Between two contacts the best motion is a straight line at constant
speed. Take a contact on an edge with the unit direction e, on an obstacle that moves with the velocity u. The path
arrives with v₁ and leaves with v₂. The contact can move along the edge, and it can happen earlier or later. Neither may
lower the cost, which gives two conditions:

- (v₂ − v₁) · e = 0: along the edge the velocity does not change.
- |v₂ − u| = |v₁ − u|: seen from the obstacle, the speed does not change.

The change of velocity also has to point into the obstacle, as the bend of a string does around a post. If it points
away from it, the path is better off without the contact. A path that obeys this at every corner is called **taut**.

For an obstacle that stands still, the second condition says that the speed is the same before and after. The path then
crosses the edge at equal angles, which is the known law for shortest paths over the edges of a polyhedron. On a flat
map the edge stands upright, and what remains is that the path bends around a corner of the outline.

## Pulling a path tight

Three operations take turns, and none of them raises the cost.

1. **Contract.** A corner and its two neighbors span a triangle in space and time. If nothing is in it, the corner goes.
   Otherwise the obstacles inside cut the triangle, and the corner is replaced by the tightest chain around these cuts.
   Each corner of the chain now lies on an edge.
2. **Slide.** A contact moves along its edge to the best place and time. Unfolding the two planes beside the edge into
   one turns this into a straight line, so the answer has a closed form.
3. **Move together.** A Newton step moves all contacts at once, which settles a long chain in a few rounds.

If an obstacle blocks a move, the edge that blocks it becomes a new contact. The work ends when every corner obeys the
law to a jump of velocity near the rounding of the numbers. The note of a run counts the paths that were pulled tight,
and `--post contact` and the operation [`tighten`](api.md#operations) say whether theirs is taut.

Taut means that no path which touches the same edges in the same order is better. Another order can be better, and
finding it is the task of the planner.

## The planner around it

Four parts work side by side and put what they find into one pool of paths. The settings say how the first three share
the work, and corridors take a twentieth at most.

**Weaving** has four fifths of it, or less where the others bring more. A try begins with the straight way and looks at
the first obstacle in it. There are only a few ways around that obstacle: over one of its edges or another. The path
takes one of them, comes to rest there as a taut path, and the next obstacle in its way is the next question. Each path
on the way, with one more obstacle passed, is a draft. When nothing is in the way any more, the path is free and bends
only where it touches. No sample is drawn for that.

- Most tries weave only a stretch of a path that is there already, some obstacles long, and leave the rest as it is.
  Most mistakes of a path are of that kind: one obstacle passed on the wrong side. Two of them that are far from each
  other are put right one after the other, where a restart would have to get both right at once. On a way through
  sixteen groups of nine obstacles that takes about 12 ms, and twenty times as long with whole paths only. Restarts alone
  did not get past six such groups in two seconds.
- Half of these tries take the stretch by what it can save. The straight way past its obstacles would cost least, so what
  the stretch costs more than that is the most that any try can win there. The other half take any stretch.
- A draft of such a try that suddenly costs much less has let go of obstacles beyond the stretch, and would have to find
  the rest of the path anew. The try leaves it there and looks at the next one. With that it sees all ways through a
  stretch in some hundred steps, where it would take ten thousand.
- One try in four joins the beginning of one path to the end of another, on an edge that both touch if there is one. What
  each of the two has got right comes together, and the try only has to mend the place where they meet.
- One try in ten weaves a whole path from nothing, so that no way stays out of reach.
- The pool keeps 24 paths, and the tries begin with any of them, a little more often with the better ones. The way to the
  best path often leads over one that is not among the first.
- A try ends after some steps, and how many follows the sequence of Luby, Sinclair and Zuckerman (1993). Whatever the
  map is like, this is within a logarithmic factor of the best plan for it.

**Restarts.** RRT-Connect finds a path from nothing, and the path is mended by the same steps. Restarts are quick, and
different: each may find another way. There is one in the first round, and up to four in the later ones. The path of
the very first one is told at once, so there is an answer as soon as RRT-Connect alone would have one. Where nothing moves
it is a short one, for weaving is sooner to find a way that is hard to find. There an answer takes longer: up to half a
millisecond on the flat maps, and one or two milliseconds in 3D. Among moving obstacles its two
trees go on until they meet, and every sample has a time at which the vehicle can be there and still arrive, as in
ST-RRT\*. After 3000 samples the other parts begin as well, and the trees have 1500 samples in every round.

- They sample only [where a better path can pass](#where-a-better-path-can-be), and half of them beside the edges at
  which such a path can bend.
- Once there is a path, a restart gives up after 1000 samples, since the next one may be luckier.
- One in eight is made [for the proof](#why-it-reaches-the-best-path) and not for speed: it grows a single tree over the
  whole map, and its path becomes the best one of its corridor.
- As long as there is no path, restarts have half of the samples of a run, and the graph has the other half. Among moving
  obstacles the first two trees have that half, since a narrow way that is long needs large trees.

**A graph.** From the second round on, one graph that stays has a tenth of what weaving leaves, or more. It is built
like that of BIT\*. It connects samples to ever better paths and forgets none, so it also finds a way that is short but
hard to hit. It follows no way that is longer than the best path by more than a tenth. One that is longer by less may
still become the best one when it is pulled tight.

**Who leads depends on the map.** Among thousands of small obstacles nearly every restart ends in a dead end, and weaving
goes from one of them to the next without end. The graph forgets nothing, so there it is far ahead of both. The planner
sees which case it has by what each part brings:

- After every round it compares how much weaving and the others have lately taken off the cost for the same work. Where
  the others bring more, weaving has down to an eighth of its turn, and the graph up to five times its share. On a map
  with 300 parts or more that is how it begins.
- If the first round finds none, the graph has eight times the work of the restarts until there is a path. The turn of
  weaving gets shorter from round to round. Among fewer than 300 parts, some of which move, the graph has as much work as
  the two trees at first, and up to eight times as much when they have found nothing for long.
- With a path, the graph has more work the fewer restarts find another one: from a tenth of theirs, if all do, up to eight
  times as much, if none does. The turn of weaving gets shorter by half.
- BIT\* does not look at a line again after the way to it got shorter. This graph does, so its path is as good as any in it,
  but that takes two to three times the checks. Where most restarts fail it is done only when the samples have doubled.
- A vehicle that needs room to turn has more use for trees: up to eight restarts in a round, a third of the work of a round
  for the graph, and half of all work for weaving, on any map.

[On such maps](measuring.md#maps-with-thousands-of-obstacles) it has the first path about as soon as BIT\*, and after a
second one that costs no more.

**Corridors.** The last path of the graph, and now and then that of a restart, is made the best one of its corridor: the
planner notes on which side the path passes each obstacle, and finds the best path that keeps to these sides. That is a
convex problem, which is solved to ten digits in about a tenth of a millisecond.

Besides that, the best path of the pool is [pulled tight](#pulling-a-path-tight) with every kind of corner, whenever a
tenth of the work allows it. It goes on until the samples or the time are used up. `--set weave=0` leaves weaving out,
`--set graph=0` the graph, and `--set batch=16` makes up to sixteen restarts in each round, or 32 for a vehicle that
needs room to turn.

**Several cores.** With a limit of time, `--time-ms`, every core searches on its own with other random numbers, and the
best path of all counts. How long a search takes to the best path is a matter of luck, and some take ten times as long
as others. With several at once it is rare that all of them are slow:

| Time to the best path | One core | Eight |
| :--- | ---: | ---: |
| The 28 example maps without crossing drones, median | 0.7 ms | 0.6 ms |
| Nine runs in ten | 5.3 ms | 1.7 ms |
| The slowest run | 79 ms | 12 ms |
| The eleven [among drones](measuring.md#among-drones), median | 53 ms | 12 ms |
| Nine runs in ten | 220 ms | 54 ms |
| The slowest run | 1.2 s | 0.23 s |

Where obstacles are packed so closely that none of the searches finds a way, all cores grow one graph instead. Each
round draws half as many samples as there are, and the cores check the lines together, spreading from the start and from
the goal like water: most samples there lie in gaps that nothing leads to, and their lines need no check. Then the best
path of the graph is pulled tight. With eight cores the first path among 3000 obstacles comes after 12 ms, and what it
costs after 0.1 s is 2 % above the optimum. This takes at least four cores, a map on which
nothing moves, and about a thousand obstacles or a large maze. A graphics card, if there is one, makes such graphs in
their place. [Measuring](measuring.md#on-eight-cores-and-a-graphics-card) has the numbers.

A run that ends with its samples or with its first path is one search, and gives the same path on any number of cores.

## On a graphics card

Where thousands of obstacles stand, most of the work is one question asked millions of times: is this line free? In a
city with 5000 obstacles, of which one in five moves, an RTX 4090 makes a graph with 7.7 million lines in 60 ms and has
its best path then. Eight cores take 1.8 s for the lines alone. So an NVIDIA card makes graphs while the cores search:

```bash
rrtisan run large.rrtmap -p apex-rrt-star --time-ms 100 --all-samples
```

This is so in every run that a time ends and that does not stop at its first path, on two threads or more, on maps with
300 convex parts or more and for vehicles that turn on the spot. `--set gpu=false` leaves the card out. `rrtisan machine`
tells which one there is, and [Installing](install.md#with-a-graphics-card) what it needs.

1. **States.** The card draws 8,000 random states at once and keeps those that are free. When a path is known it draws
   them only where a better one can pass, and among moving obstacles most of them [at the time that fits their
   place](#where-a-better-path-can-be).
2. **Lines.** Every state is joined with all others within the radius of BIT\*, and the card checks all these lines: a
   few hundred thousand for the first graph, and millions for a large one.
3. **The best path.** The costs spread from the start like a wave, from many states at once, until nothing gets cheaper.
   What this ends with is the best path of the graph, whatever the order in which the threads came.
4. **Shortcuts.** The path has a corner in every state. The card checks every pair of its states, and the best path
   through some of them remains.
5. **Tight.** A core [pulls it tight](#pulling-a-path-tight), which takes about a millisecond, and every second search on
   the cores gets it at once. The others go on looking for ways of their own.

Then the next graph follows, a new one with twice as many states, as long as one of that size is likely to be done in
time. Nothing of the old graph is kept: drawing and checking everything again is quicker than finding out what is still
of use.

**The same answers.** The card is at its best with numbers of 32 bits, and the engine decides with 64. Rounding alone
would make some lines free there that are not. So the card first computes with 32 bits and with a bound of the error:

- Along a line, the distance from a face is a linear function. What rounding does to it is less than ε, which follows from
  the size and the speeds of the map. The piece of the line within a part therefore lies in the piece within the same faces
  moved out by ε, and holds the piece within the faces moved in by ε.
- If the outer piece is empty the line misses the part. If the inner one is not, the line enters it.
- What is left are lines that pass within about ε of a face. For these the card takes the steps of the engine, one by
  one, with 64 bits.

The answers are those of the engine for every line, which [a test](../crates/gpu/tests/card.rs) compares on 34 maps. And
nothing is taken on trust: a path from the card is checked by a core before it counts.

**When it fails.** The driver runs in a process of its own. If that ends, or does not answer in time, the run goes on with
the cores and says so in its note, and the card is left alone for a minute. If it fails again soon after, this doubles.

[Measuring](measuring.md#on-eight-cores-and-a-graphics-card) has the numbers.

## Which way first

Weaving asks the same question again and again: which way around this obstacle? If the first answer is right each time,
the path is there at once. If it is wrong, the way back costs time.

The simplest answer is the way that costs least so far. On random maps that is right in 59 % of the choices that lead to
the best path. A small Transformer does better: it sees all ways around the obstacle at the same time, each as twelve
numbers that do not depend on the place, the direction or the size of the map, compares them by attention, and is right
in 90 %. The same network without attention, which looks at each way by itself, is right in 84 %. None of these maps
was used to train it.

| On 366 random maps | Drafts until the best path, median | nine in ten need less than |
| :--- | ---: | ---: |
| Cheapest way first | 21 | 408 |
| Transformer | 11 | 127 |

- It has 2,481 weights, which are part of the program, and one answer takes about a microsecond. It needs no graphics
  card and no other library.
- It has its say in half of the tries (`guess`). In the others the cheapest way comes first, because on some maps that
  is the better rule.
- In whole runs its gain does not show. On 14 maps in 3D with motion half of 700 runs have the best path after 35 ms with
  the network and after 36 ms without it, which is the same within what can be measured: most tries weave a short stretch
  anew, where there are few ways to choose from.
- It learned from maps with 180 obstacles at most. With hundreds or thousands it is right in 84 % of the choices. Trained
  on such maps too (`rrtisan lessons --crowded 0.3`) it is right in 88 % there and as good as before on the small ones,
  but no run got faster by that. So the weights stayed as they were.
- It only decides what comes first. What it says cannot make a path wrong, and does not keep the best one out of reach.

[Studies](studies.md#how-a-path-is-woven) shows its answers on any map, and `research/sides` has the program that trains
it.

## Why it reaches the best path

**Near enough is enough.** The engine cuts every obstacle into convex parts, with outlines that the radius and the margin
have grown. A free place is beyond at least one face of each part. Choose one face for each, and the places beyond all of
them form a convex cell of free space and time. There are finitely many such cells. A best path need not enter one twice,
because the straight way between two places of a convex cell stays in it and costs no more. The cells that a path passes
are its corridor, and the best path of a corridor is the solution of one convex problem. So there are finitely many
corridors, and finitely many costs that their best paths can have. The lowest of them is that of the best path of the
map, and there is a gap to the next one. A path whose cost lies in that gap is in the right corridor, and one calculation
makes it exact.

**The graph gets near.** Its cost goes to that of the best path with probability one, for the length and for the action
among moving obstacles. For the action no radius has been published, so this one shrinks a little more slowly than that
of BIT\*, by a further power of the logarithm: with enough samples it is larger than any constant times the published
one, and no constant has to be known. That its path is not the best one of the graph after every batch, but whenever the
samples have doubled, changes nothing about where the cost goes. Nor does it that most states have [a time that fits an
even speed](#where-a-better-path-can-be): at least one in six is drawn from all places and times alike, and a graph
with a fixed share of the states and that radius is still dense enough. All of this needs one thing of the map: that the
best path does not lead through a gap of no width at all, or at the top speed throughout.

**Together** they reach, with probability one, the best path around the grown outlines after a finite number of samples.
A planner whose corners are samples never does. None of this depends on what the network says, on weaving, or on the
shares of the work, as long as the graph and the corridors have one. It does not say how soon, though: on most maps
weaving is there long before. And it does not tell when it has happened. That takes [a proof](#the-proof) for the map at
hand.

## The proof

With `--set prove=true`, or **Prove that no path is better** on the pages, the planner goes on to search all orders in
which a path can touch the edges.

For a fixed order the best contacts are the solution of a convex problem, whose multipliers give a lower bound that
holds at any accuracy. An order whose bound is not below the best path is closed, and with it every longer order that
contains it. The search starts without obstacles and adds those that the best path so far runs through. When no order is
left, the path is the best one of the map, and the run says so.

| The note says | It means |
| :--- | :--- |
| `exact:` | No path of the map costs less than the bound, and this one reaches it within a millionth. |
| `exact for the grown outlines:` | The same among all paths around the outlines that the radius and the margin grow. Their corners are straight pieces in place of arcs, so a path along the true arcs can be [a little shorter](maps.md#what-is-exact). |
| `the proof was not finished after N problems` | The time was up, or somebody pressed **Stop**. The bound is the best one until then. |
| `the proof gave up after N problems` | One order was too close to call at the accuracy of the numbers, or more than three million were open. |

- On a flat map without motion the visibility graph gives the proof, in milliseconds.
- Obstacles that touch or overlap are allowed. The search then also counts the places where a path comes back to a face
  that it has left.
- Obstacles have to move uniformly. On a map with waypoints there is no proof.
- It can take minutes on a map with hundreds of edges in the way. The city takes less than a second with 32
  logical processors, and about six with 8.

## Where a better path can be

Every place that a better path can reach at a time t lies in a ball around the straight way, which is widest at half of
the time. All balls together fill an ellipse with the start and the goal as its foci, whose long axis is √(2 T A) for
the duration T and the cost A of the best path so far. It is the same ellipse as that of Informed RRT\* for a path of
this length. The planner draws its samples from the balls, and the button **Radii** shows them.

**And when.** Among moving obstacles a sample is a place and a time, and most times are of no use: to be close to the
goal after a second, or still at the start when half of the time is over, takes a detour in time that costs more than any
detour in space. A good path bends in three directions and hardly ever hurries or waits. So the planner gives many samples
the time at which a way over this place at one speed would come by, give or take 2 % of the whole time. These samples
search a space of one dimension less, and in a city with thousands of obstacles that is the difference between a few of
them and a lot of them near the best path.

- Their share grows with the number of obstacles n, as 0.8 n / (n + 100): three in ten samples among 60 obstacles, and
  nearly four in five among thousands. Among few obstacles samples are not what a search lacks, and on a flat map, where
  no way leads over an obstacle, it can be right to wait for a gap.
- One sample in five at least keeps a time drawn from all of it, so a way that has to wait is found as before, and [the
  proof](#why-it-reaches-the-best-path) needs no more than such a fixed share. The trees that are made for the proof draw
  all their samples that way.
- Around a sample there are more others now, so among moving obstacles the graph joins those within 0.8 times the usual
  radius.
- About one state of the graph in seven lies near the best path so far, at distances of every scale. There a small
  change of the path is the most likely to pay.
- The graphs on the [graphics card](#on-a-graphics-card) draw their states by the same rule. The other planners do not:
  they are what their authors describe.

## Replanning

When an obstacle changes its course, most of a path is still good. The contacts on that obstacle move with their edges,
and only the part between the first and the last contact that the change has reached is pulled tight again. The planner
keeps up to eight tight paths from cycle to cycle and begins the next search with them: weaving replaces stretches of
them, and restarts compete with them. [Flight](flight.md#replanning) explains how this is compared.

## Watching it work

On the page **Plan** the playback goes through a search [step by step](guide.md#step-by-step): each branch, each path
that a restart finds, and each round of tightening, with the counts beside it. `rrtisan run city --steps` prints the
same as a table.

The page **Study** and the command [`rrtisan study`](studies.md) open the parts of the method one by one: the law at
every contact of a path, what each rule leaves of the length, what the proof has to do, how a path is woven, and what
other ways of choosing the corners lose. They work on any map.

## How good it is

On the 39 [example maps](measuring.md#results), on one thread:

- **No planner in the program finds a lower cost on any of them**, and it ends there with every one of 50 seeds.
- **It is there in milliseconds.** On the 28 maps without crossing drones the median of [the time to the best
  path](measuring.md#time-to-the-best-path) is 0.7 ms, and nine runs in ten need no more than 5.3 ms. On the eleven
  [among drones](measuring.md#among-drones) it is 53 ms and 220 ms, and the slowest of all runs took 1.2 s.
- **In cities with thousands of obstacles** the first path is there after 1 to 4 ms, and after a tenth of a second [it lies
  2 to 6 % above the best one known](measuring.md#maps-with-thousands-of-obstacles), on one thread.
- **On 22 of the 28 that cost is [proven](#the-proof) to be the lowest there is.** No planner can do better there. On the
  others the proof was not finished in two minutes or gave up.
- **Its first path is as quick** as that of RRT-Connect where the way is open.

Against [the planners of OMPL](measuring.md#against-other-programs) it is the only one whose runs end at the best path
at all. Where nothing moves, the next best ones after a second are BIT\* of rrtisan, 0.50 % over it, and Informed RRT\*
of OMPL, 0.66 %. Where obstacles move, BIT\* of rrtisan comes closest, 2.4 % over it.

## What it does not do

- The proof is for paths that bend at points. [With arcs](turns.md#apexrrt-with-arcs), for a vehicle that needs room to turn,
  the planner looks for the best path in the same way, and nothing tells whether there is a better one.
- Obstacles move without turning. The vehicle is a ball that may move in any direction. The way of a car or a wing, which
  starts and ends with a heading, is another problem.
- The law speaks of one edge. Where an outline has an inward corner, or two obstacles overlap, the best path can bend
  right where edges meet. The planner finds such a path as well, by way of the corridors, but the run does not call it
  taut. On random city maps with half of the obstacles moving there was none among 132 paths, and with all of them
  moving one in eight.
- It does not know when it is done. That the best path comes after a finite number of samples says nothing about how
  many they are, and only the proof tells whether there is a better one.
- Among [thousands of obstacles](measuring.md#maps-with-thousands-of-obstacles) the best path is out of reach within a
  second. On flat maps with 3000 and more that are packed closely, ApexRRT\* and BIT\* are about as good as each other
  there. If nothing moves, the visibility graph finds the best path of such a map in a few seconds.
- No planner is the best at everything. Finding the shortest path among obstacles in space is a hard problem (NP-hard),
  so there are maps on which this one takes long as well. Arms with many joints are not its field.
