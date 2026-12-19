# `[PROJECT_NAME: Sweets and Treats]` — Master Project Plan & DevPost Playbook

> **⚠️ GLOBAL RENAME NOTICE (READ FIRST)**
> **"Sweets and Treats"** is currently a working title matching the hackathon theme. Once we finalize our official game title, **update it everywhere simultaneously** using a global find-and-replace:
> 1. **`crates/shared_core/src/config.rs`**: Update `pub const PROJECT_NAME: &str = "...";` (all window titles, HUD headers, and credits MUST read from this single constant).
> 2. **`Cargo.toml`**: Update workspace metadata and binary display names.
> 3. **Docs & Submission**: Update this `PROJECT_PLAN.md`, `README.md`, DevPost submission title, and the live presentation title slide.

---

## 1. Hackathon Rules, Submission & Judging Criteria

* **Submission Portal (DevPost):** `https://devpost.com/submit-to/32392-roslyn-code-club/manage/submissions` *(verify full URL in browser)*
* **Team Size:** 4 / 4 (Maximum allowed)
* **Live Presentation:** Required — be ready to demo live on Billy's M4 MacBook Pro.
* **Questions:** Ask any of the event organizers if anything is unclear.

### Judging Rubric (50 Points Total) & How We Win Each Category
| Criterion | Points | Our Strategy to Max Out Points |
| :--- | :---: | :--- |
| **Creativity & Originality** | **10** | Surreal AAA candy nuclear warfare + emotional *Omori*/*Deltarune*/*RDR2* narrative + live candy stock market + diabetes lose condition. |
| **Technical Complexity** | **10** | 100% Rust (Bevy ECS), real-time structural gingerbread destruction physics, beat-synced rhythm engine, and macOS fan-speed modulation tied to flight velocity. |
| **Functionality** | **10** | Smooth, playable World 1 vertical slice on Billy's M4 MacBook Pro with zero crashes, working combat, trading, destruction, and audio sync. |
| **Impact & Usefulness** | **10** | Showcases Rust's viability for high-fidelity 3D games, explores emotional storytelling around labor/conflict, and raises playful awareness of glycemic management. |
| **Presentation / Communication** | **5** | Tight, rehearsed 4-person live pitch + live hardware-reactive demo + clear human-first design story. |
| **Theme Incorporation** | **5** | Deeply rooted in "Sweets and Treats" across every mechanic, enemy, destructible building, and economic system. |

---

## 2. Official IP & Copyright Permissions

We have worked extensively to obtain **official, project-specific permission** to use the following copyrighted intellectual property exclusively for this project:

* **Ralsei (*Deltarune*):** Official consent obtained from **Toby Fox** and **Materia Collective (Materia Collections)** for use as our mandatory companion/sidekick in this specific project only.
* **Sour Patch Kids:** Official consent obtained from **Mondelēz International** for use as in-game laborers woven into the candy economy and narrative for this specific project only.

