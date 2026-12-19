//! Peppermint Patrol. The flyable sortie and the film use the same formation,
//! projectile integrator and scenery. Only the film supplies a flight path.
use crate::{
    airframe::Airframe,
    battlefield,
    flight::{Flight, Page, Presentation},
    skirmish::Skirmish,
};
use bevy::{input::InputSystems, prelude::*};
use shared_core::{DemoMoment, ExitDemoRequested, GameMode};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AirState {
    #[default]
    Off,
    Flying,
    Paused,
    Won,
    Lost,
}

#[derive(Resource, Default)]
pub struct AirBattle {
    pub state: AirState,
    pub fight: Skirmish,
    pub visible: bool,
    pub reason: &'static str,
    pub(crate) requested: bool,
    reel: Option<DemoMoment>,
    reel_time: f32,
    launch_held: bool,
    pub atlas: Option<crate::atlas::Atlas>,
    pub(crate) open_skies: bool,
}

pub fn install(app: &mut App) {
    app.init_resource::<AirBattle>()
        .add_systems(PreUpdate, take_command.after(InputSystems));
}

fn take_command(
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<GameMode>,
    mut air: ResMut<AirBattle>,
    mut exit: MessageWriter<ExitDemoRequested>,
    mut once: Local<bool>,
    presenting: Option<Res<shared_core::Presenting>>,
) {
    if !*once {
        *once = true;
        if *mode == GameMode::Full && std::env::args_os().any(|s| s == "--battle") {
            air.requested = true;
        }
    }
    if *mode == GameMode::Demo
        && !presenting.is_some_and(|p| p.active || p.slides_on_screen)
        && keys.just_pressed(KeyCode::KeyA)
    {
        *mode = GameMode::Full;
        exit.write(ExitDemoRequested);
        air.requested = true;
    }
}

impl AirBattle {
    pub fn active(&self) -> bool {
        self.state != AirState::Off
    }

    pub(crate) fn limit(&self) -> f32 {
        if self.atlas.is_some() { battlefield::OPEN_LIMIT } else { 310. }
    }

    fn launch(&mut self, f: &mut Flight) {
        if self.atlas.is_some() {
            self.atlas = Some(default());
            self.fight = Skirmish::default();
            self.fight.health = 100.;
        } else {
            self.fight.start();
        }
        self.state = AirState::Flying;
        self.visible = true;
        self.reel = None;
        self.reason = "";
        f.launch();
        f.air = Airframe::new(Vec3::new(0., 38., 140.));
        f.chase.follow(&f.air, 0.);
        f.hidden = false;
    }

    pub fn controls(&mut self, f: &mut Flight, keys: &ButtonInput<KeyCode>) -> bool {
        use AirState::*;
        let on = |key| keys.just_pressed(key);
        let requested = std::mem::take(&mut self.requested);
        // The menu shortcut doubles as left roll. Wait for its release.
        self.launch_held = keys.pressed(KeyCode::KeyA) && (self.state == Off || self.launch_held);
        let explore = std::mem::take(&mut self.open_skies);
        match self.state {
            Off if explore || (f.page == Page::Title && on(KeyCode::KeyO)) => {
                self.atlas = Some(default());
                self.launch(f);
            }
            Off if requested || (f.page == Page::Title && on(KeyCode::KeyA)) => self.launch(f),
            Off => {
                self.visible = false;
                self.reel = None;
                return false;
            }
            Flying if on(KeyCode::Escape) || on(KeyCode::KeyP) => self.state = Paused,
            Paused | Won | Lost if on(KeyCode::Escape) => {
                self.state = Off;
                self.atlas = None;
                self.visible = false;
                f.page = Page::Title;
                f.hidden = false;
                return true;
            }
            Flying if on(KeyCode::Tab) => {
                if let Some(map) = self.atlas.as_mut() {
                    map.cycle();
                }
            }
            Paused if on(KeyCode::Enter) || on(KeyCode::KeyP) => self.state = Flying,
            Won | Lost if on(KeyCode::Enter) => self.launch(f),
            _ if on(KeyCode::KeyR) => self.launch(f),
            _ => {}
        }
        f.page = if self.state == Flying {
            Page::Flying
        } else {
            Page::Paused
        };
        true
    }

