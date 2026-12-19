# `.story` format (audio_narrative)

Story files live in `assets/story/*.story` and are compiled into the binary with
`include_str!` (so the demo never depends on files on disk). One file can hold
many scenes and bark pools. UTF-8, one statement per line.

```text
# comment (whole line only)

== scene_id                 start a scene (ids: lowercase, digits, underscore)
@music battle               switch music when the scene starts (title|flight|battle|lullaby|crash|end|none)
@card                       show this scene as a full-screen card (title/end cards), not a dialogue box
@auto 2.5                   in demo mode, auto-advance each line after it finishes typing + 2.5 s (default 1.6)
Ralsei [soft]: Line text.   a spoken line. [mood] is optional.
* Narration text.           narration (no speaker, no voice blips, italic)
(pause 1.2)                 wait 1.2 s with the box empty-ish (a beat of silence)
> Choice text -> other_id   a choice; consecutive `>` lines form one choice menu (max 4)
-> other_id                 jump to another scene (end of this one)
@end                        end of the scene (optional; a new `==` also ends it)

~~ pool_id                  a bark pool: short one-line reactions, played in order and cycling
Ralsei [worried]: Oh! Are you all right?
Ralsei: That one was close...
```

Rules
* Speaker names map to voices: `Ralsei` -> Companion, `Pip`, `Fizz`, `Lemmy`, `Kid`, `Taffy` -> SourKid,
  `Old Tart` -> SourElder, any name starting with `Alien`/`Glaze` -> Alien, `Mr. Brittle` and
  everyone else -> Generic.
  (The companion's display name comes from `shared_core::config::COMPANION_NAME`.)
* Moods (free text, shown as a small portrait tint/tag): `soft`, `happy`, `worried`, `sad`,
  `tired`, `angry`, `laughing`, `quiet`, `scared`, `determined`.
* Text may use `...` and `--` freely. Keep each line under ~140 characters (it must fit the box).
* Every `-> target` and choice target must name an existing scene (a test checks this).
* Banned "AI-tell" words in any line (a test fails on them): delve, tapestry, testament,
  "a symphony of", "in the realm of", embark, unwavering, "a beacon of", "navigate the complexities".

Required ids (the director plays these; tests check they exist)
* Cards: `demo_title`, `demo_end`
* Demo scenes: `flight_reveal`, `gingerbread_collapse`, `rhythm_intro`, `rhythm_won`, `rhythm_lost`,
  `sour_patch_break`, `market_crash`, `sugar_warning`, `sugar_critical`, `diabetes_game_over`
* Full game: `prologue` (first scene of the full game)
* Bark pools: `bark_flight`, `bark_gingerbread`, `bark_hit_perfect`, `bark_hit`, `bark_miss`,
  `bark_market`, `bark_sugar`, `bark_alien` (Glaze color-purity taunts, `Glaze...` speakers)

Files: `demo.story` (the demo only; it must never jump into another file), `world1.story`,
`world1_ch2.story` .. `world1_ch5.story`, `hints.story`. All are compiled in by
`story::BUILTIN_FILES`. A scene id may be defined in only one file (a test checks this).

Chapters (full game only, `src/chapters.rs`)
* World 1 has five chapters, chained with plain gotos (`lemmy_wrappers -> ch2_start`, ...).
  In the full game the dialogue stops instead of jumping into the next chapter's start scene,
  and a gameplay gate has to be met first. Then the Story page plays that start scene the
  next time it is open. The demo has no gates. `PATCH_STORY_TEST=1` turns the gates off.
* | Chapter | Starts at | Ends on | Gate before the next part |
  |---|---|---|---|
  | 1 Gumdrop Flats | `prologue` | `lemmy_wrappers` | fly 60 s |
  | 2 The Caramel Mill | `ch2_start` | `laser_take`, `laser_sure` | win 1 rhythm fight |
  | 3 After the Raid | `ch3_start` | `old_tart_story` | knock down 2 gingerbread houses |
  | 4 The Sorting Yard | `ch4_start` | `strike_now`, `strike_wait`, `strike_market` | play 180 s |
  | 5 Strike Night | `ch5_start` | `sugar_moon` | win 1 rhythm fight |
  | 5 (part 2) | `ch5_cable` | `world1_end` | none: World 1 is over |
* Every gate also opens by itself after 240 s of play (`GATE_FALLBACK_SECS`).
* An end scene's only exit is `-> <next chapter's start>` (none for `world1_end`). Every scene
  in a chapter that jumps to the next start, or dead-ends, must be listed as an end scene, and
  nothing may jump past the next chapter (tests check all of this).
* While a gate is locked, opening the Story page plays `hint_ch1` .. `hint_ch5` (`hints.story`);
  after World 1 it plays `hint_end`.
