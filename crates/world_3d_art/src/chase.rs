//! A horizon-stabilized boom trails the flight path, independent of the
//! aircraft's roll and rudder slip. Looking around never steers the aircraft.
use crate::{airframe::Airframe, landscape::ground};
use bevy::prelude::*;

#[derive(Default)]
pub struct Chase {
    path: Vec2,
    rate: Vec2,
    look: Vec2,
    pub aim: Option<Vec2>,
    pub zoom: f32,
    distance: f32,
}
fn direction(angles: Vec2) -> Quat {
    Quat::from_euler(EulerRot::YXZ, -angles.x, angles.y, 0.)
}
fn path(air: &Airframe) -> Vec2 {
    Vec2::new(air.heading, air.pitch)
}

impl Chase {
    pub fn input(
        &mut self,
        air: &Airframe,
        dt: f32,
        motion: Vec2,
        orbit: bool,
        zoom: bool,
        toggle: bool,
    ) {
        self.zoom += ((if zoom { 1. } else { 0. }) - self.zoom) * (1. - (-9. * dt).exp());
        if toggle {
            self.aim = if self.aim.is_some() {
                None
            } else {
                Some(path(air))
            };
        }
        let delta = motion * Vec2::new(1., -1.) * (1. - 0.45 * self.zoom);
        if orbit {
            self.look =
                (self.look + delta * 0.0055).clamp(Vec2::new(-3.1, -1.35), Vec2::new(3.1, 1.35));
        } else {
            self.look *= (-8.5 * dt).exp();
            if let Some(course) = &mut self.aim {
                *course += delta * 0.0024;
                course.x = course.x.clamp(air.heading - 1.2, air.heading + 1.2);
                course.y = course.y.clamp(-0.94, 0.94);
            }
        }
    }
    pub fn guide(&mut self, air: &Airframe, pitch: f32, roll: f32, rudder: f32) -> (f32, f32, f32) {
        let Some(goal) = self.aim else {
            return (pitch, roll, rudder);
        };
        let delta = goal - path(air);
        // An explicit stick input has priority over the heading selector.
        if pitch != 0. || roll != 0. || rudder != 0. {
            self.aim = Some(path(air));
            return (pitch, roll, rudder);
        }
        let target_bank = (-delta.x * 1.65).clamp(-1.05, 1.05);
        let ailerons = ((air.bank - target_bank) * 2.8).clamp(-1., 1.);
        let trim = air.pitch.clamp(-0.48, 0.48);
        let authority = (air.speed / 7.).sqrt().clamp(0.78, 1.08);
        let hold = trim / (0.70 * authority + trim.abs());
        let elevator = (delta.y * 3.35 + hold + air.bank.sin().powi(2) * 0.09).clamp(-1., 1.);
        (elevator, ailerons, (delta.x * 0.85).clamp(-0.34, 0.34))
    }
    pub fn follow(&mut self, air: &Airframe, dt: f32) {
        let goal = path(air);
        let dist = 9.15 + 0.108 * air.speed;
        if self.distance == 0. {
            self.path = goal;
            self.distance = dist;
        }
        // Analytic critically damped response. Angular lag stays bounded on
        // a tight turn. The arm follows speed more slowly than direction.
        let omega = 10.5;
        let err = self.path - goal;
        let decay = (-omega * dt).exp();
        let step = (self.rate + omega * err) * dt;
        self.path = goal + ((err + step) * decay).clamp(Vec2::splat(-0.39), Vec2::splat(0.39));
        self.rate = (self.rate - omega * step) * decay;
        self.distance += (dist - self.distance) * (1. - (-2.5 * dt).exp());
    }
    pub fn camera(&self, air: &Airframe) -> Transform {
        let mut angles = self.path + self.look;
        angles.y = angles.y.clamp(-1.28, 1.28);
        let rotation = direction(angles);
        let front = rotation * Vec3::NEG_Z;
        let up = rotation * Vec3::Y;
        let mut eye = air.pos - front * self.distance.max(9.) + up * (2.35 - 0.43 * self.zoom);
        // Raise the camera over the terrain while pulling out of a dive.
        eye.y = eye.y.max(ground(eye.x, eye.z) + 1.18).max(1.35);
        let ahead = air.pos + front * 4.6 + up * (0.90 - 0.23 * self.zoom);
        Transform::from_translation(eye).looking_at(ahead, Vec3::Y)
    }
    pub fn fov(&self) -> f32 {
        (51.0 - 19.5 * self.zoom).to_radians()
    }
    pub fn aim_point(&self, air: &Airframe) -> Option<Vec3> {
        self.aim
            .map(|angles| air.pos + direction(angles) * Vec3::NEG_Z * 40.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orbit_changes_view_without_touching_course_and_release_recenters() {
        let a = Airframe::new(Vec3::Y * 12.);
        let mut c = Chase::default();
        c.follow(&a, 0.);
        let before = c.camera(&a);
        c.input(&a, 0.05, Vec2::new(310., 0.), true, true, false);
        assert!(c.camera(&a).translation.distance(before.translation) > 8.);
        assert!(c.fov() < 51f32.to_radians());
        assert_eq!(c.guide(&a, 0., 0., 0.), (0., 0., 0.));
        c.input(&a, 1.2, Vec2::ZERO, false, false, false);
        assert!(c.camera(&a).translation.distance(before.translation) < 0.005);
    }
    #[test]
    fn camera_lags_a_turn_and_keeps_the_horizon_level() {
        let mut a = Airframe::new(Vec3::Y * 10.);
        let mut c = Chase::default();
        c.follow(&a, 0.);
        a.heading = 0.4;
        a.bank = 1.5;
        c.follow(&a, 1. / 60.);
        assert!(c.path.x > 0. && c.path.x < 0.1);
        assert!(c.camera(&a).right().y.abs() < 0.0001);
        c.follow(&a, 1.);
        assert!((c.path.x - a.heading).abs() < 0.003);
    }
    #[test]
    fn pointer_aim_commands_a_bank_instead_of_teleporting() {
        let mut a = Airframe::new(Vec3::Y * 10.);
        let mut c = Chase::default();
        c.input(&a, 0.05, Vec2::new(185., -70.), false, false, true);
        for _ in 0..360 {
            let (p, r, y) = c.guide(&a, 0., 0., 0.);
            a.advance(1. / 120., 0., p, r, y);
        }
        assert!((a.heading - 0.444).abs() < 0.09);
        assert!((a.pitch - 0.168).abs() < 0.08);
        assert!(a.bank.abs() < 0.15);
    }
}
