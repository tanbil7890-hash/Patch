#!/bin/bash
# A stand-alone copy of the game that Finder can open directly in pitch mode.
set -euo pipefail
[[ $# == 1 ]] || { echo 'Usage: bash tools/valley/package_presentation.sh DESTINATION' >&2; exit 2; }
mkdir -p "$1"
dest=$(cd "$1" && pwd -P)
title="Start Presentation"
app="$dest/$title.app"
[[ ! -e "$app" && ! -L "$app" ]] || { echo "Already exists: $app" >&2; exit 1; }
stage=$(mktemp -d "$dest/.presentation.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
bash tools/valley/package_macos.sh "$stage"
bundles=("$stage"/*.app)
bundle=${bundles[0]}
plist="$bundle/Contents/Info.plist"
bin="$bundle/Contents/MacOS"

# Replace the launcher process with the game itself. This keeps the standard
# resource lookup, audio permissions and input focus in one signed bundle.
rustc --edition=2021 -O -o "$bin/present" - <<'RUST'
use std::{env, io, os::unix::process::CommandExt, process::Command};
fn main() -> io::Result<()> {
    let game = env::current_exe()?.with_file_name("game");
    Err(Command::new(game).arg("--present").args(env::args_os().skip(1)).exec())
}
RUST
plutil -replace CFBundleDisplayName -string "$title" "$plist"
plutil -replace CFBundleName -string "$title" "$plist"
plutil -replace CFBundleIdentifier -string game.patch.caramel-valley.presentation "$plist"
plutil -replace CFBundleExecutable -string present "$plist"
codesign --force --sign - --timestamp=none "$bin/game"
codesign --force --sign - --timestamp=none "$bundle"
codesign --verify --deep --strict "$bundle"
mkdir "$app"
mv "$bundle/Contents" "$app/Contents"
codesign --verify --deep --strict "$app"
echo "Ready for the presentation: $app"
