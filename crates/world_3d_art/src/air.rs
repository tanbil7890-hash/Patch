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

    fn launch(&mut self, f: &mut Flight) {
        self.fight.start();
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
        match self.state {
            Off if requested || (f.page == Page::Title && on(KeyCode::KeyA)) => self.launch(f),
            Off => {
                self.visible = false;
                self.reel = None;
                return false;
            }
            Flying if on(KeyCode::Escape) || on(KeyCode::KeyP) => self.state = Paused,
            Paused | Won | Lost if on(KeyCode::Escape) => {
                self.state = Off;
                self.visible = false;
                f.page = Page::Title;
                f.hidden = false;
                return true;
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
            self.reason = if pos.y <= battlefield::elevation(pos.x, pos.z).max(0.) + 0.77 {
                "Clipped the terrain"
            } else if pos.x.abs() > 310. || pos.z.abs() > 310. || pos.y > 110. {
                "Left the patrol zone"
            } else {
                ""
            };
            if !self.reason.is_empty() {
                break;
            }
        }
        self.fight
            .step(dt, &f.air.pose(), (f.air.speed * 2.4).min(30.), fire);
        if self.fight.health <= 0. {
            self.reason = "Shield depleted";
        }
        if !self.reason.is_empty() {
            self.state = AirState::Lost;
        } else if self.fight.remaining() == 0 {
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
        p.y = p.y.max(battlefield::elevation(p.x, p.z) + 1.2);
        view.fov = f.chase.fov();
    }

    // The camera eases from the escort formation to a stabilised chase shot.
    pub fn film(&mut self, view: &mut Presentation, moment: DemoMoment) -> bool {
        let active = matches!(
            moment,
            DemoMoment::FlightReveal | DemoMoment::RhythmEncounter
        );
        self.visible = active;
        if !active {
            self.reel = None;
            return false;
        }
        let time = view.shot.max(0.);
        if self.reel != Some(moment) || time < self.reel_time {
            self.fight.start();
            self.reel = Some(moment);
            self.reel_time = 0.;
        }
        // Seek deterministically if a screenshot jumps ahead of the live clock.
        while time - self.reel_time > 0.00001 {
            let h = (time - self.reel_time).min(1. / 60.);
            self.reel_time += h;
            let t = self.reel_time;
            let target = patrol_path(t, moment);
            let period = if moment == DemoMoment::RhythmEncounter {
                60. / 128.
            } else {
                60. / 100.
            };
            self.fight.step(h, &target, 19., (t % period) < 0.048);
        }
        view.plane = patrol_path(time, moment);
        view.plane_visible = true;
        let axis = view.plane.rotation * Vec3::NEG_Z;
        let side = axis.cross(Vec3::Y).normalize_or_zero();
        let zoom = (1. - time / 5.).clamp(0., 1.).powi(2);
        let shoulder = side * (zoom * 8. + 2.1 * (time * 0.58).sin());
        let eye = view.plane.translation - axis * (10.8 + 10. * zoom)
            + Vec3::Y * (3.2 + 4. * zoom)
            + shoulder;
        let aim = view.plane.translation + axis * 8. + Vec3::Y * 0.9;
        view.camera = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        view.fov = 52f32.to_radians();
        true
    }
}

fn patrol_path(t: f32, moment: DemoMoment) -> Transform {
    // Enter on the scout's six, then bank onto a continuous turn above the canal.
    let side = if moment == DemoMoment::RhythmEncounter {
        -1.
    } else {
        1.
    };
    let position = |s: f32| {
        let bend = (s - 4.).max(0.);
        let a = 0.20 * bend;
        Vec3::new(
            side * 95. * (1. - a.cos()),
            38. + 9. * (bend * 0.34).sin(),
            140. - 19. * s.min(4.) - 95. * a.sin(),
        )
    };
    let center = position(t);
    let dir = (position(t + 0.03) - position(t - 0.03)).normalize();
    let roll = -side * 0.66 * ((t - 3.5) / 1.2).clamp(0., 1.);
    let mut pose = Transform::from_translation(center).looking_to(dir, Vec3::Y);
    pose.rotate_local_z(roll);
    pose
}
#[cfg(test)]
mod tests {
    use super::*;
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
