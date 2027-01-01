#!/bin/sh
# Gets White for this computer, checks it, puts it into ~/.local/bin and opens it.
#
#   curl -fsSL https://raw.githubusercontent.com/karthikodes/White/main/install.sh | sh
#
# It fetches one file, from the release of this repository, and takes nothing but the exact file whose SHA-256 stands below.
# It never asks for your password and changes no settings. To be rid of White: rm ~/.local/bin/white
#
# Everything is in functions, and the last line calls them. So half a download does nothing.

# The same lines stand in plugin/start.sh. `node tools/ready.mjs` writes them after a release, and a test compares them.
# >>> ready programs
ready() {
  VERSION="0.6.1"
  PROGRAMS="
    9058fe76ad40e1f4fd6ab9046a20166b7281ece59e8b550f338190b850887c5d  white-0.6.1-linux-arm64.gz
    863d3d1150707ce4fb9874966a0b641c3488cda19a9d01d248d7bc7ccada5210  white-0.6.1-linux-x64.gz
    a746a811736fb33ab4f884ab9cafb32982890a71ffdcd380479217b295288748  white-0.6.1-mac-arm64.gz
    56035994b8fa1cefc938ee7ddb35458eed5fe32681b128d41a256a67f22ce0f5  white-0.6.1-mac-x64.gz
    de549e6db9ed45b3593e7547e9376e3f3c5e88a100deec661561d82f33899232  white-0.6.1-windows-x64.exe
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

main() {
  ready
  trap 'exit 1' HUP INT TERM
  if [ -z "${HOME:-}" ]; then
    say "I do not know your home folder." && return 1
  fi
  folder="$HOME/.local/bin"
  white="$folder/white"
  there=$(version_of "$white")
  if [ -e "$white" ] && [ -z "$there" ]; then
    say "$white is another program, so I leave it alone. Nothing was changed." && return 1
  fi
  if [ -n "$there" ] && [ "$there" = "$VERSION" ]; then
    say "White $there is there already: $white"
  else
    say "Getting White${VERSION:+ $VERSION} for $folder ..."
    get "$folder" || return 1
    say "White $VERSION is there: $white${there:+ (it was $there)}"
  fi
  case ":${PATH:-}:" in
    *":$folder:"*) ;;
    *)
      say ""
      say "Your terminal does not look into that folder yet. To start it as \`white\`, add this line to your shell's settings:"
      say "  export PATH=\"\$HOME/.local/bin:\$PATH\""
      say "" ;;
  esac
  # What stands behind the name of this script is for White itself, such as: setup --connect codex
  "$white" "$@" </dev/null
}

main "$@"
