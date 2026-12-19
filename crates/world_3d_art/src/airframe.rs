//! A point-mass aircraft in still air. Positions and velocities use world axes.
//! Heading and pitch describe the flight path. The fuselage can yaw relative
//! to that path as the rudder deflects. All angles and rates use radians.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub const MIN_SPEED: f32 = 3.5;
pub const MAX_SPEED: f32 = 14.0;
const CRUISE: f32 = 7.0;
const RANGE: f32 = MAX_SPEED - MIN_SPEED;
// Gravity in valley units. At cruise, 45 degrees of bank gives a 12.25 m radius.
const G: f32 = 4.0;
const MAX_PITCH: f32 = 1.20;

#[derive(Debug, Clone, Copy)]
pub struct Airframe {
    pub pos: Vec3,
    pub velocity: Vec3,
    /// Positive toward +X from -Z. Unwrapped for continuous camera tracking.
    pub heading: f32,
    pub pitch: f32,
    /// Left wing down is positive. Wrapped to [-pi, pi).
    pub bank: f32,
    pub speed: f32,
    /// Persistent lever position, independent of instantaneous airspeed.
    pub throttle: f32,
    /// The long-winged airframe retains the current flight path on selection.
    pub(crate) heavy: bool,
    pub(crate) levelled: bool,
    engine: f32,
    roll_rate: f32,
    elevator_rate: f32,
    rudder_rate: f32,
    slip: f32,
}

impl Default for Airframe {
    fn default() -> Self {
        Self::new(Vec3::ZERO)
    }
}

impl Airframe {
    pub fn new(pos: Vec3) -> Self {
        let throttle = (CRUISE - MIN_SPEED) / RANGE;
        Self {
            pos,
            velocity: Vec3::NEG_Z * CRUISE,
            heading: 0.0,
            pitch: 0.0,
            bank: 0.0,
            speed: CRUISE,
            throttle,
            heavy: false,
            levelled: false,
            engine: throttle,
            roll_rate: 0.0,
            elevator_rate: 0.0,
            rudder_rate: 0.0,
            slip: 0.0,
        }
    }

    pub fn pose(&self) -> Transform {
        let attitude = Quat::from_euler(EulerRot::YXZ, -self.heading, self.pitch, self.bank);
        Transform::from_translation(self.pos)
            .with_rotation(attitude * Quat::from_rotation_y(-self.slip))
    }

