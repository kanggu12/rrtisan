# ApexRRT\*

RRT\* and its relatives shorten a path by connecting samples in a better way. A corner of such a path lies where a
sample happened to fall, so the path comes closer to the best one with every sample and never reaches it. ApexRRT\*
puts the corners where they belong. A best path is straight until it touches an obstacle, and it bends there and nowhere
else, like a string that is pulled tight.

<img alt="Four pictures of one search among 46 obstacles. First two trees join, and the path between them has many corners. Then the corners at its left are gone. Then it is straight between the places where it touches an obstacle. In the last one a shorter path goes another way, with the graph around it and the ellipse in which a better one could still be." src="assets/apex-dark.webp" width="100%">

- [The name](#the-name)
- [The law at a contact](#the-law-at-a-contact)
- [Pulling a path tight](#pulling-a-path-tight)
- [The planner around it](#the-planner-around-it)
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
  It does not say that the trees rewire as those of RRT\* do: they are those of RRT-Connect, which could not give the
  promise, since each restart forgets the one before. The [graph beside them](#the-planner-around-it), that of BIT\*,
  forgets nothing and brings it. As for BIT\* itself, it is proven where the cost is the length. Where obstacles move
  the cost is the action, and there [nobody has proven it yet](measuring.md#the-search-radius).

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

It works in rounds, and each of them has two halves.

**Restarts.** Eight times RRT-Connect finds a path from nothing. Each path is contracted once, which costs little, and
the one with the lowest cost is pulled tight. Restarts are quick, and different: each may find another way around the
obstacles. The very first path is told at once, so there is an answer as soon as RRT-Connect alone would have one.

**A graph.** From the second round on, a third of the work goes into one graph that stays, that of BIT\*. It connects
samples to ever better paths and forgets none, so it also finds a way that is short but hard to hit. Each new path that
it finds is pulled tight as well.

Both halves use the best path so far:

- They sample only [where a better path can pass](#where-a-better-path-can-be). Half of the restarts sample beside the
  edges at which such a path can bend.
- Once there is a path, a restart gives up after 1000 samples, since the next one may be luckier.
- The graph follows no way that is longer than the best path by more than a tenth. That much may still become the best
  one when it is tight.

It goes on until the samples or the time are used up. `--set graph=0` leaves the graph out, and then only the restarts
remain. `--set batch=16` makes more of them in each round.

The choice among the eight can also be made by a small network (`--set ranking=network`). It sees each corner of the
contracted paths as eight numbers that do not depend on the place, the direction or the size of the map, and guesses how
much each path will still lose. It gains nothing: in 902 rounds on the example maps the
lowest cost was the right choice in 76 % and the network's in 70 %, where chance would be right in 24 %. It is off for
that reason, and stays in the program as [something to compare with](studies.md#candidates-of-a-round).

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

## Replanning

When an obstacle changes its course, most of a path is still good. The contacts on that obstacle move with their edges,
and only the part between the first and the last contact that the change has reached is pulled tight again. The planner
keeps up to eight tight paths from cycle to cycle, and a few restarts compete with them. [Flight](flight.md#replanning)
explains how this is compared.

## Watching it work

On the page **Plan** the playback goes through a search [step by step](guide.md#step-by-step): each branch, each path
that a restart finds, and each round of tightening, with the counts beside it. `rrtisan run city --steps` prints the
same as a table.

The page **Study** and the command [`rrtisan study`](studies.md) open the parts of the method one by one: the law at
every contact of a path, what each rule leaves of the length, what the proof has to do, and what other ways of choosing
the corners lose. They work on any map.

## How good it is

On [the example maps](measuring.md#results), with 200 ms on one thread:

- **It has the lowest cost on all 28**, of all planners in the program, and ends there with nearly every seed.
- **On 22 of them that cost is [proven](#the-proof) to be the lowest there is**: on the 12 flat maps without motion, on
  the city, the forest and the eight lanes, and on seven of the ten maps of papers in 3D. No planner can do better
  there. On the other six the proof was not finished in 40 s or gave up.
- **Its first path is as quick** as that of RRT-Connect.

Against [the planners of OMPL](measuring.md#against-other-programs), on the 23 maps on which nothing moves, its median
is the shortest on every map after 30 ms, 100 ms and a second. After 100 ms the next best one, AORRTC, lies 1.8 % over
the best length, and 92 % of the runs of ApexRRT\* end at it.

## What it does not do

- The path bends at points, and a vehicle cannot. [Flight](flight.md) rounds the corners, and the margin of the map
  leaves room for that.
- Obstacles move without turning. The vehicle is a ball that may move in any direction.
- Where several edges meet almost in one point, a path can end within 0.1 % of taut and not at it. On random city maps
  with half of the obstacles moving that is one path in 240, and with all of them moving one in thirteen. Such a path is
  valid and checked, and the run does not call it taut.
- Where the best order is hard to find, more samples help, and only the proof tells whether there is a better one. On
  the spiral in 3D one path in four ends at the best length after 200 ms, and most others a tenth of a percent over it.
- No planner is the best at everything. Finding the shortest path among obstacles in space is a hard problem (NP-hard),
  so there are maps on which this one takes long as well. Arms with many joints are not its field.
