#!/usr/bin/env bash
# Build bot: watches BUILD_REQUESTS.md on origin/main, builds each pending
# request on a remote builder (never locally), writes the result back, pushes.
#   scripts/build-bot.sh [host]      (default host: desktop)
set -uo pipefail
host="${1:-desktop}"
cd "$(dirname "$0")/.." || exit 1
file=BUILD_REQUESTS.md
allowed='^cargo (check|test|build|clippy)( [A-Za-z0-9_./=:-]+)*$'

while true; do
  git pull --rebase --autostash -q origin main >/dev/null 2>&1
  line=$(grep -m1 -E '^- \[ \] ' "$file" 2>/dev/null)
  if [ -z "$line" ]; then sleep 60; continue; fi
  cmd=${line#- \[ \] }
  cmd=$(echo "$cmd" | sed 's/[[:space:]]*$//')
  commit=$(git rev-parse --short HEAD)
  stamp=$(date '+%H:%M')
  if [[ "$cmd" =~ $allowed ]]; then
    echo "[$stamp] building on $host at $commit: $cmd"
    out=$(REMOTE_BUILD_NAME=buildbot scripts/remote-build.sh "$host" ${cmd#cargo } 2>&1 </dev/null)
    status=$?
    [ $status -eq 0 ] && verdict=PASS || verdict=FAIL
    tail_out=$(echo "$out" | grep -vE '^\s+(Compiling|Checking|Downloaded|Downloading)' | tail -40)
  else
    verdict=REJECTED
    tail_out="Not an allowed command. Use: cargo check|test|build|clippy with plain arguments."
  fi
  python3 - "$file" "$line" "$cmd" "$verdict" "$commit" "$stamp" "$tail_out" <<'PY'
import sys
f, line, cmd, verdict, commit, stamp, out = sys.argv[1:]
s = open(f).read()
s = s.replace(line, f"- [x] {cmd} -> **{verdict}** ({stamp}, commit {commit})", 1)
block = f"### {verdict}: `{cmd}` ({stamp}, commit {commit})\n<details><summary>last lines of output</summary>\n\n```\n{out}\n```\n</details>\n\n"
marker = "<!-- newest first; written by the build bot -->\n"
s = s.replace(marker, marker + block, 1)
open(f, "w").write(s)
PY
  git add "$file"
  git commit -qm "build bot: $verdict $cmd

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
  for i in 1 2 3; do git push -q origin main 2>/dev/null && break; git pull --rebase --autostash -q origin main; done
  echo "[$stamp] $verdict: $cmd"
done
