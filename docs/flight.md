# Flight

A planned path is a line with corners. A vehicle has mass, so it cannot turn at a point, and the wind pushes it. rrtisan
flies every path with a simulated quadrotor to show what is left of it.

- [From a path to a flight](#from-a-path-to-a-flight)
- [The vehicle](#the-vehicle)
- [The wind](#the-wind)
- [Collisions](#collisions)
- [Flat maps](#flat-maps)
- [What is measured](#what-is-measured)
- [Replanning](#replanning)
- [Limits](#limits)

## From a path to a flight

Every corner becomes an arc of constant acceleration. The rotors carry the weight and overcome the drag as well, so an
arc is as strong as what they have left for that direction at that speed. The arcs are blurred over a short time so that
the acceleration has no jumps. An arc cuts its corner, toward the obstacle that the path bends around, so the corner is
first moved out by half of that. The vehicle then follows this plan.

On maps with moving obstacles the times are those of the path. On others the plan goes as fast as the top speed and
the rotors allow, slower into a climb than along the ground, and the flight starts and ends at rest.

A path that was planned [with arcs](turns.md) has them already, as wide as the vehicle needs. They are flown as they are,
and only blurred like the others. The vehicle then passes the obstacles [at a greater distance](turns.md#what-it-brings-in-flight).

Paths are flown as their planner made them. `--post` improves them first. [`rrtisan path MAP FILE
--fly`](commands.md#path) flies one from a file.

## The vehicle

The equations are those of [RotorPy](https://github.com/spencerfolk/rotorpy) ([Folk, Paulos and Kumar
2023](https://arxiv.org/abs/2306.04485)), and the numbers those of the AscTec Hummingbird, a quadrotor of 0.5 kg:

- Four rotors that follow their command with a delay of 25 ms.
- Drag of the rotors, which grows with speed, and of the frame, which grows with its square, each across and along the
  axis of the vehicle.
- The power that the rotor discs need for their thrust by momentum theory, at a figure of merit of 0.6, summed to the
  energy of the flight. A climb and the drag at speed cost more than hovering, air from the side makes it cheaper, and a
  descent gives nothing back.

The controller is the geometric tracking controller of [Lee, Leok and McClamroch
(2010)](https://doi.org/10.1109/CDC.2010.5717652), with an integral term against a steady push such as wind, up to what
the vehicle can accelerate. If the rotors cannot give everything it asks for, yaw gives way first and then lift.

The vehicle of the map can have another size. It is then the same aircraft at another scale by the rule of Froude:
lengths grow by the factor, masses by its third power, times by its root, and accelerations stay. A large vehicle is
slower to answer, as real ones are. The greatest thrust is what the acceleration of the map needs beside the weight, and
half as much again. Near its top speed most of that goes into the drag, and little is left for a climb.

One step of the simulation takes 2 ms. A flight can last 4000 s; a longer one is refused.

## The wind

The mean wind is given for a height of ten meters and grows with the height to the power of 1/7, as over open ground.
The gusts follow the model of Dryden for low heights (MIL-F-8785C): their strength is a share of the wind at 20 feet,
which falls with the height, and they change over lengths that grow with it. `gusts` scales their strength.

The speed can be from 0 to 1000 and the strength of the gusts from 0 to 100. A flight begins as if the vehicle had
hovered in this wind for a while: it leans against the mean wind already.

Gusts have a seed of their own. The same seed gives the same gusts to every planner.

## Collisions

[Rapier](https://rapier.rs) moves the bodies and finds their contacts. The vehicle is a flat drum that just fits into
the ball that the planners keep free. A contact pushes it off, and one with more than 0.7 m/s at the size of the
Hummingbird breaks a rotor. A broken vehicle falls, and what is measured of the flight ends at the impact.

The ground is the lower face of the area. No path leads closer to it than the radius and the margin, unless the start or
the goal is lower.

## Flat maps

On a 2D map the vehicle keeps its height and pushes itself in the plane with a delay of 60 ms. The units of such a map
need not be meters, so its drag is a share of what the vehicle can do: a quarter of its acceleration at top speed. There
is no tilt and no energy.

A vehicle with neither radius nor margin is a point whose path lies on the walls themselves. It does not collide.

## What is measured

| Value | Meaning |
| :--- | :--- |
| Closest to an obstacle | Least distance between the ball of the vehicle and the drawn shapes. Below zero the ball has cut into one; whether the vehicle itself touched is told by the contacts. |
| Farthest off the path | On maps with moving obstacles from its place at the same time, on others from the line. |
| Greatest tilt | Of the axis of the vehicle against the vertical. |
| Energy of the rotors | Joules, from the start to the end. |
| Jerk | Integral of the squared change of the acceleration, a common measure for smoothness. |
| Arrived | Not broken, and at the end within the radius and the margin of the goal. |

The page **Flight**, tab **Wind**, and `rrtisan wind` fly many paths in stronger and stronger wind, each with another
path, direction and gusts, and count those that arrive:

```console
$ rrtisan wind city -r 20
flights that arrive, of 20
wind                        margin   paths      0      2      4      6      8     10     12
ApexRRT*                       0.8       3     20     20     20     20     19     13      9
Quick-RRT*-Connect             0.8      20      3      4      4      4      3      2      2
RRT-Connect                    0.8      20      0      0      0      0      0      0      0
```

<img alt="The page Flight, tab Wind: the share of flights that arrive for five planners over the speed of the wind, and on the map of the city the places where the others crashed." src="assets/screen-wind-dark.webp" width="100%">

Every planner uses all its samples here. `paths` counts how many different paths the seeds gave: a planner that always
finds the best one flies the same path in each of the winds.

The corners decide this. In this city a path that turns sharply at speed between two buildings asks for more
than the vehicle has, in still air already. A taut path has few corners and gentle ones. On open flat maps it can be the
other way round: a taut path runs along the obstacles, and one with detours has more room for the wind.

`--margins` compares distances that planners keep from the obstacles beyond the radius. More room helps a little
in strong wind:

```console
$ rrtisan wind city -r 20 -p apex-rrt-star --margins 0.8,1.2,1.6
flights that arrive, of 20
wind                        margin   paths      0      2      4      6      8     10     12
ApexRRT*                       0.8       3     20     20     20     20     19     13      9
ApexRRT*                       1.2       1     20     20     20     20     20     15      9
ApexRRT*                       1.6       2     20     20     20     20     20     16     10
```

## Replanning

On the tab **Replanning** and with `rrtisan fly`, some of the moving obstacles change their velocity at every cycle.
The vehicle learns the new velocities and plans the rest of its way from where it is, for the same time of arrival. All
planners get the same changes.

| Way | On the page | What it does |
| :--- | :--- | :--- |
| `apex-rrt-star` | Interval Rewiring | Keeps its paths from cycle to cycle, rewires what a change has reached, and begins the next search with them. |
| `apex-rrt-star:again` | ApexRRT\* | Plans from nothing at every cycle, as all other planners but RRTX do. |
| `apex-rrt-star:once` | Without replanning | Flies the first path to the end. |
| `rrtx` | RRTX | Keeps its graph from cycle to cycle and repairs it where a change has reached it. |

All others take `:again` and `:once` too. With a limit of time, `--time-ms`, every cycle has that much, and what is kept
from the last one takes no more than half of it.

<img alt="A flight among obstacles that change their course: the way that was flown in gold, the plan of the cycle that is shown, and at the right the flights of each planner with their costs over that in hindsight." src="assets/screen-flight-dark.webp" width="100%">

**In hindsight** is the cost of the best path with all changes known from the beginning: the least of six searches by
ApexRRT\* and of the flight itself. The cost of a flight is compared with that. It can lie a little below, when
an obstacle turned toward the vehicle and left it less room than the margin, which no path in hindsight takes. Here the
vehicle is a point that can change its velocity at once; its mass comes in when the finished way is flown.

Sixty flights on each of three maps, with the medians of the cost over that in hindsight and the flights that arrive:

| | City crossing | Low-altitude traffic | Eight lanes |
| :--- | ---: | ---: | ---: |
| Interval Rewiring (`apex-rrt-star`) | 0.00 %, 60 of 60 | 0.62 %, 60 of 60 | 0.69 %, 60 of 60 |
| ApexRRT\* (`apex-rrt-star:again`) | 0.00 %, 60 of 60 | 1.14 %, 60 of 60 | 2.13 %, 60 of 60 |
| Without replanning (`apex-rrt-star:once`) | 0.00 %, 60 of 60 | 1.07 %, 47 of 60 | 5.15 %, 3 of 60 |
| RRT-Connect | 53.79 %, 60 of 60 | 140.44 %, 60 of 60 | 87.08 %, 60 of 60 |

```bash
rrtisan fly lanes -r 60 --samples 3000 -p apex-rrt-star,apex-rrt-star:again,apex-rrt-star:once,rrt-connect
```

In the city the best way bends at buildings only, so no change reaches it. Every cycle ends with the first path here, so
ApexRRT\* needs less than a millisecond for it, with its old paths and without them. `--all-samples` or a limit of time
lets it go on.

## Limits

- The air knows no buildings: no gusts around corners, no lee, no ground effect.
- The vehicle knows its place, speed and attitude exactly. There are no sensors and no estimator.
- The battery has no limit, and the rotors do not disturb each other.
