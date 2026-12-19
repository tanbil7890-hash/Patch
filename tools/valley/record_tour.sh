#!/usr/bin/env bash
# Run from the workspace root on macOS or Linux. FFMPEG may name a custom binary.
# Only the example receives recording settings. No desktop or microphone capture.
set -euo pipefail

fail() { printf 'record_tour: %s\n' "$*" >&2; exit 1; }
if [[ $# != 2 || -z $1 || -z $2 ]]; then
    printf 'Usage: bash tools/valley/record_tour.sh "Valley Tour.wav" new-tour.mp4\n' >&2
    exit 2
fi

audio=$1
output=$2
[[ $audio == /* ]] || audio="$PWD/$audio"
[[ $output == /* ]] || output="$PWD/$output"
[[ -f $audio && -r $audio && -s $audio ]] || fail "Missing or unreadable soundtrack: $audio"
[[ $output == *.[mM][pP]4 ]] || fail "Choose a new .mp4 file."
[[ ! -e $output && ! -L $output ]] || fail "Refusing to overwrite $output"
dest=${output%/*}
[[ -d $dest && -w $dest ]] || fail "Missing or unwritable output directory: $dest"
[[ -f crates/game/Cargo.toml ]] || fail "Run this command from the Patch workspace root."
encoder=${FFMPEG:-ffmpeg}
command -v "$encoder" >/dev/null || fail "Set FFMPEG to the path of an FFmpeg executable."
cargo build --release --locked -p game --example record_valley
target=${CARGO_TARGET_DIR:-target}
if [[ -n ${CARGO_BUILD_TARGET:-} ]]; then target="$target/$CARGO_BUILD_TARGET"; fi
recorder="$target/release/examples/record_valley"
[[ -x $recorder ]] || fail "Recorder not found at $recorder. Check CARGO_TARGET_DIR."

umask 077
work=
stage=
encoder_pid=
cleanup() {
    local status=$?
    trap - EXIT HUP INT TERM
    if [[ -n $encoder_pid ]]; then
        # Failure or interruption. The encoder only owns an unpublished file.
        kill -KILL "$encoder_pid" 2>/dev/null || :
        wait "$encoder_pid" 2>/dev/null || :
    fi
    if [[ -n $work ]]; then
        rm -f "$work/frames" "$work/progress"
        rmdir "$work" || :
    fi
    if [[ -n $stage ]]; then
        rm -f "$stage/tour.mp4"
        rmdir "$stage" || :
    fi
    exit "$status"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Keep the pipe private and the temporary movie on the destination filesystem.
work=$(mktemp -d "${TMPDIR:-/tmp}/patch-tour.XXXXXXXX")
stage=$(mktemp -d "$dest/.patch-tour.XXXXXXXX")
mkfifo "$work/frames"

"$encoder" -nostdin -loglevel warning -nostats -n -progress "$work/progress" \
    -f rawvideo -pixel_format bgra -video_size 1440x810 -framerate 30 -i pipe:0 \
    -i "$audio" -map 0:v:0 -map 1:a:0 -shortest \
    -c:v libx264 -threads 4 -crf 17 -preset veryfast -pix_fmt yuv420p \
    -c:a aac -b:a 192k -ar 48000 -movflags +faststart \
    "$stage/tour.mp4" <"$work/frames" &
encoder_pid=$!
# Pair the FIFO open immediately. Hold one writer until the recorder exits,
# so an early window close still delivers EOF even if it never opened the pipe.
exec 3>"$work/frames"
unset PATCH_CAPTURE_DIR
PATCH_VIDEO_PIPE="$work/frames" PATCH_VIDEO_FPS=30 PATCH_VIDEO_CLEAN=1 \
    "$recorder" --demo 3>&-
exec 3>&-
result=0
wait "$encoder_pid" || result=$?
encoder_pid=
[[ $result == 0 ]] || fail "FFmpeg exited with status $result."

# Closing the window mid-tour can return success. Only publish a full 123 s cut.
[[ -s $stage/tour.mp4 ]] && grep -Eq '^frame=[[:space:]]*3690$' "$work/progress" \
    || fail "Incomplete recording. Expected 3690 video frames."
[[ ! -e $output && ! -L $output ]] || fail "Output appeared during recording: $output"
# A hard link publishes atomically and fails if another process won the name.
ln "$stage/tour.mp4" "$output"
printf 'Saved %s\n' "$output"
