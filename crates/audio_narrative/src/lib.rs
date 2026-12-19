//! Music, SFX, beat clock, beatmaps, dialogue and story.
//!
//! Everything works with zero asset files: music and SFX are synthesized in
//! code (`synth`), the story is compiled in from `assets/story/*.story`.
//! Optional `.ogg` files in `assets/audio/` override synthesized tracks.

use bevy::prelude::*;

pub mod beat;
pub mod beatmap;
pub mod captions;
pub mod chapters;
pub mod dialogue;
pub mod director;
pub mod music;
pub mod story;
pub mod synth;
pub mod ui;

/// Music tracks. Each has a fixed tempo so the beat grid is exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackId {
    /// Title / "tiny slice" card: slow, heavenly pad.
    Title,
    /// Sunrise flight: big, soaring.
    Flight,
    /// World 1 rhythm encounter: driving, very clear beat.
    Battle,
    /// Sour Patch Kids break: quiet, unhurried, music-box/guitar feel.
    Lullaby,
    /// Market crash + sugar spike: tense, detuned.
    Crash,
    /// End card: warm resolution.
    End,
}

impl TrackId {
    pub const ALL: [TrackId; 6] = [
        TrackId::Title,
        TrackId::Flight,
        TrackId::Battle,
        TrackId::Lullaby,
        TrackId::Crash,
        TrackId::End,
    ];

    /// Name used in story files (`@music battle`) and for override files
    /// (`assets/audio/battle.ogg`).
    pub fn name(self) -> &'static str {
        match self {
            TrackId::Title => "title",
            TrackId::Flight => "flight",
            TrackId::Battle => "battle",
            TrackId::Lullaby => "lullaby",
            TrackId::Crash => "crash",
            TrackId::End => "end",
        }
    }

    pub fn from_name(s: &str) -> Option<TrackId> {
        Self::ALL.into_iter().find(|t| t.name() == s)
    }

    /// Tempo of the synthesized track. Beat 0 is at sample 0 of the file.
    pub fn bpm(self) -> f64 {
        match self {
            TrackId::Title => 72.0,
            TrackId::Flight => 100.0,
            TrackId::Battle => 128.0,
            TrackId::Lullaby => 66.0,
            TrackId::Crash => 140.0,
            TrackId::End => 80.0,
        }
    }

    /// Length in 4/4 bars. The synthesized file is exactly this long so it
    /// loops seamlessly on the beat grid.
    pub fn bars(self) -> u32 {
        match self {
            TrackId::Title => 8,
            TrackId::Flight => 16,
            TrackId::Battle => 32,
            TrackId::Lullaby => 8,
            TrackId::Crash => 16,
            TrackId::End => 8,
        }
    }

    pub fn length_secs(self) -> f64 {
        self.bars() as f64 * 4.0 * 60.0 / self.bpm()
    }
}

/// What the music module is playing right now. Written by `music`, read by
/// `beat` to drive `SongPosition`.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct NowPlaying {
    pub track: Option<TrackId>,
    /// The entity holding the `AudioPlayer`/`AudioSink` (None = silent).
    pub entity: Option<Entity>,
    /// `Time::elapsed_secs_f64()` when the track started (fallback clock).
    pub started_elapsed: f64,
}

/// One-shot sound effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sfx {
    /// Gingerbread wall cracking and falling.
    GingerbreadCrunch,
    /// Rhythm hit, perfect timing.
    HitPerfect,
    /// Rhythm hit, ok timing.
    HitGood,
    /// Rhythm miss.
    Miss,
    /// Alien slimed out.
    SlimeSplat,
    /// Market crash sting.
    MarketSting,
    /// Blood-sugar warning heartbeat.
    SugarWarning,
    /// Dialogue advance / UI confirm.
    UiConfirm,
    /// Title card / end card shimmer.
    Shimmer,
}

impl Sfx {
    pub const ALL: [Sfx; 9] = [
        Sfx::GingerbreadCrunch,
        Sfx::HitPerfect,
        Sfx::HitGood,
        Sfx::Miss,
        Sfx::SlimeSplat,
        Sfx::MarketSting,
        Sfx::SugarWarning,
        Sfx::UiConfirm,
        Sfx::Shimmer,
    ];
}

/// Per-speaker text "voice" (short blips played as letters appear).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceId {
    /// The companion: soft, warm, mid-high.
    Companion,
    /// Sour Patch Kids: small, bright, slightly sour (detuned).
    SourKid,
    /// Older/tired worker kid: lower, breathier.
    SourElder,
    /// Nuclear candy aliens: buzzy, ring-modulated.
    Alien,
    /// Anyone else.
    Generic,
}

impl VoiceId {
    pub const ALL: [VoiceId; 5] = [
        VoiceId::Companion,
        VoiceId::SourKid,
        VoiceId::SourElder,
        VoiceId::Alien,
        VoiceId::Generic,
    ];
}

/// Ask the music module to play a one-shot SFX.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct PlaySfx(pub Sfx);

/// Ask the music module to play one voice blip (dialogue typewriter).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct PlayVoiceBlip {
    pub voice: VoiceId,
    /// Varies pitch slightly per letter, deterministic.
    pub variant: u8,
}

/// Ask the music module to switch tracks (None = fade to silence).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct PlayMusic(pub Option<TrackId>);

pub struct AudioNarrativePlugin;

impl Plugin for AudioNarrativePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .add_message::<PlaySfx>()
            .add_message::<PlayVoiceBlip>()
            .add_message::<PlayMusic>()
            .init_resource::<NowPlaying>()
            .add_plugins((
                music::MusicPlugin,
                beat::BeatPlugin,
                beatmap::BeatmapPlugin,
                dialogue::DialoguePlugin,
                ui::DialogueUiPlugin,
                captions::CaptionsPlugin,
                director::NarrativeDirectorPlugin,
                chapters::ChapterPlugin,
            ));
    }
}
