//! Four prop discs, the higher turbine band and intermittent airframe flex.
//! The two looping parts spool at different rates. Only their sinks are
//! retuned, never the music. All waveforms are generated locally.
use audio_narrative::{music::AudioMix, synth::wav_bytes};
use bevy::{
    audio::{AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackSettings, Volume},
    prelude::*,
    tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task},
};
use std::f32::consts::TAU;
use world_3d_art::{Bomber, Flight, Page};
pub(super) mod comms;
mod flex;

const RATE: usize = 48000;
const LENGTH: usize = 6 * RATE;

#[derive(Default)]
struct Wind {
    low: f32,
    core: f32,
    body: f32,
    hiss: f32,
    grit: f32,
}
impl Wind {
    fn step(&mut self, x: f32) -> (f32, f32) {
        self.low += 0.004 * (x - self.low);
        self.core += 0.014 * (x - self.core);
        self.body += 0.038 * (x - self.body);
        self.hiss += 0.195 * (x - self.hiss);
        self.grit += 0.55 * (x - self.grit);
        (
            (self.core - self.low) * 4.4 + (self.body - self.core) * 1.65,
            (self.hiss - self.body) * 1.11 + (self.grit - self.hiss) * 0.23,
        )
    }
}

fn noise(r: &mut u32) -> f32 {
    *r ^= *r << 13;
    *r ^= *r >> 17;
    *r ^= *r << 5;
    (*r as i32) as f32 / 2147483648.
}

fn discs() -> [Vec<f32>; 2] {
    let mut tracks = [
        Vec::with_capacity(LENGTH * 2),
        Vec::with_capacity(LENGTH * 2),
    ];
    let mut filters = [
        Wind::default(),
        Wind::default(),
        Wind::default(),
        Wind::default(),
    ];
    let mut seed = 0x115afe;
    let mut air = vec![[0.; 4]; LENGTH];
    for row in &mut air {
        for x in row {
            *x = noise(&mut seed);
        }
    }
    // Feed the end of the noise through the filters first to close the seam.
    for row in &air[LENGTH - 4096..] {
        for j in 0..4 {
            filters[j].step(row[j]);
        }
    }
    for (i, row) in air.iter().enumerate() {
        let t = TAU * i as f32 / LENGTH as f32;
        let mut prop = [0.; 2];
        let mut turbine = [0.; 2];
        for j in 0..4 {
            let side: f32 = [-0.78, -0.39, 0.39, 0.78][j];
            let phase = [0.12, 2.81, 5.38, 1.46][j];
            let shaft = t * [73., 74., 75., 76.][j] + phase + 0.038 * (t * 3. + phase).sin();
            let blade = 4. * shaft;
            // Counter-rotating blades meet in pairs. Prop wash produces
            // broadband pulses behind the lower, more regular exhaust beat.
            let beat = (2. * blade + 0.23 * (shaft + phase).sin()).sin();
            let (roar, hiss) = filters[j].step(row[j]);
            let slap = (0.5 + 0.5 * beat).powi(4);
            let push = 0.80 + 0.16 * (t * 4. + phase).sin() + 0.04 * (2. * shaft).sin();
            let bass = (blade + 0.18 * roar).sin() * 0.26
                + 0.29 * beat
                + 0.12 * (3. * blade + phase).sin()
                + 0.07 * (4. * blade + 1.4).sin()
                + 0.055 * (7. * blade + 0.5 * roar).sin()
                + 0.065 * (2. * shaft).sin();
            let piston = push * (bass + 0.55 * roar + slap * (0.49 * hiss + 0.12));
            let whine = t * [4529., 4553., 4541., 4561.][j] + phase + 0.23 * (t * 5. + phase).sin();
            let wash = push
                * ((0.66 + 0.35 * slap) * hiss
                    + 0.25 * roar
                    + 0.033 * whine.sin()
                    + 0.014 * (2. * whine + 0.4).sin()
                    + 0.021 * (t * (2266. + j as f32 * 8.) + phase).sin());
            for ch in 0..2 {
                let gain = (0.5 + if ch == 0 { -0.5 * side } else { 0.5 * side }).sqrt();
                prop[ch] += gain * (piston - 0.026);
                turbine[ch] += gain * wash;
            }
        }
        for ch in 0..2 {
            tracks[0].push(0.88 * (prop[ch] * 0.94).tanh());
            tracks[1].push(0.82 * (turbine[ch] * 1.7).tanh());
        }
    }
    tracks
}

