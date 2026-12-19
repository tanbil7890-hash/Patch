# Compile & Test Hand-Off for Shloak (`gameplay_economy`)

- **Branch:** `askar/rhythm-market` (based on `origin/main` at `7f9e559`)
- **Crate to compile & test:** `gameplay_economy` (and full `--workspace` check before merging to `main`)
- **Scope:** Zero edits outside `crates/gameplay_economy/` plus this doc. No new external dependencies were added to `crates/gameplay_economy/Cargo.toml`.

> `main` was intentionally left untouched so everyone else stays on a guaranteed-green build until Shloak's computer compiles and verifies this branch.

---

## Files to Compile

Total: **3,649 lines** across `crates/gameplay_economy/`.

| File | Lines | Status | Responsibility | Tests |
| :--- | :---: | :---: | :--- | :--- |
| `crates/gameplay_economy/Cargo.toml` | 8 | Unchanged | Depends only on workspace `bevy` (0.20.1) and `shared_core` | — |
| `crates/gameplay_economy/src/lib.rs` | 210 | Modified | `GameplayEconomyPlugin` wiring all submodules | 5 integration tests (headless smoke in Full & Demo, gingerbread collapse cascade, 20-loop demo soak using `TimeUpdateStrategy::ManualDuration`, banned AI-tell copy check, `NarrativeCue` flow via `SeenCues`) |
| `crates/gameplay_economy/src/rhythm.rs` | 1,076 | New | 4-lane beat-synced judge (`D`/`F`/`J`/`K`), candy guns & lasers (Licorice-Laser Beam, Sprinkle Minigun, Rock-Candy Rifle, Gumball Cannon), Caramel Railgun overcharge, Jawbreaker Grenades, `[Q]`/`Tab` weapon switch, `[U]` Color-Team upgrades, color-targeting Glazer waves with frosting lasers & glaze bombs, hot-adopts `ActiveBeatmap` & `SongPosition` with 128 BPM fallback, demo auto-play with instant manual takeover, `[`/`]` latency calibration | 5 unit tests |
| `crates/gameplay_economy/src/market.rs` | 756 | New | *Confectionery Board* live exchange with 6 tickers (`GNGR`, `SOUR`, `GLAZ`, `LICR`, `BLUE`, `INSL`), deterministic fixed-timestep ticks, reactions to `GingerbreadDestroyedEvent`, color targeting, combat wins, and sugar panics, `[M]` terminal toggle, `[B]`/`[X]`/`[V]` trading, `[C]` surplus candy snack, `[I]` Bitter Tea | 4 unit tests |
| `crates/gameplay_economy/src/diabetes.rs` | 476 | New | Writes `shared_core::BloodSugarLevel`, maps to 85–400 mg/dL, hysteresis cues (`SugarWarning`/`SugarCritical`/`DiabetesGameOver`), `FlightVelocity` cardio burn, `DialogueActive` hazard pause, Demo-mode critical cap (`0.94`), Full-mode `[R]` restart | 5 unit tests |
| `crates/gameplay_economy/src/demo.rs` | 140 | New | `DemoMoment` coordinator for Moments #3 (`RhythmEncounter`) and #5 (`MarketCrash`), deterministic `DEMO_SEED` loop resets, `ExitDemoRequested` cleanup | Covered by 20-loop soak test in `lib.rs` |
| `crates/gameplay_economy/src/ui.rs` | 904 | New | Bevy 0.20.1 editorial broadsheet HUD: top-left vintage glucometer, right-side Confectionery Board with Unicode sparklines, center-upper 4-lane rhythm highway with pre-allocated note pool (leaves bottom dialogue box unobstructed), Full-mode Diabetes Crisis modal; headless-safe | Covered by headless smoke & soak tests |
| `crates/gameplay_economy/src/rng.rs` | 79 | New | Cross-architecture deterministic SplitMix64 PRNG with zero external crates | 2 unit tests |

**Total automated tests in `gameplay_economy`:** 21 tests.

---

## `shared_core` Integration Summary

- **Resources read/written:** `GameMode`, `DemoMoment`, `DemoClock`, `SongPosition`, `ActiveBeatmap`, `FlightVelocity`, `BloodSugarLevel`, `DialogueActive`
- **Messages read/written:** `GingerbreadDestroyedEvent`, `NarrativeCue`, `ExitDemoRequested`
- **Ready for follow-up wiring after merge:** `NarrativeCue::GlazeWave` and `DestroyAt` (added to `shared_core` on `main` in `7f9e559`) are not yet emitted by `rhythm.rs` and can be wired up right after this branch compiles cleanly.

---

## Compile, Test & Merge Commands for Shloak

```bash
git fetch origin
git checkout askar/rhythm-market
git pull --rebase origin main
cargo check --workspace
cargo test -p gameplay_economy
cargo test --workspace

# Optional macOS arm64 check (if target is installed):
cargo check --workspace --target aarch64-apple-darwin

# Optional live demo check:
cargo run -p game -- --demo
```

Once everything compiles and passes, merge into `main` and push:

```bash
git checkout main
git pull --rebase origin main
git merge askar/rhythm-market
git push origin main
```

---

## Multi-Architecture Safety Checklist

- [x] Zero `std::arch::x86_64` intrinsics, inline asm, or x86-only code paths
- [x] Zero OS-specific crates or system APIs (no ALSA, `/proc`, `/sys`, Win32)
- [x] Zero external RNG crates (uses built-in SplitMix64 in `rng.rs`)
- [x] Deterministic fixed-seed simulation using `shared_core::config::DEMO_SEED`
- [x] Float assertions in unit tests use tolerances rather than bit-exact equality
- [x] No asset files requiring platform-specific decoders added

---

## Result from Shloak (2026-12-19): compiled, fixed, merged into `main` at `ff427d4`

Compiled and tested on Shloak's desktop (rebased on `main`, including Billy's latest). `cargo test --workspace`: **174 passed, 0 failed, 0 warnings**, including all 21 `gameplay_economy` tests. Three fixes were needed:

1. **Startup crash (Bevy error B0002):** `market_world_reaction_system` had both a `MessageReader<NarrativeCue>` and a `MessageWriter<NarrativeCue>`. Bevy 0.20 forbids that and panics when the app starts. Fixed with `ParamSet<(MessageReader<NarrativeCue>, MessageWriter<NarrativeCue>)>`: read first, then write. **Remember this rule:** never read and write the same message type in one system without a `ParamSet`.
2. **"Message not initialized":** `ExitDemoRequested` was only registered by `DemoDirectorPlugin`, so tests without it crashed. It's now also registered by `SharedCorePlugin` and re-exported as `shared_core::ExitDemoRequested`.
3. **Soak test:** the demo peaked at sugar 0.778, under `CRITICAL_THRESHOLD` (0.80), so the critical cue never fired. The demo aftershock spike went from 0.34 to 0.42 (peak about 0.86; `DEMO_CRITICAL_CAP` still clamps, so there's no game over in the demo).

## Next time you need something compiled

Use **`BUILD_REQUESTS.md`** at the repo root: add a line like `- [ ] cargo test -p gameplay_economy`, push, and the build bot compiles it on the desktop and pushes the result back within a couple of minutes. The table there says which command to use for which change.
