# Contributing to rrtisan

People draw conclusions from the numbers of this program, so a change comes with a test that shows what it does, and a
planner that gives a wrong path is the worst thing that can happen.

- [Ways to help](#ways-to-help)
- [How the pieces fit](#how-the-pieces-fit)
- [Build and try it](#build-and-try-it)
- [Run the tests](#run-the-tests)
- [Make a change](#make-a-change)
- [Release](#release)
- [Style](#style)
- [Report a problem](#report-a-problem)

## Ways to help

- **A map that a planner handles badly.** One where a path is wrong, missing or much too long, with the seed, is the
  most useful report there is.
- **A planner.** One that is missing here, with its paper. It can start as [a program of your
  own](../docs/api.md#a-planner-of-your-own).
- **A mistake in a planner.** If one here differs from its paper, say where.
- **Docs.** If something made you stop and search, add what you were looking for.

## How the pieces fit

[Architecture](../docs/architecture.md) has the pictures, [the files](../docs/architecture.md#where-things-are) and [where
new things go](../docs/architecture.md#where-new-things-go). In short:

| Folder | What it is |
| :--- | :--- |
| `crates/engine` | The library: maps, collisions, planners, the check, the flight. No files, no network, no clock. |
| `crates/gpu` | The helper that talks to a graphics card, and what runs there. After a change of `graph.cu`, `sh scripts/gpu.sh` translates it, which needs the CUDA toolkit. |
| `crates/cli` | The program: the commands and the server. |
| `web` | The pages: React and TypeScript, three.js for the map, built with Vite. |
| `examples` | The example maps, and a planner from outside. |
| `research` | The comparison with OMPL and the training of the network for weaving. The program does not need them. |
| `test` | Tests of the whole: `server` asks the server what a browser never would, `ui` uses the pages in a browser. |
| `scripts` | What the Makefile and CI call. `release` packs a release, and `docs` makes the pictures and notices. |

## Build and try it

You need Rust with `rustup`, Node.js 24 and a C compiler. `cargo` is run in `crates`: `rust-toolchain.toml` there names
the version of Rust, and `rustup` gets it.

```sh
git clone https://github.com/kanggu12/rrtisan && cd rrtisan
make build                      # the pages, and the program with them in it
target/release/rrtisan
```

For work on the pages, `npm run dev` in `web` reloads them while you write, beside a running `rrtisan serve --no-open`.

## Run the tests

```sh
make check                      # layout, lints, unit tests, and the server
make ui                         # the pages in Chromium: what a person does on them, and nothing cut off at four sizes
make browsers                   # the pages in Firefox and WebKit, in a container that is gone after; needs Docker
```

`make check` is what CI runs on Linux, macOS and Windows. CI also fails on a broken link in the docs and if `make
notices` would change its file. `sh scripts/ui.sh race` runs a single test of `test/ui`; before the first one, `cd
test/ui && npx playwright install chromium` gets the browser.

## Make a change

- **A planner** starts as a function in `crates/engine/src/planner`. [These are the other
  places](../docs/architecture.md#where-new-things-go) that have to know it. It then appears in the pages, the commands
  and the comparison, and the tests run it on every kind of map.
- **A change of what a planner does** changes the fixed hashes in `crates/engine/tests/hashes.txt`. `make hashes` writes
  them again. A change that should not alter any path leaves them as they are.
- **Numbers in the engine** come from operations that IEEE 754 fixes and from `libm`. `f64::sin` and the like differ
  between systems, and a run would no longer repeat.
- **Words on the pages** are written as `t("…")` in English, with their Korean in `web/src/words/ko.ts`. A test finds
  what is missing.
- **A change of the pages** is looked at in both themes and in a narrow window.
- **A new dependency** has a license of the MIT, BSD, Apache-2.0, ISC or Zlib kind. `make notices` writes
  [docs/THIRD_PARTY_NOTICES.md](../docs/THIRD_PARTY_NOTICES.md) again, and CI fails while the file is out of date.

## Release

1. `CHANGELOG.md` gets a section `## [X.Y.Z] - YYYY-MM-DD` that opens with a sentence on what the release is. It becomes
   the release's notes; `sh scripts/release/notes.sh vX.Y.Z` shows them.
2. The same version goes into `crates/Cargo.toml`, its `Cargo.lock` (any `cargo build` writes it), both lines of
   `deploy/helm/rrtisan/Chart.yaml`, and `CITATION.cff`, whose `date-released` is the day of the tag. `make badges`
   draws the one in the README.
3. A commit with these goes to `main`. Once CI is green, start the workflow `release` by hand on `main`: it builds and
   installs all archives, lays out the image, runs the chart on a cluster and publishes nothing.
4. An annotated tag `vX.Y.Z` on that commit publishes. The workflow builds the archives, the install scripts and the
   checksums, puts the same programs into the image `ghcr.io/kanggu12/rrtisan`, publishes the chart
   `ghcr.io/kanggu12/charts/rrtisan`, signs a record of where each was built, and then installs the release on every
   system and on a cluster as people would.

The repository needs these settings once:

| Setting | Value |
| :--- | :--- |
| Private vulnerability reporting | on; SECURITY.md and the issue forms lead there |
| Labels | `planner`, which one of the issue forms sets |
| Packages `rrtisan` and `charts/rrtisan` | public, after the first release that has them |

## Style

- Comment nearly every step, saying why it is there.
- Names of tests are sentences about the behavior.
- `cargo fmt` and Prettier decide the layout, with lines of up to 160 characters.
- Commits: a short subject in the imperative ("Keep a contact inside its edge"), then what was wrong, what changed and
  how it was checked.

By contributing you agree that your contribution is licensed under the [MIT License](../LICENSE), and to follow the
[code of conduct](CODE_OF_CONDUCT.md).

## Report a problem

- **A wrong path, or something that does not work:** open an
  [issue](https://github.com/kanggu12/rrtisan/issues/new/choose); the form asks for what helps to find it.
- **A larger change** (a new page, a new kind of map): open an issue first, so the behavior is agreed before the code.
- **A security problem:** report it privately, as [SECURITY.md](SECURITY.md) says.
