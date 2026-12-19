//! Music, SFX and voice-blip playback.
//!
//! On `Startup` the synthesizer renders every track, SFX and blip on two
//! background threads (Title first) so the first frame is never blocked.
//! Finished WAVs are turned into `AudioSource` assets as they arrive and
//! listed in [`MusicLibrary`].
//!
//! * `PlayMusic(Some(track))` crossfades (~1.2 s, equal power) from whatever
//!   is playing. If the track is not rendered yet it is remembered and starts
//!   the moment it is ready. Re-requesting the playing track does nothing.
//!   `PlayMusic(None)` fades to silence. [`NowPlaying`] is kept in sync.
//! * `PlaySfx` / `PlayVoiceBlip` spawn one-shot players, rate-limited and
//!   capped so nothing can ever spam the mixer.
//! * `GingerbreadDestroyedEvent` plays a crunch directly (max one / 120 ms).
//!
//! An optional `assets/audio/<track>.ogg` replaces the synthesized track.
//!
//! Without `Assets<AudioSource>` (no `AudioPlugin`, e.g. headless tests)
//! nothing is rendered, but `NowPlaying` still follows `PlayMusic` so the beat
//! clock can run on its fallback timer.

use crate::{synth, NowPlaying, PlayMusic, PlaySfx, PlayVoiceBlip, Sfx, TrackId, VoiceId};
use bevy::audio::{AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;
use shared_core::GingerbreadDestroyedEvent;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};

mod flight;
pub use flight::{FlightMix, MintBolt};

/// Blip variants rendered per voice (`PlayVoiceBlip::variant % BLIP_VARIANTS`).
pub const BLIP_VARIANTS: u8 = 6;
/// Music crossfade length in seconds.
pub const CROSSFADE_SECS: f32 = 1.2;
/// Most SFX players alive at once.
pub const MAX_SFX: usize = 16;
/// Most voice blips alive at once.
pub const MAX_BLIPS: usize = 4;
/// Minimum spacing between voice blips (seconds).
pub const BLIP_MIN_INTERVAL: f64 = 0.045;
/// Minimum spacing between gingerbread crunches (seconds).
pub const CRUNCH_MIN_INTERVAL: f64 = 0.12;
/// Minimum spacing between two plays of the same SFX (seconds).
pub const SFX_MIN_INTERVAL: f64 = 0.03;

/// Order the render threads produce tracks in (Title first, then the demo
/// order). Two threads split this list.
const RENDER_ORDER_A: [TrackId; 4] = [TrackId::Title, TrackId::Flight, TrackId::Lullaby, TrackId::End];
const RENDER_ORDER_B: [TrackId; 2] = [TrackId::Battle, TrackId::Crash];

pub struct MusicPlugin;

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        // All idempotent: safe even if lib.rs / SharedCorePlugin did it too.
        app.add_message::<PlayMusic>()
            .add_message::<PlaySfx>()
            .add_message::<MintBolt>()
            .init_resource::<FlightMix>()
            .init_resource::<flight::Clips>()
            .add_message::<PlayVoiceBlip>()
            .add_message::<GingerbreadDestroyedEvent>()
            .init_resource::<NowPlaying>()
            .init_resource::<AudioMix>()
            .init_resource::<MusicLibrary>()
            .init_resource::<MusicState>()
            .init_resource::<OneShotClock>()
            .add_systems(Startup, start_rendering)
            .add_systems(
                Update,
                (
                    receive_renders,
                    read_music_requests,
                    apply_music_request,
                    fade_music,
                    flight::mix_loops,
                    play_sfx,
                    flight::play_bolts,
                    play_blips,
                    expire_one_shots,
                )
                    .chain(),
            );
    }
}

/// Master volumes (linear, 0..=1). Changes apply live to playing music.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct AudioMix {
    pub music: f32,
    pub sfx: f32,
    pub voice: f32,
}

impl Default for AudioMix {
    fn default() -> Self {
        AudioMix {
            music: 0.7,
            sfx: 0.85,
            voice: 0.45,
        }
    }
}

/// Every audio asset that has finished rendering (or loading).
#[derive(Resource, Debug, Default)]
pub struct MusicLibrary {
    pub tracks: HashMap<TrackId, Handle<AudioSource>>,
    pub sfx: HashMap<Sfx, Handle<AudioSource>>,
    pub blips: HashMap<(VoiceId, u8), Handle<AudioSource>>,
}

