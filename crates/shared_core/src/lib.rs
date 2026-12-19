//! Shared config, messages, resources and components used across crates.
//! Every type that more than one crate reads or writes lives here.
//!
//! Bevy 0.20 note: buffered events are called *messages*. Derive `Message`,
//! read them with `MessageReader<T>`, send them with `MessageWriter<T>`.
//! `SharedCorePlugin` registers every message below, so add it once (the
//! `game` binary does) and never call `add_message` for these types yourself.
pub mod config;
pub mod demo;

use bevy::prelude::*;

pub use demo::{DemoClock, DemoDirectorPlugin, DemoMoment, ExitDemoRequested};

/// Registers every shared message and resource. Safe to add more than once.
pub struct SharedCorePlugin;

impl Plugin for SharedCorePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<BeatEvent>()
            .add_message::<GingerbreadDestroyedEvent>()
            .add_message::<NarrativeCue>()
            .add_message::<CompanionLine>()
            // Also registered by DemoDirectorPlugin; registering here too means
            // crates can read it even when the demo director isn't loaded.
            .add_message::<ExitDemoRequested>()
            .add_message::<DestroyAt>()
            .init_resource::<GameMode>()
            .init_resource::<SongPosition>()
            .init_resource::<FlightVelocity>()
            .init_resource::<BloodSugarLevel>()
            .init_resource::<DialogueActive>()
            .init_resource::<Presenting>()
            .init_resource::<ActiveBeatmap>();
    }

    fn is_unique(&self) -> bool {
        false
    }
}

/// Emitted on every rhythm-grid beat (by `audio_narrative`'s beat clock).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatEvent {
    pub index: u64,
}

/// Where the music is right now. Written every frame by `audio_narrative`;
/// the rhythm judge reads this to score hits (compare `seconds` to note times).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SongPosition {
    /// Seconds since the current track's first beat (negative during count-in).
    pub seconds: f64,
    /// Fractional beat index (`seconds * bpm / 60`).
    pub beat: f64,
    pub bpm: f64,
    /// True while a track is actually playing.
    pub playing: bool,
}

impl Default for SongPosition {
    fn default() -> Self {
        Self {
            seconds: 0.0,
            beat: 0.0,
            bpm: 120.0,
            playing: false,
        }
    }
}

/// One note in a rhythm chart. `lane` 0..=3 maps to the four combat inputs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatNote {
    /// Beat index (fractional allowed, e.g. 4.5 = an eighth note).
    pub beat: f64,
    pub lane: u8,
}

/// A rhythm chart, written by `audio_narrative`, judged by `gameplay_economy`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Beatmap {
    pub name: String,
    pub bpm: f64,
    /// Seconds from the start of the audio file to beat 0.
    pub offset_secs: f64,
    pub notes: Vec<BeatNote>,
}

impl Beatmap {
    pub fn secs_per_beat(&self) -> f64 {
        60.0 / self.bpm
    }
    /// Song time (same clock as `SongPosition::seconds`) when `note` should be hit.
    pub fn note_time(&self, note: &BeatNote) -> f64 {
        note.beat * self.secs_per_beat()
    }
}

/// The chart for the encounter that is playing now (None outside encounters).
#[derive(Resource, Debug, Clone, Default)]
pub struct ActiveBeatmap(pub Option<Beatmap>);

/// The player-controlled entity (spawned by `physics_destruction`). Art
/// attaches models as children; combat reads its `Transform`.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Player;

/// The main gameplay camera (spawned by `physics_destruction` if none exists).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct PlayerCamera;

/// Apply destructive force at a point: guns, lasers, glaze bombs, explosions.
/// `physics_destruction` breaks gingerbread within `radius`.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct DestroyAt {
    pub position: Vec3,
    pub radius: f32,
    /// Roughly "metres per second" of push given to debris at the centre.
    pub force: f32,
}

/// Player flight speed (drives macOS fan modulation).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct FlightVelocity(pub f32);

/// 0.0 = healthy, 1.0 = critical diabetes (lose condition).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct BloodSugarLevel(pub f32);

#[derive(Message, Debug, Clone, Copy)]
pub struct GingerbreadDestroyedEvent {
    pub position: Vec3,
}

/// True while a dialogue box is on screen. Gameplay crates should ignore
/// player input (and may pause hazards) while this is true.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DialogueActive(pub bool);

/// "Something story-worthy just happened." Any crate may send one; the
/// narrative crate answers with companion barks, music changes or scenes.
#[derive(Message, Debug, Clone, PartialEq)]
pub enum NarrativeCue {
    FlightStarted,
    GingerbreadCollapsed,
    RhythmEncounterStarted,
    RhythmHit {
        perfect: bool,
    },
    RhythmMiss,
    RhythmEncounterWon,
    RhythmEncounterLost,
    /// A wave of Glaze aliens just spawned (gameplay sends this). The
    /// narrative answers with a color-purity taunt from `bark_alien`.
    GlazeWave,
    MarketCrash {
        commodity: String,
        percent_drop: f32,
    },
    /// Blood sugar crossed into the warning band (gameplay decides where).
    SugarWarning,
    SugarCritical,
    /// Lose condition hit.
    DiabetesGameOver,
    /// Start a named scene from the story script (see `assets/story/`).
    PlayScene(String),
}

/// A line of dialogue that just started showing. Other crates can use it for
/// lip flaps, camera framing, or ducking SFX.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct CompanionLine {
    pub speaker: String,
    pub text: String,
}

/// Live-pitch mode (`--present`): slides drawn over the running demo. The
/// `presentation` crate drives it; other crates only need to stay out of the
/// way while `slides_on_screen` is true (no demo hotkeys, no title card).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Presenting {
    pub active: bool,
    pub slides_on_screen: bool,
}

impl Presenting {
    pub fn from_args() -> Self {
        Self::from_arg_list(std::env::args())
    }

    pub fn from_arg_list<I: IntoIterator<Item = S>, S: AsRef<str>>(args: I) -> Self {
        let active = args.into_iter().any(|a| a.as_ref() == "--present");
        Self {
            active,
            slides_on_screen: active,
        }
    }
}

/// Full game vs. quick guided demo (`--demo`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    #[default]
    Full,
    Demo,
}

impl GameMode {
    pub fn from_args() -> Self {
        Self::from_arg_list(std::env::args())
    }

    pub fn from_arg_list<I: IntoIterator<Item = S>, S: AsRef<str>>(args: I) -> Self {
        // `--present` runs the demo too, with slides on top.
        if args
            .into_iter()
            .any(|a| matches!(a.as_ref(), "--demo" | "--present"))
        {
            GameMode::Demo
        } else {
            GameMode::Full
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_mode_is_full() {
        assert_eq!(GameMode::default(), GameMode::Full);
    }

    #[test]
    fn demo_flag_parsed() {
        assert_eq!(GameMode::from_arg_list(["game", "--demo"]), GameMode::Demo);
        assert_eq!(GameMode::from_arg_list(["game"]), GameMode::Full);
        assert_eq!(
            GameMode::from_arg_list(["game", "--present"]),
            GameMode::Demo
        );
        assert!(Presenting::from_arg_list(["game", "--present"]).active);
        assert!(!Presenting::from_arg_list(["game", "--demo"]).active);
    }

    #[test]
    fn plugin_registers_messages() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(SharedCorePlugin);
        app.world_mut().write_message(BeatEvent { index: 3 });
        app.update();
        assert!(app.world().contains_resource::<SongPosition>());
        assert!(app.world().contains_resource::<DialogueActive>());
    }
}