    pub fn fly(&mut self, f: &mut Flight, dt: f32, axis: [f32; 4], fire: bool) {
        if self.state != AirState::Flying || dt <= 0. {
            return;
        }
        let [throttle, pitch, roll, rudder] = axis;
        let roll = if self.launch_held { roll.max(0.) } else { roll };
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            let (p, r, y) = f.chase.guide(&f.air, pitch, roll, rudder);
            let prev = f.air.pos;
            f.air.advance(h, throttle, p, r, y);
            // The airfields are spaced farther apart than the courier gates.
            f.air.pos = prev + (f.air.pos - prev) * 2.4;
            f.chase.follow(&f.air, h);
            f.prop_angle =
                (f.prop_angle + h * (18. + 36. * f.air.throttle)) % std::f32::consts::TAU;
            f.course_time += h;
            let pos = f.air.pos;
            // Switching back to the courier above its ceiling gives the pilot
            // a chance to descend. The ordinary ceiling resumes once below it.
            let too_high = pos.y > 110.
                && (self.atlas.is_none() || (!f.air.heavy && prev.y <= 110.));
            self.reason = if pos.y <= battlefield::floor(&f.air, pos) + 0.77 {
                "Clipped the terrain"
            } else if pos.x.abs().max(pos.z.abs()) > self.limit() || too_high {
                "Left the patrol zone"
            } else {
                ""
            };
            if !self.reason.is_empty() {
                break;
            }
        }
        let finished = if let Some(map) = self.atlas.as_mut() {
            self.fight.elapsed += dt;
            map.visit(f.air.pos, dt);
            map.count() == crate::atlas::SITES.len()
        } else {
            self.fight
                .step(dt, &f.air.pose(), (f.air.speed * 2.4).min(30.), fire);
            self.fight.remaining() == 0
        };
        if self.fight.health <= 0. {
            self.reason = "Shield depleted";
        }
        if !self.reason.is_empty() {
            self.state = AirState::Lost;
        } else if finished {
            self.state = AirState::Won;
        }
        if self.state != AirState::Flying {
            f.page = Page::Paused;
            f.hidden = false;
        }
    }

    pub fn view(&self, f: &Flight, view: &mut Presentation) {
        view.plane = f.air.pose();
        view.camera = f.chase.camera(&f.air);
        let p = &mut view.camera.translation;
        p.y = p.y.max(battlefield::floor(&f.air, *p) + 1.2);
        view.fov = f.chase.fov();
    }

    // Both flybys use fixed ticks. Jumping ahead for a capture follows the
    // same turns and fires the same volleys as watching from the beginning.
    pub fn film(&mut self, view: &mut Presentation, moment: DemoMoment) -> bool {
        let battle = moment == DemoMoment::RhythmEncounter;
        self.visible = battle || moment == DemoMoment::FlightReveal;
        if !self.visible {
            self.reel = None;
            return false;
        }

        const FPS: f32 = 60.;
        let frame = (view.shot.clamp(0., moment.duration_secs()) * FPS).round() as u32;
        let mut previous = (self.reel_time * FPS).round() as u32;
        let side = if battle { -1. } else { 1. };
        if self.reel != Some(moment) || frame < previous {
            self.reel = Some(moment);
            self.fight.start();
            previous = 0;
            view.plane = Transform::from_xyz(0., 38., 140.);
            view.camera = escort_camera(
                Vec3::new(-side * 5., -4.8, -21.),
                view.plane,
                &self.fight,
                0.,
                0.,
                side,
            );
        }
        let bpm = if battle { 128 } else { 100 };
        for i in previous..frame {
            let t = (i + 1) as f32 / FPS;
            let h = 1. / FPS;
            let old = view.plane;
            let (plane, speed) = patrol_path(old, &self.fight, t, h, side);
            let beat = i == 0 || i * bpm / 3600 != (i - 1) * bpm / 3600;
            self.fight.step(h, &plane, speed, beat);
            view.plane = plane;
            view.camera = escort_camera(
                old.translation - view.camera.translation,
                plane,
                &self.fight,
                t,
                h,
                side,
            );
        }
        self.reel_time = frame as f32 / FPS;
        view.plane_visible = true;
        view.fov = 52f32.to_radians();
        true
    }
}

fn bearing(v: Vec3) -> f32 {
    v.x.atan2(-v.z)
}

fn shortest_arc(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}