fn render() -> Vec<Vec<u8>> {
    discs()
        .into_iter()
        .chain((0..4).map(flex::creak))
        .chain(comms::effects())
        .map(|v| wav_bytes(&v, RATE as u32))
        .collect()
}

#[derive(Resource)]
struct Rendering(Task<Vec<Vec<u8>>>);
#[derive(Resource)]
struct Clips(Vec<Handle<AudioSource>>);

fn prepare(mut c: Commands, assets: Option<Res<Assets<AudioSource>>>) {
    if assets.is_some() {
        c.insert_resource(Rendering(
            AsyncComputeTaskPool::get().spawn(async { render() }),
        ));
    }
}
fn finish(
    mut c: Commands,
    job: Option<ResMut<Rendering>>,
    mut assets: ResMut<Assets<AudioSource>>,
) {
    let Some(mut job) = job else {
        return;
    };
    if let Some(out) = block_on(future::poll_once(&mut job.0)) {
        c.remove_resource::<Rendering>();
        c.insert_resource(Clips(
            out.into_iter()
                .map(|bytes| {
                    assets.add(AudioSource {
                        bytes: bytes.into(),
                    })
                })
                .collect(),
        ));
    }
}

#[derive(Default)]
struct Motion {
    previous: Option<Vec3>,
    force: f32,
    cooldown: f32,
    last: usize,
    seed: u32,
}
fn change(delta: f32) -> f32 {
    delta.sin().atan2(delta.cos())
}

impl Motion {
    fn flex(&mut self, angles: Vec3, dt: f32) -> Option<(usize, f32, f32)> {
        let old = self.previous.replace(angles)?;
        if dt < 0.0001 {
            return None;
        }
        self.cooldown = (self.cooldown - dt).max(0.);
        let delta = angles - old;
        let roll = change(delta.x).abs() / dt;
        let pull = change(delta.y).abs() / dt;
        let yaw = change(delta.z).abs() / dt;
        let load = (0.45 * roll + 0.85 * pull + 1.24 * yaw + 0.24 * angles.x.sin().abs()).min(1.3);
        self.force += (load - self.force) * (1. - (-dt * 10.).exp());
        if self.force < 0.21 || self.cooldown > 0. {
            return None;
        }
        if self.seed == 0 {
            self.seed = 0x557bc807;
        }
        let variation = noise(&mut self.seed);
        let power = self.force.min(1.);
        self.cooldown = 2.30 - 0.90 * power + 0.28 * variation;
        self.last = (self.last + 1 + (self.seed as usize % 3)) % 4;
        Some((
            self.last,
            0.17 + 0.27 * power,
            0.93 + variation * 0.105 + 0.08 * power,
        ))
    }
}

