#!/bin/bash
# Build the Mac package and the visual preview from the same checkout.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0 CARGO_PROFILE_RELEASE_STRIP=symbols
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/home/build"$'\x1f'"--remap-path-prefix=$(pwd -P)=/soundel"
mkdir -p target
tmp="$(mktemp -d target/soundel-site.XXXXXXXX)"
trap 'rm -rf "$tmp"' EXIT
out="$tmp/hosting"
mkdir -p "$out" "$tmp/package"
cp -R site/. "$out/"
python3 scripts/prepare-loops.py "$out/audio"
cargo build --locked --release --bin soundel --target aarch64-apple-darwin --target x86_64-apple-darwin
cargo metadata --locked --format-version=1 --filter-platform aarch64-apple-darwin > "$tmp/packages.json"
bin="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["target_directory"])' "$tmp/packages.json")"
lipo -create "$bin"/{aarch64,x86_64}-apple-darwin/release/soundel -output "$tmp/package/soundel"
codesign --force --sign - --identifier io.github.josancamon19.soundel "$tmp/package/soundel"
codesign --verify --strict --all-architectures "$tmp/package/soundel"
lipo "$tmp/package/soundel" -verify_arch arm64 x86_64
cp LICENSE "$tmp/package/LICENSE"
python3 scripts/notices.py "$tmp/packages.json" > "$tmp/package/THIRD-PARTY-NOTICES.txt"
cp "$tmp/package/THIRD-PARTY-NOTICES.txt" "$out/"
COPYFILE_DISABLE=1 tar -czf "$out/soundel-mac.tar.gz" -C "$tmp/package" soundel LICENSE THIRD-PARTY-NOTICES.txt
digest="$(shasum -a 256 "$out/soundel-mac.tar.gz" | cut -d ' ' -f 1)"
sed "s/@SHA256@/$digest/g" scripts/install.sh > "$out/install.sh"
printf '%s  soundel-mac.tar.gz\n' "$digest" > "$out/SHA256SUMS.txt"
rustc --edition 2021 --target wasm32-unknown-unknown --crate-type cdylib \
  -C opt-level=3 -C panic=abort -C strip=symbols -C lto=fat \
  scripts/stage.rs -o "$out/stage.wasm"
rm -rf target/hosting
mv "$out" target/hosting