impl MusicLibrary {
    pub fn is_ready(&self, track: TrackId) -> bool {
        self.tracks.contains_key(&track)
    }
    /// True once every track, SFX and blip variant is available.
    pub fn all_ready(&self) -> bool {
        self.tracks.len() == TrackId::ALL.len()
            && self.sfx.len() == Sfx::ALL.len()
            && self.blips.len() == VoiceId::ALL.len() * BLIP_VARIANTS as usize
    }
}

/// A looping music player. `gain` ramps toward `target` (0 or 1).
#[derive(Component, Debug)]
pub struct MusicVoice {
    pub track: TrackId,
    gain: f32,
    target: f32,
    started_elapsed: f64,
}

/// One-shot SFX player (despawned by Bevy when done, or by us at `expires`).
#[derive(Component, Debug)]
pub struct SfxVoice {
    expires: f64,
}

/// One-shot dialogue blip player.
#[derive(Component, Debug)]
pub struct BlipVoice {
    expires: f64,
}

#[derive(Resource, Debug, Default)]
struct MusicState {
    /// What the game asked for most recently.
    desired: Option<TrackId>,
    /// `Assets<AudioSource>` exists, so we render and spawn players.
    audio_enabled: bool,
}

#[derive(Resource, Debug, Default)]
struct OneShotClock {
    last_blip: Option<f64>,
    last_sfx: HashMap<Sfx, f64>,
}

enum Rendered {
    Track(TrackId, Vec<u8>),
    Flight(flight::Arrangement),
    MintBolt(Vec<u8>),
    Sfx(Sfx, Vec<u8>),
    Blip(VoiceId, u8, Vec<u8>),
}

#[derive(Resource)]
struct RenderInbox(Mutex<mpsc::Receiver<Rendered>>);

/// Relative loudness of each SFX (before `AudioMix::sfx`).
pub fn sfx_gain(sfx: Sfx) -> f32 {
    match sfx {
        Sfx::GingerbreadCrunch => 0.9,
        Sfx::HitPerfect => 0.8,
        Sfx::HitGood => 0.7,
        Sfx::Miss => 0.75,
        Sfx::SlimeSplat => 0.8,
        Sfx::MarketSting => 0.85,
        Sfx::SugarWarning => 0.9,
        Sfx::UiConfirm => 0.5,
        Sfx::Shimmer => 0.6,
    }
}

