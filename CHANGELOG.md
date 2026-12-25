# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
versions follow [semantic versioning](https://semver.org/). Each release's section here is its release notes, and its
heading gets the date when the release is tagged.

## [Unreleased]

## [0.1.0] - 2026-12-25

The first release: a path planning simulator for RRT and its relatives, in the plane, in space, and among obstacles that
move.

### Added

- Sixteen planners on one engine with exact collision checks, among them Contact Rewiring, which pulls a path tight until
  it bends only where it touches an obstacle. [Planners](docs/planners.md) has all of them.
- A second check of every path, by separate code that measures its distance to the shapes as they were drawn.
- A map editor for flat maps and for space, with obstacles that move; seven example maps, random maps, and imports of
  pictures and of maps of the JGK RRT Simulator.
- Playback of the search, sample by sample, with charts of each run.
- Comparisons over many seeds, and races side by side.
- Flights with a simulated quadrotor in still air and in wind, and flights in which the obstacles change their course.
- All of it as commands and as an HTTP API, planners from outside, and exports as CSV, JSON, SVG, LaTeX, Markdown and
  OMPL logs.
- The same pages in the browser without an installation, in English and Korean.
