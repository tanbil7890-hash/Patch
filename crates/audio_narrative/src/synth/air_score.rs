//! Three independently mixed parts of The Last Delivery share one 64-beat timeline.
use super::orchestra;
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Layer {
    Rush,
    Bank,
    Pursuit,
}

impl Layer {
    pub const ALL: [Self; 3] = [Self::Rush, Self::Bank, Self::Pursuit];
    pub fn render(self) -> Vec<f32> {
        orchestra::layer(self as usize)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{synth::track_len_samples, TrackId};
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
