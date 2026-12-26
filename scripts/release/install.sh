#!/bin/sh
# Installs rrtisan on Linux or macOS from a GitHub release and starts it. The copy in each release installs that release:
#
#   curl -fsSL https://github.com/kanggu12/rrtisan/releases/download/vX.Y.Z/rrtisan-X.Y.Z-installer.sh | sh
#
# Settings, all optional:
#   RRTISAN_VERSION   another release, such as 0.1.0
#   RRTISAN_BIN_DIR   where the program goes, ~/.local/bin by default
#   RRTISAN_BASE_URL  another place with the files of the release, such as a mirror
#   RRTISAN_NO_START  anything here: only install it
set -eu

# Written in by scripts/release/package.sh. Empty in the repository, where the newest release is installed.
release=""

# All of it is one function that the last line calls: a script that was cut off on the way does nothing.
main() {
  repo=kanggu12/rrtisan
  say() { printf '%s\n' "$*"; }
  fail() {
    printf 'rrtisan: %s\n' "$*" >&2
    exit 1
  }

  # get ADDRESS FILE, with whichever of the two is there. curl stays with HTTPS also where an address leads elsewhere.
  if command -v curl >/dev/null 2>&1; then
    get() {
      case $1 in
        https:*) curl -fsSL --proto '=https' --proto-redir '=https' --retry 3 -o "$2" "$1" ;;
        *) curl -fsSL -o "$2" "$1" ;;
      esac
    }
  elif command -v wget >/dev/null 2>&1; then
    get() { wget -q -O "$2" "$1"; }
  else
    fail "this needs curl or wget"
  fi

  # The same with a word on what went wrong, as far as the two tell it.
  fetch() {
    code=0
    why=$(get "$1" "$2" 2>&1) || code=$?
    [ "$code" != 0 ] || return 0
    [ -z "$why" ] || printf '%s\n' "$why" >&2
    case $code in
      22 | 8) fail "there is no such file: $1" ;;
      23 | 3) fail "could not write to $tmp: is the disk full?" ;;
      *) fail "could not get $1" ;;
    esac
  }

  dir=${RRTISAN_BIN_DIR:-${HOME:+$HOME/.local/bin}}
  [ -n "$dir" ] || fail "there is no HOME; set RRTISAN_BIN_DIR to a folder for the program"
  [ ! -d "$dir/rrtisan" ] || fail "$dir/rrtisan is a folder"

  case $(uname -s) in
    Linux) system=linux ;;
    Darwin) system=macos ;;
    *) fail "there is no build for $(uname -s); https://github.com/$repo/blob/main/docs/install.md tells how to build it" ;;
  esac
  machine=$(uname -m)
  # A shell that runs under Rosetta says x86_64 on Apple silicon.
  [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || :)" != 1 ] || machine=arm64
  case $machine in
    x86_64 | amd64) machine=x64 ;;
    aarch64 | arm64) machine=arm64 ;;
    *) fail "there is no build for $machine; https://github.com/$repo/blob/main/docs/install.md tells how to build it" ;;
  esac

  tmp=$(mktemp -d)
  new=""
  # Whatever happens, only the program stays.
  tidy() {
    rm -rf "$tmp"
    [ -z "$new" ] || rm -f "$new"
  }
  trap tidy EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM

  version=${RRTISAN_VERSION:-$release}
  version=${version#v}
  if [ -z "$version" ]; then
    fetch "https://api.github.com/repos/$repo/releases/latest" "$tmp/latest"
    version=$(sed -n 's/.*"tag_name": *"v\([^"]*\)".*/\1/p' "$tmp/latest")
  fi
  case $version in
    [0-9]*) ;;
    *) fail "no release found" ;;
  esac
  base=${RRTISAN_BASE_URL:-https://github.com/$repo/releases/download/v$version}
  name=rrtisan-$version-$system-$machine

  say "rrtisan $version for $system-$machine"
  fetch "$base/$name.tar.gz" "$tmp/$name.tar.gz"
  fetch "$base/rrtisan-$version-checksums.txt" "$tmp/sums"
  want=$(awk -v f="$name.tar.gz" '$2 == f { print $1 }' "$tmp/sums")
  if command -v sha256sum >/dev/null 2>&1; then
    have=$(sha256sum "$tmp/$name.tar.gz")
  else
    have=$(shasum -a 256 "$tmp/$name.tar.gz")
  fi
  [ "${want:-none}" = "${have%% *}" ] || fail "the download does not have the checksum of the release; nothing was installed"
  tar -xzf "$tmp/$name.tar.gz" -C "$tmp"

  mkdir -p "$dir"
  # Beside the old one first and then in its place: a full disk leaves the old one whole, and one that runs goes on.
  new=$dir/.rrtisan.$$
  cp "$tmp/$name/rrtisan" "$new"
  chmod 755 "$new"
  "$new" --version >/dev/null || fail "the program does not start here; nothing was installed"
  mv -f "$new" "$dir/rrtisan"
  new=""
  say "installed: $dir/rrtisan"

  # The usual folder is not in the path of every system. One that was named by hand is left to who named it.
  start=rrtisan
  case ":$PATH:" in
    *":$dir:"*) ;;
    *)
      start=$dir/rrtisan
      if [ -z "${RRTISAN_BIN_DIR:-}" ] && learn; then
        say "added to your PATH in $file"
        start="rrtisan, in a new terminal"
      fi
      ;;
  esac

  # Where nobody looks, as in a script, it is only installed.
  if [ -n "${RRTISAN_NO_START:-}" ] || [ ! -t 1 ]; then
    say "start it with: $start"
    return
  fi
  say "the next time, start it with: $start"
  say
  # The program takes the place of this script, and the pipe that the script came through is no input for it.
  tidy
  trap - EXIT
  exec "$dir/rrtisan" </dev/null
}

# Adds the folder, once, to the file that the shell of this person reads in every new terminal.
learn() {
  # $HOME and $PATH are for that shell to fill in.
  # shellcheck disable=SC2016
  line='export PATH="$HOME/.local/bin:$PATH"'
  case ${SHELL:-} in
    */zsh) file=${ZDOTDIR:-$HOME}/.zshrc ;;
    */fish)
      file=${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/rrtisan.fish
      # shellcheck disable=SC2016
      line='fish_add_path "$HOME/.local/bin"'
      mkdir -p "${file%/*}" 2>/dev/null || return 1
      ;;
    */bash)
      file=$HOME/.bashrc
      if [ "$system" = macos ]; then
        # Every terminal there is a login, which reads only the first of these files that exists. A new one before an old one
        # would put the old one out of use.
        for file in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile" "$HOME/.bash_profile"; do
          [ ! -e "$file" ] || break
        done
      fi
      ;;
    *) file=$HOME/.profile ;;
  esac
  grep -qsxF "$line" "$file" || { printf '\n# rrtisan\n%s\n' "$line" >> "$file"; } 2>/dev/null
}

main
