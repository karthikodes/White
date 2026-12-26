#!/bin/sh
# Starts White for Claude Code: start.sh --data <the plugin's data folder> <what White should do>
#
# It takes a White that is on this computer already, if it is new enough. Otherwise it fetches one into the plugin's own data folder,
# which goes when the plugin goes. It takes nothing but the exact file whose SHA-256 stands below.
#
# Claude Code waits 30 seconds for this and then ends it. So the fetching is done by a child that lives on. On a slow line the first
# start may fail, and the next one finds White there.

# The same lines stand in install.sh. `node tools/ready.mjs` writes them after a release, and a test compares them.
# >>> ready programs
ready() {
  VERSION="0.3.0"
  PROGRAMS="
    6da7cbf13cbdef2979c59b31329b9a267ad61082aee0e9d27bf385675cf6c47b  white-0.3.0-linux-arm64.gz
    9e6597714269ebef63cb813055484f61ac70e9c25a989dfec94cb5554cb2d9c4  white-0.3.0-linux-x64.gz
    614922e4da5de7bdf5ea500482bef550009791f9034c26cb78965a0abe1127e2  white-0.3.0-mac-arm64.gz
    ba46b1ea0d71dea482c0d89cec576c761b20da9cf5fcfc0cdc69320c2823fb2f  white-0.3.0-mac-x64.gz
    b5c42a0518abc9ba1d9cf711b45189a34f4731f119061a2689d55b9d7238ebe4  white-0.3.0-windows-x64.exe
  "
}

say() { echo "$*" >&2; }

# The name of this kind of computer in the list.
kind() {
  case "$(uname -s)" in
    Darwin)
      # A terminal that runs in Rosetta says x86_64, also on an Apple chip.
      if [ "$(uname -m)" = arm64 ] || [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then echo mac-arm64; else echo mac-x64; fi ;;
    Linux)
      case "$(uname -m)" in
        x86_64 | amd64) echo linux-x64 ;;
        aarch64 | arm64) echo linux-arm64 ;;
      esac ;;
  esac
}

sum() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"
  elif command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1"
  else openssl dgst -sha256 -r "$1"
  fi | cut -d ' ' -f 1
}

fetch() {
  if command -v curl >/dev/null 2>&1; then curl -fsSL --proto '=https' --retry 3 --connect-timeout 15 -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then wget -q -O "$2" "$1"
  else say "This needs curl or wget." && return 1
  fi
}

# The version of the White at $1, or nothing if that is no White.
version_of() { [ -x "$1" ] && "$1" --version 2>/dev/null </dev/null | sed -n 's/^white \([0-9][0-9.]*\)$/\1/p'; }

# Puts the right program into the folder $1, whole or not at all.
get() {
  kind=$(kind)
  file="white-$VERSION-$kind.gz"
  right=$(echo "$PROGRAMS" | sed -n "s/^ *\([0-9a-f]\{64\}\)  $file\$/\1/p")
  if [ -z "$VERSION" ] || [ -z "$kind" ] || [ -z "$right" ]; then
    say "There is no ready program for this computer ($(uname -s) $(uname -m)) yet. https://github.com/karthikodes/White says how to build it."
    return 1
  fi
  mkdir -p "$1" || return 1
  new=$(mktemp -d "$1/.white-new.XXXXXX") || return 1
  trap 'rm -rf "$new"' EXIT
  if ! fetch "https://github.com/karthikodes/White/releases/download/v$VERSION/$file" "$new/white.gz"; then
    say "White could not be fetched. Is this computer online? Nothing was changed."
    return 1
  fi
  if [ "$(sum "$new/white.gz")" != "$right" ]; then
    say "What came is not the White it should be, so it was thrown away. Nothing was changed. Please try again later."
    return 1
  fi
  gzip -dc "$new/white.gz" >"$new/white" && chmod 755 "$new/white" || return 1
  if [ "$(version_of "$new/white")" != "$VERSION" ]; then
    say "This White does not run on this computer. Nothing was changed."
    return 1
  fi
  mv -f "$new/white" "$1/white" && rm -rf "$new"
}
# <<< ready programs

# Whether version $1 is $2 or newer.
enough() {
  [ -n "$1" ] && echo "$1 ${2:-0}" | awk '{ n = split($1, a, "."); m = split($2, b, "."); for (i = 1; i <= (n > m ? n : m); i++) if (a[i] + 0 != b[i] + 0) exit !(a[i] + 0 > b[i] + 0) }'
}

# Where a White is that is new enough.
find_one() {
  for w in "$(command -v white 2>/dev/null)" "${HOME:-}/.local/bin/white" "$data/bin/white"; do
    if [ -n "$w" ] && enough "$(version_of "$w")" "$VERSION"; then
      echo "$w" && return 0
    fi
  done
  return 1
}

# Another start may be fetching it at this moment. What is older than ten minutes is left from one that was ended.
is_getting() { [ -n "$(find "$data/getting" -mmin -10 2>/dev/null)" ] && kill -0 "$(cat "$data/getting")" 2>/dev/null; }

main() {
  ready
  if [ "${1:-}" != --data ] || [ -z "${2:-}" ]; then
    say "start.sh --data <folder> <what White should do>" && return 1
  fi
  data=$2
  shift 2
  white=$(find_one)
  if [ -z "$white" ]; then
    mkdir -p "$data" || return 1
    if ! is_getting; then
      (trap '' HUP INT TERM && get "$data/bin") </dev/null >/dev/null 2>"$data/said" &
      echo $! >"$data/getting"
      wait $!
      rm -f "$data/getting"
    fi
    while is_getting; do sleep 1; done
    white=$(find_one)
  fi
  if [ -z "$white" ]; then
    cat "$data/said" >&2
    return 1
  fi
  exec "$white" "$@"
}

main "$@"