// Fly through the formation. Follow a crossing target while it is ahead,
// then roll into a fresh pass instead of circling over an empty valley.
fn patrol_path(plane: Transform, fight: &Skirmish, t: f32, h: f32, side: f32) -> (Transform, f32) {
    let p = plane.translation;
    let forward = plane.rotation * Vec3::NEG_Z;
    let speed = 16.5 + 0.5 * side + 2.5 * (t * 0.68).cos();
    let (yaw, pitch, bank) = plane.rotation.to_euler(EulerRot::YXZ);
    let mut bearing_delta = side * 0.8;
    let mut climb = 0.;
    let mut best = f32::NEG_INFINITY;
    for pilot in &fight.pilots {
        if pilot.ally || pilot.hp <= 0. {
            continue;
        }
        let d = pilot.pose.translation - p;
        let distance = d.length();
        if distance < 18. {
            continue;
        }
        let angle = shortest_arc(bearing(d) + yaw);
        let quality = 1.6 * forward.dot(d / distance) - (distance - 65.).abs() * 0.006
            + angle.sin() * (side * 0.18 - 0.3 * bank);
        if quality > best {
            best = quality;
            bearing_delta = angle;
            climb = d.y.atan2(d.x.hypot(d.z));
        }
    }
    if let Some(mark) = fight.lead(&plane, speed) {
        let d = mark - p;
        if d.length_squared() > 20. * 20. {
            bearing_delta = shortest_arc(bearing(d) + yaw);
            climb = d.y.atan2(d.x.hypot(d.z));
        }
    }
    // Weave through three four-second passes, crossing on the beat.
    if (1.0..13.0).contains(&t) {
        bearing_delta += side * 0.34 * ((t - 1.) * std::f32::consts::FRAC_PI_4).sin();
    }
    if p.x.abs().max(p.z.abs()) > 193. {
        bearing_delta = shortest_arc(bearing(-p) + yaw);
    }
    if p.y < 33. {
        climb = 0.16;
    }
    if p.y > 63. {
        climb = -0.17;
    }
    let bank = bank + ((-1.65 * bearing_delta).clamp(-0.68, 0.68) - bank) * (h * 3.5);
    let pitch = pitch + (climb.clamp(-0.22, 0.22) - pitch) * (h * 3.);
    let rotation = Quat::from_euler(EulerRot::YXZ, yaw + bank * h * 0.85, pitch, bank);
    let next = p + rotation * Vec3::NEG_Z * (speed * h);
    (
        Transform::from_translation(next).with_rotation(rotation),
        speed,
    )
}

// A level boom pivots toward the densest group of aircraft. Give nearby
// contacts and the current view a small preference so passing planes never
// whip the camera around. The courier stays above the subtitle band.
fn escort_camera(
    previous: Vec3,
    plane: Transform,
    fight: &Skirmish,
    t: f32,
    h: f32,
    side: f32,
) -> Transform {
    let p = plane.translation;
    let forward = plane.rotation * Vec3::NEG_Z;
    let old = bearing(previous);
    let mut heading = bearing(forward);
    let mut best = f32::NEG_INFINITY;
    for pilot in &fight.pilots {
        if pilot.hp <= 0. {
            continue;
        }
        let delta = pilot.pose.translation - p;
        let dir = delta.normalize_or_zero();
        let mut score = 0.55 * dir.dot(forward) + 0.60 * (bearing(dir) - old).cos();
        for other in &fight.pilots {
            if other.hp <= 0. {
                continue;
            }
            let offset = other.pose.translation - p;
            let coverage = ((dir.dot(offset.normalize_or_zero()) - 0.65) * 3.).max(0.);
            score += coverage * (if other.ally { 0.7 } else { 1. }) / (1. + offset.length() / 160.);
        }
        if score > best {
            best = score;
            heading = bearing(dir);
        }
    }
    let open = (1. - t / 4.5).clamp(0., 1.);
    let shoulder = side * (0.16 * (0.74 * t).sin() - 0.22 * open);
    let turn = shortest_arc(heading + shoulder - old);
    let yaw = old + (turn * 1.8).clamp(-0.57, 0.57) * h;
    let axis = Vec3::new(yaw.sin(), 0., -yaw.cos());
    let pull = 15.5 + 5.5 * open * open + 2.0 * (0.73 * t).sin();
    let lift = 0.18 + 0.055 * (0.54 * t).cos();
    let eye = p - axis * pull + Vec3::Y * (pull * lift);
    let aim = p - Vec3::Y * (pull * 0.055) + axis.cross(Vec3::Y) * (pull * 0.08 * side);
    Transform::from_translation(eye).looking_at(aim, Vec3::Y)
}

#[cfg(test)]
mod reel_tests {
    use super::*;

