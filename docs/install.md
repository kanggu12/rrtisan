# Installing

rrtisan is one file with the pages in it. It needs nothing else and writes nothing but the files you save.

- [With the script](#with-the-script)
- [By hand](#by-hand)
- [Checking a download](#checking-a-download)
- [From the source](#from-the-source)
- [Upgrading and removing](#upgrading-and-removing)
- [The pages on a web site](#the-pages-on-a-web-site)

## With the script

The commands in the [README](../README.md#quick-start) download the release for your system, compare its checksum, and
put the program into `~/.local/bin`, on Windows into `%LOCALAPPDATA%\Programs\rrtisan`.

| Setting            | Meaning                                         |
| :----------------- | :---------------------------------------------- |
| `RRTISAN_VERSION`  | Another release, such as `0.1.0`.               |
| `RRTISAN_BIN_DIR`  | Another folder.                                 |
| `RRTISAN_BASE_URL` | Another place with the files, such as a mirror. |

```bash
curl -fsSL https://github.com/kanggu12/rrtisan/releases/download/v0.1.0/rrtisan-0.1.0-installer.sh | RRTISAN_BIN_DIR=/opt/bin sh
```

## By hand

Take the archive for your system from the [releases](https://github.com/kanggu12/rrtisan/releases) and put the program
anywhere:

| System               | File                               |
| :------------------- | :--------------------------------- |
| Linux, x64           | `rrtisan-X.Y.Z-linux-x64.tar.gz`   |
| Linux, arm64         | `rrtisan-X.Y.Z-linux-arm64.tar.gz` |
| macOS, Apple silicon | `rrtisan-X.Y.Z-macos-arm64.tar.gz` |
| macOS, Intel         | `rrtisan-X.Y.Z-macos-x64.tar.gz`   |
| Windows, x64         | `rrtisan-X.Y.Z-windows-x64.zip`    |

The Linux files are linked statically and run on every distribution. The example maps are in each archive.

## Checking a download

`rrtisan-X.Y.Z-checksums.txt` has the SHA-256 of every file. GitHub also keeps a signed record of where each was built:

```bash
gh attestation verify rrtisan-X.Y.Z-linux-x64.tar.gz --repo kanggu12/rrtisan
```

## From the source

You need Rust with the target `wasm32-unknown-unknown`, and Node.js 24.

```bash
git clone https://github.com/kanggu12/rrtisan && cd rrtisan
rustup target add wasm32-unknown-unknown
make build
target/release/rrtisan
```

## Upgrading and removing

The script of a newer release replaces the program. To remove it, delete the file. The pages keep their settings, such as
the theme and the last choice of planners, in the storage of the browser.

## The pages on a web site

`make web` puts them into `web/dist`, as plain files for any web server and any folder on it. They then compute in the
browser. A server that sends the headers `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy:
require-corp` gives them a clock fine enough for short runs; without these the page adds them itself with a service
worker.
