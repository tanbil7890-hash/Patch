//! The courier and two escort planes face six Glaze interceptors.
//! All flight and projectile motion uses the campaign's virtual clock.
use bevy::prelude::*;

pub const MAX_SHOTS: usize = 128;
pub const MAX_BURSTS: usize = 32;
pub const BURST_LIFE: f32 = 0.65;
pub const CONVERGENCE: f32 = 78.;
const MINT_SPEED: f32 = 118.;
const MINT_LIFE: f32 = 1.45;
const NOSE: Vec3 = Vec3::new(0., -0.29, -0.6);
const PLAYER: usize = 8;

#[derive(Clone, Copy)]
pub struct Pilot {
    pub pose: Transform,
    pub ally: bool,
    pub hp: f32,
    velocity: Vec3,
    bank: f32,
    reload: f32,
    trail: u8,
    volley: u32,
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub pos: Vec3,
    pub velocity: Vec3,
    pub ally: bool,
    life: f32,
    owner: usize,
}

#[derive(Clone, Copy)]
pub struct Burst {
    pub pos: Vec3,
    pub age: f32,
}

#[derive(Default)]
pub struct Skirmish {
    pub pilots: Vec<Pilot>,
    pub shots: Vec<Shot>,
    pub bursts: Vec<Burst>,
    pub health: f32,
    /// Number of Glaze planes brought down by the courier.
    pub kills: usize,
    pub volleys: u32,
    pub elapsed: f32,
    pub hit_flash: f32,
    pub confirmed: f32,
    reload: f32,
    previous: Option<Vec3>,
}

// Solve |offset + v t| = speed t. The mint bolts are faster than any plane.
fn intercept(origin: Vec3, pos: Vec3, velocity: Vec3, speed: f32) -> (Vec3, f32) {
    let offset = pos - origin;
    let closing = speed * speed - velocity.length_squared();
    let along = offset.dot(velocity);
    let t = (along + (along * along + closing * offset.length_squared()).sqrt()) / closing;
    (pos + t * velocity, t)
}

// Closest approach in the moving plane's frame, over one simulation tick.
fn contact(a: Vec3, b: Vec3, radius: f32) -> Option<f32> {
    let d = b - a;
    let t = (-a.dot(d) / d.length_squared().max(1e-8)).clamp(0., 1.);
    ((a + d * t).length_squared() <= radius * radius).then_some(t)
}

impl Skirmish {
    pub fn start(&mut self) {
        *self = Self {
            health: 100.,
            pilots: Vec::with_capacity(8),
            shots: Vec::with_capacity(MAX_SHOTS),
            bursts: Vec::with_capacity(MAX_BURSTS),
            ..default()
        };
        // The first scout holds a level course during the opening seconds.
        for (x, y, z, course, cruise, hp) in [
            (0., 38., 79., Vec3::NEG_Z, 15., 48.),
            (-48., 45., 32., Vec3::new(1., 0., -0.25), 19., 68.),
            (55., 35., 8., Vec3::new(-1., 0., -0.4), 21., 68.),
            (-97., 52., -43., Vec3::new(0.86, 0., 1.), 22., 80.),
            (94., 64., -82., Vec3::new(-0.54, 0., 1.), 23., 88.),
            (5., 56., -126., Vec3::new(0.45, 0., 1.), 24., 96.),
            (-14., 40., 134., Vec3::NEG_Z, 22., 100.),
            (14., 42., 134., Vec3::NEG_Z, 22., 100.),
        ] {
            let i = self.pilots.len();
            self.pilots.push(Pilot {
                pose: Transform::from_xyz(x, y, z).looking_to(course, Vec3::Y),
                ally: i >= 6,
                hp,
                velocity: course.normalize() * cruise,
                bank: 0.,
                reload: if i < 6 { 3.2 + i as f32 * 0.47 } else { 1.4 },
                trail: 0,
                volley: 0,
            });
        }
    }

    pub fn remaining(&self) -> usize {
        self.pilots.iter().filter(|p| !p.ally && p.hp > 0.).count()
    }

