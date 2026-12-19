//! The six cues and three Flight parts share a little room and one old
//! instrument case. All timings are in score beats, including the clockwork.
use super::{reverb, track_len_samples, SAMPLE_RATE};
use crate::TrackId;
use std::f32::consts::TAU;

mod heat_music;
mod home_music;
mod sky_music;

#[derive(Clone, Copy)]
enum Voice {
    Felt,  // worn upright, two unison strings
    Tine,  // spring-steel music box
    Glass, // a wet finger circling a glass rim
    Bow,   // muted viola and cello
    Pluck, // stopped gut string
    Pulse, // low padded beater
    Tick,  // escapement, alternating teeth
}

// Beat, MIDI note, duration in beats, velocity.
type Note = (f32, i32, f32, f32);

struct Score {
    dry: Vec<[f32; 2]>,
    beat: f64,
    seed: u32,
}

const SR: f32 = SAMPLE_RATE as f32;

impl Score {
    fn new(id: TrackId) -> Self {
        Self {
            dry: vec![[0.; 2]; track_len_samples(id)],
            beat: 60. / id.bpm(),
            seed: 0x13a0_d387,
        }
    }

    fn line(&mut self, voice: Voice, pan: f32, notes: &[Note]) {
        for &(at, key, hold, gain) in notes {
            self.note(voice, at, hold, key, gain, pan);
        }
    }

    // The upper desk arrives just after the cello.
    fn strings(&mut self, at: f32, hold: f32, keys: &[i32], gain: f32) {
        for (i, &key) in keys.iter().enumerate() {
            let delay = [0., 0.055, 0.023][i];
            self.note(
                Voice::Bow,
                at + delay,
                hold - delay,
                key,
                gain,
                [-0.34, 0.41, 0.17][i],
            );
        }
    }

    fn clock(&mut self, at: f32, count: usize, gain: f32) {
        for i in 0..count {
            let (key, level) = if i % 2 == 0 { (80, 1.) } else { (88, 0.74) };
            self.note(Voice::Tick, at + i as f32, 0.08, key, gain * level, -0.42);
        }
    }

    fn noise(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.seed as i32 as f32 / 2_147_483_648.
    }

    fn note(&mut self, voice: Voice, at: f32, duration: f32, key: i32, gain: f32, pan: f32) {
        use Voice::*;
        let n = self.dry.len();
        let mut index = (f64::from(at) * self.beat * f64::from(SAMPLE_RATE)).round() as usize;
        debug_assert!(at >= 0. && index < n && duration > 0. && (0..=90).contains(&key));
        let hold = duration * self.beat as f32;
        // Attack, release in seconds, voice trim and tuning drift in cents.
        let (attack, release, trim, drift): (f32, f32, f32, f32) = match voice {
            Felt => (0.006, 0.81, 0.90, 1.8),
            Tine => (0.0024, 1.14, 0.66, 3.7),
            Glass => (0.235, 1.08, 0.50, 2.1),
            Bow => (0.196, 0.57, 0.61, 1.6),
            Pluck => (0.004, 0.29, 0.77, 1.6),
            Pulse => (0.003, 0.32, 0.91, 0.),
            Tick => (0.0008, 0.065, 0.68, 4.),
        };
        let attack = attack.min(hold * 0.65);
        let length = hold + release;
        let frames = (length * SR).round() as usize;
        let left = (0.5 - 0.5 * pan).sqrt() * gain * trim;
        let right = (0.5 + 0.5 * pan).sqrt() * gain * trim;
        // Let each tine keep its own tuning from one strike to the next.
        let wear = ((key * 17 % 23) - 11) as f32 / 11.;
        let f = 440. * 2f32.powf(((key - 69) as f32 + 0.01 * drift * wear) / 12.);
        let phase = TAU * self.noise();
        let speed = TAU * (4.12 + 0.41 * self.noise());
        let mut wood = 0.;
        let mut felt = 0.;
        for i in 0..frames {
            let t = i as f32 / SR;
            let p = (TAU * f) * t;
            let noise = self.noise();
            wood += 0.35 * (noise - wood);
            felt += 0.15 * (wood - felt);
            let a = (t / attack).min(1.);
            let r = ((length - t) / release).min(1.);
            let envelope = a * a * (3. - 2. * a) * r * r * (3. - 2. * r);
            let sample = match voice {
                Felt => {
                    // A string out of unison beats more slowly in the bass.
                    // The hammer dies away before the soundboard does.
                    let unison = 0.63 * p.sin() + 0.37 * (1.0019 * p).sin();
                    let hammer = 0.39 * (2.001 * p).sin()
                        + (0.215 * (3.005 * p).sin() + 0.103 * (4.014 * p).sin())
                            * (-4.2 * t).exp();
                    (unison + hammer * (-1.83 * t).exp()) * (-(0.72 + 0.00155 * f) * t).exp()
                        + 0.32 * felt * (-60. * t).exp()
                }
                Tine => {
                    // Short inharmonic attack and a softer note from the case.
                    let pin = (0.32 * (4.76 * p).sin() + 0.13 * (8.96 * p).sin() + 0.32 * wood)
                        * (-27. * t).exp();
                    (0.78 * p.sin()
                        + 0.22 * (0.9959 * p).sin()
                        + 0.146 * (2.012 * p).sin() * (-4.4 * t).exp()
                        + pin)
                        * (-2.03 * t).exp()
                }
                Glass => {
                    let turn = (TAU * 0.83 * t + phase).sin();
                    let rim = p + 0.19 * turn;
                    (0.68 * rim.sin()
                        + 0.29 * (p * 1.0024 + 0.4).sin()
                        + 0.062 * (rim * 2.72).sin()
                        + 0.025 * (rim * 4.97).sin())
                        * (0.93 + 0.07 * turn)
                }
                Bow => {
                    // Vibrato grows after the bow catches. Two neighbours
                    // continue through the centre player's vibrato.
                    let sway = (phase + speed * t).sin();
                    let q = p + (f * 0.00097).min(0.40) * sway * (t * 2.5).min(1.);
                    let unison = 0.59 * q.sin()
                        + 0.26 * (0.9974 * p + 0.33).sin()
                        + 0.23 * (1.0027 * p).sin();
                    let body = 0.42 * (2. * q).sin()
                        + 0.23 * (3. * q).sin()
                        + 0.11 * (4. * q).sin()
                        + 0.073 * (5. * q).sin();
                    (unison + body + 0.051 * (wood - felt))
                        * (0.86 + 0.14 * (phase + 4.8 * t).sin())
                }
                Pluck => {
                    let finger = (0.45 * (2. * p).sin() + 0.29 * (3. * p).sin() + wood * 0.18)
                        * (-11. * t).exp();
                    (p.sin() + finger) * (-5.9 * t).exp()
                }
                Pulse => {
                    let skin = p + 3.9 * (1. - (-65. * t).exp());
                    (skin.sin() + 0.29 * (1.59 * skin).sin()) * (-9.8 * t).exp()
                        + 0.71 * wood * (-78. * t).exp()
                }
                Tick => {
                    let tooth = (1.58 * p).sin() + 0.53 * (2.57 * p).sin();
                    (0.34 * tooth + 1.25 * (wood - felt)) * (-84. * t).exp()
                }
            } * envelope;
            self.dry[index][0] += sample * left;
            self.dry[index][1] += sample * right;
            index += 1;
            if index == n {
                index = 0;
            }
        }
    }

