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

- **A map that a planner handles badly.** One where a path is wrong, missing or much too long, with the seed, is the most
  useful report there is.
- **A planner.** One that is missing here, with its paper. It can start as [a program of your
  own](../docs/api.md#a-planner-of-your-own).
- **A mistake in a planner.** If one here differs from its paper, say where.
- **Docs.** If something made you stop and search, add what you were looking for.

## How the pieces fit

[Architecture](../docs/architecture.md) says what the parts do and why they are so. This is where they are.

| Folder                                            | What it is                                                                                                                                                       |
| :------------------------------------------------ | :--------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/engine`                                   | The library: maps, collisions, planners, the check, the flight. No files, no network, no clock.                                                                  |
| `crates/engine/src/scene.rs`                      | The map file.                                                                                                                                                    |
| `crates/engine/src/world.rs`                      | The map prepared for planning, and the exact collision check.                                                                                                    |
| `crates/engine/src/check.rs`                      | The check of a finished path. It shares nothing with `world.rs`.                                                                                                 |
| `crates/engine/src/planner`                       | The planners. `mod.rs` has the list, the settings, and what all of them share.                                                                                   |
| `crates/engine/src/taut.rs`, `exact.rs`, `net.rs` | Contact Rewiring: pulling a path tight, the proof, and the network that ranks.                                                                                   |
| `crates/engine/src/physics.rs`, `fly.rs`          | The vehicle with mass, and the flight along a path.                                                                                                              |
| `crates/engine/src/api.rs`                        | The one entry for requests, used by everything around the engine.                                                                                                |
| `crates/cli`                                      | The program: the commands and the server.                                                                                                                        |
| `crates/wasm`                                     | The engine for browsers.                                                                                                                                         |
| `web`                                             | The pages: React and TypeScript, three.js for the map, built with Vite. `web/src/view` draws, `web/src/pages` has the panes, `web/src/store.ts` what they share. |
| `examples`                                        | The example maps, and a planner from outside.                                                                                                                    |
| `train`                                           | The training of the ranking network. The program does not need it.                                                                                               |
| `test`                                            | Tests of the whole: `engine` compares the program with WebAssembly, `ui` uses the pages in a browser.                                                            |
| `scripts`                                         | What the Makefile and CI call.                                                                                                                                   |

## Build and try it

You need Rust, Node.js 24, and the target for browsers.

```sh
git clone https://github.com/kanggu12/rrtisan && cd rrtisan
rustup target add wasm32-unknown-unknown
make build                      # the engine for browsers, the pages, and the program with them in it
target/release/rrtisan
```

For work on the pages, `npm run dev` in `web` reloads them while you write, beside a running `rrtisan serve --no-open`.

## Run the tests

```sh
make check                      # formats, lints, unit tests, and the program against WebAssembly
make ui                         # the pages in Chromium
sh scripts/browsers.sh          # the pages in Firefox and WebKit, in a container that is gone after; needs Docker
node test/ui/layout.mjs         # every page at eight sizes and in both languages; takes four minutes
```

`make check` is what CI runs on Linux, macOS and Windows.

## Make a change

- **A planner** is a function in `crates/engine/src/planner` and a line in the list `PLANNERS` in `mod.rs`. It then
  appears in the pages, the commands and the comparison, and the tests run it on every kind of map. Add its idea to
  `web/src/ko.ts` and its row to [docs/planners.md](../docs/planners.md).
- **A change of what a planner does** changes the fixed hashes in `crates/engine/tests/hashes.txt`. `make hashes` writes
  them again. A change that should not alter any path leaves them as they are.
- **Numbers in the engine** come from operations that IEEE 754 fixes and from `libm`. `f64::sin` and the like differ
  between systems, and a run would no longer repeat.
- **Words on the pages** are written as `t("…")` in English, with their Korean in `web/src/ko.ts`. A test finds what is
  missing.
- **A change of the pages** is looked at in both themes and in a narrow window.
- **A new dependency** has a license of the MIT, BSD, Apache-2.0, ISC or Zlib kind. `make notices` writes
  [docs/THIRD_PARTY_NOTICES.md](../docs/THIRD_PARTY_NOTICES.md) again, and CI fails while the file is out of date.

## Release

A release is a `## [X.Y.Z] - YYYY-MM-DD` section in `CHANGELOG.md` that opens with a sentence on what the release is, the
same number in `Cargo.toml`, `make badges`, a commit, and an annotated tag `vX.Y.Z` on it once CI is green. The section
is the release's notes. The workflow builds the archives, the install scripts and the checksums, signs a record of where
each was built, puts the demo onto GitHub Pages, and then installs the release on every system as people would.

## Style

- Comment nearly every step, saying why it is there.
- Names of tests are sentences about the behavior.
- `cargo fmt` and Prettier decide the layout, with lines of up to 160 characters.
- Commits: a short subject in the imperative ("Keep a contact inside its edge"), then what was wrong, what changed and how
  it was checked.

By contributing you agree that your contribution is licensed under the [MIT License](../LICENSE), and to follow the
[code of conduct](CODE_OF_CONDUCT.md).

## Report a problem

- **A wrong path, or something that does not work:** open an
  [issue](https://github.com/kanggu12/rrtisan/issues/new/choose); the form asks for what helps to find it.
- **A larger change** (a new page, a new kind of map): open an issue first, so the behavior is agreed before the code.
- **A security problem:** report it privately, as [SECURITY.md](SECURITY.md) says.
