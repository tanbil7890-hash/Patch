//! Deterministic flight cues, interleaved stereo at the mixer's sample rate.
use super::SAMPLE_RATE;
use std::f32::consts::TAU;

const SR: f32 = SAMPLE_RATE as f32;

/// Two cascaded low passes take the edge off the air. Subtracting the slow
/// follower keeps turbulence out of the sub bass.
struct Air {
    seed: u32,
    cutoff: f32,
    rumble: f32,
    first: f32,
    second: f32,
    low: f32,
}

impl Air {
    fn new(seed: u32, low_hz: f32, high_hz: f32) -> Self {
        Self {
            seed,
            cutoff: 1. - (-TAU * high_hz / SR).exp(),
            rumble: 1. - (-TAU * low_hz / SR).exp(),
            first: 0.,
            second: 0.,
            low: 0.,
        }
    }

    fn sample(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let white = self.seed as i32 as f32 / 2_147_483_648.;
        self.first += self.cutoff * (white - self.first);
        self.second += self.cutoff * (self.first - self.second);
        self.low += self.rumble * (self.second - self.low);
        self.second - self.low
    }
}

/// Use the same gain for both channels. For a one-shot, window the DC
/// correction itself so the silent endpoints stay exactly silent.
fn finish(buffer: &mut [f32], peak: f32, looping: bool) {
    let frames = buffer.len() / 2;
    let mut sum = [0.0f64; 2];
    for frame in buffer.chunks_exact(2) {
        sum[0] += f64::from(frame[0]);
        sum[1] += f64::from(frame[1]);
    }
    let span = if looping { frames } else { frames - 1 };
    let mean = sum.map(|s| (s / span as f64) as f32);
    let mut max = 0.0f32;
    for (i, frame) in buffer.chunks_exact_mut(2).enumerate() {
        let weight = if looping {
            1.
        } else {
            1. - (TAU * i as f32 / span as f32).cos()
        };
        for (value, dc) in frame.iter_mut().zip(mean) {
            *value -= dc * weight;
            max = max.max(value.abs());
        }
    }
    let gain = peak / max.max(1e-8);
    for s in buffer {
        *s *= gain;
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A compressed-air squeak settling onto D4, with a fizzy, widening trail.
/// At 5.5 volleys/s there is still 40 ms of space before the next attack.
pub fn mint_bolt() -> Vec<f32> {
    let frames = SAMPLE_RATE as usize * 140 / 1000;
    let mut out = Vec::with_capacity(frames * 2);
    let mut spray = Air::new(0x5ac1_1337, 950., 5_400.);
    let mut fizz = Air::new(0xa6ce_0493, 1_200., 4_700.);
    for i in 0..frames {
        let t = i as f32 / SR;
        let remaining = (frames - 1 - i) as f32 / SR;
        let env = smooth(t / 0.002) * smooth(remaining / 0.020);
        // Analytic integral of an exponential pitch glide. A short sub-octave
        // adds weight to the attack without masking the rhythm cues.
        let sweep = 1. - (-t / 0.024).exp();
        let phase = TAU * (293.66 * t + 740. * 0.024 * sweep);
        let pop = (phase.sin() + 0.39 * (phase * 0.5).sin()) * (-t / 0.034).exp();
        let glass = (2.03 * phase).sin() * (-t / 0.013).exp();
        let trail = smooth(t / 0.011) * (-t / 0.040).exp();
        let mid = pop + 0.23 * glass + 0.91 * spray.sample() * trail;
        let side = 0.58 * fizz.sample() * trail;
        out.extend([env * (mid + side), env * (mid - side)]);
    }
    finish(&mut out, 0.62, false);
    out
}

/// Two seconds of twin-blade propeller wash at nominal speed. Only integer
/// numbers of revolutions and speed fluctuations occur in a single period.
pub fn motor_loop() -> Vec<f32> {
    let frames = SAMPLE_RATE as usize * 2;
    let mut out = Vec::with_capacity(frames * 2);
    let mut wake = Air::new(0x42da_3ff1, 92., 1_130.);
    let mut breeze = Air::new(0x1397_2fd3, 315., 1_970.);

    // Replay the same noise after one filter warm-up lap. The first output
    // frame follows the last naturally, even in the independent side band.
    let seeds = (wake.seed, breeze.seed);
    for _ in 0..frames {
        wake.sample();
        breeze.sample();
    }
    (wake.seed, breeze.seed) = seeds;
    for i in 0..frames {
        let t = TAU * i as f32 / frames as f32;
        let shaft = 73. * t + 0.83 * t.sin() + 0.24 * (3. * t).sin() + 0.057 * (13. * t).sin();
        let blade = shaft * 2.;
        let gust = 0.94 + 0.08 * (2. * t).cos() + 0.052 * (7. * t).sin();
        let pulse = (0.5 + 0.5 * blade.cos()).powi(3);
        let purr = 0.044 * shaft.sin()
            + 0.096 * blade.sin()
            + 0.063 * (blade * 2. - 0.61).sin()
            + 0.034 * (blade * 3. - 0.97).sin()
            + 0.016 * (blade * 5. - 1.36).sin();
        let mid = gust * (purr + wake.sample() * (0.76 + 0.56 * pulse));
        let side = breeze.sample() * (0.275 + 0.060 * (t + 0.4).cos());
        out.extend([mid + side, mid - side]);
    }
    finish(&mut out, 0.64, true);

    // Rotate stereo frames to a quiet crossing for a clean start without
    // fading down or duplicating an endpoint on every revolution.
    let crossing = out
        .windows(4)
        .step_by(2)
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let level = |f: &[f32]| f.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            level(a).total_cmp(&level(b))
        })
        .map_or(0, |(i, _)| i + 1);
    out.rotate_left(crossing * 2);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_mix(samples: &[f32]) {
        let n = (samples.len() / 2) as f32;
        let mut energy = [0.; 2];
        let mut dc = [0.; 2];
        let mut width = 0.;
        let mut mono = 0.;
        for f in samples.chunks_exact(2) {
            for c in 0..2 {
                assert!(f[c].is_finite() && f[c].abs() < 0.66);
                energy[c] += f[c] * f[c];
                dc[c] += f[c];
            }
            mono += ((f[0] + f[1]) * 0.5).powi(2);
            width += ((f[0] - f[1]) * 0.5).powi(2);
        }
        assert!(dc.iter().all(|x| (x / n).abs() < 1e-5));
        assert!((0.85..1.18).contains(&(energy[0] / energy[1])));
        assert!(width > mono * 0.001 && width < mono * 0.50);
        assert!((0.05..0.25).contains(&(mono / n).sqrt()));
    }

    #[test]
    fn bolt_has_silent_edges_and_clears_a_held_volley() {
        let bolt = mint_bolt();
        assert_eq!(bolt.len(), 2 * (SAMPLE_RATE as usize * 140 / 1000));
        assert!((bolt.len() / 2) as f32 * 5.5 < SR);
        assert_eq!(&bolt[..2], &[0., 0.]);
        assert_eq!(&bolt[bolt.len() - 2..], &[0., 0.]);
        assert_eq!(bolt, mint_bolt());
        check_mix(&bolt);
    }

    #[test]
    fn propeller_stays_audible_across_the_seam_without_a_click() {
        let air = motor_loop();
        assert_eq!(air.len(), 4 * SAMPLE_RATE as usize);
        assert_eq!(air, motor_loop());
        check_mix(&air);
        for c in 0..2 {
            let last = air[air.len() - 2 + c];
            assert!(air[c].abs() < 0.01);
            assert!(last.abs() < 0.01);
            assert!((last - air[c]).abs() < 0.02);
        }
        for part in air.chunks_exact(SAMPLE_RATE as usize / 10) {
            let rms = (part.iter().map(|s| s * s).sum::<f32>() / part.len() as f32).sqrt();
            assert!((0.05..0.28).contains(&rms));
        }
    }
}
