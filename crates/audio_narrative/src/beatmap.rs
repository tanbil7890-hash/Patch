//! Rhythm charts.
//!
//! # Text format (`assets/beatmaps/*.chart`)
//! ```text
//! # comment (also allowed after the header, between notes)
//! name: battle_w1
//! bpm: 128
//! offset: 0.0        # optional, seconds from file start to beat 0
//! notes:
//! 8 1                # beat lane   (beat may be fractional: 8.5)
//! 8.5 2
//! ```
//! Header keys come before `notes:`. Beats must be finite and >= 0, lanes
//! 0..=3, bpm > 0. Notes may be in any order (they are sorted) and exact
//! duplicates are dropped. Errors carry the 1-based line number.

use crate::{NowPlaying, TrackId};
use bevy::prelude::*;
use shared_core::{ActiveBeatmap, BeatNote, Beatmap};
use std::fmt;

/// Parse error. `line` is 1-based; 0 means the chart as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatmapError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for BeatmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "beatmap: {}", self.message)
        } else {
            write!(f, "beatmap line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for BeatmapError {}

fn err(line: usize, message: impl Into<String>) -> BeatmapError {
    BeatmapError {
        line,
        message: message.into(),
    }
}

/// Parse the text chart format described in the module docs.
pub fn parse_beatmap(src: &str) -> Result<Beatmap, BeatmapError> {
    let mut name = String::from("unnamed");
    let mut bpm: Option<f64> = None;
    let mut offset = 0.0;
    let mut in_notes = false;
    let mut notes: Vec<BeatNote> = Vec::new();

    for (i, raw) in src.lines().enumerate() {
        let ln = i + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if !in_notes {
            if line == "notes:" {
                in_notes = true;
                continue;
            }
            let Some((key, val)) = line.split_once(':') else {
                return Err(err(
                    ln,
                    format!("expected `key: value` or `notes:`, got `{line}`"),
                ));
            };
            let (key, val) = (key.trim(), val.trim());
            match key {
                "name" => name = val.to_string(),
                "bpm" => {
                    let v: f64 = val
                        .parse()
                        .map_err(|_| err(ln, format!("bad bpm `{val}`")))?;
                    if !v.is_finite() || v <= 0.0 {
                        return Err(err(ln, format!("bpm must be > 0, got {val}")));
                    }
                    bpm = Some(v);
                }
                "offset" => {
                    let v: f64 = val
                        .parse()
                        .map_err(|_| err(ln, format!("bad offset `{val}`")))?;
                    if !v.is_finite() {
                        return Err(err(ln, "offset must be finite"));
                    }
                    offset = v;
                }
                other => return Err(err(ln, format!("unknown header key `{other}`"))),
            }
        } else {
            let mut parts = line.split_whitespace();
            let (Some(b), Some(l), None) = (parts.next(), parts.next(), parts.next()) else {
                return Err(err(ln, format!("expected `beat lane`, got `{line}`")));
            };
            let beat: f64 = b.parse().map_err(|_| err(ln, format!("bad beat `{b}`")))?;
            if !beat.is_finite() || beat < 0.0 {
                return Err(err(ln, format!("beat must be finite and >= 0, got {b}")));
            }
            let lane: u8 = l.parse().map_err(|_| err(ln, format!("bad lane `{l}`")))?;
            if lane > 3 {
                return Err(err(ln, format!("lane must be 0..=3, got {lane}")));
            }
            notes.push(BeatNote { beat, lane });
        }
    }

    let bpm = bpm.ok_or_else(|| err(0, "missing `bpm:`"))?;
    if !in_notes {
        return Err(err(0, "missing `notes:` section"));
    }
    notes.sort_by(|a, b| a.beat.total_cmp(&b.beat).then(a.lane.cmp(&b.lane)));
    notes.dedup_by(|a, b| a.beat == b.beat && a.lane == b.lane);
    Ok(Beatmap {
        name,
        bpm,
        offset_secs: offset,
        notes,
    })
}

/// Serialize a chart to the text format (inverse of [`parse_beatmap`]),
/// with a `# bar N` comment before each bar (1-based, 4 beats per bar).
pub fn beatmap_to_text(map: &Beatmap) -> String {
    let mut s = String::new();
    s.push_str("# Rhythm chart. Format: see crates/audio_narrative/src/beatmap.rs.\n");
    s.push_str("# Lines are `beat lane` (lane 0..=3). Edit freely; tests keep it valid.\n");
    s.push_str(&format!(
        "name: {}\nbpm: {}\noffset: {}\nnotes:\n",
        map.name, map.bpm, map.offset_secs
    ));
    let mut last_bar = None;
    for n in &map.notes {
        let bar = (n.beat / 4.0).floor() as u64 + 1;
        if last_bar != Some(bar) {
            s.push_str(&format!("# bar {bar}\n"));
            last_bar = Some(bar);
        }
        s.push_str(&format!("{} {}\n", n.beat, n.lane));
    }
    s
}

/// One bar of a phrase: `(beat within bar, lane)`.
type Bar<'a> = &'a [(f64, u8)];

fn put(notes: &mut Vec<BeatNote>, bar0: u32, bar: Bar) {
    for &(b, lane) in bar {
        notes.push(BeatNote {
            beat: bar0 as f64 * 4.0 + b,
            lane,
        });
    }
}

/// Eight eighth notes from a lane list.
fn eighths(lanes: [u8; 8]) -> Vec<(f64, u8)> {
    lanes
        .iter()
        .enumerate()
        .map(|(i, &l)| (i as f64 * 0.5, l))
        .collect()
}

/// Eighths whose final eighth splits into two sixteenths (a pickup into the next bar).
fn eighths_pickup(lanes: [u8; 8], extra: u8) -> Vec<(f64, u8)> {
    let mut v = eighths(lanes);
    v.push((3.75, extra));
    v
}

/// The hand-designed code version of the Battle chart (128 bpm, 32 bars).
/// Bars are 0-indexed here; bars 0-1 are the silent count-in.
pub fn battle_chart_code() -> Beatmap {
    let mut n = Vec::new();

    // Bars 2-3: half notes, learn the lanes.
    put(&mut n, 2, &[(0.0, 1), (2.0, 2)]);
    put(&mut n, 3, &[(0.0, 0), (2.0, 3)]);
    // Bars 4-7: easy quarters, a gentle up-down shape.
    put(&mut n, 4, &[(0.0, 0), (1.0, 1), (2.0, 2), (3.0, 3)]);
    put(&mut n, 5, &[(0.0, 3), (1.0, 2), (2.0, 1), (3.0, 0)]);
    put(&mut n, 6, &[(0.0, 0), (1.0, 2), (2.0, 1), (3.0, 3)]);
    put(&mut n, 7, &[(0.0, 3), (1.0, 1), (2.0, 2), (3.0, 0)]);
    // Bars 8-11: eighths join in.
    put(
        &mut n,
        8,
        &[(0.0, 0), (1.0, 1), (1.5, 2), (2.0, 3), (3.0, 2), (3.5, 1)],
    );
    put(
        &mut n,
        9,
        &[(0.0, 0), (0.5, 1), (1.0, 2), (2.0, 3), (2.5, 2), (3.0, 1)],
    );
    put(&mut n, 10, &eighths([0, 1, 2, 3, 3, 2, 1, 0]));
    put(
        &mut n,
        11,
        &[(0.0, 1), (1.0, 2), (2.0, 0), (2.5, 1), (3.0, 3), (3.5, 2)],
    );
    // Bars 12-15: syncopation, notes pushed onto the off-beats.
    put(&mut n, 12, &[(0.0, 0), (1.5, 1), (2.5, 2), (3.0, 3)]);
    put(
        &mut n,
        13,
        &[(0.5, 2), (1.0, 1), (2.0, 0), (2.5, 3), (3.5, 1)],
    );
    put(
        &mut n,
        14,
        &[(0.0, 0), (0.5, 1), (1.5, 2), (2.0, 3), (3.0, 2), (3.5, 1)],
    );
    put(
        &mut n,
        15,
        &[(0.0, 0), (1.0, 1), (1.5, 2), (2.5, 3), (3.0, 0)],
    );
    // Bars 16-19: call (lanes 0/1) and response (lanes 2/3), second pair busier.
    put(&mut n, 16, &[(0.0, 0), (1.0, 1), (1.5, 0), (2.0, 1)]);
    put(&mut n, 17, &[(0.0, 3), (1.0, 2), (1.5, 3), (2.0, 2)]);
    put(
        &mut n,
        18,
        &[(0.0, 0), (0.5, 1), (1.0, 0), (1.5, 1), (2.0, 0), (3.0, 1)],
    );
    put(
        &mut n,
        19,
        &[(0.0, 3), (0.5, 2), (1.0, 3), (1.5, 2), (2.0, 3), (3.0, 2)],
    );
    // Bars 20-21: the break. Silence; breathe.
    // Bars 22-23: gentle return.
    put(&mut n, 22, &[(0.0, 0), (2.0, 3)]);
    put(&mut n, 23, &[(0.0, 1), (1.0, 2), (2.0, 1), (3.0, 2)]);
    // Bars 24-27: finale, steady eighths in flowing shapes.
    put(&mut n, 24, &eighths([0, 1, 2, 1, 0, 1, 2, 3]));
    put(&mut n, 25, &eighths([3, 2, 1, 2, 3, 2, 1, 0]));
    put(&mut n, 26, &eighths([0, 1, 0, 2, 1, 2, 3, 2]));
    put(&mut n, 27, &eighths([3, 2, 3, 1, 2, 1, 0, 1]));
    // Bars 28-30: eighths with a sixteenth pickup into each next bar.
    put(&mut n, 28, &eighths_pickup([0, 1, 2, 3, 2, 1, 0, 1], 2));
    put(&mut n, 29, &eighths_pickup([3, 2, 1, 0, 1, 2, 3, 2], 1));
    put(&mut n, 30, &eighths_pickup([0, 2, 1, 3, 1, 2, 0, 1], 3));
    // Bar 31: closing run and a final hit.
    put(
        &mut n,
        31,
        &[
            (0.0, 0),
            (0.5, 1),
            (1.0, 2),
            (1.5, 3),
            (2.0, 2),
            (2.5, 1),
            (3.0, 0),
        ],
    );

    // The code builder pushes in bar order, so notes are already sorted;
    // sort anyway to keep the invariant explicit.
    n.sort_by(|a, b| a.beat.total_cmp(&b.beat).then(a.lane.cmp(&b.lane)));
    Beatmap {
        name: "battle_w1".into(),
        bpm: 128.0,
        offset_secs: 0.0,
        notes: n,
    }
}

const BATTLE_CHART_SRC: &str = include_str!("../../../assets/beatmaps/battle_w1.chart");

/// The Battle chart: the checked-in text file, falling back to the code
/// version if the file fails to parse.
pub fn battle_chart() -> Beatmap {
    match parse_beatmap(BATTLE_CHART_SRC) {
        Ok(m) if !m.notes.is_empty() => m,
        _ => battle_chart_code(),
    }
}

/// The chart for a track, if it has one.
pub fn chart_for(track: TrackId) -> Option<Beatmap> {
    match track {
        TrackId::Battle => Some(battle_chart()),
        _ => None,
    }
}

/// Keeps `ActiveBeatmap` in step with `NowPlaying.track`.
pub struct BeatmapPlugin;

impl Plugin for BeatmapPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .init_resource::<NowPlaying>()
            .add_systems(Update, sync_active_beatmap);
    }
}

