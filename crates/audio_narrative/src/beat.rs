//! Beat clock: turns the playing track into `shared_core::SongPosition` and
//! one `shared_core::BeatEvent` per integer beat.
//!
//! Clock sources, in order of preference:
//! 1. The `AudioSink` of `NowPlaying.entity` (`position()`), unwrapped across
//!    loops and blended with the frame clock (the sink position is coarse).
//! 2. `Time` elapsed minus `NowPlaying.started_elapsed` (no audio device,
//!    headless tests, or the sink has not spawned yet).
//!
//! `SongPosition.seconds` is monotonic across loops (it does not wrap), and
//! is negative while `started_elapsed` lies in the future (count-in).

use crate::NowPlaying;
use bevy::audio::{AudioSink, AudioSinkPlayback};
use bevy::prelude::*;
use shared_core::{BeatEvent, SongPosition};
use std::ops::Range;

/// Most beats emitted in a single frame (guards against floods after a hitch).
pub const MAX_BEATS_PER_FRAME: u64 = 8;
/// Sink/frame disagreement above which the smoothed clock snaps to the sink.
pub const SNAP_THRESHOLD_SECS: f64 = 0.050;
/// Fraction of the sink error corrected per frame when below the threshold.
pub const CORRECTION_GAIN: f64 = 0.10;

pub fn song_seconds_to_beat(secs: f64, bpm: f64) -> f64 {
    secs * bpm / 60.0
}

pub fn beat_to_song_seconds(beat: f64, bpm: f64) -> f64 {
    beat * 60.0 / bpm
}

/// Integer beats `i >= 0` with `prev_beat < i <= new_beat`. Capped to the
/// latest [`MAX_BEATS_PER_FRAME`]. Empty on non-finite input, no progress,
/// or when `new_beat < 0`.
pub fn beats_crossed(prev_beat: f64, new_beat: f64) -> Range<u64> {
    if !prev_beat.is_finite() || !new_beat.is_finite() || new_beat < 0.0 || new_beat <= prev_beat {
        return 0..0;
    }
    let last = new_beat.floor() as u64;
    let first = if prev_beat < 0.0 {
        0
    } else {
        prev_beat.floor() as u64 + 1
    };
    if first > last {
        return 0..0;
    }
    let end = last + 1;
    let start = first.max(end.saturating_sub(MAX_BEATS_PER_FRAME));
    start..end
}

/// Where the current clock value came from (debugging).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockSource {
    #[default]
    None,
    Frame,
    Sink,
}

/// Internal state of the beat clock, public for debugging overlays.
#[derive(Resource, Debug, Clone, Default)]
pub struct BeatClockState {
    pub track: Option<crate::TrackId>,
    pub started_elapsed: f64,
    /// Smoothed, monotonic song time in seconds.
    pub song_secs: f64,
    /// Beat position at the previous frame (-1 right after a reset).
    pub prev_beat: f64,
    pub source: ClockSource,
    /// Last raw sink position seen.
    pub last_sink_raw: f64,
    /// Total beats emitted since the last reset.
    pub beats_emitted: u64,
}

/// Unwrap a raw sink position (which may wrap at loop boundaries or keep
/// counting) onto the timeline nearest to `reference`.
pub fn unwrap_sink(raw: f64, reference: f64, len: f64) -> f64 {
    if len <= 0.0 || !len.is_finite() {
        return raw;
    }
    let k = ((reference - raw) / len).round().max(0.0);
    raw + k * len
}

pub struct BeatPlugin;

impl Plugin for BeatPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .init_resource::<NowPlaying>()
            .init_resource::<BeatClockState>()
            .add_systems(Update, update_beat_clock);
    }
}