    fn finish(self, target: f32, ceiling: f32) -> Vec<f32> {
        // Prime the hall with the preceding three seconds of the loop. The
        // instrument releases are already wrapped into the start of the bus.
        let n = self.dry.len();
        let warm = (3 * SAMPLE_RATE as usize).min(n);
        let send: Vec<_> = self.dry[n - warm..]
            .iter()
            .chain(&self.dry)
            .map(|p| 0.5 * (p[0] + p[1]))
            .collect();
        let (l, r) = reverb(&send, 0.866, 0.49, 0.024);
        let mut stereo = Vec::with_capacity(n * 2);
        let mut sum = [0f64; 2];
        let mut energy = 0f64;
        for (i, &[a, b]) in self.dry.iter().enumerate() {
            let pair = [
                a + 0.13 * self.dry[(n + i - 1079) % n][1] + 0.86 * l[i + warm],
                b + 0.12 * self.dry[(n + i - 1499) % n][0] + 0.86 * r[i + warm],
            ];
            for (s, x) in sum.iter_mut().zip(pair) {
                *s += f64::from(x);
                energy += f64::from(x).powi(2);
            }
            stereo.extend_from_slice(&pair);
        }
        let mean = sum.map(|s| (s / n as f64) as f32);
        let gain = target / (energy / stereo.len() as f64).sqrt().max(1e-6) as f32;
        let knee = 0.76 * ceiling;
        for (i, sample) in stereo.iter_mut().enumerate() {
            let x = (*sample - mean[i % 2]) * gain;
            let over = (x.abs() - knee).max(0.);
            *sample = x.signum() * (x.abs().min(knee) + over / (1. + over / (ceiling - knee)));
        }
        stereo
    }
}

pub(super) fn track(id: TrackId) -> Vec<f32> {
    let mut s = Score::new(id);
    let (compose, target): (fn(&mut Score), f32) = match id {
        TrackId::Title => (home_music::title, 0.119),
        TrackId::Flight => (sky_music::flight, 0.123),
        TrackId::Battle => (heat_music::battle, 0.149),
        TrackId::Lullaby => (home_music::lullaby, 0.097),
        TrackId::Crash => (heat_music::crash, 0.132),
        TrackId::End => (home_music::end, 0.113),
    };
    compose(&mut s);
    s.finish(target, if id == TrackId::Flight { 0.72 } else { 0.88 })
}

pub(super) fn layer(index: usize) -> Vec<f32> {
    let mut s = Score::new(TrackId::Flight);
    sky_music::layer(&mut s, index);
    s.finish([0.028, 0.029, 0.042][index], 0.174)
}
