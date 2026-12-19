#!/usr/bin/env bash
# Build on a stronger machine: copy this checkout there, run cargo there,
# stream the output back here. Nothing is built on your own laptop.
#
#   scripts/remote-build.sh [host] [cargo args...]
#
# Examples:
#   scripts/remote-build.sh                                   # desktop: cargo check --workspace
#   scripts/remote-build.sh desktop test -p gameplay_economy
#   scripts/remote-build.sh desktop build -p game --release
#   scripts/remote-build.sh homelab check -p gameplay_economy  # backup builder (NixOS)
#
# Env vars:
#   REMOTE_BUILD_USER  remote login (default: your local $USER)
#   REMOTE_BUILD_NAME  folder name on the server (default: your local $USER)
#   FETCH=path         after the build, copy this file back from the remote
#                      target dir, e.g. FETCH=debug/game
set -euo pipefail

host="${1:-desktop}"
[ $# -gt 0 ] && shift
[ $# -eq 0 ] && set -- check --workspace

name="${REMOTE_BUILD_NAME:-$USER}"
login="${REMOTE_BUILD_USER:+$REMOTE_BUILD_USER@}$host"
root="$(cd "$(dirname "$0")/.." && pwd)"
remote_dir="patch-remote/$name"
target_dir="patch-remote/$name-target"

ssh "$login" "mkdir -p $remote_dir $target_dir"
echo ">> syncing $root -> $login:~/$remote_dir"
rsync -az --delete --exclude target --exclude .git --exclude .claude \
  "$root/" "$login:$remote_dir/"

# Quote the cargo args for the remote shell.
args=""
for a in "$@"; do args+=" $(printf '%q' "$a")"; done

# The homelab is NixOS: get a Rust toolchain and Bevy's Linux libraries from
# the repo's shell.nix. Everything else is expected to have cargo installed.
inner="cd ~/$remote_dir && CARGO_TARGET_DIR=~/$target_dir"
case "$host" in
  homelab*) cmd="$inner nix-shell shell.nix --run 'cargo$args'" ;;
  *)        cmd="$inner cargo$args" ;;
esac

echo ">> running on $host: cargo$args"
# bash -lc: the servers may use fish as their login shell.
ssh -t "$login" "bash -lc $(printf '%q' "source ~/.cargo/env 2>/dev/null; $cmd")"

if [ -n "${FETCH:-}" ]; then
  mkdir -p "$root/target/remote"
  echo ">> fetching $FETCH"
  rsync -az "$login:$target_dir/$FETCH" "$root/target/remote/"
  echo ">> saved to target/remote/$(basename "$FETCH")"
fi
