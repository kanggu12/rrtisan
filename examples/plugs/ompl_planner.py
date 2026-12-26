#!/usr/bin/env python3
"""Runs a planner of OMPL (pip install ompl) on flat maps without motion, so that it can be compared here.

    rrtisan bench clutter -p bit-star,taut-rrt-star \
        --plug "OMPL BIT*=python3 examples/plugs/ompl_planner.py BITstar" --time-ms 1000 --all-samples -r 5

It is an example of how any planner is plugged in: a request comes as JSON on the standard input, and a path goes out
as JSON on the standard output.
"""

import json
import sys
import time

from ompl import base, geometric, util


def walls(map):
    """Edges of all obstacles as x, y, dx, dy, and one over the squared length."""
    out = []
    for o in map["obstacles"]:
        for ring in [o["outline"], *o.get("holes", [])]:
            for (ax, ay), (bx, by) in zip(ring, ring[1:] + ring[:1]):
                dx, dy = bx - ax, by - ay
                out.append((ax, ay, dx, dy, 1.0 / (dx * dx + dy * dy)))
    return out


def main():
    ask = json.load(sys.stdin)
    map = ask["map"]
    if map["dim"] != 2 or map.get("duration"):
        sys.exit("this example plans on flat maps without motion only")
    util.setLogLevel(util.LOG_ERROR)
    util.RNG.setSeed(ask["seed"] or 1)

    keep = map["vehicle"]["radius"] + map["vehicle"]["margin"]
    edges = walls(map)

    def free(s):
        # Inside if a ray to the right crosses the outlines an odd number of times.
        x, y, inside = s[0], s[1], False
        for ax, ay, dx, dy, k in edges:
            r = ((x - ax) * dx + (y - ay) * dy) * k
            r = min(1.0, max(0.0, r))
            if (ax + r * dx - x) ** 2 + (ay + r * dy - y) ** 2 < keep * keep:
                return False
            if (ay > y) != (ay + dy > y) and x < ax + (y - ay) / dy * dx:
                inside = not inside
        return not inside

    space = base.RealVectorStateSpace(2)
    bounds = base.RealVectorBounds(2)
    for i in range(2):
        bounds.setLow(i, map["area"][0][i])
        bounds.setHigh(i, map["area"][1][i])
    space.setBounds(bounds)
    setup = geometric.SimpleSetup(space)
    setup.setStateValidityChecker(free)
    # Lines are tested point by point; this many points keep the gaps below a unit of the map.
    info = setup.getSpaceInformation()
    info.setStateValidityCheckingResolution(1.0 / space.getMaximumExtent())
    ends = []
    for p in (map["start"], map["goal"]):
        s = space.allocState()
        s[0], s[1] = p[0], p[1]
        ends.append(s)
    setup.setStartAndGoalStates(*ends)
    setup.setOptimizationObjective(base.PathLengthOptimizationObjective(info))
    setup.setPlanner(getattr(geometric, sys.argv[1] if len(sys.argv) > 1 else "RRTstar")(info))

    began = time.perf_counter()
    solved = setup.solve((ask["time_ms"] or 1000) / 1000)
    ms = (time.perf_counter() - began) * 1000
    path = [[s[0], s[1]] for s in setup.getSolutionPath().getStates()] if solved and setup.haveExactSolutionPath() else []
    print(json.dumps({"path": path, "ms": ms}))


if __name__ == "__main__":
    main()
