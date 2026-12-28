# Studies

Eight experiments that take [ApexRRT\*](apex-rrt-star.md) apart. They show how a path becomes tight, how good it is,
and what other ways of choosing its corners lose. Each one works on any map that you open or draw.

They are in three places, with the same numbers:

- on the page **Study**, with charts, and with the path and its contacts on the map,
- in the command `rrtisan study`,
- and as the operation [`study`](api.md#operations) of the API.

| On the page | Command | The question | Works on |
| :--- | :--- | :--- | :--- |
| [Contacts](#contacts) | `contacts` | Does the path obey the law wherever it touches? | every map |
| [Rules of improvement](#rules-of-improvement) | `rules` | What does each rule leave of the length? | every map |
| [Size of the proof](#size-of-the-proof) | `search` | How much work is it to show that no path is better? | every map |
| [Cost of a contact](#cost-of-a-contact) | `action` | What does it cost to touch somewhere else, or at another time? | moving obstacles |
| [Change of course](#change-of-course) | `change` | How much of a path is still good after an obstacle has turned? | moving obstacles |
| [Random samples](#random-samples) | `samples` | How many samples does it take to hit a contact? | moving obstacles |
| [Steps of time](#steps-of-time) | `steps` | What does a grid of times lose? | moving obstacles |
| [How a path is woven](#how-a-path-is-woven) | `ways` | How does the planner come to the path, and which guess is right? | every map |

All examples below are from the map **Low-altitude traffic**, on which a drone flies for eight seconds among a hill, a
tower, a hall, an airship, two cars and nine other drones. The margin is 0 there, so that the numbers are those of the
bodies as they are drawn. Every number comes out the same on your machine:

```bash
rrtisan study contacts low-altitude-traffic --margin 0 --samples 60000
```

- `--samples`, `--margin`, `--set` and the other settings are those of [`run`](commands.md#run). They decide which path
  is found, and the experiment looks at the best one.
- `--path FILE` looks at a path of your own in its place, in any form that [`rrtisan path`](commands.md#path) reads. It
  is pulled tight first. On the page **Use the path of the Plan page** does the same, also for a path that was opened
  from a file.
- `--csv` prints the numbers for a table or a chart, and `--json` everything, with the paths.

The figures are those of the page, put together and saved in its window
[**Figure**](guide.md#figures-for-a-paper), with **Dark** as their colors.

## Contacts

A tight path touches the obstacles at its corners and nowhere else. At each contact [two things stay the
same](apex-rrt-star.md#the-law-at-a-contact): the speed as the obstacle sees it, and the velocity along the edge.

```console
$ rrtisan study contacts low-altitude-traffic --margin 0 --samples 60000
cost 456.430510, 13 contacts

obstacle  contact  edge    time  speed_before  speed_after  along_before  along_after    jump
hill            1     2  0.9033     11.384626    11.384626      5.807018     5.807018  0.6605
hill            2     5  1.1136     11.384626    11.384626     -2.067229    -2.067229  2.6529
uav7            3     6  1.8151     11.083785    11.083785     -0.569979    -0.569979  2.3870
uav2            4     4  2.2836     10.579155    10.579155      3.742648     3.742648  2.1865
[…]
```

`speed_before` and `speed_after` are equal in every row, and so are `along_before` and `along_after`. `jump` is by how
much the velocity turns there. As seen from the ground the speed is not constant: a drone that passes behind the path
pulls it along, and the chart **Speed along the path** shows these steps.

<img alt="The map with a golden path from the start to the goal, whose thirteen contacts have numbers, and a dashed line with sharp corners for the first path. Below it four pictures from near: the contacts on the hill, the airship and twice the hall, each with the edges that the path touches lit in ice blue." src="assets/study-contacts-dark.webp" width="100%">

On the map the dashed line is the first path that RRT-Connect finds with the same seed, or your own path before it was
pulled tight. With `--json` it is `first`, and its cost `first_cost`.

**Bends, seen along the edge** draws the law. Every contact has a circle, with the obstacle below and at rest. The path
comes from the left and leaves to the right, and both ends lie on the circle, which is the first condition. The dashed
line is the way straight on, and the arrow from there to the path is the change of velocity. It points into the
obstacle.

<img alt="Thirteen circles, one for each contact. In each the obstacle fills the lower part, gray if it stands still and blue if it moves. A golden path comes from the left to the middle and leaves to the right, a dashed line goes straight on, and an orange arrow from its end to the path is the change of velocity." src="assets/study-bends-dark.webp" width="100%">

On a map with height **Unfolded** shows the same contacts in another way. The half-plane of the way on is turned about
the edge into that of the way before it. A path that keeps both conditions is one straight line there, and that is why
the best place of a contact has a closed form.

On the page a press on a row goes to the contact on the map and shows its edge. The arrows over the map go from one
contact to the next, on the page **Plan** as well.

## Rules of improvement

Many seeds give many first paths. Each is improved by three rules, and the question is how much of the detour is left:

- **Random shortcuts** join two random points of the path by a straight line if it is free, 4000 times for each path.
- **Contraction** cuts every corner off as far as the obstacles in its plane allow, once.
- **Contact rewiring** pulls the path tight.

```console
$ rrtisan study rules low-altitude-traffic --margin 0 --samples 60000 --runs 783
783 first paths of rrt-connect, best 456.430510

rule              25% over best  median     75%  % within 1%  % within 2%
first path                76.70  107.20  142.71          0.0          0.0
random shortcuts           6.43   10.66   16.06          0.0          0.1
contraction                7.72   12.82   19.42          0.0          0.4
contact rewiring           1.68    2.96    4.13          8.0         40.1
[…]
```

<img alt="Four hills, one under the other, over how far the paths are above the best one, in percent: first paths near 100, random shortcuts and contraction near 10, and contact rewiring in gold with two peaks between 1 and 5, since many of its paths end in the same order. A ring marks each median." src="assets/study-rules-dark.webp" width="100%">

What contact rewiring leaves is no matter of polish any more. Such a path is the best one for the order in which it
touches the edges, and the rest is the price of that order. The table below it on the page lists the orders in which the
paths end, how many runs led to each, and what they cost. The planner pays that price down by trying many orders.

`--tries` changes the number of shortcuts, and `-p` the planner that makes the first paths.

## Size of the proof

[The proof](apex-rrt-star.md#the-proof) goes through all orders in which a path could touch the edges, and closes those
that cannot be better. This experiment starts with one obstacle, adds those that the best path touches one by one, and
counts the problems that had to be solved.

```console
$ rrtisan study search low-altitude-traffic --margin 0 --samples 60000 --most 200000 --bare
obstacles                                            edges  longest  problems  without_rule  contacts        cost
tower                                                    8        1        18            10         2  430.828530
tower, hall                                             16        3       150            71         4  448.300202
tower, hall, hill                                       36       10      1846         12700         6  451.062217
tower, hall, hill, ship                                 56       13      7389      > 209172         7  453.120136
tower, hall, hill, ship, uav2                           68       13     16191      > 224004         8  453.302352
[…]
```

- `longest` is the longest order that was still open.
- `without_rule` is the count without the rule about neighbors: a contact has to be a corner of the obstacle as seen
  from the one before it and from the one after it. For few edges the rule costs more than it saves. From three
  obstacles on it saves work, and from four on it decides whether the proof ends.
- A `>` says that the search was given up there. `--most` sets how far it may go.
- `--only tower,hall` asks for one set of your own, and can be given several times.

The chart shows how many orders stay open at each length, with the rule and without it. Here it is for the first five
obstacles:

<img alt="Columns for the lengths 1 to 13: up to 500 orders are open, and the column of length 8, which the best path has, is gold. An orange line for the search without the rule rises to a hundred times as many at length 4, where the search was given up, and a dashed line for all orders that fit into the time rises faster still." src="assets/study-search-dark.webp" width="100%">


## Cost of a contact

The place of one contact on its edge and its time are the only two numbers that can change while the rest of the path
stays. The chart shows how much more each choice costs than the best one, as a map with lines of equal height.

```bash
rrtisan study action low-altitude-traffic --margin 0 --samples 60000 --contact 9
```

<img alt="The cost over the place on the edge and the time as a map with level lines: ellipses around one lowest place, which is marked in gold. A line leads there from the place after contraction." src="assets/study-action-dark.webp" width="100%">

It is always one valley without a second one, since the cost is convex in both. The mark shows where the contact lies
after contraction, and the point where rewiring takes it. Without `--contact` it is the contact at which the velocity
turns most.

## Change of course

One obstacle changes its velocity by `--by` at the time `--from`. The contacts on it move with it, and so do their
neighbors. Farther away the contacts move less and less.

```console
$ rrtisan study change low-altitude-traffic --margin 0 --samples 60000
uav3 at contact 7 changes by (0.053, 0.369, -0.491) from 2.390 on: the best path costs 2.2934 less than the old contacts, at 458.191680

obstacle  contact   moved    bound
[…]
tower           6  1.0796  33.5783
uav3            7  0.6459  31.6860
uav8            8  1.0182  30.5540
ship            9  0.5426  25.0000
uav9           10  0.4990  20.4555
[…]
contacts_rewired  % recovered
               1          0.1
               3         84.4
               5         92.3
               7         95.0
[…]
```

<img alt="Left: how far each of the thirteen contacts moves, as stems on a scale of powers of ten, highest around the changed one and lower to both sides, below a dashed line for the bound. A golden area marks the part that is rewired. Right: the share of the gain by how many contacts are rewired, as columns that reach 100 percent." src="assets/study-change-dark.webp" width="100%">

- `moved` is how far each contact moves, and `bound` what the theory allows at most. Both fall off to the two sides.
- `% recovered` is what rewiring only the contacts around the changed one brings, compared with rewiring all of them.
  Seven of the thirteen bring 95.0 % here.

That is why [replanning](apex-rrt-star.md#replanning) rewires a part of the path and leaves the rest. If the change is
so large that the path has to take another order, the command says so.

## Random samples

What if a contact is not computed but taken from random points, the best one of all that were drawn? That is what a
planner does that only connects samples.

```console
$ rrtisan study samples low-altitude-traffic --margin 0 --samples 60000 --contact 9 --most 1000000
contact 9 of 13, on ship; the loss should fall with the power -0.333

 points     25%  median     75%
    100  0.7785  1.0327  1.4036
    300  0.5437  0.7187  0.9311
   1000  0.3298  0.4854  0.6191
   3000  0.2337  0.3226  0.3971
  10000  0.1711  0.2227  0.2720
  30000  0.0979  0.1426  0.1892
 100000  0.0691  0.0894  0.1104
 300000  0.0486  0.0659  0.0817
1000000  0.0337  0.0462  0.0574
```

<img alt="The loss over the number of random points, both in powers of ten: nine medians with their quarters fall along a dashed line of slope minus one third." src="assets/study-samples-dark.webp" width="100%">

To halve the loss at one contact, eight times as many samples are needed. A contact that is computed loses nothing. The
chart has the line of that power beside the measured one.

## Steps of time

Planners with a fixed time step let the path bend only at the times of a grid. Here the contacts move to the times of
such a grid, to those that cost the least together, and then to the best places for these times.

```console
$ rrtisan study steps low-altitude-traffic --margin 0 --samples 60000
cost 456.430510 with 13 contacts; the loss should stay below 705.4 times the square of the step

steps     loss    bound
   24  14.6827  78.3759
[…]
  791   0.0200   0.0722
```

<img alt="The loss over the number of steps, both in powers of ten: a cloud of points falls from 15 at 24 steps to below 0.01 at 1000, always under the dashed line of the bound." src="assets/study-steps-dark.webp" width="100%">

The loss falls with the square of the step, so a grid is good when it is fine. Its price is the number of unknowns: a
hundred steps have three hundred coordinates, and the thirteen contacts have twenty-six.

## How a path is woven

[Weaving](apex-rrt-star.md#the-planner-around-it) puts a path together from contacts alone: it takes one way around the
first obstacle in the path, then looks at the next one. This experiment goes on with that until it has the best path of
the search, and keeps every path that was better than all before it. For each of them it tells which ways there were
around every obstacle, what the [small network](apex-rrt-star.md#which-way-first) thought of them, and which one led to
the path.

```console
$ rrtisan study ways low-altitude-traffic --margin 0 --samples 60000
cost 456.430510 after 5 tries and 45 drafts; of 25 choices the cheapest way was the right one 13 times, and that of the network 19 times

try  drafts  woven    choices  cheapest  network        cost  % over best
  2      15  whole         14         8       11  462.405461        1.309
  3      22  stretch        2         0        1  461.003194        1.002
  4      26  stretch        2         1        2  456.545639        0.025
  5      45  stretch        7         4        5  456.430510        0.000
```

<img alt="Left: the cost over the tries, a staircase that falls from 1.3 percent over the best to zero at the fifth try. Right: the chance that the network gives to every way at each choice, with the way that led to the path in gold." src="assets/study-ways-dark.webp" width="100%">

The second try is 1.3 % over the best path after fifteen drafts, and three stretches that are woven anew take
the rest away. `cheapest` and `network` count how often the way that costs least so far, or the one that the network
finds most likely, was the right one. A choice with one way only does not count.

Neither rule is the better one everywhere. Here the network is right more often, and on the eight lanes, also with a margin of 0,
in all of 13 choices, the cheapest way in five. In the forest among drones, `forest-moving`, the cheapest way is right in 79 of
98 choices and the network in 52. That is why the planner asks the network in half of its tries.

On the page, a press on a path of the table opens its choices, and a press on a choice shows the draft and all its ways
on the map.