/// Places an override `assets/audio/<name>.ogg` may live, mirroring Bevy's
/// asset root (`BEVY_ASSET_ROOT`, else `CARGO_MANIFEST_DIR`, else next to the
/// executable), plus the workspace root two levels up from a crate dir and
/// the working directory.
pub fn override_candidates(track: TrackId) -> Vec<PathBuf> {
    let file = format!("{}.ogg", track.name());
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["BEVY_ASSET_ROOT", "CARGO_MANIFEST_DIR"] {
        if let Ok(v) = std::env::var(var) {
            let p = PathBuf::from(v);
            roots.push(p.join("../.."));
            roots.push(p);
        }
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        roots.push(dir);
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    roots
        .into_iter()
        .map(|r| r.join("assets").join("audio").join(&file))
        .collect()
}

/// Bytes of an override file for `track`, if one exists and is readable.
pub fn override_bytes(track: TrackId) -> Option<Vec<u8>> {
    override_candidates(track)
        .into_iter()
        .filter(|p| p.is_file())
        .find_map(|p| std::fs::read(&p).ok().filter(|b| b.len() > 64))
}

fn start_rendering(mut commands: Commands, assets: Option<Res<Assets<AudioSource>>>, mut state: ResMut<MusicState>) {
    state.audio_enabled = assets.is_some();
    if !state.audio_enabled {
        info!("audio_narrative: no Assets<AudioSource>, music runs silent (clock only)");
        return;
    }
    let (tx, rx) = mpsc::channel::<Rendered>();
    commands.insert_resource(RenderInbox(Mutex::new(rx)));
    let tx_b = tx.clone();
    let a = std::thread::Builder::new()
        .name("synth-music-a".into())
        .spawn(move || {
            for t in RENDER_ORDER_A {
                let item = if t == TrackId::Flight {
                    Rendered::Flight(flight::Arrangement::render(override_bytes(t)))
                } else {
                    Rendered::Track(t, override_bytes(t).unwrap_or_else(|| synth::render_track(t)))
                };
                if tx.send(item).is_err() {
                    return;
                }
            }
        });
    let b = std::thread::Builder::new()
        .name("synth-music-b".into())
        .spawn(move || {
            let bolt = synth::wav_bytes(&synth::flight_sounds::mint_bolt(), synth::SAMPLE_RATE);
            if tx_b.send(Rendered::MintBolt(bolt)).is_err() {
                return;
            }
            for s in Sfx::ALL {
                if tx_b.send(Rendered::Sfx(s, synth::render_sfx(s))).is_err() {
                    return;
                }
            }
            for v in VoiceId::ALL {
                for k in 0..BLIP_VARIANTS {
                    if tx_b.send(Rendered::Blip(v, k, synth::render_voice_blip(v, k))).is_err() {
                        return;
                    }
                }
            }
            for t in RENDER_ORDER_B {
                let bytes = override_bytes(t).unwrap_or_else(|| synth::render_track(t));
                if tx_b.send(Rendered::Track(t, bytes)).is_err() {
                    return;
                }
            }
        });
    if let Err(e) = a.and(b) {
        warn!("audio_narrative: could not start synth thread ({e}); some audio will be silent");
    }
}

fn receive_renders(
    inbox: Option<Res<RenderInbox>>,
    assets: Option<ResMut<Assets<AudioSource>>>,
    mut lib: ResMut<MusicLibrary>,
    mut clips: ResMut<flight::Clips>,
) {
    let (Some(inbox), Some(mut assets)) = (inbox, assets) else {
        return;
    };
    let Ok(rx) = inbox.0.lock() else {
        return;
    };
    // A handful per frame keeps any single frame's work tiny.
    for _ in 0..32 {
        let Ok(item) = rx.try_recv() else {
            break;
        };
        match item {
            Rendered::Flight(arrangement) => {
                let base = clips.install(arrangement, &mut assets);
                lib.tracks.insert(TrackId::Flight, base);
            }
            Rendered::MintBolt(bytes) => {
                clips.bolt = Some(assets.add(AudioSource { bytes: bytes.into() }));
            }
            Rendered::Track(t, bytes) => {
                let h = assets.add(AudioSource { bytes: bytes.into() });
                lib.tracks.insert(t, h);
            }
            Rendered::Sfx(s, bytes) => {
                let h = assets.add(AudioSource { bytes: bytes.into() });
                lib.sfx.insert(s, h);
            }
            Rendered::Blip(v, k, bytes) => {
                let h = assets.add(AudioSource { bytes: bytes.into() });
                lib.blips.insert((v, k), h);
            }
        }
    }
}

fn read_music_requests(mut reader: MessageReader<PlayMusic>, mut state: ResMut<MusicState>) {
    if let Some(last) = reader.read().last() {
        state.desired = last.0;
    }
}

fn apply_music_request(
    mut commands: Commands,
    state: Res<MusicState>,
    lib: Res<MusicLibrary>,
    mut now: ResMut<NowPlaying>,
    time: Res<Time>,
    mut voices: Query<(Entity, &mut MusicVoice)>,
    clips: Res<flight::Clips>,
) {
    if state.desired == now.track {
        return;
    }
    let elapsed = time.elapsed_secs_f64();
    match state.desired {
        None => {
            for (_, mut v) in voices.iter_mut() {
                v.target = 0.0;
            }
            *now = NowPlaying {
                track: None,
                entity: None,
                started_elapsed: elapsed,
            };
        }
        Some(track) if !state.audio_enabled => {
            *now = NowPlaying {
                track: Some(track),
                entity: None,
                started_elapsed: elapsed,
            };
        }
        Some(track) => {
            // Not rendered yet: keep the old music until it is.
            let Some(handle) = lib.tracks.get(&track) else {
                return;
            };
            // A quick return to Flight reverses its fade instead of stacking
            // another four loops on top of the still-playing arrangement.
            let mut resume = None;
            for (entity, mut v) in voices.iter_mut() {
                if track == TrackId::Flight && v.track == track {
                    v.target = 1.0;
                    resume = Some((entity, v.started_elapsed));
                } else {
                    v.target = 0.0;
                }
            }
            if let Some((entity, started_elapsed)) = resume {
                *now = NowPlaying { track: Some(track), entity: Some(entity), started_elapsed };
                return;
            }
            let e = commands
                .spawn((
                    AudioPlayer::new(handle.clone()),
                    PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
                    MusicVoice {
                        track,
                        gain: 0.0,
                        target: 1.0,
                        started_elapsed: elapsed,
                    },
                    Name::new(format!("music: {}", track.name())),
                ))
                .id();
            if track == TrackId::Flight {
                clips.start(&mut commands, e);
            }
            *now = NowPlaying {
                track: Some(track),
                entity: Some(e),
                started_elapsed: elapsed,
            };
        }
    }
}

/// Equal-power fade curve.
fn fade_curve(gain: f32) -> f32 {
    (gain.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin()
}

fn fade_music(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mix: Res<AudioMix>,
    now: Res<NowPlaying>,
    mut q: Query<(Entity, &mut MusicVoice, Option<&mut AudioSink>)>,
) {
    let step = time.delta_secs() / CROSSFADE_SECS;
    for (e, mut v, sink) in q.iter_mut() {
        if now.entity != Some(e) {
            v.target = 0.0;
        }
        if v.gain < v.target {
            v.gain = (v.gain + step).min(v.target);
        } else if v.gain > v.target {
            v.gain = (v.gain - step).max(v.target);
        }
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(fade_curve(v.gain) * mix.music.max(0.0)));
        }
        if v.target <= 0.0 && v.gain <= 0.0 {
            // Despawning drops the sink, which stops playback.
            commands.entity(e).try_despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn play_sfx(
    mut commands: Commands,
    mut sfx: MessageReader<PlaySfx>,
    mut crunches: MessageReader<GingerbreadDestroyedEvent>,
    state: Res<MusicState>,
    lib: Res<MusicLibrary>,
    mix: Res<AudioMix>,
    time: Res<Time<Real>>,
    mut clock: ResMut<OneShotClock>,
    alive: Query<(), With<SfxVoice>>,
) {
    let mut wanted: Vec<Sfx> = sfx.read().map(|m| m.0).collect();
    if crunches.read().count() > 0 {
        wanted.push(Sfx::GingerbreadCrunch);
    }
    if !state.audio_enabled || wanted.is_empty() {
        return;
    }
    let now = time.elapsed_secs_f64();
    let mut count = alive.iter().count();
    for s in wanted {
        if count >= MAX_SFX {
            break;
        }
        let min = if s == Sfx::GingerbreadCrunch {
            CRUNCH_MIN_INTERVAL
        } else {
            SFX_MIN_INTERVAL
        };
        if clock.last_sfx.get(&s).is_some_and(|&t| now - t < min) {
            continue;
        }
        let Some(h) = lib.sfx.get(&s) else {
            continue;
        };
        commands.spawn((
            AudioPlayer::new(h.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(mix.sfx.max(0.0) * sfx_gain(s))),
            SfxVoice { expires: now + 3.0 },
        ));
        clock.last_sfx.insert(s, now);
        count += 1;
    }
}

fn play_blips(
    mut commands: Commands,
    mut blips: MessageReader<PlayVoiceBlip>,
    state: Res<MusicState>,
    lib: Res<MusicLibrary>,
    mix: Res<AudioMix>,
    time: Res<Time<Real>>,
    mut clock: ResMut<OneShotClock>,
    alive: Query<(), With<BlipVoice>>,
) {
    // Only the newest request matters within a frame.
    let Some(req) = blips.read().last().copied() else {
        return;
    };
    if !state.audio_enabled {
        return;
    }
    let now = time.elapsed_secs_f64();
    if clock.last_blip.is_some_and(|t| now - t < BLIP_MIN_INTERVAL) {
        return;
    }
    if alive.iter().count() >= MAX_BLIPS {
        return;
    }
    let Some(h) = lib.blips.get(&(req.voice, req.variant % BLIP_VARIANTS)) else {
        return;
    };
    commands.spawn((
        AudioPlayer::new(h.clone()),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(mix.voice.max(0.0))),
        BlipVoice { expires: now + 1.0 },
    ));
    clock.last_blip = Some(now);
}

/// Safety net: if no audio device exists Bevy never finishes (or despawns)
/// one-shots, so we retire them ourselves.
fn expire_one_shots(
    mut commands: Commands,
    time: Res<Time<Real>>,
    sfx: Query<(Entity, &SfxVoice)>,
    blips: Query<(Entity, &BlipVoice)>,
) {
    let now = time.elapsed_secs_f64();
    for (e, v) in sfx.iter() {
        if now > v.expires {
            commands.entity(e).try_despawn();
        }
    }
    for (e, v) in blips.iter() {
        if now > v.expires {
            commands.entity(e).try_despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;
    use bevy::time::TimeUpdateStrategy;
    use std::time::{Duration, Instant};

    const FRAME: Duration = Duration::from_millis(16);

    fn app(with_assets: bool) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        if with_assets {
            app.add_plugins(AssetPlugin::default());
            app.init_asset::<AudioSource>();
        }
        app.add_plugins(shared_core::SharedCorePlugin)
            .add_message::<PlaySfx>()
            .add_message::<PlayVoiceBlip>()
            .add_message::<PlayMusic>()
            .init_resource::<NowPlaying>()
            .add_plugins(MusicPlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME));
        app
    }

    /// Update until `done` or the wall-clock budget runs out.
    fn run_until(app: &mut App, secs: f64, mut done: impl FnMut(&mut App) -> bool) -> bool {
        let t0 = Instant::now();
        while t0.elapsed().as_secs_f64() < secs {
            app.update();
            if done(app) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    #[test]
    fn fade_curve_is_equal_power() {
        assert_eq!(fade_curve(0.0), 0.0);
        assert!((fade_curve(1.0) - 1.0).abs() < 1e-6);
        let mid = fade_curve(0.5);
        assert!((mid * mid * 2.0 - 1.0).abs() < 1e-3);
        assert_eq!(fade_curve(-1.0), 0.0);
        assert!((fade_curve(2.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn override_candidates_point_at_audio_dir() {
        let c = override_candidates(TrackId::Battle);
        assert!(!c.is_empty());
        for p in &c {
            assert!(p.ends_with("assets/audio/battle.ogg"), "{p:?}");
        }
        // No override files ship in the repo; must not panic either way.
        let _ = override_bytes(TrackId::Battle);
    }

    #[test]
    fn mix_defaults_are_sane() {
        let m = AudioMix::default();
        for v in [m.music, m.sfx, m.voice] {
            assert!(v > 0.0 && v <= 1.0);
        }
        for s in Sfx::ALL {
            assert!(sfx_gain(s) > 0.0 && sfx_gain(s) <= 1.0);
        }
    }

    #[test]
    fn headless_without_assets_still_tracks_now_playing() {
        let mut app = app(false);
        for _ in 0..3 {
            app.update();
        }
        app.world_mut().write_message(PlayMusic(Some(TrackId::Battle)));
        app.update();
        let np = *app.world().resource::<NowPlaying>();
        assert_eq!(np.track, Some(TrackId::Battle));
        assert_eq!(np.entity, None);
        assert!(np.started_elapsed > 0.0);
        // Re-requesting the same track keeps the original start time.
        for _ in 0..5 {
            app.update();
        }
        app.world_mut().write_message(PlayMusic(Some(TrackId::Battle)));
        app.update();
        assert_eq!(app.world().resource::<NowPlaying>().started_elapsed, np.started_elapsed);
        app.world_mut().write_message(PlaySfx(Sfx::HitPerfect));
        app.world_mut().write_message(PlayVoiceBlip {
            voice: VoiceId::Companion,
            variant: 2,
        });
        app.world_mut().write_message(PlayMusic(None));
        for _ in 0..60 {
            app.update();
        }
        let np = *app.world().resource::<NowPlaying>();
        assert_eq!(np.track, None);
        assert_eq!(count::<SfxVoice>(&mut app), 0);
        assert!(!app.world().resource::<MusicLibrary>().all_ready());
    }

    #[test]
    fn smoke_renders_plays_crossfades_and_limits() {
        let mut app = app(true);
        app.update();
        app.world_mut().write_message(PlayMusic(Some(TrackId::Title)));
        app.world_mut().write_message(PlaySfx(Sfx::UiConfirm));
        // Title is pending until rendered, then starts on its own.
        assert!(run_until(&mut app, 60.0, |a| a.world().resource::<NowPlaying>().track == Some(TrackId::Title)));
        let np = *app.world().resource::<NowPlaying>();
        let title_e = np.entity.expect("music entity");
        assert!(app.world().get::<AudioPlayer>(title_e).is_some());
        assert!(app.world().get::<MusicVoice>(title_e).is_some());

        // Wait for everything to render.
        assert!(run_until(&mut app, 120.0, |a| a.world().resource::<MusicLibrary>().all_ready()));
        for _ in 0..60 {
            app.update();
        }
        // Title has faded fully in.
        let g = app.world().get::<MusicVoice>(title_e).unwrap().gain;
        assert!((g - 1.0).abs() < 1e-4, "gain {g}");

        // Same track again: nothing changes.
        app.world_mut().write_message(PlayMusic(Some(TrackId::Title)));
        app.update();
        assert_eq!(app.world().resource::<NowPlaying>().entity, Some(title_e));
        assert_eq!(count::<MusicVoice>(&mut app), 1);

        // Crossfade to Battle: both alive mid-fade, old one gone after.
        app.world_mut().write_message(PlayMusic(Some(TrackId::Battle)));
        app.update();
        let np = *app.world().resource::<NowPlaying>();
        assert_eq!(np.track, Some(TrackId::Battle));
        let battle_e = np.entity.unwrap();
        assert_ne!(battle_e, title_e);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(count::<MusicVoice>(&mut app), 2);
        let gt = app.world().get::<MusicVoice>(title_e).unwrap().gain;
        let gb = app.world().get::<MusicVoice>(battle_e).unwrap().gain;
        assert!(gt < 1.0 && gb > 0.0 && gb < 1.0, "{gt} {gb}");
        for _ in 0..80 {
            app.update();
        }
        assert!(app.world().get_entity(title_e).is_err(), "old music not despawned");
        assert_eq!(count::<MusicVoice>(&mut app), 1);

        // Mid-fade third request: every non-current voice fades out.
        app.world_mut().write_message(PlayMusic(Some(TrackId::Lullaby)));
        app.update();
        app.update();
        app.world_mut().write_message(PlayMusic(Some(TrackId::Crash)));
        for _ in 0..120 {
            app.update();
        }
        assert_eq!(count::<MusicVoice>(&mut app), 1);
        assert_eq!(app.world().resource::<NowPlaying>().track, Some(TrackId::Crash));

        // SFX spam is capped.
        for _ in 0..10 {
            for s in Sfx::ALL {
                app.world_mut().write_message(PlaySfx(s));
            }
            app.update();
        }
        let n = count::<SfxVoice>(&mut app);
        assert!(n > 0 && n <= MAX_SFX, "{n} sfx alive");

        // Gingerbread crunches: many events, rate-limited to 1 / 120 ms.
        for _ in 0..4 {
            for _ in 0..3 {
                app.world_mut().write_message(GingerbreadDestroyedEvent { position: Vec3::ZERO });
            }
            app.update();
        }
        // One-shots expire even without an audio device.
        for _ in 0..(4.0 / FRAME.as_secs_f64()) as usize {
            app.update();
        }
        assert_eq!(count::<SfxVoice>(&mut app), 0);

        // Blips: rate-limited (45 ms) and capped.
        for k in 0..30u8 {
            app.world_mut().write_message(PlayVoiceBlip {
                voice: VoiceId::SourKid,
                variant: k,
            });
            app.update();
        }
        let b = count::<BlipVoice>(&mut app);
        assert!(b >= 1 && b <= MAX_BLIPS, "{b} blips");

        // Fade to silence.
        app.world_mut().write_message(PlayMusic(None));
        for _ in 0..100 {
            app.update();
        }
        assert_eq!(app.world().resource::<NowPlaying>().track, None);
        assert_eq!(count::<MusicVoice>(&mut app), 0);
    }

    #[test]
    fn crunch_rate_limit() {
        let mut app = app(true);
        app.update();
        assert!(run_until(&mut app, 60.0, |a| a.world().resource::<MusicLibrary>().sfx.len() == Sfx::ALL.len()));
        // 5 frames of 16 ms = 80 ms < 120 ms: exactly one crunch.
        for _ in 0..5 {
            app.world_mut().write_message(GingerbreadDestroyedEvent { position: Vec3::ONE });
            app.update();
        }
        assert_eq!(count::<SfxVoice>(&mut app), 1);
        for _ in 0..4 {
            app.update();
        }
        app.world_mut().write_message(GingerbreadDestroyedEvent { position: Vec3::ONE });
        app.update();
        assert_eq!(count::<SfxVoice>(&mut app), 2);
    }
}
