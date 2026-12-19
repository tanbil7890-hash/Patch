#!/bin/bash
# Build first with: cargo build --release -p game
# Run from the Patch workspace: bash tools/valley/package_macos.sh dist [path/to/AppIcon.icns]
set -euo pipefail
export LC_ALL=C

usage() {
    echo "Usage: bash tools/valley/package_macos.sh DESTINATION [--icon] [ICON.icns]"
}
fail() { printf 'Packaging failed: %s\n' "$*" >&2; exit 1; }

if [[ ${1:-} == --help || ${1:-} == -h ]]; then usage; exit 0; fi
if [[ $# -lt 1 || -z $1 ]]; then usage >&2; exit 2; fi
dest=$1
shift
icon=
case $# in
    0)
        for file in tools/valley/CaramelValley.icns tools/valley/candy.icns assets/icons/candy.icns; do
            if [[ -f $file ]]; then icon=$file; break; fi
        done ;;
    1) [[ $1 != --icon && -n $1 ]] || fail "Missing icon after --icon."; icon=$1 ;;
    2) [[ $1 == --icon && -n $2 ]] || { usage >&2; exit 2; }; icon=$2 ;;
    *) usage >&2; exit 2 ;;
esac

[[ $(uname -s) == Darwin ]] || fail "Build and sign this app on macOS."
root=$(pwd -P)
# Read one literal Rust constant. Only simple words and separators are safe here
# because the title is also the app's directory name.
config="$root/crates/shared_core/src/config.rs"
title=$(awk -F'"' '
    /^[[:space:]]*pub[[:space:]]+const[[:space:]]+PROJECT_NAME([^[:alnum:]_]|$)/ {
        count++
        if ($0 !~ /^[[:space:]]*pub[[:space:]]+const[[:space:]]+PROJECT_NAME[[:space:]]*:[[:space:]]*&str[[:space:]]*=[[:space:]]*"[^"]+"[[:space:]]*;[[:space:]]*$/) exit 1
        title = $2
    }
    END {
        if (count != 1 || length(title) > 80 || title !~ /^[[:alnum:]]+([ -][[:alnum:]]+)*$/) exit 1
        print title
    }
' "$config") || fail "Expected one literal PROJECT_NAME in $config (1-80 ASCII letters or digits, with single spaces or hyphens between words)."
src="$root/assets"
game="${CARGO_TARGET_DIR:-target}/release/game"
[[ $game == /* ]] || game="$root/$game"
[[ -f $game && -x $game ]] || fail "Missing $game. Run cargo build --release -p game from the workspace root."
[[ -d $src && ! -L $src ]] || fail "Expected a real assets directory in $root."
if [[ -n $icon ]]; then
    [[ $icon == /* ]] || icon="$root/$icon"
    [[ -f $icon && -r $icon && $icon == *.icns ]] || fail "Provide a readable .icns file."
fi

[[ $dest == /* ]] || dest="$root/$dest"
mkdir -p "$dest"
dest=$(cd "$dest" && pwd -P)
case "$dest/" in "$src/"*) fail "Choose a destination outside the assets folder." ;; esac
app="$dest/$title.app"
[[ ! -e $app && ! -L $app ]] || fail "$app already exists. Choose another destination."

stage=$(mktemp -d "$dest/.valley-package.XXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' INT HUP TERM
bundle="$stage/$title.app"
contents="$bundle/Contents"
resources="$contents/Resources"
mkdir -p "$contents/MacOS" "$resources"

# A relative link here lets the game open its usual sibling assets path.
# codesign treats loose files in MacOS as nested programs, so seal them in Resources.
find "$src" ! -type d ! -type f -print0 > "$stage/unsupported"
if [[ -s $stage/unsupported ]]; then fail "Remove symlinks and special files from assets before packaging."; fi
ditto --norsrc --noextattr --noacl "$src" "$resources/assets"
ln -s ../Resources/assets "$contents/MacOS/assets"
cp -X "$game" "$contents/MacOS/game"
chmod 755 "$contents/MacOS/game"
# Leave the development binary intact. Local symbols are unnecessary for
# distribution and account for tens of megabytes in each Mac download.
strip -x -S "$contents/MacOS/game"

# Check the copy being shipped. Use NUL delimiters for spaces and Unicode in filenames.
find "$resources/assets" -type f -print0 > "$stage/files"
[[ -s $stage/files ]] || fail "No asset files to package."
while IFS= read -r -d '' asset; do
    [[ -r $asset ]] || fail "Unreadable asset: ${asset#"$resources/"}"
    prefix=
    IFS= read -r -n 48 prefix < "$asset" || :
    case $prefix in
        'version https://git-lfs.github.com/spec/v1'*|'version https://hawser.github.com/spec/v1'*)
            fail "Git LFS pointer found: ${asset#"$resources/"}. Download the assets with git lfs pull first." ;;
    esac
done < "$stage/files"

plist="$contents/Info.plist"
cat > "$plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleIdentifier</key><string>game.patch.caramel-valley</string>
    <key>CFBundleExecutable</key><string>game</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.games</string>
    <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -insert CFBundleDisplayName -string "$title" "$plist"
plutil -insert CFBundleName -string "$title" "$plist"
if [[ -n $icon ]]; then
    iconutil -c iconset -o "$stage/check.iconset" "$icon" || fail "Invalid icon: $icon"
    cp -X "$icon" "$resources/CaramelValley.icns"
    plutil -insert CFBundleIconFile -string CaramelValley.icns "$plist"
fi
plutil -lint "$plist" >/dev/null
codesign --force --sign - --timestamp=none "$bundle"
codesign --verify --strict "$bundle"

# Reserve the name only after validation. An existing app is never replaced.
mkdir "$app" || fail "Cannot reserve $app. Check for an existing app."
if ! mv "$contents" "$app/Contents"; then
    rmdir "$app" 2>/dev/null || :
    fail "Could not install the verified bundle."
fi
codesign --verify --strict "$app"
printf 'Ad-hoc signed and verified: %s\n' "$app"
