//! Peppermint Pursuit. Three independently mixed parts for the D-major
//! flight cue. Notes are placed on its 64-beat timeline, with overlapping
//! releases folded over the loop seam. No pitch changes to the music bus.
use super::{track_len_samples, SAMPLE_RATE};
use crate::TrackId;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Layer {
    Rush,
    Bank,
    Pursuit,
}

// Each bar's three rising pitches, followed by an answer in a lower register.
// The final suspended fourth falls to C# on the last two beats.
const VOICES: [[i32; 4]; 16] = [
    [62, 66, 69, 57],
    [61, 64, 69, 57],
    [59, 62, 66, 54],
    [59, 62, 67, 55],
    [62, 66, 69, 54],
    [59, 62, 67, 55],
    [59, 64, 67, 52],
    [62, 64, 69, 57],
    [59, 62, 69, 55],
    [61, 64, 69, 57],
    [61, 64, 66, 54],
    [59, 62, 66, 54],
    [59, 62, 66, 55],
    [61, 64, 69, 57],
    [59, 62, 66, 54],
    [62, 64, 69, 57],
];

// Two-bar phrases, staggered against the flute in the first half. The
// second half descends in contrary motion to the string section.
const BELLS: &[(f32, i32, f32)] = &[
    (0.75, 69, 0.7),
    (1.5, 74, 1.),
    (3.5, 73, 0.7),
    (4.5, 69, 0.86),
    (6.75, 64, 0.6),
    (8.5, 66, 0.88),
    (9.25, 71, 0.74),
    (10.5, 74, 1.),
    (12.75, 71, 0.83),
    (13.5, 67, 0.66),
    (16.5, 69, 0.77),
    (17.5, 74, 1.),
    (19.5, 76, 0.72),
    (20.5, 74, 0.91),
    (22.75, 71, 0.76),
    (24.5, 67, 0.91),
    (25.25, 71, 0.78),
    (26.5, 76, 0.83),
    (28.5, 74, 0.7),
    (30., 73, 0.94),
    (32., 79, 0.92),
    (33.5, 76, 0.68),
    (35., 74, 0.8),
    (37., 73, 0.88),
    (38.5, 69, 0.8),
    (40., 73, 0.92),
    (41.5, 69, 0.7),
    (43., 66, 0.71),
    (45., 62, 0.86),
    (46.5, 66, 0.8),
    (48., 74, 1.),
    (49.5, 71, 0.78),
    (51., 67, 0.67),
    (53., 69, 0.85),
    (54.5, 73, 0.66),
    (56., 74, 0.92),
    (57.5, 78, 0.75),
    (59., 74, 0.73),
    (60.5, 69, 0.69),
    (62., 73, 0.91),
    (63.5, 69, 0.67),
];

impl Layer {
    pub const ALL: [Self; 3] = [Self::Rush, Self::Bank, Self::Pursuit];

    pub fn render(self) -> Vec<f32> {
        let size = track_len_samples(TrackId::Flight);
        let sr = SAMPLE_RATE as f32;
        let mut buf = vec![0.; size * 2];
        let mut note = |beat: f32, midi: i32, gain: f32, pan: f32| {
            let start = (beat * size as f32 / 64.).round() as usize;
            let freq = 440. * 2f32.powf((midi - 69) as f32 / 12.);
            let seconds = match self {
                Self::Rush => 0.38,
                Self::Bank => 1.74,
                Self::Pursuit => 0.42,
            };
            let left = (0.5 - pan * 0.5).sqrt();
            let right = (0.5 + pan * 0.5).sqrt();
            for j in 0..(seconds * sr) as usize {
                let t = j as f32 / sr;
                let phase = TAU * freq * t;
                let tail = ((seconds - t) * 70.).min(1.);
                let sample = match self {
                    // Short wooden mallet with a high, quickly damped partial.
                    Self::Rush => {
                        0.135
                            * (1. - (-680. * t).exp())
                            * (-13. * t).exp()
                            * (phase.sin() + 0.48 * (-25. * t).exp() * (3.02 * phase).sin())
                    }
                    // A pair of slightly detuned glass bars, with a soft hammer.
                    Self::Bank => {
                        0.115
                            * (1. - (-220. * t).exp())
                            * (-3.4 * t).exp()
                            * (0.62 * phase.sin()
                                + 0.38 * (1.003 * phase).sin()
                                + 0.27 * (-4. * t).exp() * (2.71 * phase).sin())
                    }
                    // Pitched hand drum, falling a minor third into the bass.
                    Self::Pursuit => {
                        let drum = phase + freq * 0.043 * (1. - (-34. * t).exp());
                        0.185
                            * (1. - (-950. * t).exp())
                            * (-12. * t).exp()
                            * (drum.sin() + 0.33 * (-11. * t).exp() * (1.52 * drum).sin())
                    }
                } * gain
                    * tail;
                let i = (start + j) % size * 2;
                buf[i] += sample * left;
                buf[i + 1] += sample * right;
                if self == Self::Bank {
                    let echo = (i + 2 * (size * 3 / 256)) % (size * 2);
                    buf[echo] += sample * right * 0.22;
                    buf[echo + 1] += sample * left * 0.22;
                }
            }
        };
        if self == Self::Bank {
            for &(beat, key, gain) in BELLS {
                note(
                    beat,
                    key,
                    gain,
                    if (beat as usize / 2) % 2 == 0 {
                        -0.43
                    } else {
                        0.47
                    },
                );
            }
        } else {
            for (bar, [a, b, c, d]) in VOICES.into_iter().enumerate() {
                let beat = bar as f32 * 4.;
                let resolve = if bar == 7 || bar == 15 { 61 } else { a };
                match self {
                    Self::Rush => {
                        note(beat + 0.5, a, 1., -0.45);
                        note(beat + 1.25, b, 0.69, 0.31);
                        note(beat + 1.75, c, 0.83, 0.4);
                        if bar % 2 == 0 {
                            note(beat + 2.5, b, 0.68, -0.18);
                        }
                        note(beat + 3.5, resolve, 0.91, -0.35);
                        if bar % 4 == 3 {
                            note(beat + 3.75, d, 0.73, 0.25);
                        }
                    }
                    Self::Pursuit => {
                        note(beat, d - 12, 0.84, -0.14);
                        note(beat + 0.75, a - 12, 0.60, 0.28);
                        note(beat + 1.5, d - 12, 1., -0.1);
                        note(beat + 2.75, resolve - 12, 0.78, 0.23);
                        if bar % 4 == 3 {
                            note(beat + 3.25, b - 12, 0.67, 0.26);
                            note(beat + 3.5, resolve - 12, 0.81, -0.16);
                            note(beat + 3.75, d - 12, 0.9, -0.28);
                        }
                    }
                    Self::Bank => unreachable!(),
                }
            }
        }
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_three_parts_fit_the_score_and_leave_headroom() {
        let mut combined = vec![0f32; 2 * track_len_samples(TrackId::Flight)];
        for layer in Layer::ALL {
            let s = layer.render();
            assert_eq!(s.len(), combined.len());
            assert!(s.iter().all(|x| x.is_finite() && x.abs() < 0.4));
            assert!(s.iter().any(|x| x.abs() > 0.04));
            for c in [0, 1] {
                assert!((s[c] - s[s.len() - 2 + c]).abs() < 0.01);
            }
            for (dst, x) in combined.iter_mut().zip(s) {
                *dst += x;
            }
        }
        assert!(combined.iter().all(|x| x.abs() < 0.55));
    }
}
