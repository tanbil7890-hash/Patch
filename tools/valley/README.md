# Galactose Galore · Caramel Valley tools

See [Controls](Controls.md) for the complete player guide.

Run these commands from the **Patch workspace root**. The shell examples use Bash. You need Rust with Cargo, Git LFS and the platform dependencies for Bevy 0.20. Blender and FFmpeg are only needed for asset generation and movie recording.

## Build and play

```sh
git lfs install --local
git lfs pull
cargo check --workspace --locked
cargo test --workspace --locked
cargo build --release --locked -p game
cargo run --release --locked -p game
```

The workspace tests include a complete Air battle win using keyboard and mouse inputs, plus all eight Open Skies stamps with mouse steering at 30, 60 and 120 Hz. To rerun just those two tests, use these filters.

```sh
cargo test --locked -p world_3d_art patrol_can_be_won_with_ordinary_mouse_and_keyboard_inputs
cargo test --locked -p world_3d_art open_skies_collects_every_stamp_with_mouse_steering_alone
```

The game looks for an `assets` directory beside the binary, then in the working directory, then in the source workspace. Each candidate needs `valley/glider.glb`. If a model is missing or a change seems to have no effect, check for an older sibling assets folder and verify that the GLBs are real files from Git LFS.

| Title key | Mode | Manual check |
| --- | --- | --- |
| **Enter** or **Space** | Story mode | Choose a reply. Press Esc during the three-second Get ready countdown and check that the card disappears at the title. |
| **C** | Campaign / Continue | Deliver a parcel, visit the market, leave with Esc and press C to resume. Check that the snack is still unpacked. |
| **A** | Air battle | Hold F for the first scout. Use the map to find the remaining Glaze. |
| **O** | Open Skies | Fly straight to Berry Bend. Approach within 13 m of the gold marker inside a ring to stamp it. Tab selects another waypoint. |
| **F** | Free flight | Toggle mouse steering with M, hold C to look around and check that releasing C recenters the camera. |
| **D** | Watch demo | Check the seven scenes, including the two aerial sequences. A switches to live Air battle. |

For direct launches, append `-- --battle` or `-- --demo` to the Cargo run command. In the demo, **N** or **→** advances, **R** restarts and **Esc** launches Free flight. The Night shift scene can hold the clock for dialogue.

## Run the keyboard and graphics checks

Use a graphical session. Leave the game window open and the controls alone until each command exits. Run one check at a time with other `PATCH_*` test variables unset. Create fresh output paths for each run.

```sh
mkdir -p target
qa=$(mktemp -d "$PWD/target/valley-qa.XXXXXX")
mkdir "$qa/campaign" "$qa/air" "$qa/takeover"
printf 'QA output in %s\n' "$qa"

PATCH_CAMPAIGN_TEST="$qa/campaign" cargo run --release --locked -p game
PATCH_AIR_TEST="$qa/air" cargo run --release --locked -p game
PATCH_STORY_TEST=1 cargo run --release --locked -p game
PATCH_CAMPAIGN_TEST="$qa/takeover" cargo run --release --locked -p game -- --demo
```

**Campaign** and **Air battle** take an existing, empty, absolute directory. They keep the window for input and capture a 1440 × 810 offscreen image with the HUD. Inspect the PNGs along with the terminal result.

| Check | What a pass covers |
| --- | --- |
| Campaign | All three deliveries, a market checkpoint and purchase, a weapon upgrade, a deliberate loss, retry, scored duels and victory. |
| Air battle and Open Skies | A confirmed scout hit, steering, zoom, pause, restart, defeat and retry. The same run returns home, stamps Berry Bend, switches targets with Tab and leaves through pause. Nine PNGs are checked for size, dimensions and black frames. |
| Story | Enter opens Story. The test checks scene order across five chapters and picks the first response at each choice. This dialogue test skips the gameplay objectives. The audio_narrative chapter tests exercise them separately. |
| Demo takeover | The same campaign test variable with `--demo` presses A during visible dialogue. It checks dialogue cleanup, player fire, pause, return to title and entry to the first campaign briefing. |

### Checking the chapter scenery

Run these separately from the shorter tests. They capture 1440 × 810 images of the current camera and dialogue, including alternate replies and the bell sequence. Each directory must be empty. The test waits for the GPU to return the last card before checking the files.

```sh
for reply in 1 2 3; do
    mkdir "$qa/story-$reply"
    PATCH_STORY_TEST=1 PATCH_STORY_CHOICE="$reply" PATCH_STORY_SHOTS="$qa/story-$reply" cargo run --release --locked -p game || break
done
mkdir "$qa/story-gated"
PATCH_STORY_TEST=gated PATCH_STORY_SHOTS="$qa/story-gated" cargo run --release --locked -p game
```

The numbered runs choose the requested reply or the last available one. Together they visit each story branch. The gated run keeps the ordinary chapter objectives active, waits through flight or the in-game fallback timers, reopens Story with B from the title or flight results and checks all six hints. Both use a virtual clock. Review the resulting images for framing and continuity.

### Campaign checkpoints

