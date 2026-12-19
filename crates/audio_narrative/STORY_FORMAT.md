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
* Speaker names map to voices: `Ralsei` -> Companion, `Pip`, `Fizz`, `Lemmy`, `Kid` -> SourKid,
  `Old Tart` -> SourElder, any name starting with `Alien`/`Glaze` -> Alien, otherwise Generic.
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
