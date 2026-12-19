//! A bank of damped panel modes excited by uneven friction, a slow shudder,
//! and small pairs of clicks. Render once per variation and cache the buffer.
use std::f32::consts::{PI, TAU};
const RATE: f32 = 48_000.;

struct Noise(u32);
impl Noise {
    fn sample(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        ((x >> 8) as f32) * (1. / 8388608.) - 1.
    }
}

struct Mode {
    x: f32,
    y: f32,
    c: f32,
    s: f32,
    level: [f32; 2],
}

impl Mode {
    fn new(hz: f32, decay: f32, gain: f32, pan: f32) -> Self {
        let (s, c) = (TAU * hz / RATE).sin_cos();
        let damping = (-1. / (decay * RATE)).exp();
        Self {
            x: 0.,
            y: 0.,
            c: c * damping,
            s: s * damping,
            level: [gain * (1. - pan).sqrt(), gain * (1. + pan).sqrt()],
        }
    }

    fn ring(&mut self, force: f32, pair: &mut [f32; 2]) {
        let next = self.c * self.x - self.s * self.y + force;
        self.y = self.s * self.x + self.c * self.y;
        self.x = next;
        pair[0] += self.y * self.level[0];
        pair[1] += self.y * self.level[1];
    }
}

// Smooth load, a slight slip and a second pull before release. Times are
// fractions of the take so the gestures stay distinct at every duration.
fn strain(t: f32, start: f32, peak: f32, end: f32) -> f32 {
    let p = if t < peak {
        (t - start) / (peak - start)
    } else {
        (end - t) / (end - peak)
    };
    let p = p.clamp(0., 1.);
    p * p * (3. - 2. * p)
}

