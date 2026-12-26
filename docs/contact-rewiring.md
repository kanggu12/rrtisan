# Contact Rewiring

RRT\* and its relatives shorten a path by connecting samples in a better way. A corner of such a path lies where a
sample happened to fall, so the path comes closer to the best one with every sample and never reaches it. Contact
Rewiring puts the corners where they belong. A best path is straight until it touches an obstacle, and it bends there and
nowhere else, like a string that is pulled tight.

- [The law at a contact](#the-law-at-a-contact)
- [Pulling a path tight](#pulling-a-path-tight)
- [The planner around it](#the-planner-around-it)
- [The proof](#the-proof)
- [Where a better path can be](#where-a-better-path-can-be)
- [Replanning](#replanning)
- [What it does not do](#what-it-does-not-do)

## The law at a contact

A path among moving obstacles costs ½ ∫ |v|² dt. Between two contacts the best motion is a straight line at constant
speed. Take a contact on an edge with the unit direction e, on an obstacle that moves with the velocity u. The path
arrives with v₁ and leaves with v₂. The contact can move along the edge, and it can happen earlier or later. Neither may
lower the cost, which gives two conditions:

- (v₂ − v₁) · e = 0: along the edge the velocity does not change.
- |v₂ − u| = |v₁ − u|: seen from the obstacle, the speed does not change.

The change of velocity also has to point away from the obstacle, or the path would be better off without the contact. A
path that obeys this at every corner is called **taut**.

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

1. A round makes several restarts of RRT-Connect. Each path is contracted once, which costs little.
2. The one with the lowest cost is pulled tight.
3. Later rounds sample only where a better path can pass. Half of the restarts sample beside the edges at which such a
   path can bend. A restart now gives up after 1000 samples, since the next one may be luckier.

It goes on until the samples or the time are used up. The first round already gives an answer: within three milliseconds
on 20 of the 27 examples and within 14 on all of them. RRT-Connect alone has a path eight to seventy times sooner.

The choice in step 2 can also be made by a small network (`--set ranking=network`). It sees each corner of the
contracted paths as eight numbers that do not depend on the place, the direction or the size of the map, and guesses how
much each path will still lose. It gains little: the lowest cost is already the right choice in 93.8 % of the rounds of
the test maps, and the network makes it in 93.2 %. It is off for that reason, and stays in the program as something to
compare with.

## The proof

With `--set prove=true`, or **Prove that no path is better** on the pages, the planner goes on to search all orders in
which a path can touch the edges.

For a fixed order the best contacts are the solution of a convex problem, whose multipliers give a lower bound that holds
at any accuracy. An order whose bound is not below the best path is closed, and with it every longer order that contains
it. The search starts without obstacles and adds those that the best path so far runs through. When no order is left, the
path is the best one of the map, and the run says so.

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

## What it does not do

- The path bends at points, and a vehicle cannot. [Flight](flight.md) rounds the corners, and the margin of the map
  leaves room for that.
- Obstacles move without turning. The vehicle is a ball that may move in any direction.
- Where several edges meet almost in one point, a path can end within 0.1 % of taut and not at it. On random city maps
  with a quarter of the obstacles moving that is one to three paths in a hundred, with half of them moving eleven, and
  with all of them nineteen. Such a path is valid and checked, and the run does not call it taut.
- Where the best order is hard to find, more samples help, and only the proof tells whether there is a better one. On the
  spiral in 3D its paths stay 23 % longer than those of BIT\* that were [pulled tight
  afterwards](measuring.md#maps-of-two-papers).
