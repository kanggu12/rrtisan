# The first hour

The pages one after the other, and what to try on each. `rrtisan` opens them in the browser, and so does
[the demo](https://kanggu12.github.io/rrtisan/).

- [Plan](#plan)
- [Map](#map)
- [Compare](#compare)
- [Flight](#flight)
- [Keys](#keys)

## Plan

The first start opens **City crossing**: 34 buildings, 14 aircraft between them, and a path from the start at the left to
the goal at the right.

1. Choose a planner, such as RRT\*, and press **Plan**. The bar below plays the search: every sample, every branch, and
   the best path so far. **Search** plays how the planner searched, **Time** how the vehicle moves among the obstacles.
2. The panel at the right has the cost, how far it is above the bound, and the check of the path. **Charts** shows the
   cost during the search, the distance to the obstacles, the height, the speed and the turns along the way. Press into
   a chart to go to that moment.
3. Choose Contact Rewiring and plan again. Both runs stay in the list below, and a press on one shows it.
4. Press the camera in the bar to follow the vehicle, and the wind beside it to fly the path in wind.

Every setting left empty is chosen from the map, and the chosen value stands in gray. Point at a name to read what the
setting does. With more than one **run**, the seeds follow each other, all paths are drawn, and the best is gold.

**Colors.** Gold is the path. Blue is what moves. Ice blue is what you have chosen, and the search radius. The white ring
is where the vehicle is.

**Radii.** The button beside the layers shows the search radius, the step length, the room that the vehicle needs along
the path, and the region in which a better path can still be.

## Map

**Maps** at the top has the examples, new and random maps, and opens and saves files. A file or a picture can also be
dropped onto the page.

1. Draw an obstacle with **Polygon**, **Rectangle** or **Regular polygon**. In space it stands on the ground, and a
   second movement gives its height.
2. Drag it, turn it at the round handle, or type its numbers at the right. Double click it to move single corners.
3. Give it a **Motion**: straight, or waypoints with their times. **Obstacles move** at the left sets the time from start
   to goal.
4. With **Plan while editing** the path follows every change.

Several obstacles can be joined into one or cut out of each other. Lines snap to round numbers and to other obstacles;
Alt switches that off for a moment.

At the left is also the vehicle: its radius, the margin it keeps, its top speed and its acceleration.

## Compare

**Statistics** runs every chosen planner with many seeds. Each run is a mark in the row of its planner, so one sees the
spread as well as the median. Below are what a better path costs in time, how the cost falls over the search, how likely
a planner is to have a path by then, and who beats whom. Press on a run to see it on the map. **Save** has the runs and
the tables for a paper. [Measuring](measuring.md) explains the numbers.

**Race** runs every planner once and plays them side by side, at the same time of the clock or after the same number of
samples.

## Flight

**Planning again** flies a map whose obstacles change their course, with a new plan at every cycle. **Wind** flies the
paths of several planners in stronger and stronger wind and marks where they crashed. [Flight](flight.md) has what is
behind both.

## Keys

The question mark at the top right shows them on the page.

| Everywhere   |                           |
| :----------- | :------------------------ |
| Enter        | Plan                      |
| Space        | Play or pause             |
| Ctrl O       | Open a map or a picture   |
| Ctrl S       | Save the map              |
| Wheel        | Closer or farther         |
| Right button | Move the view, or turn it |

| Map: tools |                                                |
| :--------- | :--------------------------------------------- |
| 1          | Select and move                                |
| 2, 3, 4    | Polygon, rectangle, regular polygon or ellipse |
| 5, 6       | Place the start, the goal                      |
| Alt        | Do not snap                                    |
| Shift      | Straight, square, or one more                  |

| Map: what is chosen |                      |
| :------------------ | :------------------- |
| W A S D             | Move                 |
| Q E                 | Turn                 |
| Z X                 | Narrower or wider    |
| F R                 | Lower or higher      |
| N M                 | Smaller or larger    |
| Shift with these    | Twenty steps at once |
| Ctrl D              | Duplicate            |
| Delete              | Remove               |
| Double click        | Move single corners  |
| Ctrl Z              | Undo                 |
