# Flight

A planned path is a line with corners. A vehicle has mass, so it cannot turn at a point, and the wind pushes it. rrtisan
flies every path with a simulated quadrotor to show what is left of it.

- [From a path to a flight](#from-a-path-to-a-flight)
- [The vehicle](#the-vehicle)
- [The wind](#the-wind)
- [Collisions](#collisions)
- [Flat maps](#flat-maps)
- [What is measured](#what-is-measured)
- [Planning again](#planning-again)
- [Limits](#limits)

## From a path to a flight

Every corner becomes an arc of constant acceleration, as strong as the vehicle allows. The arcs are blurred over a short
time so that the acceleration has no jumps. An arc cuts its corner, toward the obstacle that the path bends around, so
the corner is first moved out by half of that. The vehicle then follows this plan.

On maps with moving obstacles the times are those of the path. On others they follow from the top speed and the
acceleration of the vehicle, and the flight starts and ends at rest.

Paths are flown as their planner made them. `--post` improves them first.

## The vehicle

The equations are those of [RotorPy](https://github.com/spencerfolk/rotorpy) (Folk, Paulos and Kumar 2023), and the
numbers those of the AscTec Hummingbird, a quadrotor of 0.5 kg:

- Four rotors that follow their command with a delay of 25 ms.
- Drag of the rotors, which grows with speed, and of the frame, which grows with its square, each across and along the
  axis of the vehicle.
- The power that the rotor discs need for their thrust, at a figure of merit of 0.6, summed to the energy of the flight.

The controller is the geometric tracking controller of Lee, Leok and McClamroch (2010), with a correction for what pushes
the same way all the time. If the rotors cannot give everything it asks for, yaw gives way first and then lift.

The vehicle of the map can have another size. It is then the same aircraft at another scale by the rule of Froude:
lengths grow by the factor, masses by its third power, times by its root, and accelerations stay. A large vehicle is
slower to answer, as real ones are. The greatest thrust is what the acceleration of the map needs beside the weight, and
half as much again.

One step of the simulation takes 2 ms.

## The wind

The mean wind is given for a height of ten meters and grows with the height to the power of 1/7, as over open ground. The
gusts follow the model of Dryden for low heights (MIL-F-8785C): their strength is a share of the wind that falls with the
height, and they change over lengths that grow with it. `gusts` scales their strength.

Gusts have a seed of their own. The same seed gives the same gusts to every planner.

## Collisions

[Rapier](https://rapier.rs) moves the bodies and finds their contacts. The vehicle is a flat drum that just fits into the
ball that the planners keep free. A contact pushes it off, and one with more than 0.7 m/s at the size of the Hummingbird
breaks a rotor. A broken vehicle falls.

The ground is the lower face of the area.

## Flat maps

On a 2D map the vehicle keeps its height and pushes itself in the plane with a delay of 60 ms. The units of such a map
need not be meters, so its drag is a share of what the vehicle can do: a quarter of its push at top speed. There is no
tilt and no energy.

A vehicle with neither radius nor margin is a point whose path lies on the walls themselves. It does not collide.

## What is measured

| Value                  | Meaning                                                                                                                                                                |
| :--------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Closest to an obstacle | Least distance between the ball of the vehicle and the drawn shapes. Below zero the ball has cut into one; whether the vehicle itself touched is told by the contacts. |
| Farthest off the path  | On maps with moving obstacles from its place at the same time, on others from the line.                                                                                |
| Greatest tilt          | Of the axis of the vehicle against the vertical.                                                                                                                       |
| Energy of the rotors   | Joules, from the start to the end.                                                                                                                                     |
| Jerk                   | Integral of the squared change of the acceleration, a common measure for smoothness.                                                                                   |
| Arrived                | Not broken, and at the end within the radius and the margin of the goal.                                                                                               |

The page **Flight**, tab **Wind**, and `rrtisan wind` fly many paths in stronger and stronger wind, each with another
path, direction and gusts, and count those that arrive:

```console
$ rrtisan wind examples/city.rrtmap -r 20 --time-ms 100
flights that arrive, of 20
wind                        margin      0      2      4      6      8     10     12
contact                        0.8     20     20     20     20     17     11      9
quick-rrt-star-connect         0.8      4      4      5      4      5      4      3
rrt-connect                    0.8      1      1      0      0      0      0      0
```

What decides here are the corners. In this city a path that turns sharply at speed between two buildings asks for more
than the vehicle has, in still air already. A taut path has few corners and gentle ones. On open flat maps it can be the
other way round: a taut path runs along the obstacles, and one with detours has more room for the wind.

`--margins 0.8,1.2,1.6` compares distances that planners keep from the obstacles beyond the radius.

## Planning again

On the tab **Planning again** and with `rrtisan fly`, some of the moving obstacles change their velocity at every cycle.
The vehicle learns the new velocities and plans the rest of its way from where it is, for the same time of arrival. All
planners get the same changes.

| Way             | What it does                                                                |
| :-------------- | :-------------------------------------------------------------------------- |
| `contact`       | Keeps its paths from cycle to cycle, and rewires what a change has reached. |
| `contact:again` | Plans from nothing at every cycle, as all other planners do.                |
| `contact:once`  | Flies the first path to the end.                                            |

**In hindsight** is the cost of the best path that was found with all changes known from the beginning. The cost of a
flight is compared with that. The vehicle is a point with a velocity here; its mass comes in when the finished way is
flown.

## Limits

- The air knows no buildings: no gusts around corners, no lee, no ground effect.
- The vehicle knows its place, speed and attitude exactly. There are no sensors and no estimator.
- The battery has no limit, and the rotors do not disturb each other.
