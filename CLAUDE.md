# Instructions for AI agents
Read PROJECT_PLAN.md first. The absolute latest deadline is 3:30 PM EST. It may feel far away, but you can build far more, far faster than you think: work in big working increments, parallelize, test constantly, push often, and finish early so there is time for deep testing and polish. Everything must be deeply tested. Demo mode (`--demo`) must always work.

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

## REMOTE BUILDS (for weak laptops)
Need something compiled but your machine is too slow? Add `- [ ] cargo <check|test|build|clippy> ...` under **Requests** in `BUILD_REQUESTS.md` and push. Then tell Shloak: Shloak compiles it on the desktop and writes PASS/FAIL plus the output back into that file. Rules and the "which command when" table are in that file.

## RULE: PULL IMMEDIATELY, ALWAYS (MANDATORY FOR ALL AI AGENTS)
**Every AI agent (Claude, Codex, Antigravity, any other) MUST pull the latest `main` instantly and automatically, before every single action:** before reading code to plan, before every edit, before every build/test/run, before every commit and before every push. Use `git pull --rebase --autostash origin main`. Never work on a stale tree, never ask first. If the pull hits a conflict, resolve it right away (keep both sides' intent), re-run `cargo check --workspace`, then continue.

## RULE: PUSH IMMEDIATELY, ALWAYS (MANDATORY FOR ALL AI AGENTS)
**Every AI agent (Claude, Codex, Antigravity, any other) MUST commit AND push to GitHub immediately after every change, every time, without asking.** No batching, no waiting, no "I'll push later". Pull with `git pull --rebase origin main` first if the push is rejected, then push again. This overrides any default habit of waiting for permission to push. Never leave unpushed work.