    #[test]
    fn late_flybys_keep_the_courier_and_the_formation_in_frame() {
        for moment in [DemoMoment::FlightReveal, DemoMoment::RhythmEncounter] {
            let mut reel = AirBattle::default();
            let mut view = Presentation::default();
            let samples = (moment.duration_secs() * 4.) as u32;
            let (mut company, mut streaks) = (0, 0);
            for i in 0..samples {
                view.shot = i as f32 * 0.25;
                assert!(reel.film(&mut view, moment));
                let project = |position: Vec3| {
                    let local =
                        view.camera.rotation.inverse() * (position - view.camera.translation);
                    let half_height = -local.z * (view.fov * 0.5).tan();
                    Vec3::new(
                        local.x / (1.6 * half_height),
                        local.y / half_height,
                        -local.z,
                    )
                };
                let visible = |point| {
                    let q = project(point);
                    q.z > 1. && q.x.abs() < 1. && (-0.5..1.).contains(&q.y)
                };
                let center = project(view.plane.translation);
                assert!(center.z > 10. && center.x.abs() < 0.2 && (0.0..0.25).contains(&center.y));
                if i >= samples / 2 {
                    let f = &reel.fight;
                    company += u32::from(
                        f.pilots
                            .iter()
                            .any(|p| p.hp > 0. && visible(p.pose.translation)),
                    );
                    streaks += u32::from(f.shots.iter().any(|s| visible(s.pos)));
                }
            }
            assert!(
                company > samples / 4,
                "{moment:?} aircraft present in {company} late frames"
            );
            assert!(
                streaks > samples / 4,
                "{moment:?} shots present in {streaks} late frames"
            );
            let mut seek = AirBattle::default();
            let mut still = Presentation {
                shot: view.shot,
                ..default()
            };
            seek.film(&mut still, moment);
            assert_eq!(still.camera, view.camera);
            assert_eq!(still.plane, view.plane);
            assert_eq!(seek.fight.volleys, reel.fight.volleys);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outer_counties_and_high_flight_are_survey_only() {
        let mut b = AirBattle::default();
        let mut f = Flight::default();
        b.launch(&mut f);
        f.air.pos = Vec3::new(320., 85., 0.);
        b.fly(&mut f, 1. / 60., [0.; 4], false);
        assert_eq!(b.state, AirState::Lost);

        b.atlas = Some(default());
        b.launch(&mut f);
        f.air.pos = Vec3::new(1200., 103., -950.);
        b.fly(&mut f, 1. / 60., [0.; 4], false);
        assert_eq!(b.state, AirState::Flying);
        f.air.heavy = true;
        f.air.pos.y = 640.;
        b.fly(&mut f, 1. / 60., [0.; 4], false);
        f.air.heavy = false;
        b.fly(&mut f, 1. / 60., [0.; 4], false);
        assert_eq!(b.state, AirState::Flying);
        f.air.pos.x = battlefield::OPEN_LIMIT + 1.;
        b.fly(&mut f, 1. / 60., [0.; 4], false);
        assert_eq!(b.state, AirState::Lost);
    }

    #[test]
    fn only_the_heavy_airframe_may_cross_the_survey_ceiling() {
        for heavy in [false, true] {
            let mut b = AirBattle { atlas: Some(default()), ..default() };
            let mut f = Flight::default();
            b.launch(&mut f);
            f.air.pos.y = 109.99;
            f.air.heavy = heavy;
            f.air.pitch = 0.37;
            f.air.velocity.y = 2.5;
            b.fly(&mut f, 1. / 60., [0.; 4], false);
            assert_eq!(b.state == AirState::Flying, heavy);
        }
    }

    #[test]
    fn patrol_pauses_restarts_and_can_leave_from_results() {
        let mut b = AirBattle::default();
        let mut f = Flight::default();
        b.launch(&mut f);
        for _ in 0..180 {
            b.fly(&mut f, 1. / 60., [0.; 4], true);
        }
        assert!(b.fight.kills >= 1);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyP);
        b.controls(&mut f, &keys);
        let pos = f.air.pos;
        b.fly(&mut f, 0.06, [1.; 4], true);
        assert_eq!(pos, f.air.pos);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyR);
        b.controls(&mut f, &keys);
        assert_eq!(b.fight.remaining(), 6);
        assert_eq!(b.fight.volleys, 0);
        for _ in 0..2000 {
            b.fly(&mut f, 1. / 60., [0.; 4], false);
        }
        assert_eq!(b.state, AirState::Lost);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::Escape);
        b.controls(&mut f, &keys);
        assert!(!b.visible && f.page == Page::Title);
    }
}
