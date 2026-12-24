#!/bin/sh
# The Hosting build sets the expected SHA-256 for this exact Mac archive.
# Wrap the whole installer so an interrupted script download cannot run half of it.
install_soundel() (
  set -eu
  umask 077
  fail() { printf 'Soundel: %s\n' "$1" >&2; exit 1; }
  case "$(uname -s)/$(uname -m)" in
    Darwin/arm64|Darwin/x86_64) ;;
    *) fail "This package is for Mac. See https://soundel.web.app/#source for the source build." ;;
  esac
  major="$(sw_vers -productVersion | cut -d . -f 1)"
  [ "$major" -ge 13 ] || fail "macOS 13 or newer is required."
  bin="${HOME:?}/.local/bin"
  share="$HOME/.local/share/soundel"
  mkdir -p "$bin"
  temp="$(mktemp -d "$bin/.soundel.XXXXXXXX")"
  trap 'rm -rf "$temp"' EXIT
  trap 'exit 1' HUP INT TERM
  printf 'Downloading Soundel for Mac…\n'
  curl --fail --silent --show-error --proto '=https' --retry 2 \
    https://soundel.web.app/soundel-mac.tar.gz -o "$temp/package.tar.gz"
  actual="$(shasum -a 256 "$temp/package.tar.gz" | cut -d ' ' -f 1)"
  [ "$actual" = "@SHA256@" ] || fail "Download checksum mismatch. Nothing was installed."
  tar -xzf "$temp/package.tar.gz" -C "$temp" soundel LICENSE THIRD-PARTY-NOTICES.txt
  codesign --verify --strict --all-architectures "$temp/soundel"
  chmod 755 "$temp/soundel"
  [ ! -d "$bin/soundel" ] || fail "$bin/soundel is a directory."
  mkdir -p "$share"
  mv -f "$temp/LICENSE" "$temp/THIRD-PARTY-NOTICES.txt" "$share/"
  mv -f "$temp/soundel" "$bin/soundel"
  printf 'Installed Soundel in ~/.local/bin.\n'
  case ":${PATH:-}:" in
    *":$bin:"*) printf 'Start a session with  soundel focus --timer\n' ;;
    *) printf 'Start a session with  ~/.local/bin/soundel focus --timer\n' ;;
  esac
)
install_soundel