*(Note for DevPost & Presentation: Keep a concise attribution line in the game's title/credits screen and on the DevPost page noting that official permission was secured for this project.)*

---

## 3. Game Design Summary

* **Genre:** 3D Open-World Rhythm Action-RPG / Economic Sim
* **Engine & Language:** 100% Rust (**Bevy 0.20** ECS)
* **Core Mechanics:**
  * **Rhythm Combat:** Beat-synced combat to "slime out" World 1 nuclear candy aliens.
  * **Realistic Movement & Flight:** Physics-based locomotion and aerial traversal across a large, detailed open world.
  * **Gingerbread Destruction:** Extremely detailed, realistic structural fracturing and collapse of gingerbread houses.
  * **Candy Trading Stock Market:** Live commodities market reacting to player warfare and supply-chain disruption.
  * **Diabetes Lose Condition:** Manage blood sugar levels; spiking into critical diabetes loses the game.
  * **Hardware Immersion:** Laptop fans spin dynamically in sync with in-game flight speed.
* **Audio & Narrative:** Heavenly, breathtaking original music and SFX, composed and synthesized in-house in Rust (no ElevenLabs or other external AI audio service), with per-character text "voice" blips instead of recorded voice acting, paired with a deeply emotional, unhurried storyline featuring **Ralsei** and **Sour Patch Kids** laborers.
  * **Music owner: Billy.** All music development (composition, the synthesizer, SFX, mixing, any `.ogg` overrides) belongs to Billy. Shloak does not work on music. We are **not** using ElevenLabs. A working starting point is already in `main`: `crates/audio_narrative/src/synth.rs` (pure-Rust synthesized tracks, SFX and voice blips, works with zero asset files) and `src/music.rs` (playback, crossfades, `.ogg` overrides from `assets/audio/<track>.ogg`). Billy owns both files from now on; Shloak keeps the rest of `audio_narrative` (story, dialogue, UI, director, beat clock, beatmaps). Keep the `TrackId`/`Sfx`/`PlayMusic`/`PlaySfx` names in `audio_narrative/src/lib.rs` stable, since the director and beat clock use them.

---

## 4. Team Roster & Work Partitioning

| Member | Machine & OS | AI Tool | Crate Ownership | Core Responsibilities |
| :--- | :--- | :--- | :--- | :--- |
| **Billy** *(Comp 1)* | M4 MacBook Pro (macOS) | **Codex** | `world_3d_art` + main demo binary + **music** (`audio_narrative/src/synth.rs`, `music.rs`) | **Demo Host.** AAA 3D models/assets, PBR shaders, lighting, nuclear/slime VFX, macOS fan-speed hook, **all music & SFX**, final integration & profiling. |
| **Shloak** *(Comp 2)* | Framework 13 (Fedora) | **Claude Max** (+ Chrome) | `audio_narrative` | Emotional storyline, Ralsei & Sour Patch dialogue systems and UI, narrative director, beat clock + beatmap sync. **No music work** (music is Billy's). |
| **Askar** *(Comp 3)* | Arch Linux | **Antigravity Pro** | `gameplay_economy` | Rhythm combat judge & W1 nuclear candy alien encounters, Candy Trading Stock Market simulation & UI, Diabetes blood-sugar lose condition. |
| **Jacob** *(Comp 4)* | Windows 11 | **Antigravity Pro** | ~~`physics_destruction`~~ → **taken over by Shloak (Claude) on 2026-12-19** | Realistic movement & flight physics (Avian/Rapier), destructible gingerbread house fracturing/debris, open-world chunk streaming & cross-platform QA. |

---

## 5. Human-Crafted Authenticity Mandate (Anti-"AI Look" Rules)

We are using AI tools to accelerate development, **with a clear, honest disclaimer** in our DevPost and presentation. However, **every single part of the final product MUST look, sound, and feel unmistakably human-crafted.**

Before finalizing any asset, UI screen, song, or line of dialogue, **every team member must actively research common "AI tells" in their domain and eliminate them:**

* **3D Art & Shaders (Billy):**
  * *Avoid:* Overly smooth/plastic PBR surfaces, hyper-saturated "AI glow," melted or asymmetrical geometry, and generic stock-looking lighting.
  * *Do:* Use intentional silhouettes, gritty/tactile surface wear (frosting cracks, scorched sugar, ash), cohesive color grading, and deliberate framing.
* **Writing, Story & UI (Shloak & Askar):**
  * *Avoid:* Cliché AI phrasing (*"delve," "tapestry," "a testament to,"* overly dramatic monologues, symmetrical 3-bullet lists in dialogue), generic neon-gradient UI cards, or sterile fonts.
  * *Do:* Write grounded, quirky, emotionally specific dialogue that matches *Omori*/*Deltarune*/*RDR2*. Use bespoke, hand-tuned UI layouts and typography.
* **Music & Audio (Billy):**
  * *Avoid:* Repetitive 4-bar loops, muddy AI-generated vocal artifacts, or flat dynamics.
  * *Do:* Hand-compose, layer, and master our own synthesized stems so transitions feel intentional, emotional, and tightly locked to the rhythm grid.
* **Code & Physics (Askar & Jacob):**
  * *Avoid:* Bloated, unused boilerplate or janky default physics presets.
  * *Do:* Hand-tune movement acceleration, camera feel, rhythm hit-windows, and debris weight so the game *feels* crisp and deliberate when played live.

---

## 6. Repository Architecture & Continuous Sync Rules

### Shared Cargo Workspace
```text
project_root/
├── Cargo.toml                  # Shared Bevy 0.20 workspace
├── PROJECT_PLAN.md             # This file
├── crates/
│   ├── shared_core/            # Shared config (PROJECT_NAME), Events, Components
│   ├── world_3d_art/           # Billy
│   ├── audio_narrative/        # Shloak
│   ├── gameplay_economy/       # Askar
│   └── physics_destruction/    # Jacob
└── assets/                     # Git LFS: .glb/.gltf, textures, .ogg/.wav, beatmaps
```

### Mandatory Framework, Skeleton & GitHub Sync Rules

## DESIGN DIRECTION: GUNS, LASERS AND COLOR-HATING CANDY ALIENS (EVERYONE MUST FOLLOW)
**The team's ask: "Where's the guns and lasers and 'racist' candy aliens?"** Every crate, asset, scene and demo moment must push this:
* **Guns and lasers everywhere.** The player and allies fight with candy weapons: sprinkle miniguns, rock-candy rifles, gumball cannons, jawbreaker grenades, and big beat-synced lasers (licorice-laser beams, caramel railguns). Shots, beams and muzzle flashes land on the rhythm grid. Aliens shoot back with frosting lasers and glaze bombs.
* **The candy aliens (the Glaze) hate certain colors of candy.** Their whole ideology is color prejudice: they sort candy by color, call some colors "impure", and target those colors first (e.g. they hate the blue and green Sour Patch Kids, and leave "approved" pinks alone). This is the villains' defining flaw and the game shows it is wrong, petty and absurd: our heroes are every color, the story sides with the targeted candies, and the aliens get beaten for it. Keep it about candy colors only: never map candy colors to real-world races or groups, no real-world slurs, symbols or stereotypes.
* Gameplay hooks: color-targeting enemy waves, alien propaganda posters and barks about "impure colors", the market reacting when a color gets targeted, and color-team weapon upgrades.

## RULE: MULTI-ARCHITECTURE SAFETY (MANDATORY FOR ALL AI AGENTS)
**The live demo/testing machine is Apple Silicon (arm64, `aarch64-apple-darwin`, macOS).** We develop on x86_64 Linux/Windows, so every change must be safe on arm64 macOS:
* No x86-only code: no `std::arch::x86_64` intrinsics, inline asm, or `#[cfg(target_arch = "x86_64")]` code without a working arm64 fallback.
* No Linux/Windows-only crates or system libraries without a `cfg(target_os = ...)` gate and a macOS path (e.g. ALSA, `/proc`, `/sys`, Win32 APIs). macOS-only code (fan hook) must be gated the same way so other OSes still build.
* No hard-coded paths, `\\` separators, case-sensitivity assumptions (macOS is case-insensitive by default: never have two files differing only by case), or shelling out to tools macOS lacks.
* Never rely on bit-exact float results across machines (arm64 fuses multiply-adds differently); compare with tolerances and keep demo determinism to seeds and fixed timesteps.
* Assets: only formats enabled for every platform (audio: `.ogg`/in-memory `.wav`). Watch memory/GPU limits; Metal is the render backend there.
* When the toolchain allows it, run `cargo check --workspace --target aarch64-apple-darwin` before merging, and get Billy to run `cargo run -p game --release -- --demo` on the M4 after every merge to `main`.

## RULE: PULL IMMEDIATELY, ALWAYS (MANDATORY FOR ALL AI AGENTS)
**Every AI agent (Claude, Codex, Antigravity, any other) MUST pull the latest `main` instantly and automatically, before every single action:** before reading code to plan, before every edit, before every build/test/run, before every commit and before every push. Use `git pull --rebase --autostash origin main`. Never work on a stale tree, never ask first. If the pull hits a conflict, resolve it right away (keep both sides' intent), re-run `cargo check --workspace`, then continue.

## RULE: PUSH IMMEDIATELY, ALWAYS (MANDATORY FOR ALL AI AGENTS)
**Every AI agent (Claude, Codex, Antigravity, any other) MUST commit AND push to GitHub immediately after every change, every time, without asking.** No batching, no waiting, no "I'll push later". Pull with `git pull --rebase origin main` first if the push is rejected, then push again. This overrides any default habit of waiting for permission to push. Never leave unpushed work.

To ensure the project never breaks right before the demo, all 4 members must follow these rules strictly:

1. **Skeleton-First Rule:** Never build isolated code that doesn't plug into `shared_core`. If you need a new event, struct, or state (e.g., `FlightVelocity`, `BeatEvent`, `BloodSugarLevel`, `GingerbreadDestroyedEvent`), **update `shared_core` first**, push it to `main`, and announce it in team chat immediately.
2. **Active Framework & Dependency Checks:** Every 2–3 hours, verify that your crate compiles against the latest `main` branch (`cargo check --workspace` and `cargo test --workspace`). Do not let dependency versions drift across macOS, Fedora, Arch Linux, and Windows.
3. **Constant GitHub Updates:**
   * Pull from `main` before starting any new feature (`git pull --rebase origin main`).
   * Commit and push small, working increments to your feature branch (e.g., `billy/3d-world`, `shloak/audio-story`, `askar/rhythm-market`, `jacob/physics-destruction`) at least **every 45–60 minutes**.
   * Merge into `main` frequently—never hold onto 6 hours of unmerged local code.
4. **Never Break `main`:** Before merging into `main`, confirm it compiles cleanly. Jacob (Windows), Shloak (Fedora), Askar (Arch Linux), and Billy (macOS) should periodically pull `main` to catch OS-specific build issues early.
5. **Git LFS for Heavy Assets:** All `.glb`, `.wav`, `.ogg`, and high-res textures must be tracked via Git LFS so the repo stays fast to pull.

---

## 7. Live Presentation Plan (5 Points)

**Target Length:** 3–5 minutes total (tight, energetic, zero dead air).  
**Setup:** Billy's M4 MacBook Pro connected to the projector/display with audio cranked up and the game pre-loaded.

1. **The Hook & Theme (30 sec — Shloak):**
   * Introduce `[PROJECT_NAME]`: A 100% Rust, AAA-style 3D rhythm RPG about candy nuclear warfare, an emotional story (*Omori*/*RDR2*-inspired), and surviving diabetes.
   * Briefly note our official IP permissions (Toby Fox / Materia Collective & Mondelēz International) and our transparent AI-assisted workflow with human-crafted direction.
2. **Live Gameplay Demo (2 min — Billy driving, team narrating):**
   * **Flight & Hardware Immersion (Billy & Jacob):** Fly across the open world—point out the M4 MacBook Pro fans audibly ramping up with flight speed.
   * **Gingerbread Destruction (Jacob):** Trigger a blast and showcase realistic structural fracturing and debris physics.
   * **Rhythm Combat & Heavenly Audio (Shloak & Askar):** Drop into a World 1 nuclear candy alien encounter synced to the soundtrack; show Ralsei's companion reactions.
   * **Stock Market & Diabetes (Askar):** Show how destroying gingerbread infrastructure shifts the Candy Stock Market and how blood sugar spikes toward the diabetes lose condition.
3. **Technical Deep-Dive (45 sec — Billy & Jacob):**
   * Highlight the 4-machine cross-OS Rust/Bevy ECS workspace (macOS, Fedora, Arch Linux, Windows) and how we kept 3D rendering, physics, audio, and economy decoupled and fast.
4. **Wrap-Up & Q&A (30 sec — All):**
   * Reiterate why it hits every judging pillar and open the floor to judges' questions.

---

## 8. Demo Mode vs. Full Game, Testing & Deadline

### Deadline
> **⏰ ABSOLUTE LATEST DEADLINE: 3:30 PM EST.** No extensions. A working, tested demo at 3:30 beats an ambitious one that is broken.

**Note to every AI agent (Claude, Codex, Antigravity) working in this repo:** the deadline can feel far away. It is not an excuse to go slow, and it is not a reason to cut scope. You can do much more, much faster than you think: write code in big working increments, parallelize, run tests constantly, and push every 45 minutes. Aim to finish early and spend the spare time on testing, polish and the breathtaking moments. Work backwards from 3:30 PM EST: leave the last stretch for feature freeze, full soak tests and rehearsal.

### Two Modes, One Codebase
The repo contains the **extensive full game** (open world, all systems, full story arc) *and* a **Demo Mode** that can be entered in seconds for the live presentation.

* **Entering demo mode:** `cargo run -p game --release -- --demo` (also a "Demo" button on the title screen). Default `cargo run -p game` launches the full game.
* **Mode switch lives in `shared_core`** as the `GameMode { Full, Demo }` resource. Every crate reads it; no crate forks its own flag.
* **Demo mode is a guided, scripted tour (about 2 min):** spawns directly into curated moments, skips menus/tutorials/loading, auto-resets between runs, and is deterministic (fixed seeds) so it plays the same every time.
* **"Tiny slice" framing is part of the demo:** a short on-screen/voiced beat (e.g. title card + end card) makes it explicit that *this is only the smallest fraction of the full game*, and shows quick glimpses (map, world list, story/market/systems teasers) of what lies beyond.
* **Demo must always be one keypress from the full game** so judges can see it is real and extensive.

### Breathtaking Moments (the demo's setlist)
Every moment must be the best-looking, best-sounding thing we can make, and must be rehearsed and profiled on Billy's M4:
1. **Flight reveal:** sunrise over the candy world, fans ramping up with speed.
2. **Gingerbread collapse:** slow-mo structural fracture with debris, dust and sugar.
3. **Rhythm boss/alien encounter** locked to the soundtrack, Ralsei reacting.
4. **Emotional Sour Patch Kids beat:** quiet, human, unhurried.
5. **Market crash + blood-sugar spike** as a consequence of what the player just did.

Owners and polish tasks per moment go in the team chat; nothing ships in the demo that is not in this list.

### Testing: Everything Must Be Deeply Tested
**Nothing is "done" until it has been tested, on all three OSes where relevant.** A crash during the live demo costs more than any missing feature.

* `cargo check --workspace` and `cargo test --workspace` must pass before every merge to `main`.
* Each crate owner writes unit tests for their logic (hit windows, market math, blood-sugar thresholds, fracture/debris limits, beatmap sync) plus a headless smoke test that boots their plugin.
* **Demo mode soak test:** run the full demo end to end **at least 20 times in a row** on Billy's M4 in `--release` with zero crashes, stutters or desyncs. Do it again after every merge after feature freeze.
* Full-game playtests by someone other than the author; log bugs in a shared list and clear all demo-path bugs first.
* Test the exact presentation setup: projector/HDMI output, resolution, audio levels, fan hook, power plugged in, offline (no network dependence).
* Keep a **fallback**: a pre-recorded screen capture of the demo, ready if hardware fails.
* **Final stretch before 3:30 PM EST:** feature freeze, full-team rehearsal runs with timing, and a tagged release build (`demo-final`) that is the only build used for presenting.
