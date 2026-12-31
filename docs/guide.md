# The first hour

The pages one after the other, and what to try on each. `rrtisan` opens them in the browser.

- [Your first path](#your-first-path)
- [Around the pages](#around-the-pages)
- [Plan](#plan)
- [Map](#map)
- [Compare](#compare)
- [Flight](#flight)
- [Study](#study)
- [Figures for a paper](#figures-for-a-paper)
- [Words](#words)
- [Keys](#keys)

## Your first path

The first start opens **City crossing**: 34 buildings, 14 aircraft between them, a start at the left and a goal at the
right. The vehicle has 12 seconds to cross it.

1. Press **Plan**. ApexRRT\* is chosen, and a few milliseconds later the panel at the right shows its result:

   | It says | That means |
   | :--- | :--- |
   | **2,669.96** action | The cost, which is the price of the path. Where something moves it is the action, which grows with the speed and so punishes haste and detours. Less is better. |
   | **Above the bound** 7.6 % | No path at all can cost less than the bound, which is the straight way without obstacles. The path is at most this far from the best one. |
   | **Clearance** 0.8 m | The margin of the map: the path touches the grown bodies where it bends, and keeps exactly the distance that was asked for. |
   | **Checked against the drawn shapes** | A second measurement by other code finds the path free as well. |

2. Press play in the bar below. **Search** shows how the path was found, and **Time** flies it among the aircraft.
3. Choose **RRT\*** at the left and press **Plan** again. With the same 5000 samples its path costs 3,198.3, and it
   stays away from the obstacles where the shorter one touches their margin.
4. Press the wind in the bar. A vehicle with mass now follows the path in a wind, and you see where it is blown off.

Which planner is better after one run is chance. **Compare** plans with thirty seeds and shows the spread.

## Around the pages

| Page | The question it answers |
| :--- | :--- |
| **Plan** | How does this planner find its path, and what is the path worth? |
| **Map** | What does the world look like? |
| **Compare** | Which planner is better here, and by how much? |
| **Flight** | What is left of the path when obstacles change their course, or in wind? |
| **Study** | Why is the path as good as it is, and what do other methods lose? |

The map fills the window, and the panes lie over it. At its upper right are the tools for the view: layers, radii, from
above or in perspective, the whole map, closer and farther, and a picture of what is seen. The arrow beside **3D** has
the straight views of a map with height, from the front and from the side, in which heights are read off the scale.

**Colors.** Gold is the path. Blue is what moves. Ice blue is what you have chosen, the search radius, and in
the charts what was measured. The white ring is where the vehicle is.

**Units.** Lengths are in meters on maps in space. A flat map may stand for anything, so its lengths have no unit.

**A narrow window** shows the parts of a page one at a time, with a switch at the top. One of middle width keeps the
settings and turns between **Result** and **Map**.

**English and Korean** are changed at the top right, and so is the theme. Both follow the browser until then.

## Plan

1. Choose a planner, such as RRT\*, and press **Plan**. The bar below plays the search: every sample, every branch, and
   the best path so far. **Search** plays how the planner searched, **Time** how the vehicle moves among the obstacles.
   On a map where nothing moves the second one is called **Flight**.
2. The panel at the right has the cost, how far it is above the bound, and the check of the path. **Charts** shows the
   cost during the search, the distance to the obstacles, the height, the speed and the turns along the way. Press into
   a chart to go to that moment. Below the list of runs stand the settings of the one that is shown, and the button at
   the top copies all of it as text.
3. Choose ApexRRT\* and plan again. Both runs stay in the list below, and a press on one shows it.
   With **In arcs** under **How the vehicle turns** it plans for a vehicle that [needs room to turn](turns.md).
4. Choose **Time** in the bar. The video camera there follows the vehicle, and the wind beside it flies the path in
   wind.

| In the bar | |
| :--- | :--- |
| **−1**, **+1**, **+10**, **+100** | That many steps, back or on |
| The arrow beside them | A step of your own, and how long the whole search takes to play |
| **Next path**, **Next rewiring**, **Next new beginning** | To the next step in which that happens |
| **0.25×**, **1×**, **4×** | How fast the time goes |

### Step by step

Every planner can be gone through one step at a time, forward and back: with **−1** and **+1**, or with the keys `,` and
`.` while the search stands still. A step is one sample and what the planner does with it. Over the bar stands what
happened in it:

| It says | That means |
| :--- | :--- |
| **Attempt** | How many times the planner has begun anew, such as at the restarts of ApexRRT\* |
| **Sample** | Which one it is, and where on the map |
| **Lines tested**, **Lines blocked** | How many lines were checked in this step, and how many of them something blocks |
| **New branches**, **Rewired**, **Removed** | What changed in the tree |
| **Candidate**, **Pulled tight** | The cost of a path that was found, or of one while it is being pulled tight |
| **Best path** | The cost of the best path so far |

To compare two planners by their steps, plan with both and press on their runs in the list. `rrtisan run --steps` prints
the steps [as a table](commands.md#run).

### A limit of time

**The search ends** after a number of samples, or after a time. With samples the run is recorded and can be played, and it
is the same on every machine. With a time ApexRRT\* shows what it can do:

<img alt="The page Plan with a flat map of 2500 small obstacles and a golden path through the gaps between them. At the left the search ends after a time of 100 milliseconds, and the switch for the graphics card is on. At the right the first path came after 6.9 milliseconds, there were 16 searches at once and the graphics card, and 36 million collision checks." src="assets/screen-cores-dark.webp" width="100%">

It searches on every core at once, and on large maps makes graphs on [an NVIDIA graphics
card](apex-rrt-star.md#on-a-graphics-card), if there is one. **Searches at once** says how many there were. There is no
record of so many, so only the path and its flight are there to be seen. On the page **Map** the path that follows every
change keeps to the same time.

### More on this page

**Settings.** One that is left empty is chosen from the map, and the chosen value stands in gray. Point at a name to
read what the setting does. While something is typed that a field cannot take, it says what it can.

**Several runs.** With more than one **run**, each takes the next seed. All paths are drawn, and the best is gold. The
panel then has the least, the average and the greatest cost, number of samples and time, and the charts show how the
costs of the runs are spread.

**Layers** has the tree, the samples, the collision checks and, for the planner Visibility graph, all lines of sight
between the corners, on maps with up to 2,000 of them. **Scales and readings** are the rulers along the map, on which
the place of the pointer is marked when the map is seen from above, the names and places of the start and the goal, the
size of the map, and the speed and the height at the vehicle while it moves. They are not in saved pictures. **Cut at**
takes everything off a map in space that is above a height: the halls under a roof lie open, and from above one has the
floor plan of that height. On the page **Map** the bodies under a roof can be pressed then. Saved pictures have the cut
too.

**Radii** shows the search radius, the step length, the room that the vehicle needs along the path, and the region
in which [a better path can still be](apex-rrt-star.md#where-a-better-path-can-be).

**Contacts.** Over the map stands how often a tight path touches something. The arrows go from one contact to the next,
the map moves close to it, and the edge that the path touches there is lit. **Contacts of a tight path** in the layers
hides the marks.

**After a flight that touches something** the panel offers to plan again with as much more margin as was missing.

## Map

**Maps** at the top has the examples, new and random maps, and opens and saves files. [The maps of two
papers](maps.md#maps-of-two-papers) are among them, each flat and in 3D. A file or a picture can also be dropped onto
the page. A map that is not saved is still there after the page was loaded again, and before you leave it for another
one the page offers to save it.

1. Draw an obstacle with **Polygon**, **Rectangle** or **Regular polygon**. In space it stands on
   the ground and is as high as **Height** beside the tools says; the arrow above it changes that.
2. Drag it, turn it at the round handle, or type its numbers at the right. Double click it to move single corners.
3. Give it a **Motion**: straight, or waypoints with their times. **Obstacles move** at the left sets the time from
   start to goal. Switched off, all of them stand still; switched on again, they have their ways back.
4. With **Plan while editing** the path follows every change.

| To | Do this |
| :--- | :--- |
| add a corner | Drag the dot between two of them. |
| take one away | Press it with Alt held. |
| lift a body | Drag the handle over it, or type **Lower end** and **Upper end**. |
| join obstacles | Choose several, then **Join into one**. The new one reaches from the lowest end to the highest. |
| join all that touch | Choose one of them, then press Ctrl J. In space their heights have to meet as well. |
| draw freely | A polygon may cross itself: it is put in as the plain shapes that it encloses, with their holes. |
| put one flush against the edge | Hold Alt and press W, A, S or D for the upper, left, lower or right edge of the map. |
| take obstacles to another map | Ctrl C or Ctrl X, open the other map, Ctrl V. |
| cut one out of others | Choose it last, then cut. On a map with height what lies under and over it stays: a wall gets a window. |
| see what the map asks for | **Blocked** and **Free line of sight** at the left, as in [the table of the examples](maps.md#the-examples). |

Lines snap to the raster on the ground and to other obstacles; Alt switches that off for a moment, and the magnet for
good. Closer, the raster gets finer. Beside the tools stands where on the map the pointer is.

At the left is also the vehicle: its radius, the margin it keeps, its top speed and its acceleration. The start and the
goal are moved with the mouse or by their numbers, in space with their height.

## Compare

**Statistics** runs every chosen planner with many seeds, with the settings from the page **Plan**. Each run is a mark
in the row of its planner, under a hill that is high where many runs lie. A ring is the median, and a bar the middle half.

| Below | |
| :--- | :--- |
| Cost against planning time | What a better path costs, in time or in collision checks |
| Cost over time | How it falls, by time or by samples |
| Share of runs with a path | How likely a planner is to have one after a given time |
| Who beats whom | On how many of the same seeds one is better than the other |

- Press on a run to see it on the map. A trial that was stopped keeps what is done and says how much that is.
- **Keep** leaves the rows where they are, beside the next comparison on the same map. Change a setting on the page
  **Plan** in between, and a planner stands there with both, each row under what it was set to.
- **Median** and **Average** stand over the rows. Where some runs found no path, the cost is that of the solved ones,
  and the head says so.
- Beyond six planners the lines differ by their style as well as by their color, and the last table numbers them.
- **Save** has all runs as CSV or JSON, a log for Planner Arena, and the table for LaTeX or Markdown. The button at a
  chart copies or saves [the chart as a picture](#figures-for-a-paper).
- `rrtisan bench` writes the same files and tables. It also takes [several maps](commands.md#several-maps) at once, and
  [one planner with several settings](commands.md#one-planner-with-several-settings).

[Measuring](measuring.md) explains the numbers.

**Race** runs every planner once and plays them side by side, at the same moment or after the same number of
samples. A press on one opens its run on the page **Plan**.

<img alt="A race in the forest: five planners side by side at the same moment, each with its tree and its best path so far, and in the sixth field their costs over time." src="assets/screen-race-dark.webp" width="100%">

## Flight

**Replanning** flies a map whose obstacles change their course, with a new plan at every cycle. Press on a flight to see
it on the map, and go through its cycles in the bar.

**Wind** flies the paths of several planners in stronger and stronger wind and marks where they crashed. Press on a
speed in the first chart to see how the flights in it ended.

[Flight](flight.md) explains both.

## Study

Eight experiments on the map that is open. They take apart how a path becomes tight and compare it with what other
methods do.

1. Choose one at the left, such as **Contacts**, and press **Run**. The settings are those of the page **Plan**.
2. The charts at the right show the result, and the map the path that it is about. Point at a chart for its numbers.
3. Press on a row of a table or on a mark in a chart to see that contact, order or path on the map.

Four of them need obstacles that move, and are gray on other maps. The button at a chart copies or saves it as [a
picture](#figures-for-a-paper), and **Save** has the numbers as CSV or JSON. [Studies](studies.md) explains all eight,
and `rrtisan study` prints the same.

## Figures for a paper

Every chart has a button at its right, and the map has one in its bar:

| In its menu | What you get |
| :--- | :--- |
| **Copy as a picture** | The chart on the clipboard, to paste into a document or a mail. |
| **Save as PNG** | A picture with 300 dots per inch. Of the map it is one with 3840 pixels in width. |
| **Save as SVG** | A drawing, whose letters and lines stay sharp at any size. |
| **Put into a figure** | The chart as one panel of a figure, beside those that are in it already. |

A chart that is saved alone has the colors of the pages: dark when they are dark, and on white when they are light.

<img alt="The window Figure over the page Study: a white sheet with four charts, called (a) to (d). At the right stand its width on paper, the size of the letters, its colors, the font, and how many charts are side by side." src="assets/screen-figure-dark.webp" width="100%">

**Figure** is a sheet of paper with these panels. Go on to another chart, on another page or map too, and put it there
as well.

- The sheet is as wide as one column (85 mm) or a full page (175 mm), or what you write there. The letters have the size
  of the text around the figure, and all charts get the same ones.
- The figure is **On white** as a journal prints it, whatever the pages look like, or **Dark** for slides and web pages.
  Charts and pictures of the map change together. **Serif** gives it the letters of most journals.
- **Side by side** says how many panels a row has. Press on a panel to give it another title, more columns, another
  height or another place, or to take it out.
- Panels are called (a), (b), (c). Every chart has its key over it. With **Names at the curves** the names stand beside the
  curves instead, where there is room.
- PDF and SVG are drawings in the true size, ready for LaTeX and Word. **PDF** opens the print window of the browser
  with a page as large as the figure; choose to save it there. PNG has the number of dots that you set.

A picture of the map can be a panel too. It shows the view that you see, without the panes. In a race
there is one for each planner. **Picture with close-ups** under **Contacts** on the page **Study** makes five: the whole
path with its contacts by number, and the four at which it turns most, each at the moment when it touches.

## Words

| Word | What it means here |
| :--- | :--- |
| Seed | The number that the chance of a run comes from. The same seed gives the same run. |
| Cost | The length of the path where nothing moves, and the action where something does. |
| Action | Half the squared speed, summed over the time. For equal times a shorter and more even path has less of it. |
| Bound | What no path can cost less than. |
| Clearance | The distance between the vehicle and the nearest obstacle. |
| Radius, margin | The size of the vehicle, and the room that it keeps beyond that. |
| Taut | Pulled tight like a string: no small change makes the path shorter. |
| Hindsight | The best path that somebody could have flown who had known all changes in advance. |
| Effort | Samples, nodes and collision checks: the work of a search, the same on every machine. |

## Keys

The question mark at the top right shows them on the page. On macOS, Cmd works like Ctrl.

| Everywhere | |
| :--- | :--- |
| Ctrl O | Open a map, a picture or a path |
| Ctrl S | Save the map |
| Space | Play or pause |
| , and . | One step of a search back, one step on |
| Enter | Plan, on the page **Plan** |
| Left button | Turn a view in perspective |
| Right button | Move the view |
| ↑ ↓ ← → | Turn the view, or move it if it is seen from above |
| Wheel, + and - | Closer or farther, toward what is under the pointer |
| 0 | The whole map |

| Map: tools | |
| :--- | :--- |
| 1 | Select and move |
| 2, 3, 4 | Polygon, rectangle, regular polygon or ellipse |
| 5, 6 | Place the start, the goal |
| Right button | Turn a view in perspective; with Shift, move it |
| Alt | Do not snap |
| Shift | Right angles and equal sides |
| Enter | Finish a polygon |
| Backspace | Take back its last corner |
| Ctrl Z, Ctrl Y | Undo, redo |

| Map: what is chosen | |
| :--- | :--- |
| Shift and a click | Choose one more |
| W A S D | Move |
| Q E | Turn |
| Z X | Less or more width |
| F R | Less or more depth |
| N M | Smaller or larger |
| Shift with these | Twenty steps at once |
| Ctrl D | Duplicate |
| Delete | Remove |
| Double click | Move single corners |
| Alt and a click | Remove a corner |
| Ctrl A | Choose all |
| Escape | Cancel, or choose nothing |
