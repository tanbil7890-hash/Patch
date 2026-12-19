//! Travelling twin mint bolts for the courier run. The HUD, collision check
//! and visible saucers all sample the same course clock, including on pause.
use crate::flight::route;
use bevy::prelude::*;

pub const SAUCERS: usize = 5;
pub const BOLTS: usize = 16;
pub const LIFE: f32 = 1.22;
pub const RELOAD: f32 = 0.18;
pub const CONVERGENCE: f32 = 24.;
const SPEED: f32 = 24.;
const RADII: Vec3 = Vec3::new(1.52, 1.03, 1.48);
const Z: [f32; SAUCERS] = [48.1, 20.5, -7.1, -34.7, -59.4];

pub fn saucer(i: usize, time: f32) -> Vec3 {
    // Weave across the gaps between peppermint rings.
    let phase = (1.37 + 0.09 * i as f32) * time + 1.9 * i as f32;
    let (side, altitude) = [
        (0., 0.76),
        (2.6, 2.15),
        (-2.5, 1.25),
        (2.9, -0.9),
        (-1.8, 1.9),
    ][i];
    route(Z[i])
        + Vec3::new(
            side + 3.45 * phase.sin(),
            altitude + 0.85 * (phase * 1.47).cos(),
            0.,
        )
}

#[derive(Clone, Copy, Default)]
pub struct Bolt {
    pub position: Vec3,
    pub velocity: Vec3,
    pub life: f32,
}

#[derive(Default)]
pub struct Volley {
    pub bolts: [Bolt; BOLTS],
    pub popped: [bool; SAUCERS],
    pub burst: Vec3,
    pub burst_left: f32,
    pub cooldown: f32,
    pub fired: u32,
}

// In the saucer's moving frame the bolt traces a short segment. Intersect
// that segment with the scaled hull, including shots crossing between frames.
fn overlaps(a: Vec3, b: Vec3, src: Vec3, dst: Vec3) -> bool {
    let p = (a - src) / RADII;
    let d = (b - dst) / RADII - p;
    let t = (-p.dot(d) / d.length_squared().max(1e-10)).clamp(0., 1.);
    (p + t * d).length_squared() <= 1.
}

impl Volley {
    pub fn score(&self) -> usize {
        self.popped.iter().filter(|&&v| v).count()
    }

    pub fn fire(&mut self, plane: &Transform, speed: f32) {
        if self.cooldown > 0. {
            return;
        }
        self.cooldown = RELOAD;
        self.fired += 1;
        let aim = plane.transform_point(Vec3::NEG_Z * CONVERGENCE);
        for side in [-1., 1.] {
            let p = plane.transform_point(Vec3::new(side * 0.94, -0.29, -0.60));
            if let Some(slot) = self.bolts.iter_mut().find(|b| b.life <= 0.) {
                *slot = Bolt {
                    position: p,
                    velocity: (aim - p).normalize() * (SPEED + speed),
                    life: LIFE,
                };
            }
        }
    }

    pub fn step(&mut self, time: f32, dt: f32) {
        self.cooldown = (self.cooldown - dt).max(0.);
        self.burst_left = (self.burst_left - dt).max(0.);
        for bolt in &mut self.bolts {
            if bolt.life <= 0. {
                continue;
            }
            let prev = bolt.position;
            let step = dt.min(bolt.life);
            bolt.position += bolt.velocity * step;
            bolt.life -= step;
            for (i, z) in Z.into_iter().enumerate() {
                if self.popped[i]
                    || z < bolt.position.z.min(prev.z) - RADII.z
                    || z > prev.z.max(bolt.position.z) + RADII.z
                {
                    continue;
                }
                let dst = saucer(i, time + step);
                if overlaps(prev, bolt.position, saucer(i, time), dst) {
                    self.burst = dst;
                    self.burst_left = 0.64;
                    self.popped[i] = true;
                    bolt.life = 0.;
                    break;
                }
            }
        }
    }

    /// A suggested intercept, never a change to an in-flight bolt's direction.
    pub fn lead(&self, plane: &Transform, time: f32, speed: f32) -> Option<Vec3> {
        let p = plane.transform_point(Vec3::new(0., -0.29, -0.6));
        let forward = plane.rotation * Vec3::NEG_Z;
        let i = (0..SAUCERS)
            .filter(|&i| {
                let delta = saucer(i, time) - p;
                !self.popped[i]
                    && delta.dot(forward) > 1.5
                    && delta.normalize_or_zero().dot(forward) > 0.70
            })
            .min_by(|&a, &b| {
                p.distance_squared(saucer(a, time))
                    .total_cmp(&p.distance_squared(saucer(b, time)))
            })?;
        let mut travel = 0.;
        for _ in 0..5 {
            travel = p.distance(saucer(i, time + travel)) / (SPEED + speed);
        }
        (travel <= LIFE).then(|| saucer(i, time + travel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fire_toward(p: Vec3, aim: Vec3, speed: f32) -> Volley {
        let plane = Transform::from_translation(p).looking_at(aim, Vec3::Y);
        let mut volley = Volley::default();
        volley.fire(&plane, speed);
        volley
    }

    #[test]
    fn aiming_ahead_hits_a_crossing_glazer_and_aiming_at_it_misses() {
        let p = saucer(0, 0.) + Vec3::Z * 21.;
        for speed in [3.5, 7., 14.] {
            let plane = Transform::from_translation(p);
            let aim = Volley::default().lead(&plane, 0., speed).unwrap();
            let mut ahead = fire_toward(p, aim, speed);
            let mut behind = fire_toward(p, saucer(0, 0.), speed);
            for i in 0..85 {
                ahead.step(i as f32 / 60., 1. / 60.);
                behind.step(i as f32 / 60., 1. / 60.);
                if i < 24 {
                    assert_eq!(ahead.score(), 0, "No instant damage");
                }
            }
            assert_eq!(behind.score(), 0);
            assert_eq!(ahead.score(), 1, "A pair scores only once");
            assert!(ahead.bolts.iter().all(|b| b.life <= 0.));
        }
    }
    #[test]
    fn crossing_between_frames_counts_but_close_miss_does_not() {
        assert!(overlaps(3. * Vec3::Z, -2. * Vec3::Z, -Vec3::X, Vec3::X));
        assert!(!overlaps(
            3. * Vec3::Z,
            -2. * Vec3::Z,
            1.1 * Vec3::Y,
            1.1 * Vec3::Y
        ));
    }
    #[test]
    fn course_bends_and_throttle_changes_never_redirect_fired_bolts() {
        let mut v = fire_toward(Vec3::ZERO, Vec3::NEG_Z, 7.);
        let before = v.bolts[0];
        v.fire(&Transform::from_rotation(Quat::from_rotation_y(0.5)), 14.);
        v.step(0., 0.1);
        assert_eq!(v.bolts.iter().filter(|b| b.life > 0.).count(), 2);
        assert!(
            v.bolts[0]
                .position
                .distance(before.position + before.velocity * 0.1)
                < 1e-5
        );
        assert!(v.lead(&Transform::from_xyz(0., 0., 99.), 0., 3.5).is_none());
    }
}