Both campaign runs use `test-progress.json` in their own directories. Normal play on macOS stores the checkpoint in `~/Library/Application Support/GalactoseGalore/courier-v1.json`.

### Free flight, snapshots and loop stability

Run these in the same shell with `qa` set as above. The screenshot checks read the 1440 × 810 camera image directly, so covering the window does not blank the capture.

```sh
PATCH_CAPTURE_DIR="$qa/play" PATCH_PLAYTEST=1 cargo run --release --locked -p game
PATCH_CAPTURE_DIR="$qa/tour" PATCH_CAPTURE_PASSES=2 cargo run --release --locked -p game -- --demo
PATCH_SOAK_LOOPS=2 cargo run --release --locked -p game -- --demo
```

- The playtest checks 15 stages across Free flight, pause, retry and Story mode entry and exit. Omit `PATCH_PLAYTEST` for just the title and flight shots.
- The tour captures seven fixed views per pass. Compare corresponding frames for missing assets, blank scenes and stale overlays.
- The soak test advances the live director by 200 ms per update and checks scene order, timing and one rhythm victory per loop. Leave `PATCH_CAPTURE_DIR` unset for this run.

## Regenerate models

Use Blender 5.3 for the five procedural model scripts. Set `BLENDER` to the executable if it is not on your path. On macOS, the standard path is `/Applications/Blender.app/Contents/MacOS/Blender`.

```sh
mkdir -p target
models=$(mktemp -d "$PWD/target/valley-models.XXXXXX")
for model in glider glaze balloon cottages landmark
do
  "${BLENDER:-blender}" -b --factory-startup --python-exit-code 1 \
    -P "tools/valley/$model.py" -- --out="$models" || break
done
printf 'Review generated models in %s\n' "$models"
```

Review the GLBs before replacing any files in `assets/valley`. Keep the five `crumble0.glb` through `crumble4.glb` pieces aligned with the original cottage pivot. Add `--preview` after the output argument to render a preview. For editable files, use `--save-blend` with `cottages.py` and `--blend` with the other four scripts.

## Export the soundtrack and tour

The soundtrack example writes six stereo cues, `Peppermint Pursuit.wav` and `Valley Tour.wav`. It accepts a new or empty directory. The recording script needs Bash and FFmpeg with libx264 and AAC on macOS or Linux. Set `FFMPEG` to a custom executable if needed.

```sh
mkdir -p target
media=$(mktemp -d "$PWD/target/valley-media.XXXXXX")
cargo run --release --locked -p audio_narrative --example soundtrack -- "$media/score"
cargo test --locked -p game --example record_valley
bash tools/valley/record_tour.sh "$media/score/Valley Tour.wav" "$media/Valley Tour.mp4"
```

The recorder captures 1440 × 810 frames directly from the camera and uses the exported stereo mix. The fixed 172-second cut fits all seven scenes at 30 fps. The script publishes the MP4 only after checking all 5,160 frames. Choose an unused filename on a local filesystem that supports hard links.

## Package on macOS

Build natively for the target Mac. Both the packager and recorder honor `CARGO_TARGET_DIR`. The packager expects the release binary at `release/game` inside that directory.

```sh
cargo build --release --locked -p game
mkdir -p target
dist=$(mktemp -d "$PWD/target/valley-dist.XXXXXX")
bash tools/valley/package_macos.sh "$dist"
app="$dist/Galactose Galore.app"
codesign --verify --strict "$app"
open "$app"
```

The script reads `PROJECT_NAME` from `crates/shared_core/src/config.rs`, selects `tools/valley/CaramelValley.icns`, checks for unresolved LFS pointers and seals the assets in `Contents/Resources`. It signs the app ad hoc for local testing and refuses to overwrite a bundle. To supply a different icon, append `--icon path/to/icon.icns` to the packaging command.

For a ZIP, preserve the relative asset link and verify the extracted app.

```sh
ditto -c -k --keepParent "$app" "$dist/Galactose Galore.zip"
check=$(mktemp -d "$dist/unpack.XXXXXX")
ditto -x -k "$dist/Galactose Galore.zip" "$check"
codesign --verify --strict "$check/Galactose Galore.app"
test -f "$check/Galactose Galore.app/Contents/MacOS/assets/valley/glider.glb"
```

## Verify the live pitch

Run from the workspace root. Each presentation test needs its own empty absolute directory. Both tests send key-down and key-up events to the real game and capture the camera with the slide overlay. The first waits for the automatic handoff to slide 7. The second pauses the night scene and uses End to leave early.

```sh
show=$(mktemp -d "$PWD/target/pitch.XXXXXXXX")
mkdir "$show/normal" "$show/early"
PATCH_PRESENT_TEST="$show/normal" cargo run --release --locked -p game -- --present
PATCH_PRESENT_TEST="$show/early" PATCH_PRESENT_EARLY_END=1 cargo run --release --locked -p game -- --present
bash tools/valley/package_presentation.sh "$show"
```

Open **Start Presentation.app** in the output directory. This last packaging step needs a Mac with Rust and the release game binary. The app is signed locally and includes the game assets. See [Controls](Controls.md#live-presentation) for the keyboard and clicker shortcuts.
