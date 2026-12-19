//! Offline stereo orchestra. Voices ring into a circular bus so both the
//! instrument releases and the room reflections continue across the loop.
use super::{track_len_samples, SAMPLE_RATE};
use crate::TrackId;
use std::f32::consts::TAU;

mod heat_music;
mod home_music;
mod sky_music;

#[derive(Clone, Copy)]
enum Voice {
    Felt,
    Celesta,
    Pluck,
    Marimba,
    Strings,
    Reed,
    Bass,
    Brass,
    Kick,
    Snare,
    Tick,
    Cymbal,
    Tom,
}

struct Score {
    dry: Vec<[f32; 2]>,
    beat: f32,
    seed: u32,
}
const SR: f32 = SAMPLE_RATE as f32;

impl Score {
    fn new(id: TrackId) -> Self {
        Self {
            dry: vec![[0.; 2]; track_len_samples(id)],
            beat: 60. / id.bpm() as f32,
            seed: 0xac5167,
        }
    }

    fn noise(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed as i32) as f32 / 2147483648.
    }

    fn note(&mut self, voice: Voice, beat: f32, duration: f32, key: i32, gain: f32, pan: f32) {
        use Voice::*;
        let size = self.dry.len();
        let start = (beat * self.beat * SR).round() as usize;
        debug_assert!(start < size && duration > 0. && (0..128).contains(&key));
        let f = 440. * 2f32.powf((key - 69) as f32 / 12.);
        let gate = duration * self.beat;
        // Attack, damper release, maximum resonance and ensemble balance.
        let (attack, release, limit, level): (f32, f32, f32, f32) = match voice {
            Felt => (0.004, 0.51, 3.8, 0.83),
            Celesta => (0.002, 0.85, 2.6, 0.68),
            Pluck => (0.003, 0.21, 1.2, 0.92),
            Marimba => (0.002, 0.29, 1.6, 0.86),
            Strings => (0.158, 0.47, 9., 0.53),
            Reed => (0.026, 0.115, 6., 0.61),
            Bass => (0.012, 0.132, 4.5, 0.87),
            Brass => (0.049, 0.194, 6., 0.64),
            Kick => (0.002, 0.27, 0.52, 1.16),
            Snare => (0.0015, 0.2, 0.35, 0.82),
            Tick => (0.001, 0.06, 0.105, 0.42),
            Cymbal => (0.005, 0.7, 1.55, 0.46),
            Tom => (0.002, 0.25, 0.72, 0.92),
        };
        let length = (gate + release).min(limit);
        let frames = (length * SR).round() as usize;
        let attack = attack.min(gate * 0.54);
        let amp = level * gain;
        let pan = pan.clamp(-1., 1.);
        let left = (0.5 - 0.5 * pan).sqrt();
        let right = (0.5 + 0.5 * pan).sqrt();
        let pitch = TAU * f;
        let vib = TAU * self.noise();
        let mut previous = 0.;
        let mut soft = 0.;
        let mut idx = start % size;
        for j in 0..frames {
            let t = j as f32 / SR;
            let phase = pitch * t;
            let noise = self.noise();
            soft += 0.25 * (noise - soft);
            let high = 0.64 * (noise - previous);
            previous = noise;
            let onset = (t / attack).min(1.);
            let tail = ((length - t) / release.min(length)).min(1.);
            let envelope = onset * (2. - onset) * tail * tail;
            let sample = match voice {
                // Unison piano strings with progressively shorter overtones.
                Felt => {
                    let hammer = (0.4 * (2.002 * phase).sin() + 0.18 * (3.008 * phase).sin())
                        * (-5.2 * t).exp();
                    ((0.62 * phase.sin() + 0.38 * (1.0016 * phase).sin()) + hammer)
                        * (-1.86 * t).exp()
                        + 0.055 * soft * (-79. * t).exp()
                }
                Celesta => {
                    (phase.sin()
                        + 0.19 * (2.004 * phase).sin()
                        + 0.39 * (-7. * t).exp() * (3.91 * phase).sin())
                        * (-2.95 * t).exp()
                }
                Pluck => {
                    (phase.sin()
                        + 0.48 * (-8. * t).exp() * (2. * phase + 0.3).sin()
                        + 0.17 * (3. * phase).sin())
                        * (-6.4 * t).exp()
                }
                Marimba => {
                    (phase.sin() + 0.38 * (-16. * t).exp() * (4.019 * phase).sin() + 0.095 * soft)
                        * (-5.6 * t).exp()
                }
                Strings => {
                    let shimmer = 0.16 * (TAU * 5.34 * t + vib).sin();
                    let p = phase + shimmer;
                    (0.48 * p.sin()
                        + 0.31 * (phase * 1.0035).sin()
                        + 0.27 * (phase * 0.9966).sin()
                        + 0.26 * (p * 2.).sin()
                        + 0.14 * (p * 3.).sin()
                        + 0.085 * (p * 4.).sin()
                        + 0.041 * (p * 5.).sin())
                        * (0.88 + 0.12 * (vib + TAU * 1.05 * t).sin())
                }
                Reed => {
                    let p = phase
                        + 0.21 * (TAU * 5.17 * t + vib).sin() * (t * 4.).min(1.)
                        + 0.44 * (-38. * t).exp();
                    (p.sin()
                        + 0.15 * (2. * p).sin()
                        + 0.31 * (3. * p).sin()
                        + 0.082 * (5. * p).sin()
                        + 0.026 * soft)
                        * (0.85 + 0.15 * (-10. * t).exp())
                }
                Bass => {
                    (phase.sin()
                        + 0.26 * (2. * phase).sin()
                        + 0.16 * (3. * phase).sin() * (-4.7 * t).exp())
                        * (-0.73 * t).exp()
                }
                Brass => {
                    let p = phase + 0.63 * (-25. * t).exp() + 0.086 * (TAU * 4.5 * t + vib).sin();
                    let edge = 0.5 + 0.40 * gain + 0.39 * (-6. * t).exp();
                    p.sin()
                        + edge
                            * (0.43 * (2. * p).sin()
                                + 0.26 * (3. * p).sin()
                                + 0.13 * (4. * p).sin()
                                + 0.05 * (5. * p).sin())
                }
                Kick => {
                    (TAU * 54. * t + 13.7 * (1. - (-52. * t).exp())).sin() * (-8.9 * t).exp()
                        + 0.2 * noise * (-200. * t).exp()
                }
                Snare => {
                    (0.52 * (TAU * 174. * t).sin() + 0.24 * (TAU * 277. * t).sin())
                        * (-23. * t).exp()
                        + 0.8 * (noise - soft) * (-15. * t).exp()
                }
                Tick => high * (-49. * t).exp(),
                Cymbal => {
                    (0.61 * high
                        + 0.23 * noise
                        + 0.085 * (TAU * 3642. * t).sin() * (TAU * 4569. * t).sin())
                        * (-3.7 * t).exp()
                }
                Tom => {
                    let p = phase + f * 0.031 * (1. - (-27. * t).exp());
                    (p.sin() + 0.36 * (1.508 * p).sin() + 0.064 * noise) * (-7.5 * t).exp()
                }
            } * envelope
                * amp;
            self.dry[idx][0] += sample * left;
            self.dry[idx][1] += sample * right;
            idx += 1;
            if idx == size {
                idx = 0;
            }
        }
    }

    fn finish(self, rms: f32, ceiling: f32) -> Vec<f32> {
        let n = self.dry.len();
        let mut stereo = Vec::with_capacity(n * 2);
        // Unevenly spaced, cross-fed reflections keep the center clear for
        // dialogue. Each tap reads the unmodified dry signal across the seam.
        let taps = [
            (733, 0.086),
            (1271, 0.073),
            (2127, 0.079),
            (3481, 0.069),
            (5159, 0.057),
            (7561, 0.047),
            (10931, 0.036),
            (14639, 0.029),
            (19531, 0.024),
            (26573, 0.016),
        ];
        for (i, &[mut left, mut right]) in self.dry.iter().enumerate() {
            for (lag, wet) in taps {
                left += wet * self.dry[(n + i - lag) % n][1];
                right += wet * self.dry[(n + i - (lag + 233)) % n][0];
            }
            stereo.extend_from_slice(&[left, right]);
        }
        let mut mean = [0f64; 2];
        for pair in stereo.chunks_exact(2) {
            mean[0] += pair[0] as f64;
            mean[1] += pair[1] as f64;
        }
        let energy = stereo.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / stereo.len() as f64;
        let gain = rms / (energy.sqrt() as f32).max(0.0001);
        for (i, v) in stereo.iter_mut().enumerate() {
            let x = (*v - (mean[i % 2] / n as f64) as f32) * gain;
            let knee = 0.73 * ceiling;
            *v = if x.abs() <= knee {
                x
            } else {
                let over = x.abs() - knee;
                x.signum() * (knee + over / (1. + over / (ceiling - knee)))
            };
        }
        stereo
    }
}

pub(super) fn track(id: TrackId) -> Vec<f32> {
    let mut s = Score::new(id);
    let target = match id {
        TrackId::Title => {
            home_music::title(&mut s);
            0.142
        }
        TrackId::Flight => {
            sky_music::flight(&mut s);
            0.154
        }
        TrackId::Battle => {
            heat_music::battle(&mut s);
            0.177
        }
        TrackId::Lullaby => {
            home_music::lullaby(&mut s);
            0.115
        }
        TrackId::Crash => {
            heat_music::crash(&mut s);
            0.157
        }
        TrackId::End => {
            home_music::end(&mut s);
            0.138
        }
    };
    s.finish(target, 0.96)
}

pub(super) fn layer(index: usize) -> Vec<f32> {
    let mut s = Score::new(TrackId::Flight);
    sky_music::layer(&mut s, index);
    s.finish([0.037, 0.033, 0.049][index], 0.235)
}