    /// Step at up to 1/120 s. Positive inputs add power, pull up, roll right
    /// and apply right rudder. The caller handles terrain and collisions.
    pub fn advance(&mut self, dt: f32, throttle: f32, pitch: f32, roll: f32, rudder: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let stick = |x: f32| {
            if x.is_finite() {
                x.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        let (throttle, pitch, roll, rudder) =
            (stick(throttle), stick(pitch), stick(roll), stick(rudder));
        let approach =
            |x: f32, target: f32, rate: f32| x + (target - x) * (1.0 - (-rate * dt).exp());

        self.throttle = (self.throttle + (if self.heavy { 0.33 } else { 0.58 }) * throttle * dt)
            .clamp(0.0, 1.0);
        self.engine = approach(
            self.engine,
            self.throttle,
            if self.heavy { 2.2 } else { 8.0 },
        );

        // Angular inertia prevents a key press or release from snapping the
        // attitude. Releasing the ailerons levels along the shorter arc.
        let authority = (self.speed / CRUISE).sqrt().clamp(0.78, 1.08);
        // A large transport seeks a bank angle, with a long roll-in and
        // recovery. Do not inherit a fighter's roll command on the switch.
        let roll_command = if self.heavy {
            ((-roll * 0.79 - self.bank) * 1.52).clamp(-0.61, 0.61) * authority
        } else {
            let level = (-1.8 * self.bank).clamp(-1.12, 1.12);
            -roll * 1.98 * authority + level * (1.0 - roll.abs())
        };
        self.roll_rate = approach(
            self.roll_rate,
            roll_command,
            if self.heavy { 2.6 } else { 7.5 },
        );
        self.bank = (self.bank + self.roll_rate * dt + PI).rem_euclid(TAU) - PI;

        let (elevator, yaw, response) = if self.heavy {
            (0.285, 0.145, 2.35)
        } else {
            (0.70, 0.52, 6.0)
        };
        self.elevator_rate = approach(self.elevator_rate, elevator * pitch * authority, response);
        self.rudder_rate = approach(self.rudder_rate, yaw * rudder / authority, response * 0.75);
        self.slip = approach(
            self.slip,
            (if self.heavy { 0.055 } else { 0.14 }) * rudder,
            response + 1.0,
        );

        // Resolve lift and rudder acceleration perpendicular to the velocity.
        // Auto-trim supplies G*cos(pitch)/cos(bank) through moderate banks.
        // Beyond that, limit lift and unload toward knife edge so the plane
        // loses altitude. Elevator and rudder rotate with the aircraft.
        let (sb, cb) = self.bank.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let upright = cb.max(0.0);
        let gravity_normal = G * cp;
        let trim = gravity_normal * upright / (upright * upright).max(0.5);
        let recover = (1.0 - pitch.abs()) * upright * self.pitch.clamp(-0.48, 0.48);
        let lift = trim + self.speed * (self.elevator_rate - recover);
        let side = self.speed * self.rudder_rate;
        let normal = lift * cb + side * sb - gravity_normal;
        let lateral = -lift * sb + side * cb;
        let limit = if self.heavy {
            0.61_f32.max(self.pitch.abs() - dt * 0.28)
        } else {
            MAX_PITCH
        };
        self.pitch = (self.pitch + dt * normal / self.speed).clamp(-limit, limit);
        self.heading += dt * lateral / (self.speed * cp) * if self.heavy { 0.50 } else { 1. };

        // Thrust balances quadratic drag at the selected trim speed. Loading
        // the wings and skidding add drag. Gravity converts altitude to speed.
        let trim_speed = MIN_SPEED + RANGE * self.engine;
        let thrust_minus_drag = 0.19 * (trim_speed * trim_speed - self.speed * self.speed);
        let load = lift / G;
        let induced = 0.16 * (load * load - 1.0).max(0.0) + 0.32 * self.slip.powi(2) * self.speed;
        let acceleration = thrust_minus_drag - induced - G * sp;
        self.speed = (self.speed + dt * acceleration).clamp(MIN_SPEED, MAX_SPEED);

        let (sh, ch) = self.heading.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let old_velocity = self.velocity;
        self.velocity = self.speed * Vec3::new(sh * cp, sp, -ch * cp);
        self.pos += (old_velocity + self.velocity) * (0.5 * dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;
    const NEUTRAL: [f32; 4] = [0.0; 4];

    fn fly(a: &mut Airframe, steps: usize, [thrust, pitch, roll, rudder]: [f32; 4]) {
        for _ in 0..steps {
            a.advance(DT, thrust, pitch, roll, rudder);
        }
    }

    #[test]
    fn bomber_takes_longer_to_roll_and_can_climb_above_the_old_limit() {
        let mut courier = Airframe::default();
        let mut heavy = Airframe {
            heavy: true,
            ..courier
        };
        for plane in [&mut courier, &mut heavy] {
            fly(plane, 80, [0., 0., 1., 0.]);
        }
        assert!(heavy.bank.abs() < 0.42 * courier.bank.abs());
        assert!(heavy.heading.abs() < courier.heading.abs() * 0.40);
        fly(&mut heavy, 3600, [1., 1., 0., 0.]);
        assert!(heavy.pos.y > 150. && heavy.pos.is_finite());
    }

    #[test]
    fn trimmed_flight_keeps_its_world_line() {
        let origin = Vec3::new(2.0, 7.5, 69.0);
        let mut a = Airframe::new(origin);
        fly(&mut a, 120 * 20, NEUTRAL);
        assert!(a.pos.distance(origin + Vec3::NEG_Z * 140.) < 0.01);
        assert_eq!(a.velocity, Vec3::NEG_Z * CRUISE);
        assert_eq!(a.pose().translation, a.pos);
        assert_eq!(a.pose().rotation, Quat::IDENTITY);
    }

    #[test]
    fn coordinated_turn_rate_is_gravity_times_tangent_over_speed() {
        for sign in [-1., 1.] {
            let mut rates = Vec::new();
            for speed in [5., 10.] {
                let mut a = Airframe::default();
                a.bank = -sign * 0.55;
                a.speed = speed;
                a.velocity = speed * Vec3::NEG_Z;
                a.engine = (speed - MIN_SPEED) / RANGE;
                a.throttle = a.engine;
                fly(&mut a, 1, NEUTRAL);
                let rate = a.heading / DT;
                assert!((rate + G * a.bank.tan() / speed).abs() < 1e-5);
                assert!(sign * a.velocity.x > 0. && a.pitch.abs() < 1e-5);
                assert!(a.speed < speed);
                assert!(a.pose().forward().dot(a.velocity.normalize()) > 0.9999);
                rates.push(rate.abs());
            }
            assert!((rates[0] / rates[1] - 2.).abs() < 0.001);
        }
    }

    #[test]
    fn power_lags_the_lever_and_stays_set() {
        let mut a = Airframe::default();
        fly(&mut a, 60, [1., 0., 0., 0.]);
        let lever = a.throttle;
        let speed = a.speed;
        assert!(speed > CRUISE + 0.5 && speed < MIN_SPEED + RANGE * lever);
        fly(&mut a, 180, NEUTRAL);
        assert_eq!(a.throttle, lever);
        assert!(a.speed > speed);
        fly(&mut a, 240, [1., 0., 0., 0.]);
        assert!(a.throttle == 1. && a.speed > MAX_SPEED - 0.1);
        fly(&mut a, 600, [-1., 0., 0., 0.]);
        assert!(a.throttle == 0. && a.speed < MIN_SPEED + 0.1);
    }

    #[test]
    fn climb_costs_speed_and_diving_recovers_it() {
        let mut climb = Airframe::default();
        let mut dive = climb;
        fly(&mut climb, 120, [0., 1., 0., 0.]);
        fly(&mut dive, 120, [0., -1., 0., 0.]);
        assert!(climb.speed < CRUISE && climb.pos.y > 1.);
        assert!(dive.speed > CRUISE && dive.pos.y < -1.);
        assert!(climb.pose().forward().y > 0. && dive.pose().forward().y < 0.);
    }

    #[test]
    fn elevator_rotates_with_the_wings() {
        for bank in [0., -PI * 0.5, PI * 0.5, PI] {
            let mut pull = Airframe::default();
            pull.bank = bank;
            let mut push = pull;
            fly(&mut pull, 6, [0., 1., 0., 0.]);
            fly(&mut push, 6, [0., -1., 0., 0.]);
            let response = pull.velocity - push.velocity;
            assert!(response.dot(Vec3::new(-bank.sin(), bank.cos(), 0.)) > 0.025);
        }
    }

    #[test]
    fn sustained_roll_inverts_and_recovers_in_both_directions() {
        for direction in [-1., 1.] {
            let mut a = Airframe::default();
            let stick = [0., 0., direction, 0.];
            fly(&mut a, 120, stick);
            assert!((100.0..125.0).contains(&(-direction * a.roll_rate.to_degrees())));
            fly(&mut a, 84, stick);
            assert!(a.pose().up().y < -0.8);
            fly(&mut a, 180, stick);
            assert!(a.pose().up().y > 0.6);
            fly(&mut a, 360, NEUTRAL);
            assert!(a.bank.abs() < 0.01);
        }
    }

    #[test]
    fn playtest_keys_change_course_without_reversing_momentum() {
        let mut a = Airframe::default();
        fly(&mut a, 35 * 2, [1., 1., 1., 0.]);
        assert!(a.pitch > 0.15 && a.heading > 0.18);
        assert!((-1.12..-0.6).contains(&a.bank));
        assert!(a.speed > CRUISE + 0.6 && a.pos.x > 0. && a.pos.y > 0.);
        let start = a;
        let mut no_rudder = a;
        fly(&mut no_rudder, 45 * 2, [-1., 0., 0., 0.]);
        fly(&mut a, 45 * 2, [-1., 0., 0., -1.]);
        assert!(a.speed < start.speed && a.throttle < start.throttle);
        assert!(a.heading < no_rudder.heading && a.pos.x < no_rudder.pos.x);
        assert!(a.velocity.x > 0. && a.pose().forward().x < a.velocity.normalize().x);
        assert!(a.bank > start.bank && a.bank < -0.1);
    }

    #[test]
    fn sustained_extreme_inputs_remain_finite() {
        let mut a = Airframe::default();
        a.advance(0., 1., 1., 1., 1.);
        assert_eq!(a.pos, Vec3::ZERO);
        for i in 0..(120 * 120) {
            let command = |span| if (i / span) % 2 == 0 { 1. } else { -1. };
            a.advance(DT, command(337), command(493), command(241), command(119));
            assert!((MIN_SPEED..=MAX_SPEED).contains(&a.speed));
            assert!(a.pitch.abs() <= MAX_PITCH);
            assert!(a.pos.is_finite() && a.pose().rotation.is_normalized());
            assert!((a.velocity.length() - a.speed).abs() < 1e-4);
        }
    }
}