fn sync_active_beatmap(
    now: Res<NowPlaying>,
    mut active: ResMut<ActiveBeatmap>,
    mut last: Local<Option<Option<TrackId>>>,
) {
    if *last == Some(now.track) {
        return;
    }
    *last = Some(now.track);
    active.0 = now.track.and_then(chart_for);
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "# hi\nname: t\nbpm: 120\noffset: 0.5\nnotes:\n2 1\n1 0 # first\n1.5 3\n";

    #[test]
    fn parses_and_sorts() {
        let m = parse_beatmap(GOOD).unwrap();
        assert_eq!(m.name, "t");
        assert_eq!(m.bpm, 120.0);
        assert_eq!(m.offset_secs, 0.5);
        let beats: Vec<f64> = m.notes.iter().map(|n| n.beat).collect();
        assert_eq!(beats, vec![1.0, 1.5, 2.0]);
        assert_eq!(m.notes[1].lane, 3);
    }

    #[test]
    fn duplicates_removed_but_same_beat_other_lane_kept() {
        let m = parse_beatmap("bpm: 100\nnotes:\n1 0\n1 0\n1 1\n").unwrap();
        assert_eq!(m.notes.len(), 2);
    }

    #[test]
    fn defaults() {
        let m = parse_beatmap("bpm: 90\nnotes:\n").unwrap();
        assert_eq!(m.name, "unnamed");
        assert_eq!(m.offset_secs, 0.0);
        assert!(m.notes.is_empty());
    }

    #[test]
    fn errors_carry_line_numbers() {
        let e = parse_beatmap("bpm: 120\nnotes:\n1 0\n2 4\n").unwrap_err();
        assert_eq!(e.line, 4);
        assert!(e.message.contains("lane"));
        let e = parse_beatmap("bpm: 120\nnotes:\n-1 0\n").unwrap_err();
        assert_eq!(e.line, 3);
        let e = parse_beatmap("bpm: 0\nnotes:\n").unwrap_err();
        assert_eq!(e.line, 1);
        let e = parse_beatmap("bpm: abc\n").unwrap_err();
        assert_eq!(e.line, 1);
        let e = parse_beatmap("bpm: 120\nnotes:\n1\n").unwrap_err();
        assert_eq!(e.line, 3);
        let e = parse_beatmap("bpm: 120\nnotes:\n1 0 2\n").unwrap_err();
        assert_eq!(e.line, 3);
        let e = parse_beatmap("bpm: 120\nwat: 1\nnotes:\n").unwrap_err();
        assert_eq!(e.line, 2);
        let e = parse_beatmap("bpm: 120\nnotes:\nx 0\n").unwrap_err();
        assert_eq!(e.line, 3);
        let e = parse_beatmap("bpm: 120\nnotes:\n1 -1\n").unwrap_err();
        assert_eq!(e.line, 3);
        let e = parse_beatmap("bpm: 120\nnotes:\nNaN 1\n").unwrap_err();
        assert_eq!(e.line, 3);
    }

    #[test]
    fn missing_sections_error() {
        assert_eq!(parse_beatmap("notes:\n1 0\n").unwrap_err().line, 0);
        assert_eq!(parse_beatmap("bpm: 120\n1 0\n").unwrap_err().line, 2);
        assert_eq!(parse_beatmap("bpm: 120\n").unwrap_err().line, 0);
        assert_eq!(parse_beatmap("").unwrap_err().line, 0);
        assert!(parse_beatmap("")
            .unwrap_err()
            .to_string()
            .contains("beatmap"));
    }

    #[test]
    fn round_trip() {
        let m = battle_chart_code();
        let text = beatmap_to_text(&m);
        assert_eq!(parse_beatmap(&text).unwrap(), m);
    }

    #[test]
    fn checked_in_file_matches_code() {
        let parsed = parse_beatmap(BATTLE_CHART_SRC).expect("battle_w1.chart parses");
        assert_eq!(
            parsed,
            battle_chart_code(),
            "regenerate with: cargo test -p audio_narrative write_chart_file -- --ignored"
        );
    }

    /// Regenerates assets/beatmaps/battle_w1.chart from the code version.
    #[test]
    #[ignore]
    fn write_chart_file() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/beatmaps/battle_w1.chart"
        );
        std::fs::write(path, beatmap_to_text(&battle_chart_code())).unwrap();
    }

    #[test]
    fn battle_chart_properties() {
        let m = battle_chart();
        assert_eq!(m.bpm, TrackId::Battle.bpm());
        assert!(
            (120..=200).contains(&m.notes.len()),
            "{} notes",
            m.notes.len()
        );
        let first = m.notes.first().unwrap().beat;
        assert!(first >= 8.0, "starts after 2-bar count-in, got {first}");
        let last = m.notes.last().unwrap().beat;
        assert!(last < TrackId::Battle.bars() as f64 * 4.0);
        for w in m.notes.windows(2) {
            assert!(w[0].beat <= w[1].beat, "sorted");
            assert!(
                w[1].beat - w[0].beat >= 0.25 - 1e-9,
                "min 16th spacing at {:?}",
                w
            );
        }
        assert!(m.notes.iter().all(|n| n.lane <= 3));
        for lane in 0..4 {
            assert!(
                m.notes.iter().filter(|n| n.lane == lane).count() >= 20,
                "lane {lane} used enough"
            );
        }
        // the break (bars 20-21 zero-indexed = beats 80..88) is empty
        assert!(!m.notes.iter().any(|n| n.beat >= 80.0 && n.beat < 88.0));
        // finale is denser than the opening phrase
        let dense = |a: f64, b: f64| m.notes.iter().filter(|n| n.beat >= a && n.beat < b).count();
        assert!(dense(96.0, 128.0) > 2 * dense(16.0, 48.0) / 2);
        assert!(dense(96.0, 128.0) > dense(8.0, 40.0));
    }

    #[test]
    fn note_times_use_same_clock() {
        let m = battle_chart();
        let n = m.notes[0];
        assert!((m.note_time(&n) - n.beat * 60.0 / 128.0).abs() < 1e-9);
    }

    #[test]
    fn chart_for_tracks() {
        assert!(chart_for(TrackId::Battle).is_some());
        for t in TrackId::ALL {
            if t != TrackId::Battle {
                assert!(chart_for(t).is_none());
            }
        }
    }

    #[test]
    fn plugin_switches_active_beatmap() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .init_resource::<NowPlaying>()
            .add_plugins(BeatmapPlugin);
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<ActiveBeatmap>().0.is_none());
        app.world_mut().resource_mut::<NowPlaying>().track = Some(TrackId::Battle);
        app.update();
        let name = app
            .world()
            .resource::<ActiveBeatmap>()
            .0
            .as_ref()
            .map(|m| m.name.clone());
        assert_eq!(name.as_deref(), Some("battle_w1"));
        app.world_mut().resource_mut::<NowPlaying>().track = Some(TrackId::Lullaby);
        app.update();
        assert!(app.world().resource::<ActiveBeatmap>().0.is_none());
    }

    #[test]
    fn smoke_beat_and_beatmap_plugins() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .add_message::<crate::PlaySfx>()
            .add_message::<crate::PlayVoiceBlip>()
            .add_message::<crate::PlayMusic>()
            .init_resource::<NowPlaying>()
            .add_plugins((crate::beat::BeatPlugin, BeatmapPlugin));
        app.world_mut().resource_mut::<NowPlaying>().track = Some(TrackId::Battle);
        for _ in 0..60 {
            app.update();
        }
        assert!(app.world().resource::<ActiveBeatmap>().0.is_some());
        assert!(app.world().resource::<shared_core::SongPosition>().playing);
    }
}
