# Installing

rrtisan is one file with the pages in it. It needs nothing else and writes nothing but the files you save. The licenses
of what it is built from are in it too: **Help** links to them, and `docs/THIRD_PARTY_NOTICES.md` is in each archive.

- [With the script](#with-the-script)
- [With Docker](#with-docker)
- [With Docker Compose](#with-docker-compose)
- [On Kubernetes](#on-kubernetes)
- [By hand](#by-hand)
- [On another machine](#on-another-machine)
- [With a graphics card](#with-a-graphics-card)
- [Browsers](#browsers)
- [Checking a download](#checking-a-download)
- [From the source](#from-the-source)
- [Upgrading and removing](#upgrading-and-removing)

## With the script

The line in the [README](../README.md#quick-start) downloads the release for your system, compares its checksum, puts
the program into `~/.local/bin`, on Windows into `%LOCALAPPDATA%\Programs\rrtisan`, and starts it. If that folder is not
in your `PATH` yet, the script adds it, on Linux and macOS with one line in the file that your shell reads, such as
`~/.bashrc` or `~/.zshrc`. New terminals then know `rrtisan`.

| Setting | Meaning |
| :--- | :--- |
| `RRTISAN_VERSION` | Another release, such as `0.1.0`. |
| `RRTISAN_BIN_DIR` | Another folder. |
| `RRTISAN_BASE_URL` | Another place with the files, such as a mirror. |
| `RRTISAN_NO_START` | Anything here: it is installed and not started, as also in a script, where no terminal is. |

```bash
curl -fsSL https://github.com/kanggu12/rrtisan/releases/download/v0.12.0/rrtisan-0.12.0-installer.sh | RRTISAN_BIN_DIR="$HOME/bin" sh
```

A folder that you name yourself is not added to the `PATH`.

## With Docker

The image `ghcr.io/kanggu12/rrtisan` has the Linux program of the release and the C library, for x64 and arm64. Without a
command it serves the pages, and it takes every other command as well:

```bash
docker run --rm -p 8797:8797 ghcr.io/kanggu12/rrtisan                      # the pages, at http://localhost:8797
docker run --rm ghcr.io/kanggu12/rrtisan bench city                        # a command
docker run --rm -v "$PWD:/maps" ghcr.io/kanggu12/rrtisan run my.rrtmap     # with a map from this folder
docker run --rm --gpus all -p 8797:8797 ghcr.io/kanggu12/rrtisan           # with the graphics card
```

Commands that write files need your user, as in `docker run --user "$(id -u)" ...`. `ghcr.io/kanggu12/rrtisan:X.Y.Z` is
one release, and the name alone the newest.

## With Docker Compose

[deploy/compose.yaml](../deploy/compose.yaml) keeps rrtisan running, also after a restart of the computer, with a
read-only file system and without rights:

```bash
curl -fsSLO https://raw.githubusercontent.com/kanggu12/rrtisan/main/deploy/compose.yaml
docker compose up -d                                                       # and open http://localhost:8797
```

These variables come from the shell or from a file `.env` beside it:

| Variable | Default | What it sets |
| :--- | :--- | :--- |
| `RRTISAN_VERSION` | `latest` | The release, as `X.Y.Z` |
| `RRTISAN_LISTEN` | `127.0.0.1:8797` | The address and port. With `0.0.0.0:8797` other computers reach it. |
| `RRTISAN_NAME` | | The name under which other computers open the pages, such as `lab.example.org` |
| `RRTISAN_AGENTS` | `false` | With `true` [agents](agents.md#over-http) are served at `/mcp`, and see and change the open pages. |
| `RRTISAN_CPUS` | all | The processors that a comparison may use |
| `RRTISAN_RUNTIME` | | With `nvidia` ApexRRT\* uses [the graphics card](#with-a-graphics-card). |

Containers beside it, such as a notebook, ask [the API](api.md) at `http://rrtisan:8797/api`.

## On Kubernetes

A Helm chart comes out with every release, for Kubernetes 1.25 and Helm 3.14 or newer:

```bash
helm install rrtisan oci://ghcr.io/kanggu12/charts/rrtisan
kubectl port-forward service/rrtisan 8797:8797                             # and open http://localhost:8797
```

With an Ingress it has an address of its own. As rrtisan has no accounts, whoever reaches the address can use it; a
login is a matter of the controller. A request lasts as long as its run, which some controllers end after a minute:

```yaml
# rrtisan.yaml, for helm install ... --values rrtisan.yaml
ingress:
  enabled: true
  className: nginx
  annotations:
    nginx.ingress.kubernetes.io/proxy-read-timeout: "3600"
    nginx.ingress.kubernetes.io/proxy-body-size: 80m
  hosts: [rrtisan.example.org]
resources:
  limits:
    cpu: "16"
```

`httpRoute` does the same for a Gateway. With `limits.cpu` a comparison starts as many threads as that allows. Programs
in the cluster, such as notebooks, ask [the API](api.md) at `http://rrtisan.NAMESPACE:8797/api`. All values are in [the
chart's README](../deploy/helm/rrtisan/README.md). The chart is also among the files of a release, for clusters that
reach no registry: `helm install rrtisan rrtisan-X.Y.Z-helm-chart.tgz`, with `image.repository` for a copy of the image.

## By hand

Take the archive for your system from the [releases](https://github.com/kanggu12/rrtisan/releases) and put the program
anywhere:

| System | File |
| :--- | :--- |
| Linux, x64 | `rrtisan-X.Y.Z-linux-x64.tar.gz` |
| Linux, arm64 | `rrtisan-X.Y.Z-linux-arm64.tar.gz` |
| macOS, Apple silicon | `rrtisan-X.Y.Z-macos-arm64.tar.gz` |
| macOS, Intel | `rrtisan-X.Y.Z-macos-x64.tar.gz` |
| Windows, x64 | `rrtisan-X.Y.Z-windows-x64.zip` |

The Linux files are linked statically and run on every distribution. The example maps are in each archive.

The programs are not signed. macOS blocks one that was downloaded with a browser until you run `xattr -d
com.apple.quarantine rrtisan`, and Windows may ask before it starts one for the first time.

## On another machine

A large comparison may run on a computer with more cores while you look at it on yours. Through SSH it needs nothing
more:

```bash
ssh -L 8797:localhost:8797 server rrtisan serve --no-open        # and open http://localhost:8797 here
```

With `--listen` the pages answer other machines directly. Whoever reaches the port can then use them, as there are no
accounts:

```bash
rrtisan serve --no-open --listen 0.0.0.0                         # at http://ADDRESS:8797
rrtisan serve --no-open --listen 0.0.0.0 --name lab.example.org  # and at http://lab.example.org:8797
```

The server refuses names that it was not told, so that no page from elsewhere can use it through your browser. [Agents and
scripts](agents.md#over-http) see and change the open pages there only with `--agents`, as everybody would share them.

## With a graphics card

ApexRRT\* can use an NVIDIA graphics card beside the cores, [on large maps and with a limit of
time](apex-rrt-star.md#on-a-graphics-card). There is nothing to install but the driver, and nothing to switch on:

```bash
rrtisan machine                                                  # the threads and the graphics card, or why there is none
```

| | What it takes |
| :--- | :--- |
| Card | From 2018 on: GeForce GTX 16 and RTX 20 or newer, and the other cards since Turing |
| Driver | For CUDA 11.0 or newer, which is 450.80 on Linux and 452.39 on Windows |
| Linux | glibc 2.28 or newer, such as in Debian 10, Ubuntu 20.04 and RHEL 8. Alpine has none. |
| Windows, WSL | The driver of Windows. WSL needs none of its own. |
| Docker | The [NVIDIA Container Toolkit](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html) and `--gpus all`, or with Compose `RRTISAN_RUNTIME=nvidia` |
| Kubernetes | The [device plugin](https://github.com/NVIDIA/k8s-device-plugin) of NVIDIA, and `nvidia.com/gpu: 1` under `resources.limits` of the chart |

The first run with the card takes up to a second longer to begin, because the driver translates the program for it and
keeps the result. The part that talks to the driver is a process of its own. It ends after five minutes without work, and
if the driver fails, the run goes on with the cores.

Without such a card everything works as well, with the same planners and settings. macOS has no driver for one.

## Browsers

| Browser | From version |
| :--- | :--- |
| Chrome, Edge and others built on Chromium | 111 |
| Firefox | 115 |
| Safari | 16.4 |

An older one says so instead of showing an empty page. The commands and the API need no browser.

**Without WebGL** the pages work as well. Virtual machines, remote desktops and browsers whose hardware
acceleration is switched off often give a page no WebGL, or have a program on the processor that takes the place of the
card. The pages then draw the map themselves: the same map with its light, shadows, path and flight, only slower where
there are hundreds of obstacles. A chip at the top right says so and shows the way to the switch.

<img alt="The page Plan in a browser without WebGL: the city with its bodies, shadows and the golden path, and under the chip at the top right a panel that names the switch of the browser." src="assets/screen-plain-dark.webp" width="100%">

| Browser | The switch |
| :--- | :--- |
| Chrome | `chrome://settings/system`, **Use graphics acceleration when available** |
| Edge | `edge://settings/system`, the switch for graphics acceleration |
| Firefox | `about:preferences#general`, **Performance**, **Use hardware acceleration when available**. `webgl.disabled` in `about:config` is to be `false`. |

Where a program takes the place of the card, **WebGL** in the same panel draws with that program instead.

**When the graphics end** while a page is open, as after an update of the driver or when a laptop wakes up, the map stays
and is drawn in the simple way until they are back. The view, the map and the runs are kept.

**Saving a picture** needs a browser that lets pages read what they have painted. Firefox with
`privacy.resistFingerprinting` asks first, and the page says so when it is refused. SVG files do not need it, as long as
no picture of the map is in them.

## Checking a download

`rrtisan-X.Y.Z-checksums.txt` has the SHA-256 of every file. GitHub also keeps a signed record of where each was built:

```bash
gh attestation verify rrtisan-X.Y.Z-linux-x64.tar.gz --repo kanggu12/rrtisan
gh attestation verify oci://ghcr.io/kanggu12/rrtisan:X.Y.Z --repo kanggu12/rrtisan
gh attestation verify oci://ghcr.io/kanggu12/charts/rrtisan:X.Y.Z --repo kanggu12/rrtisan
```

## From the source

You need Git, make, a C compiler, Node.js 24, and Rust with `rustup`, which gets the version and the target that
`crates/rust-toolchain.toml` names. On Windows, `sh scripts/web.sh` and then `cargo build --release` in `crates` do the
same in Git Bash as `make build`.

```bash
git clone https://github.com/kanggu12/rrtisan && cd rrtisan
make build
target/release/rrtisan
```

## Upgrading and removing

The script of a newer release replaces the program. To remove it, delete the file, and the two lines that the script
added to the file of your shell. On Windows delete the folder `%LOCALAPPDATA%\Programs\rrtisan` and its entry in your
user path.

```bash
rm ~/.local/bin/rrtisan
```

With Docker, `docker pull ghcr.io/kanggu12/rrtisan` gets the newest release. With Docker Compose and on Kubernetes:

```bash
docker compose pull && docker compose up -d
docker compose down

helm upgrade rrtisan oci://ghcr.io/kanggu12/charts/rrtisan --reset-then-reuse-values
helm uninstall rrtisan
```

The pages keep their settings, such as the theme and the last choice of planners, in the storage of the browser, and a
map that is not saved for as long as its tab is open.