#[derive(Component)]
pub(super) struct Motor {
    layer: usize,
    gain: f32,
    speed: f32,
}
#[derive(Component)]
pub(super) struct Strain(f32);
fn levels(layer: usize, power: f32, speed: f32, stress: f32) -> (f32, f32) {
    if layer == 0 {
        (0.27 + 0.17 * power + 0.028 * stress, 0.90 + 0.19 * power)
    } else {
        (0.068 + 0.080 * power + 0.032 * speed, 0.78 + 0.40 * power)
    }
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut commands: Commands,
    time: Res<Time<Real>>,
    record: Option<Res<Clips>>,
    b: Res<Bomber>,
    f: Res<Flight>,
    master: Res<AudioMix>,
    voice: Query<(), With<comms::Voice>>,
    mut motion: Local<Motion>,
    mut looping: Query<(Entity, &mut Motor, Option<&mut AudioSink>)>,
    mut strains: Query<(Entity, &mut Strain), Without<Motor>>,
) {
    let Some(record) = record else {
        return;
    };
    let flying = b.visible && b.selected && f.page == Page::Flying;
    let dt = time.delta_secs().min(0.10);
    for (e, mut strain) in &mut strains {
        strain.0 -= dt;
        if !flying || strain.0 <= 0. {
            commands.entity(e).try_despawn();
        }
    }
    let power = f.air.throttle.clamp(0., 1.);
    let speed = (f.air.speed / 14.).clamp(0., 1.);
    let master = master.sfx.clamp(0., 1.);
    if flying {
        let angles = Vec3::new(f.air.bank, f.air.pitch, f.air.heading);
        if let Some((variant, gain, rate)) = motion.flex(angles, dt) {
            commands.spawn((
                Strain(2.1),
                AudioPlayer::new(record.0[variant + 2].clone()),
                PlaybackSettings::DESPAWN
                    .with_speed(rate)
                    .with_volume(Volume::Linear(gain * master)),
            ));
        }
        if looping.is_empty() {
            for layer in 0..2 {
                let speed = levels(layer, power, speed, 0.).1;
                commands.spawn((
                    Motor {
                        layer,
                        gain: 0.,
                        speed,
                    },
                    AudioPlayer::new(record.0[layer].clone()),
                    PlaybackSettings::LOOP
                        .with_volume(Volume::Linear(0.))
                        .with_speed(speed),
                ));
            }
        }
    } else {
        *motion = default();
    }
    // Let the existing spool envelope fade the engine down under speech.
    let intercom = if voice.is_empty() { 1. } else { 0.38 };
    for (e, mut m, sink) in &mut looping {
        let (level, rpm) = levels(m.layer, power, speed, motion.force);
        let duck = if b.impact.is_some() {
            0.27 + 0.73 * (b.age / 3.6).min(1.)
        } else {
            1.
        };
        let target = if flying {
            level * master * duck * intercom
        } else {
            0.
        };
        m.speed += (rpm - m.speed) * (1. - (-dt * 3.3).exp());
        m.gain += (target - m.gain) * (1. - (-dt * if flying { 7. } else { 19. }).exp());
        if !flying && m.gain < 0.001 {
            commands.entity(e).try_despawn();
        } else if let Some(mut sink) = sink {
            sink.set_speed(m.speed);
            sink.set_volume(Volume::Linear(m.gain));
        }
    }
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, (prepare, comms::prepare))
        .add_systems(Update, finish.run_if(resource_exists::<Rendering>))
        .add_systems(PostUpdate, (comms::mix, play).chain());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turns_load_the_frame_without_retriggering_per_tick() {
        let mut s = Motion::default();
        for _ in 0..120 {
            assert!(s.flex(Vec3::ZERO, 1. / 60.).is_none());
        }
        let mut calls = vec![];
        for i in 0..300 {
            if let Some((n, _, _)) = s.flex(Vec3::new(i as f32 / 60., 0., 0.), 1. / 60.) {
                calls.push(n);
            }
        }
        assert!((2..=4).contains(&calls.len()));
        assert!(calls.windows(2).all(|p| p[0] != p[1]));
        assert!(change(-TAU + 0.01).abs() < 0.02);
        assert!(levels(0, 1., 1., 0.).1 > levels(0, 0., 0., 0.).1);
    }

    #[test]
    fn engine_bands_are_finite_stereo_and_loop_cleanly() {
        let layers = discs();
        for band in &layers {
            assert_eq!(band.len(), LENGTH * 2);
            assert!(band.iter().all(|x| x.is_finite() && x.abs() < 0.9));
            let delta = band
                .chunks_exact(2)
                .map(|x| (x[0] - x[1]).abs())
                .sum::<f32>()
                / LENGTH as f32;
            assert!(delta > 0.02);
            for ch in 0..2 {
                let jump = (band[ch] - band[band.len() - 2 + ch]).abs();
                let peak = band
                    .windows(3)
                    .map(|w| (w[2] - w[0]).abs())
                    .fold(0., f32::max);
                assert!(jump < peak);
            }
        }
    }
}
