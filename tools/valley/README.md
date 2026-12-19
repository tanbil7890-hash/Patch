# Galactose Galore

## Caramel Valley courier course

Fly the Berry Express through **nine peppermint rings** and pop up to **five Glaze saucers**. Cross the far end of Caramel Valley to finish, even if you missed a ring. Hitting the ground or leaving the valley ends the run early. Your best ring count comes from completed deliveries this session.

## Start a run

On a Mac with Apple Silicon, open **Galactose Galore.app** and choose **Take flight** or press **Enter**. The app includes its assets.

To run from source, install Rust with Cargo and Git LFS. Use the `billy/auto` branch of Patch and run these commands at the workspace root.

```sh
git lfs install
git lfs pull
cargo run --release -p game
```

**B** starts Story mode. Advance with **Enter**, **Space**, **Z** or a click. Select a reply with **↑/↓** and **Enter**, or press its number. Finishing the story launches the flight. **Esc** returns to the title.

## Flight controls

| Input | Action |
| --- | --- |
| W / S or ↑ / ↓ | Pitch up / down |
| A / D or ← / → | Roll left / right to bank into a turn |
| Q / E | Left / right rudder for small heading corrections |
| Shift / Ctrl | Increase / decrease throttle. Release to keep the setting |
| M | Toggle mouse steering. Move the cream circle toward the desired heading |
| Hold C and move the mouse | Look around without steering. Release to recenter |
| Hold Z or right mouse button | Zoom in |
| Hold F, Space or left mouse button | Fire pairs of mint bolts |
| L / F1 | Toggle the lead marker / toggle the flight HUD |
| P or Esc | Pause. While paused, use P or Enter to resume and Esc for the title |
| R | Restart the course, including from pause or results |

**Bank early and ease off before the ring.** The wings level gradually when you release the roll keys. Trim helps hold altitude in moderate turns. Steep banks cost height, climbs cost speed and dives build speed. Keyboard pitch, roll and rudder take priority over mouse steering.

**Aim ahead.** The mint circle shows your line of fire. The gold diamond predicts where a nearby saucer will be when the bolts arrive. Steer until the mint dot sits inside the diamond, then fire. Bolts fly straight after launch. The gold beads inside the rings mark the route.

## Watch the demo

Press **D** at the title or results screen, or run `cargo run --release -p game -- --demo`. The seven scenes loop from the title through flight, cottage collapse, Glaze attack, Night shift and Sugar crash to the end card. **N** or **→** skips ahead, **R** restarts the tour and **Esc** starts a flight.

The Glaze encounter plays on its own. Use **D / F / J / K** to take over the four lanes once dialogue ends. **M** toggles the candy market during the demo. **F1** hides the flight and economy panels. In courier flight, **M** returns to mouse steering and **Q / E** control the rudder.

Night shift can hold the scene for dialogue even when the countdown reaches zero. The offline music preview `Valley Tour.wav` follows the fixed 123-second cue sheet.

## Team checks

Run the graphics checks with a display and fresh output folders. Leave the controls alone while the script runs.

```sh
cargo check --workspace
cargo test --workspace
PATCH_CAPTURE_DIR=target/play PATCH_PLAYTEST=1 cargo run --release -p game
PATCH_CAPTURE_DIR=target/tour PATCH_CAPTURE_PASSES=2 cargo run --release -p game -- --demo
PATCH_SOAK_LOOPS=2 cargo run --release -p game -- --demo
```

The playtest checks 15 stages across flight, pause, retry and story screens at 60 virtual frames per second. The tour captures seven fixed views per pass. The soak test checks scene order, timing and one completed rhythm victory per lap at 200 ms per update. Leave `PATCH_CAPTURE_DIR` unset for the soak test.

For a manual check, press **M**, steer toward a ring, then hold C to look sideways. Release C and check that the view recenters. Press P and check that the cursor returns and the bolts freeze.

## Rebuild assets and package

The game loads models from `assets/valley`. If models are missing, run `git lfs pull` first. To regenerate the models with Blender 5.3 on macOS, run the following and review the GLBs in `target/valley` before copying them into `assets/valley`.

```sh
blender=/Applications/Blender.app/Contents/MacOS/Blender
for model in glider glaze balloon cottages landmark
do
  "$blender" -b --factory-startup --python-exit-code 1 -P "tools/valley/$model.py" -- --out="$PWD/target/valley" || break
done
```

Export the stereo soundtrack to a new or empty directory. The macOS packager reads the app name from `PROJECT_NAME` in `crates/shared_core/src/config.rs`. It includes the icon and assets, signs locally and refuses to overwrite an existing app.

```sh
cargo run --release -p audio_narrative --example soundtrack -- target/soundtrack
cargo build --release -p game
bash tools/valley/package_macos.sh target/dist
open "target/dist/Galactose Galore.app"
```

## Record the backup movie

Use Bash and FFmpeg on macOS or Linux after exporting the score. Pick a new filename on a local disk. The example renders its own frames and adds the exported stereo mix. It leaves the microphone and desktop alone.

~~~sh
bash tools/valley/record_tour.sh "target/soundtrack/Valley Tour.wav" "target/Valley Tour.mp4"
~~~

The recording fits the complete dialogue into 123 seconds by showing full lines in the two longest scenes. The interactive demo gives the story more time. The recorder checks that all 3,690 frames arrived before publishing the movie.