pub(super) fn creak(variant: usize) -> Vec<f32> {
    let take = variant % 4;
    // Duration, tuning, average slip rate, side of the cabin, load curve, ticks.
    let (duration, tuning, rate, pan, pulls, ticks) = [
        (
            1.12,
            0.93,
            67.,
            -0.35,
            [(0., 0.21, 0.58, 0.91), (0.35, 0.53, 0.86, 0.72)],
            [0.053, 0.102, 0.291, 0.449, 0.673, 0.817],
        ),
        (
            0.76,
            1.18,
            99.,
            0.41,
            [(0., 0.12, 0.33, 0.64), (0.16, 0.37, 0.81, 1.)],
            [0.051, 0.213, 0.252, 0.47, 0.576, 0.753],
        ),
        (
            1.27,
            0.79,
            48.,
            0.22,
            [(0., 0.30, 0.69, 0.93), (0.52, 0.71, 0.90, 0.51)],
            [0.11, 0.343, 0.372, 0.582, 0.747, 0.844],
        ),
        (
            0.94,
            1.04,
            77.,
            -0.27,
            [(0., 0.16, 0.47, 0.83), (0.37, 0.58, 0.82, 0.98)],
            [0.036, 0.142, 0.411, 0.557, 0.604, 0.80],
        ),
    ][take];

    let mut rng = Noise(0x3a15_4791 ^ (take as u32 * 0x04b3_19ae));
    let mut body = [
        Mode::new(61. * tuning, 0.047, 0.87, pan * 0.41),
        Mode::new(97. * tuning, 0.038, 0.73, -pan * 0.6),
        Mode::new(151. * tuning, 0.024, 0.42, pan),
    ];
    let mut panel = [
        Mode::new(209. * tuning, 0.021, 0.84, pan),
        Mode::new(346. * tuning, 0.031, 0.52, pan + 0.13),
        Mode::new(489. * tuning, 0.018, 0.41, -pan * 0.66),
        Mode::new(816. * tuning, 0.011, 0.33, pan),
        Mode::new(1236. * tuning, 0.009, 0.16, pan - 0.19),
    ];
    let mut fasteners = [
        Mode::new(532. * tuning, 0.013, 0.64, -pan),
        Mode::new(1143. * tuning, 0.010, 0.46, pan),
        Mode::new(1764. * tuning, 0.007, 0.22, pan),
        Mode::new(2971. * tuning, 0.005, 0.17, -pan),
        Mode::new(4140. * tuning, 0.003, 0.075, pan),
    ];

    let frames = (RATE * duration).round() as usize;
    let mut audio: Vec<f32> = Vec::with_capacity(2 * frames);
    let mut next_tick = 0;
    let mut repeat = usize::MAX;
    let mut contact = 0.;
    let mut drag = 0.;
    let mut slip = 0.;
    let mut flutter = 0.;
    let mut pressure = 0.;
    let mut rumble = 0.;
    let mut highpass = [0.; 2];
    let mut peak = 0.0_f32;
    for n in 0..frames {
        let t = n as f32 / frames as f32;
        let load = pulls
            .iter()
            .map(|&(a, b, c, g)| g * strain(t, a, b, c))
            .sum::<f32>();

        // Vary the distance to the next slip instead of looping a buzz.
        drag = 0.996 * drag + 0.004 * rng.sample();
        pressure = 0.9991 * pressure + 0.0009 * rng.sample();
        slip -= rate * (0.68 + 0.55 * load + 0.19 * t + drag * 1.8).max(0.31) / RATE;
        let scrape = if slip <= 0. {
            slip += 1. + 0.31 * rng.sample();
            (0.22 + 0.12 * rng.sample()) * load
        } else {
            0.
        };
        flutter -= (14. + load * 8. + rate * 0.044) / RATE;
        let bump = if flutter <= 0. {
            flutter += 1. + 0.37 * rng.sample();
            rng.sample() * 0.21 * load
        } else {
            0.
        };

        let mut tick = 0.;
        if next_tick < ticks.len() && t >= ticks[next_tick] {
            next_tick += 1;
            tick = 0.4 + 0.19 * rng.sample();
            repeat = n + (RATE * (0.013 + 0.008 * rng.sample())) as usize;
        } else if n == repeat {
            tick = -0.145 + 0.068 * rng.sample();
        }
        contact = contact * 0.978 + tick;
        rumble = rumble * 0.82 + 0.18 * rng.sample();
        let mut pair = [0.; 2];
        let body_force = bump + 0.009 * rumble * load + 0.07 * tick;
        let friction = scrape
            + 0.008 * rng.sample() * load * (1. + pressure * 13.).clamp(0.34, 1.7)
            + 0.32 * tick;
        let rattle = tick + 0.13 * contact * rng.sample() + 0.002 * load * rng.sample();
        for m in &mut body {
            m.ring(body_force, &mut pair);
        }
        for m in &mut panel {
            m.ring(friction, &mut pair);
        }
        for m in &mut fasteners {
            m.ring(rattle, &mut pair);
        }

        // A dim, short opposite-wall reflection gives the dry contact a body.
        let fade = (0.5 - 0.5 * (PI * (n as f32 / (0.012 * RATE)).min(1.)).cos())
            * (0.5 - 0.5 * (PI * ((frames - 1 - n) as f32 / (0.080 * RATE)).min(1.)).cos());
        for side in 0..2 {
            let delay = [371, 489][side];
            let reflected = if n >= delay {
                audio[(n - delay) * 2 + (1 - side)]
            } else {
                0.
            };
            let sample = (pair[side] * 1.27 + 0.126 * reflected).tanh();
            highpass[side] += 0.0031 * (sample - highpass[side]);
            let output = (sample - highpass[side]) * fade;
            peak = peak.max(output.abs());
            audio.push(output);
        }
    }
    let gain = 0.72 / peak.max(0.001);
    for sample in &mut audio {
        *sample *= gain;
    }
    audio
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_stereo_takes_are_finite_and_fade_to_silence() {
        let mut lengths = Vec::new();
        for i in 0..4 {
            let samples = creak(i);
            assert_eq!(samples.len() % 2, 0);
            assert!((62400..=124800).contains(&samples.len()));
            assert!(samples.iter().all(|x| x.is_finite()));
            let peak = samples.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
            assert!((0.70..=0.74).contains(&peak));
            assert!(samples.chunks_exact(2).any(|p| (p[0] - p[1]).abs() > 0.01));
            assert!(samples[..96]
                .iter()
                .chain(samples.iter().rev().take(96))
                .all(|s| s.abs() < 0.002));
            assert!(!lengths.contains(&samples.len()));
            lengths.push(samples.len());
        }
    }
}
