# Galactose Galore

A candy valley is being bombed by aliens made of radioactive frosting. They only go after the blue and green candy. You fly a little candy plane, shoot them down in time with the music, try not to crash the candy stock market, and try even harder not to get diabetes.

We made it in one day for the Roslyn Code Club hackathon. The theme was Sweets and Treats. Downloads for Mac and Linux are on the [releases page](https://github.com/tanbil7890-hash/Patch/releases).

**[Watch the trailer · 2 min 52 sec](https://tanbil7890-hash.github.io/Patch/)**

[![Galactose Galore title screen](docs/images/title.png)](https://tanbil7890-hash.github.io/Patch/)

<p align="center">
  <img src="docs/images/flight.png" alt="Dawn over Licorice Ridge" width="49%">
  <img src="docs/images/glaze-attack.png" alt="A Glaze attack, fought on the beat" width="49%">
  <br>
  <sub>Left: dawn over Licorice Ridge. Ralsei is fairly sure those pink clouds aren't clouds. Right: the Glazers hum on the beat, so you fire on the beat.</sub>
</p>
<p align="center">
  <img src="docs/images/gingerbread.png" alt="A gingerbread house coming apart" width="49%">
  <img src="docs/images/night-shift.png" alt="The Sour Patch Kids on their night shift break" width="49%">
  <br>
  <sub>Left: the Glaze aim for the roof. Everyone got out, and the mat still says welcome. Right: night shift break behind the refinery, with a Glaze leaflet stuck to the syrup drum.</sub>
</p>

![The candy stock market crashing while blood sugar goes critical](docs/images/sugar-crash.png)
<p align="center"><sub>Before dawn the Glaze come back, and the candy market goes down with the valley. Sour line wages get cut first.</sub></p>

All of these are straight out of the game's demo mode.

## The story

*The first Glaze fell at four in the morning, like warm pink snow.*

You wake up buried in it. Ralsei digs you out with his grandmother's bent soup ladle, says sorry for not introducing himself sooner, and then notices you can fly. Above the rooftops, something round and pale sits where the morning should be. The grown-ups call it the Sugar Moon. It wasn't there last week.

The Glaze are aliens made of radioactive frosting, and they have one big idea: candy should be sorted by color. Pink is "approved." Blue raspberry and lime are "impure." Their Herald reads this out over loudspeakers like a weather report, and their Sorters squint at every candy in the valley and write the answer down. It's petty and it's ridiculous, and it's still hurting everyone it touches.

The ones it hurts most work the night shift at Big Sugar Refinery No. 2, sorting crystals by hand while a bell rings every four minutes and nobody remembers why. Fizz is lime, always tired, and the first to pull the gumball cannon off the wall. Pip is blue raspberry, names the caramel vats, and is extremely correct. Old Tart has worked station eleven for thirty years and sleeps through the bell on purpose. And Taffy, a pink kid from line six, climbs down from her dry bunk in the middle of a raid and stands in front of Pip's with her arms out. She still can't say why.

Over five chapters you fly raids on the beat with a licorice laser, help patch up the kids in an infirmary made of wrapper bales, and knock down the Glaze sorting towers on the ridge. Inside, you find a ledger with every kid in town ruled into color columns. Mr. Brittle, the foreman, finds his own name in the pink one: "Cooperative. No instruction needed." Then the refinery goes quiet for the first time anyone can remember, and the kids have to decide if they're going to strike.

Meanwhile the Sugar Moon keeps getting closer. Close enough to see the seams. Close enough to hear that somewhere inside it, a bell rings every four minutes.

## What's in it

**Six ways to play.** The title screen opens on Story mode, alongside a three-village Campaign, an Air battle against six Glaze interceptors, Open Skies (eight landmarks to find, no enemies), Free flight, and a guided demo. There's also a live presentation mode we used for the pitch.

**A story that takes about an hour.** World 1 has five chapters and 89 scenes. It follows the Sour Patch Kids who work the night shift at a sugar refinery, and the companion who keeps apologizing while he hands you a laser. There's also a pink kid named Taffy who stands in front of the wrong bunk on purpose. Between chapters the game sends you back out to play before the next one opens. It's sad in places. We meant that.

**Combat on the beat.** Fights are a four-lane rhythm game (D, F, J, K) with candy weapons: a licorice laser, a sprinkle minigun, a rock-candy rifle, a gumball cannon. The beat clock follows the actual audio playback position, so the notes don't drift.

**Gingerbread that really breaks.** Each house is 30 to 60 pieces that rest on each other. Knock out a wall and whatever it was holding up falls in a chain, with debris that bounces and settles on the terrain and a cloud of sugar dust. We wrote the physics ourselves. There's no physics library in the project.

**Candy nukes.** The Glaze drop glaze bombs. You get a flash, a pink frosting mushroom cloud, a shockwave ring, and a real blast that takes out whatever gingerbread is nearby.

**A stock market that reacts to you.** Six candy stocks tick live. Wreck a gingerbread house and Gingerbread Futures drops. When the Glaze target a color, that color's stock tanks. The Sour Patch Kids' wages get cut first.

**Blood sugar is how you lose.** Candy snacks heal you and raise your sugar. Go too high and it's game over. Bitter tea (and flying hard) brings it back down.

**Original art and sound.** We built the 3D models in Rust and with the Blender scripts in `tools/valley/`. Rust synthesizes the score and effects. Eight short, synthesized voice clips ship with the game for offline playback.

## Running it

You need Rust and Git LFS (the models are stored with LFS). On Linux, you also need the standard Bevy system libraries (`alsa-lib`, `libudev`, and Wayland or X11 headers).

```sh
git lfs install
git clone https://github.com/tanbil7890-hash/Patch.git
cd Patch
git lfs pull
cargo run --release -p game
```

Other ways to start it:

```sh
cargo run --release -p game -- --demo      # the three-minute guided tour
cargo run --release -p game -- --present   # slides that fly into the live demo
```

It's a real 3D game and it isn't fully optimized yet, so a weaker computer might struggle. We tested on an M4 MacBook Pro.

The full controls are in [tools/valley/Controls.md](tools/valley/Controls.md). The short version: W/S and A/D fly, Shift and Ctrl change throttle, F or Space fires, D F J K play the rhythm lanes, Q and U switch or upgrade candy weapons, M opens the stock board, C eats a candy snack, and I drinks bitter tea.

## How it's built

It's a Rust workspace on Bevy 0.20, split so four people could work at once without stepping on each other:

| Crate | What it does |
| --- | --- |
| `world_3d_art` | The valley, models, lighting, flight, Air battle, Open Skies and the campaign |
| `audio_narrative` | The story engine, dialogue box, chapter gates, beat clock, rhythm charts and synthesized music/SFX |
| `gameplay_economy` | Rhythm combat, the candy stock market and blood sugar |
| `physics_destruction` | Breaking gingerbread, debris, candy nukes and the Sour Patch Kids workers |
| `presentation` | The in-game slide deck for the pitch |
| `shared_core` | The handful of types everyone shares |
| `game` | The app that puts it all together |

The story lives in plain text files in `assets/story/` (the format is in [crates/audio_narrative/STORY_FORMAT.md](crates/audio_narrative/STORY_FORMAT.md)), so you can edit dialogue without touching Rust. The rhythm chart for the first fight is a text file too, in `assets/beatmaps/`.

There are 322 tests. Run them with `cargo test --workspace`.

## Who made what

- **Billy**: the valley and every model in it, lighting, flight, the campaign, Air battle, Open Skies, and the music. Also the Mac we demo on.
- **Shloak**: the story and dialogue, the beat clock, the gingerbread destruction, the nukes and the Sour Patch Kids workers, and the presentation.
- **Askar**: rhythm combat and its weapons, the candy stock market, and the blood sugar system.
- **Jacob**: set up the repository and helped plan the game.

We used AI coding tools (Claude, Codex and Antigravity) to write a lot of this, and we're not hiding that. The ideas, the story's direction and the final calls were ours.