    pub fn lead(&self, player: &Transform, speed: f32) -> Option<Vec3> {
        let origin = player.transform_point(NOSE);
        let forward = player.rotation * Vec3::NEG_Z;
        self.pilots
            .iter()
            .filter(|p| !p.ally && p.hp > 0.)
            .filter_map(|p| {
                let (point, t) =
                    intercept(origin, p.pose.translation, p.velocity, MINT_SPEED + speed);
                let aim = point - origin;
                let facing = aim.normalize_or_zero().dot(forward);
                // Favor a centered target over a closer one crossing the wing.
                let score = aim.length() * 0.38 + (1. - facing) * 480.;
                (facing > 0.70 && t < MINT_LIFE && t > 0.025).then_some((score, point))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    }

    fn fire_mint(&mut self, player: &Transform, speed: f32) {
        let origin = player.transform_point(NOSE);
        let center = player.transform_point(Vec3::NEG_Z * CONVERGENCE);
        let axis = (center - origin).normalize_or_zero();
        // A narrow magnetic catch helps with small stick corrections. Once
        // launched, the two visible candies travel on straight lines.
        let aim = self
            .lead(player, speed)
            .filter(|&point| (point - origin).normalize_or_zero().dot(axis) > 0.996)
            .unwrap_or(center);
        for side in [-0.94, 0.94] {
            let pos = player.transform_point(NOSE + Vec3::X * side);
            self.shots.push(Shot {
                pos,
                velocity: (aim - pos).normalize_or_zero() * (MINT_SPEED + speed),
                ally: true,
                owner: PLAYER,
                life: MINT_LIFE,
            });
        }
        self.volleys += 1;
        self.reload += 1. / 5.5;
    }

    pub fn step(&mut self, dt: f32, player: &Transform, speed: f32, fire: bool) {
        if !dt.is_finite() || dt <= 0. || self.health <= 0. || self.remaining() == 0 {
            return;
        }
        let speed = speed.clamp(0., 30.);
        let from = self.previous.unwrap_or(player.translation);
        self.previous = Some(player.translation);
        let count = (dt.min(1.) * 90.).ceil() as usize;
        let h = dt.min(1.) / count as f32;
        let mut plane = *player;
        let mut prev = from;
        for i in 1..=count {
            plane.translation = from.lerp(player.translation, i as f32 / count as f32);
            self.elapsed += h;
            self.hit_flash = (self.hit_flash - h).max(0.);
            self.confirmed = (self.confirmed - h).max(0.);
            self.reload = (self.reload - h).max(-h);
            if fire && self.reload <= 0. && self.shots.len() + 2 <= MAX_SHOTS {
                self.fire_mint(&plane, speed);
            }
            self.bursts.retain_mut(|burst| {
                burst.age += h;
                burst.age < BURST_LIFE
            });
            // Each pilot sees the same instant. No iteration-order advantage.
            let old: [Pilot; 8] = std::array::from_fn(|j| self.pilots[j]);
            for (j, p) in self.pilots.iter_mut().enumerate() {
                if p.hp <= 0. {
                    continue;
                }
                p.fly(j, h, self.elapsed, &old, &plane, speed, &mut self.shots);
            }
            self.advance_shots(h, &old, prev, plane.translation);
            prev = plane.translation;
            if self.health <= 0. || self.remaining() == 0 {
                break;
            }
        }
    }

    fn advance_shots(&mut self, h: f32, old: &[Pilot; 8], prev: Vec3, now: Vec3) {
        self.shots.retain_mut(|shot| {
            let a = shot.pos;
            shot.pos += shot.velocity * h.min(shot.life);
            shot.life -= h;
            let b = shot.pos;
            let mut nearest = None;
            let mut first = f32::INFINITY;
            if !shot.ally {
                if let Some(t) = contact(a - prev, b - now, 2.15) {
                    nearest = Some(PLAYER);
                    first = t;
                }
            }
            for (i, pilot) in self.pilots.iter().enumerate() {
                if shot.ally == pilot.ally || pilot.hp <= 0. {
                    continue;
                }
                let radius = if shot.owner == PLAYER { 3.75 } else { 2.45 };
                if let Some(t) = contact(
                    a - old[i].pose.translation,
                    b - pilot.pose.translation,
                    radius,
                ) {
                    if t < first {
                        first = t;
                        nearest = Some(i);
                    }
                }
            }
            let Some(i) = nearest else {
                return shot.life > 0. && b.y > 0.;
            };
            if i == PLAYER {
                // Even a whole salvo can only cause one hit during the flash.
                if self.hit_flash <= 0. {
                    self.health = (self.health - 5.).max(0.);
                    self.hit_flash = 0.34;
                }
                return false;
            }
            let pilot = &mut self.pilots[i];
            let damage = if shot.owner == PLAYER {
                self.confirmed = 0.20;
                16.
            } else if shot.ally {
                3.5
            } else {
                4.
            };
            pilot.hp = (pilot.hp - damage).max(0.);
            if pilot.hp == 0. {
                if shot.owner == PLAYER {
                    self.kills += 1;
                }
                if self.bursts.len() < MAX_BURSTS {
                    self.bursts.push(Burst {
                        pos: pilot.pose.translation,
                        age: 0.,
                    });
                }
            }
            false
        });
    }
}

impl Pilot {
    // Alternate crossing passes with short pursuit windows. Wingmates take
    // turns peeling defenders away from the player instead of tailgating.
    #[allow(clippy::too_many_arguments)]
    fn fly(
        &mut self,
        id: usize,
        h: f32,
        time: f32,
        old: &[Pilot; 8],
        player: &Transform,
        speed: f32,
        shots: &mut Vec<Shot>,
    ) {
        let pos = self.pose.translation;
        let fwd = self.velocity.normalize();
        let k = id as f32;
        let side = if id % 2 == 0 { 1. } else { -1. };
        let phase = time + k * 3.71;
        let cycle = (phase / 12.).floor() as usize;
        let player_forward = player.rotation * Vec3::NEG_Z;
        let (target, velocity) = if self.ally {
            let rank = |p: &Pilot| {
                let v = p.pose.translation - pos;
                v.length() - 42. * fwd.dot(v.normalize_or_zero())
            };
            let Some(other) = old
                .iter()
                .filter(|p| !p.ally && p.hp > 0.)
                .min_by(|a, b| rank(a).total_cmp(&rank(b)))
            else {
                return;
            };
            (other.pose.translation, other.velocity)
        } else {
            let escort = old[6 + (id + cycle) % 2];
            if (id + cycle) % 3 != 0
                && escort.hp > 0.
                && pos.distance_squared(escort.pose.translation) < 180. * 180.
            {
                (escort.pose.translation, escort.velocity)
            } else {
                (player.translation, player_forward * speed)
            }
        };
        let gap = target - pos;
        let dist = gap.length();
        let axis = Vec3::new(velocity.x, 0., velocity.z)
            .try_normalize()
            .unwrap_or(Vec3::NEG_Z);
        let across = axis.cross(Vec3::Y);
        let cruise = if self.ally { 25. } else { 17. + 1.25 * k };
        let opening = !self.ally && time < if id == 0 { 4.0 } else { 1.5 };
        if !opening {
            let sweep = !self.ally && phase % 12. < 5.5;
            let mut goal = if sweep {
                // Re-enter the courier's field of view from the opposite wing.
                let nose = Vec3::new(player_forward.x, 0., player_forward.z).normalize_or_zero();
                player.translation
                    + nose * (58. + speed * 1.35)
                    + nose.cross(Vec3::Y) * side * (35. - phase % 12. * 10.)
            } else {
                target + velocity * (dist / 85.).min(1.3) + across * side * 12.
            };
            goal.y += (phase * 0.55).sin() * 9. + (k % 3. - 1.) * 5.;
            // Break away before the merge, maintaining a separate flight level.
            if dist < 27. {
                goal = pos + fwd * 34. + across * side * 32. + Vec3::Y * side * 12.;
            }
            for (j, p) in old.iter().enumerate() {
                if j == id || p.hp <= 0. {
                    continue;
                }
                let delta = pos - p.pose.translation;
                if delta.length_squared() < 16. * 16. {
                    goal += delta.normalize_or_zero() * (16. - delta.length()) * 4.;
                }
            }
            goal = goal.clamp(Vec3::new(-253., 22., -253.), Vec3::new(253., 90., 253.));
            if pos.x.abs().max(pos.z.abs()) > 265. {
                goal.x = pos.x * 0.45;
                goal.z = pos.z * 0.45;
            }
            let d = goal - pos;
            let yaw = fwd.x.atan2(-fwd.z);
            let turn = d.x.atan2(-d.z) - yaw;
            let rate = (turn.sin().atan2(turn.cos()) * 1.65).clamp(-0.86, 0.86);
            let pitch = fwd.y.asin();
            let climb = d.y.atan2(d.x.hypot(d.z)).clamp(-0.4, 0.4);
            let pitch = pitch + (climb - pitch).clamp(-0.52 * h, 0.52 * h);
            self.bank += (-rate * 1.05 - self.bank) * (4.5 * h);
            let heading = yaw + rate * h;
            self.pose.rotation = Quat::from_euler(EulerRot::YXZ, -heading, pitch, self.bank);
            let desired = if !self.ally && dist > 145. {
                31.
            } else {
                cruise
            };
            let v = self.velocity.length();
            self.velocity = self.pose.rotation * Vec3::NEG_Z * (v + (desired - v) * h);
        }
        self.pose.translation += self.velocity * h;
        self.reload -= h;
        if self.reload > 0. || !(23.0..126.).contains(&dist) || shots.len() >= MAX_SHOTS {
            return;
        }
        let bolt_speed = if self.ally { 78. } else { 56. + k };
        let (future, t) = intercept(pos, target, velocity, bolt_speed);
        let forward = self.velocity.normalize();
        if t > 2.2 || forward.dot((future - pos).normalize_or_zero()) < 0.83 {
            return;
        }
        // Fire three widely visible streaks. Deliberate lateral spread gives
        // the courier time to slip out of the stream by changing course.
        let spread = if self.ally { 2.9 } else { 5.0 - k * 0.23 };
        let arc = self.volley as f32 * 2.4 + k;
        let error = spread * ((self.trail as f32 - 1.) * 0.86 + arc.sin() * 0.47);
        let aim = future + across * error + Vec3::Y * (arc.cos() * 1.3);
        shots.push(Shot {
            pos: pos + forward * 1.4,
            velocity: (aim - pos).normalize_or_zero() * bolt_speed,
            life: 2.25,
            owner: id,
            ally: self.ally,
        });
        self.trail += 1;
        if self.trail == 3 {
            self.volley += 1;
            self.trail = 0;
            self.reload = if self.ally { 2.0 } else { 3.1 + k * 0.11 };
        } else {
            self.reload = 0.14;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch() -> (Skirmish, Transform) {
        let mut game = Skirmish::default();
        game.start();
        (game, Transform::from_xyz(0., 38., 140.))
    }

    #[test]
    fn first_pass_hits_scout_on_a_straight_course() {
        for speed in [8., 18., 30.] {
            let (mut game, mut player) = launch();
            assert_eq!(game.remaining(), 6);
            assert_eq!(game.pilots.iter().filter(|p| p.ally).count(), 2);
            for _ in 0..90 {
                player.translation.z -= speed / 60.;
                game.step(1. / 60., &player, speed, true);
            }
            assert_eq!(game.kills, 1);
            assert_eq!(game.remaining(), 5);
            assert_eq!(game.health, 100.);
            assert_eq!(game.volleys, 9);
        }
    }

    #[test]
    fn marker_predicts_a_crossing_target_and_disappears_behind_the_plane() {
        let (mut game, player) = launch();
        for p in &mut game.pilots[1..6] {
            p.hp = 0.;
        }
        game.pilots[0].velocity = Vec3::X * 20.;
        let aim = game.lead(&player, 20.).unwrap();
        let t = aim.distance(player.transform_point(NOSE)) / 138.;
        assert!((aim.x - 20. * t).abs() < 0.001);
        game.pilots[0].pose.translation.z = 210.;
        assert!(game.lead(&player, 20.).is_none());
    }

    #[test]
    fn last_pop_and_last_heart_finish_and_reset_cleanly() {
        let (mut game, player) = launch();
        for p in &mut game.pilots[1..6] {
            p.hp = 0.;
        }
        game.step(1., &player, 16., true);
        assert_eq!(game.remaining(), 0);
        assert_eq!(game.kills, 1);
        assert_eq!(game.bursts.len(), 1);
        game.start();
        game.health = 5.;
        game.shots.push(Shot {
            pos: player.translation + Vec3::NEG_Z * 3.,
            velocity: Vec3::Z * 60.,
            ally: false,
            owner: 0,
            life: 1.,
        });
        game.step(0.1, &player, 16., false);
        assert_eq!(game.health, 0.);
        assert!(game.hit_flash > 0.);
        let elapsed = game.elapsed;
        game.step(0.5, &player, 16., true);
        assert_eq!(game.elapsed, elapsed);
        game.start();
        assert_eq!((game.volleys, game.kills, game.elapsed), (0, 0, 0.));
        assert!(game.shots.is_empty() && game.bursts.is_empty());
    }

    #[test]
    fn long_flight_has_bounded_storage_and_finite_poses() {
        let (mut game, mut player) = launch();
        let capacity = game.shots.capacity();
        let mut incoming = false;
        for frame in 0..1200 {
            let angle = frame as f32 * 0.018;
            player.translation = Vec3::new(angle.sin() * 100., 38., angle.cos() * 100.);
            player.rotation = Quat::from_rotation_y(angle - std::f32::consts::FRAC_PI_2);
            game.step(0.1, &player, 18., true);
            assert!(game.shots.len() <= MAX_SHOTS && game.bursts.len() <= MAX_BURSTS);
            assert_eq!(game.shots.capacity(), capacity);
            assert!(game
                .pilots
                .iter()
                .all(|p| p.pose.translation.is_finite() && p.pose.rotation.is_normalized()));
            incoming |= game.shots.iter().any(|s| !s.ally);
        }
        assert!(incoming);
    }
}
