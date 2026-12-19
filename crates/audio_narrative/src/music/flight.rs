//! Flight parts share the lifetime and beat grid of the synthesized Flight track.
use super::{
    fade_curve, synth, AudioMix, AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource,
    MusicVoice, PlaybackSettings, SfxVoice, TrackId, Volume, MAX_SFX,
};
use crate::synth::air_score::Layer;
use bevy::prelude::*;

/// Linear controls in 0..=1. Deactivating the overlay leaves the base cue alone.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct FlightMix {
    pub rush: f32,
    pub bank: f32,
    pub pursuit: f32,
    pub power: f32,
    pub active: bool,
    /// Keep the musical layers while another aircraft supplies its own sound.
    pub alternate_motor: bool,
}

/// One event per volley, including volleys during a demo battle.
#[derive(Message, Debug, Clone, Copy, Default)]
pub struct MintBolt;

// Base + all compatible parts cross the channel together. There is no frame
// in which the mixer can start the soundtrack without its other parts.
pub(super) struct Arrangement {
    base: Vec<u8>,
    layers: Option<[Vec<u8>; 3]>,
    motor: Vec<u8>,
}

impl Arrangement {
    pub(super) fn render(replacement: Option<Vec<u8>>) -> Self {
        let layers = replacement
            .is_none()
            .then(|| Layer::ALL.map(|part| synth::wav_bytes(&part.render(), synth::SAMPLE_RATE)));
        Self {
            base: replacement.unwrap_or_else(|| synth::render_track(TrackId::Flight)),
            layers,
            motor: synth::wav_bytes(&synth::flight_sounds::motor_loop(), synth::SAMPLE_RATE),
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct Clips {
    layers: Option<[Handle<AudioSource>; 3]>,
    motor: Option<Handle<AudioSource>>,
    pub(super) bolt: Option<Handle<AudioSource>>,
}

impl Clips {
    pub(super) fn install(
        &mut self,
        arrangement: Arrangement,
        assets: &mut Assets<AudioSource>,
    ) -> Handle<AudioSource> {
        let mut store = |bytes: Vec<u8>| {
            assets.add(AudioSource {
                bytes: bytes.into(),
            })
        };
        self.layers = arrangement.layers.map(|parts| parts.map(&mut store));
        self.motor = Some(store(arrangement.motor));
        store(arrangement.base)
    }

    pub(super) fn start(&self, commands: &mut Commands, owner: Entity) {
        // The parent alone is a MusicVoice. Bevy despawns the linked children
        // even if there is no sound device and no AudioSink is ever created.
        let mut add = |part, clip: &Handle<AudioSource>| {
            commands.spawn((
                ChildOf(owner),
                AudioPlayer::new(clip.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(0.)),
                FlightLoop {
                    part,
                    gain: 0.,
                    speed: 1.,
                },
            ));
        };
        if let Some(layers) = &self.layers {
            for (part, clip) in Layer::ALL.into_iter().zip(layers) {
                add(Part::Music(part), clip);
            }
        }
        if let Some(motor) = &self.motor {
            add(Part::Motor, motor);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Part {
    Music(Layer),
    Motor,
}

#[derive(Component)]
pub(super) struct FlightLoop {
    part: Part,
    gain: f32,
    speed: f32,
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}

impl FlightLoop {
    fn update(&mut self, input: FlightMix, dt: f32, master: AudioMix, parent: f32) -> f32 {
        let (target, bus) = match self.part {
            Part::Music(layer) => {
                let intensity = match layer {
                    Layer::Rush => input.rush,
                    Layer::Bank => input.bank,
                    Layer::Pursuit => input.pursuit,
                };
                (unit(intensity), master.music)
            }
            Part::Motor if input.alternate_motor => (0., master.sfx),
            Part::Motor => {
                let power = unit(input.power);
                let speed = 0.84 + 0.46 * power;
                self.speed += (speed - self.speed) * (1. - (-dt * 8.).exp());
                (0.075 + 0.065 * power, master.sfx)
            }
        };
        let target = if input.active { target } else { 0. };
        let smoothing = if target > self.gain { 10. } else { 7.5 };
        self.gain += (target - self.gain) * (1. - (-dt * smoothing).exp());
        if self.gain < 1e-5 {
            self.gain = 0.;
        }
        self.gain * unit(bus) * fade_curve(parent)
    }
}

pub(super) fn mix_loops(
    time: Res<Time<Real>>,
    input: Res<FlightMix>,
    master: Res<AudioMix>,
    parents: Query<&MusicVoice>,
    mut loops: Query<(&ChildOf, &mut FlightLoop, Option<&mut AudioSink>)>,
) {
    for (parent, mut voice, sink) in loops.iter_mut() {
        let gain = parents.get(parent.parent()).map_or(0., |p| p.gain);
        let level = voice.update(*input, time.delta_secs(), *master, gain);
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(level));
            if matches!(voice.part, Part::Motor) {
                sink.set_speed(voice.speed);
            }
        }
    }
}

pub(super) fn play_bolts(
    mut commands: Commands,
    mut shots: MessageReader<MintBolt>,
    clips: Res<Clips>,
    master: Res<AudioMix>,
    time: Res<Time<Real>>,
    alive: Query<(), With<SfxVoice>>,
    mut last: Local<Option<f64>>,
) {
    // Coalesce multiple inputs in one simulation update. Shots are independent
    // of the adaptive score and still participate in the common SFX limit.
    if shots.read().count() == 0 || alive.iter().count() >= MAX_SFX {
        return;
    }
    let Some(handle) = &clips.bolt else { return };
    let now = time.elapsed_secs_f64();
    if last.is_some_and(|t| now - t < 0.085) {
        return;
    }
    commands.spawn((
        AudioPlayer::new(handle.clone()),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.33 * unit(master.sfx))),
        SfxVoice { expires: now + 0.5 },
    ));
    *last = Some(now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        music::{MusicLibrary, MusicPlugin, MusicState},
        NowPlaying, PlayMusic,
    };
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    #[test]
    fn gains_follow_input_and_parent_without_changing_musical_pitch() {
        let input = FlightMix {
            active: true,
            rush: 1.5,
            power: 1.,
            ..default()
        };
        let bus = AudioMix {
            music: 0.6,
            sfx: 0.5,
            voice: 1.,
        };
        let mut part = FlightLoop {
            part: Part::Music(Layer::Rush),
            gain: 0.,
            speed: 1.,
        };
        let first = part.update(input, 0.016, bus, 1.);
        assert!(first > 0. && first < 0.6);
        assert!((part.update(input, 2., bus, 0.5) - 0.6 * fade_curve(0.5)).abs() < 1e-5);
        assert_eq!(part.speed, 1.);
        assert_eq!(part.update(input, 0.1, bus, 0.), 0.);
        assert_eq!(part.update(FlightMix::default(), 2., bus, 1.), 0.);
        let mut motor = FlightLoop {
            part: Part::Motor,
            gain: 0.,
            speed: 1.,
        };
        assert!((motor.update(input, 2., bus, 1.) - 0.07).abs() < 1e-5);
        assert!(motor.speed > 1.2 && motor.speed <= 1.31);
    }

    #[test]
    fn override_skips_parts_and_preserves_audio_bytes() {
        let score = Arrangement::render(Some(vec![1, 2, 3]));
        assert_eq!(score.base, vec![1, 2, 3]);
        assert!(score.layers.is_none());
        assert!(score.motor.starts_with(b"RIFF"));
    }

    #[test]
    fn rapid_return_reuses_the_group_and_battle_bolts_expire_without_a_sink() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(MusicPlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                20,
            )));
        app.update();
        // No render threads or device. Stand-ins exercise entity lifetimes.
        app.world_mut().resource_mut::<MusicState>().audio_enabled = true;
        for track in [TrackId::Flight, TrackId::Battle] {
            app.world_mut()
                .resource_mut::<MusicLibrary>()
                .tracks
                .insert(track, Handle::default());
        }
        app.insert_resource(Clips {
            layers: Some(Layer::ALL.map(|_| Handle::default())),
            motor: Some(Handle::default()),
            bolt: Some(Handle::default()),
        });
        app.world_mut()
            .write_message(PlayMusic(Some(TrackId::Flight)));
        for _ in 0..15 {
            app.update();
        }
        let flight = *app.world().resource::<NowPlaying>();
        assert_eq!(count::<MusicVoice>(&mut app), 1);
        assert_eq!(count::<FlightLoop>(&mut app), 4);
        app.world_mut()
            .write_message(PlayMusic(Some(TrackId::Battle)));
        app.update();
        app.world_mut()
            .write_message(PlayMusic(Some(TrackId::Flight)));
        app.update();
        assert_eq!(app.world().resource::<NowPlaying>().entity, flight.entity);
        assert_eq!(count::<FlightLoop>(&mut app), 4);
        app.world_mut()
            .write_message(PlayMusic(Some(TrackId::Battle)));
        for _ in 0..80 {
            app.update();
        }
        assert_eq!(count::<FlightLoop>(&mut app), 0);
        assert_eq!(count::<MusicVoice>(&mut app), 1);
        app.world_mut().write_message(MintBolt);
        app.world_mut().write_message(MintBolt);
        app.update();
        assert_eq!(count::<SfxVoice>(&mut app), 1);
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(count::<SfxVoice>(&mut app), 0);
    }
}