#[allow(clippy::too_many_arguments)]
fn update_beat_clock(
    time: Res<Time>,
    now: Res<NowPlaying>,
    mut state: ResMut<BeatClockState>,
    mut song: ResMut<SongPosition>,
    sinks: Query<&AudioSink>,
    strategy: Option<Res<bevy::time::TimeUpdateStrategy>>,
    mut beats: MessageWriter<BeatEvent>,
) {
    let Some(track) = now.track else {
        if state.track.is_some() || song.playing {
            *state = BeatClockState::default();
        }
        song.playing = false;
        song.seconds = 0.0;
        song.beat = 0.0;
        return;
    };

    let bpm = track.bpm();
    let len = track.length_secs();
    let elapsed = time.elapsed_secs_f64();
    let dt = time.delta_secs_f64();

    let fresh = state.track != Some(track) || state.started_elapsed != now.started_elapsed;
    let frame_clock = elapsed - now.started_elapsed;
    if fresh {
        *state = BeatClockState {
            track: Some(track),
            started_elapsed: now.started_elapsed,
            song_secs: frame_clock,
            prev_beat: -1.0,
            source: ClockSource::Frame,
            last_sink_raw: 0.0,
            beats_emitted: 0,
        };
    }

    // Accelerated playtests advance the chart with virtual time. A hardware
    // sink plays in wall time and would drag the beat back on every frame.
    let manual = matches!(
        strategy.as_deref(),
        Some(bevy::time::TimeUpdateStrategy::ManualDuration(_))
    );
    let sink_pos = now
        .entity
        .filter(|_| !manual)
        .and_then(|e| sinks.get(e).ok())
        .map(|s| s.position().as_secs_f64())
        .filter(|p| p.is_finite());

    match sink_pos {
        Some(raw) => {
            state.last_sink_raw = raw;
            if state.source != ClockSource::Sink {
                // First sink reading: adopt it if it disagrees with the frame clock.
                state.source = ClockSource::Sink;
            }
            if !fresh {
                state.song_secs += dt;
            }
            let target = unwrap_sink(raw, state.song_secs, len);
            let err = target - state.song_secs;
            if err.abs() > SNAP_THRESHOLD_SECS {
                state.song_secs = target;
            } else {
                state.song_secs += err * CORRECTION_GAIN;
            }
        }
        None => {
            state.source = ClockSource::Frame;
            state.song_secs = frame_clock;
        }
    }

    let beat = song_seconds_to_beat(state.song_secs, bpm);
    for index in beats_crossed(state.prev_beat, beat) {
        beats.write(BeatEvent { index });
        state.beats_emitted += 1;
    }
    // Never move prev_beat backwards (a snap back must not re-emit beats).
    if beat > state.prev_beat {
        state.prev_beat = beat;
    }

    song.seconds = state.song_secs;
    song.beat = beat;
    song.bpm = bpm;
    song.playing = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TrackId;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn conversions_round_trip() {
        assert!((song_seconds_to_beat(1.0, 120.0) - 2.0).abs() < 1e-12);
        assert!((beat_to_song_seconds(2.0, 120.0) - 1.0).abs() < 1e-12);
        let s = 3.37;
        assert!((beat_to_song_seconds(song_seconds_to_beat(s, 128.0), 128.0) - s).abs() < 1e-9);
    }

    #[test]
    fn crossed_basic() {
        assert_eq!(beats_crossed(0.2, 0.9), 0..0);
        assert_eq!(beats_crossed(0.9, 1.1), 1..2);
        assert_eq!(beats_crossed(0.5, 3.5), 1..4);
    }

    #[test]
    fn crossed_exact_boundaries() {
        // Landing exactly on a beat emits it; leaving it does not re-emit.
        assert_eq!(beats_crossed(0.5, 1.0), 1..2);
        assert_eq!(beats_crossed(1.0, 1.5), 0..0);
        assert_eq!(beats_crossed(1.0, 2.0), 2..3);
    }

    #[test]
    fn crossed_start_and_negative() {
        assert_eq!(beats_crossed(-1.0, 0.0), 0..1);
        assert_eq!(beats_crossed(-1.0, 0.3), 0..1);
        assert_eq!(beats_crossed(-1.0, -0.5), 0..0);
        assert_eq!(beats_crossed(-3.0, -0.1), 0..0);
        assert_eq!(beats_crossed(-0.5, 2.5), 0..3);
    }

    #[test]
    fn crossed_no_progress_or_backwards() {
        assert_eq!(beats_crossed(5.0, 5.0), 0..0);
        assert_eq!(beats_crossed(6.0, 2.0), 0..0);
        assert_eq!(beats_crossed(f64::NAN, 2.0), 0..0);
        assert_eq!(beats_crossed(1.0, f64::INFINITY), 0..0);
    }

    #[test]
    fn crossed_capped() {
        let r = beats_crossed(0.5, 1000.5);
        assert_eq!(r.end - r.start, MAX_BEATS_PER_FRAME);
        assert_eq!(r.end, 1001);
        let r = beats_crossed(-1.0, 100.0);
        assert_eq!(r, 93..101);
    }

    #[test]
    fn unwrap_handles_wrap_and_monotonic_sinks() {
        let len = 60.0;
        // wrapped sink: raw 1.0 while we are at 60.5 -> 61.0
        assert!((unwrap_sink(1.0, 60.5, len) - 61.0).abs() < 1e-9);
        // non-wrapping sink
        assert!((unwrap_sink(61.0, 60.5, len) - 61.0).abs() < 1e-9);
        // slightly behind the frame clock near the boundary: 59.9 at 60.02
        assert!((unwrap_sink(59.9, 60.02, len) - 59.9).abs() < 1e-9);
        // never negative loop count
        assert!((unwrap_sink(0.1, 0.0, len) - 0.1).abs() < 1e-9);
        // degenerate length
        assert_eq!(unwrap_sink(2.0, 9.0, 0.0), 2.0);
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .init_resource::<NowPlaying>()
            .init_resource::<Seen>()
            .add_plugins(BeatPlugin)
            .add_systems(Last, collect);
        app
    }

    #[derive(Resource, Default)]
    struct Seen(Vec<u64>);

    fn collect(mut r: MessageReader<BeatEvent>, mut seen: ResMut<Seen>) {
        for e in r.read() {
            seen.0.push(e.index);
        }
    }

    #[test]
    fn silent_when_nothing_plays() {
        let mut app = test_app();
        for _ in 0..60 {
            app.update();
        }
        assert!(app.world().resource::<Seen>().0.is_empty());
        let p = *app.world().resource::<SongPosition>();
        assert!(!p.playing);
        assert_eq!(p.seconds, 0.0);
    }

    #[test]
    fn battle_beats_match_128_bpm() {
        let mut app = test_app();
        app.world_mut().insert_resource(NowPlaying {
            track: Some(TrackId::Battle),
            entity: None,
            started_elapsed: 0.0,
        });
        for _ in 0..600 {
            app.update();
        }
        let seen = app.world().resource::<Seen>().0.clone();
        // 10 s at 128 bpm = 21.3 beats: indices 0..=21 (one frame of slack).
        assert!((21..=23).contains(&seen.len()), "got {}", seen.len());
        for (i, idx) in seen.iter().enumerate() {
            assert_eq!(*idx, i as u64, "beats must be consecutive and ordered");
        }
        let p = *app.world().resource::<SongPosition>();
        assert!(p.playing);
        assert_eq!(p.bpm, 128.0);
        assert!(p.seconds > 9.5 && p.seconds < 10.2, "seconds {}", p.seconds);
        assert!((p.beat - p.seconds * 128.0 / 60.0).abs() < 1e-9);
    }

    #[test]
    fn position_advances_monotonically() {
        let mut app = test_app();
        app.world_mut().insert_resource(NowPlaying {
            track: Some(TrackId::Title),
            entity: None,
            started_elapsed: 0.0,
        });
        let mut last = f64::NEG_INFINITY;
        for _ in 0..120 {
            app.update();
            let s = app.world().resource::<SongPosition>().seconds;
            assert!(s >= last);
            last = s;
        }
        assert!(last > 1.0);
    }

    #[test]
    fn track_switch_resets_index() {
        let mut app = test_app();
        app.world_mut().insert_resource(NowPlaying {
            track: Some(TrackId::Battle),
            entity: None,
            started_elapsed: 0.0,
        });
        for _ in 0..300 {
            app.update();
        }
        let before = app.world().resource::<Seen>().0.len();
        assert!(before > 8);
        app.world_mut().resource_mut::<Seen>().0.clear();
        let now_elapsed = app.world().resource::<Time>().elapsed_secs_f64();
        app.world_mut().insert_resource(NowPlaying {
            track: Some(TrackId::Flight),
            entity: None,
            started_elapsed: now_elapsed,
        });
        for _ in 0..120 {
            app.update();
        }
        let seen = app.world().resource::<Seen>().0.clone();
        assert_eq!(seen.first(), Some(&0), "index restarts at 0: {seen:?}");
        // 2 s at 100 bpm = 3.3 beats
        assert!((3..=5).contains(&seen.len()), "{seen:?}");
        assert_eq!(app.world().resource::<SongPosition>().bpm, 100.0);
    }

    #[test]
    fn count_in_has_negative_time_and_no_early_beats() {
        let mut app = test_app();
        app.world_mut().insert_resource(NowPlaying {
            track: Some(TrackId::Battle),
            entity: None,
            started_elapsed: 1.0,
        });
        for _ in 0..30 {
            app.update();
        }
        assert!(app.world().resource::<Seen>().0.is_empty());
        assert!(app.world().resource::<SongPosition>().seconds < 0.0);
        for _ in 0..90 {
            app.update();
        }
        assert!(!app.world().resource::<Seen>().0.is_empty());
    }

    #[test]
    fn stopping_music_silences_clock() {
        let mut app = test_app();
        app.world_mut().insert_resource(NowPlaying {
            track: Some(TrackId::Battle),
            entity: None,
            started_elapsed: 0.0,
        });
        for _ in 0..30 {
            app.update();
        }
        assert!(app.world().resource::<SongPosition>().playing);
        app.world_mut().insert_resource(NowPlaying::default());
        app.world_mut().resource_mut::<Seen>().0.clear();
        for _ in 0..60 {
            app.update();
        }
        assert!(!app.world().resource::<SongPosition>().playing);
        assert!(app.world().resource::<Seen>().0.is_empty());
    }

    #[test]
    fn missing_sink_entity_falls_back() {
        let mut app = test_app();
        let ghost = app.world_mut().spawn_empty().id();
        app.world_mut().despawn(ghost);
        app.world_mut().insert_resource(NowPlaying {
            track: Some(TrackId::Battle),
            entity: Some(ghost),
            started_elapsed: 0.0,
        });
        for _ in 0..60 {
            app.update();
        }
        let st = app.world().resource::<BeatClockState>();
        assert_eq!(st.source, ClockSource::Frame);
        assert!(st.song_secs > 0.5);
    }
}
