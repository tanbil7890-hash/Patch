use super::sprinkles::Volley;
use super::{geometry::*, landscape::*, village::*, ValleyCamera};
use bevy::prelude::*;
use shared_core::{DemoClock, DemoMoment, DialogueActive, GameMode};
use std::f32::consts::{PI, TAU};

pub const COUNT: usize = 9;
pub const START: f32 = 69.;
pub const END: f32 = -65.;
pub const RADIUS: f32 = 2.22;

#[derive(Debug, PartialEq, Eq, Default, Clone, Copy)]
pub enum Page {
    #[default]
    Title,
    Story,
    Flying,
    Paused,
    Results,
}
const CRUISE: f32 = 7.;
pub const MIN_SPEED: f32 = 3.5;
pub const MAX_SPEED: f32 = 14.;

#[derive(Default, Clone, Copy)]
struct Controls {
    throttle: f32,
    pitch: f32,
    roll: f32,
    slide: f32,
    fire: bool,
}
impl Controls {
    fn read(keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> Self {
        use KeyCode::*;
        let down = |a, b| {
            if keys.pressed(a) || keys.pressed(b) {
                1.
            } else {
                0.
            }
        };
        Self {
            throttle: down(ShiftLeft, ShiftRight) - down(ControlLeft, ControlRight),
            pitch: down(KeyW, ArrowUp) - down(KeyS, ArrowDown),
            roll: down(KeyD, ArrowRight) - down(KeyA, ArrowLeft),
            slide: u8::from(keys.pressed(KeyE)) as f32 - u8::from(keys.pressed(KeyQ)) as f32,
            fire: keys.pressed(KeyF) || keys.pressed(Space) || mouse.pressed(MouseButton::Left),
        }
    }
}

#[derive(Default, Resource)]
pub struct Flight {
    pub page: Page,
    pub seconds: f32,
    pub best: usize,
    pub hit: usize,
    pub passed: usize,
    pub next_z: f32,
    pub vel: Vec2,
    pub offset: Vec2,
    pub speed: f32,
    pub bank: f32,
    roll_rate: f32,
    pub prop_angle: f32,
    pub(crate) volley: Volley,
    pub hide_lead: bool,
    pub course_time: f32,
    pub feedback: f32,
    pub clean: bool,
    pub hidden: bool,
    pub was_demo: bool,
    pub story_seen: bool,
}
impl Flight {
    pub fn launch(&mut self) {
        *self = Flight {
            page: Page::Flying,
            next_z: START,
            speed: CRUISE,
            hide_lead: self.hide_lead,
            best: self.best,
            seconds: self.seconds,
            ..default()
        };
    }
    pub fn throttle(&self) -> f32 {
        ((self.speed - MIN_SPEED) / (MAX_SPEED - MIN_SPEED)).clamp(0., 1.)
    }
    pub fn pose(&self) -> Transform {
        let pos = route(self.next_z) + self.offset.extend(0.);
        let tangent = course_direction(self.next_z);
        let level = Transform::from_translation(pos).looking_at(pos + tangent, Vec3::Y);
        let yaw = -self.vel.x * 0.049;
        let pitch = self.vel.y * 0.057;
        level.with_rotation(level.rotation * Quat::from_euler(EulerRot::YXZ, yaw, pitch, self.bank))
    }
    fn step(&mut self, dt: f32, controls: Controls) {
        // Limit angular steps and collision segments even on a slow display.
        if dt <= 0. {
            return;
        }
        let steps = (dt * 120.).ceil().max(1.) as u32;
        for _ in 0..steps {
            if self.page != Page::Flying {
                break;
            }
            self.advance(dt / steps as f32, controls);
        }
    }
    fn advance(&mut self, dt: f32, c: Controls) {
        if c.fire {
            self.volley.fire(&self.pose(), self.speed);
        }
        self.volley.step(self.course_time, dt);
        self.course_time += dt;
        self.feedback = (self.feedback - dt).max(0.);
        self.speed = (self.speed + c.throttle * 5.5 * dt).clamp(MIN_SPEED, MAX_SPEED);
        self.prop_angle = (self.prop_angle + dt * (18. + 2.6 * self.speed)).rem_euclid(TAU);

        // The courier follows the valley. Holding roll completes a full revolution.
        // Releasing the key levels the wings along the shorter arc.
        let target_rate = if c.roll != 0. {
            -c.roll * 3.95
        } else {
            (-self.bank * 7.).clamp(-5., 5.)
        };
        self.roll_rate += (target_rate - self.roll_rate) * (1. - (-18. * dt).exp());
        self.bank = (self.bank + self.roll_rate * dt + PI).rem_euclid(TAU) - PI;
        let old_z = self.next_z;
        let old_offset = self.offset;
        let side = 5.8 * c.slide - self.bank.sin() * (2.3 + 1.6 * self.throttle());
        let desired = Vec2::new(side.clamp(-7.2, 7.2), c.pitch * 5.3);
        self.vel += (desired - self.vel) * (1. - (-7.7 * dt).exp());
        self.offset =
            (self.offset + self.vel * dt).clamp(Vec2::new(-5.45, -2.6), Vec2::new(5.45, 4.1));
        self.next_z = (self.next_z - self.speed * dt).max(END);
        while self.passed < COUNT && self.next_z <= gate(self.passed).z {
            let target = gate(self.passed);
            let frac = ((old_z - target.z) / (old_z - self.next_z).max(0.0001)).clamp(0., 1.);
            let pos = route(target.z) + old_offset.lerp(self.offset, frac).extend(0.);
            self.clean = pos.distance(target) < RADIUS;
            self.hit += usize::from(self.clean);
            self.passed += 1;
            self.feedback = 0.88;
        }
        if self.next_z <= END {
            self.best = self.hit.max(self.best);
            self.page = Page::Results;
        }
    }
}

#[derive(Resource, Default)]
pub struct Presentation {
    pub plane: Transform,
    pub camera: Transform,
    pub plane_visible: bool,
    pub demo: bool,
    pub object_time: f32,
    pub shot: f32,
}
#[derive(Component)]
pub struct Plane;
#[derive(Component)]
pub struct Propeller;
#[derive(Component)]
pub struct Gate(usize);
#[derive(Component)]
pub struct GateBead(usize);
pub const OFFSETS: [(f32, f32); COUNT] = [
    (0., 0.),
    (-2.55, 0.6),
    (1.1, 1.35),
    (2.9, -0.7),
    (0., -1.1),
    (-3., 0.9),
    (-0.8, 2.7),
    (2.7, 1.3),
    (0., 0.),
];
pub fn route(z: f32) -> Vec3 {
    Vec3::new(
        river(z),
        7. + 0.93 * (0.118 * z).cos() + 0.46 * (0.076 * z).sin(),
        z,
    )
}
fn course_direction(z: f32) -> Vec3 {
    (route(z - 0.2) - route(z + 0.2)).normalize()
}
pub fn gate(i: usize) -> Vec3 {
    let z = 55. - i as f32 * 13.8;
    route(z) + Vec3::new(OFFSETS[i].0, OFFSETS[i].1, 0.)
}
pub fn hangar(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    commands
        .spawn((
            Name::new("Berry Express"),
            model(&server, "glider"),
            Transform::default(),
            Plane,
        ))
        .with_children(|builder| {
            builder.spawn((
                model(&server, "propeller"),
                Transform::from_xyz(0., 0., -1.25),
                Propeller,
            ));
            for sign in [-1., 1.] {
                builder.spawn((
                    model(&server, "pod"),
                    Transform::from_xyz(sign * 0.94, -0.29, -0.17),
                ));
            }
        });
    let mut ring = Batch::default();
    // A twisted candy rope has physical depth. The white ribbon spirals along it.
    ring.patch(224, 14, |u, v| {
        let a = u * TAU;
        let b = v * TAU;
        let dir = Vec3::new(a.cos(), a.sin(), 0.);
        let n = dir * b.cos() + Vec3::Z * b.sin();
        let col = if (u * 18. + v).fract() > 0.48 {
            0xed3055
        } else {
            0xfff3c8
        };
        (dir * 2.46 + n * 0.151, n, pigment(col))
    });
    for i in 0..12 {
        let a = i as f32 * TAU / 12.;
        let p = Vec3::new(a.cos(), a.sin(), 0.) * 2.73;
        ring.sweet(
            p,
            Vec3::new(0.18, 0.095, 0.092),
            Quat::from_rotation_z(a),
            pigment(0xffbe35),
            8,
        );
    }
    let mesh = meshes.add(ring.mesh());
    let mat = mats.add(StandardMaterial {
        perceptual_roughness: 0.36,
        emissive: LinearRgba::rgb(0.12, 0.042, 0.018),
        cull_mode: None,
        ..default()
    });
    let center = meshes.add(Sphere::new(0.22).mesh().uv(12, 8));
    let gold = mats.add(StandardMaterial {
        base_color: rgb(0xffcf45),
        emissive: LinearRgba::rgb(1.8, 0.54, 0.018),
        ..default()
    });
    for i in 0..COUNT {
        commands.spawn((
            Gate(i),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(gate(i)),
            Visibility::Hidden,
        ));
        commands.spawn((
            GateBead(i),
            Mesh3d(center.clone()),
            MeshMaterial3d(gold.clone()),
            Transform::from_translation(gate(i)),
            Visibility::Hidden,
        ));
    }
}

pub fn drive(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut mode: ResMut<GameMode>,
    mut moment: ResMut<DemoMoment>,
    mut clock: ResMut<DemoClock>,
    dialogue: Option<Res<DialogueActive>>,
    mut flight: ResMut<Flight>,
    mut view: ResMut<Presentation>,
) {
    let f = &mut *flight;
    let dt = time.delta_secs().min(0.08);
    let mut demo = *mode == GameMode::Demo;
    let talking = dialogue.is_some_and(|d| d.0);
    let on = |key| keys.just_pressed(key);
    if on(KeyCode::F1) {
        f.hidden = !f.hidden;
    }
    if f.was_demo && !demo {
        f.launch();
    } else if !demo {
        match f.page {
            Page::Title | Page::Results => {
                if on(KeyCode::Enter) || on(KeyCode::Space) || on(KeyCode::KeyR) {
                    f.launch();
                }
                if on(KeyCode::KeyD) {
                    *mode = GameMode::Demo;
                    *moment = DemoMoment::TitleCard;
                    *clock = DemoClock::default();
                    demo = true;
                } else if on(KeyCode::KeyB) {
                    f.story_seen = false;
                    f.page = Page::Story;
                }
                if on(KeyCode::Escape) {
                    f.page = Page::Title;
                }
            }
            Page::Story => {
                if on(KeyCode::Escape) {
                    f.page = Page::Title;
                } else if talking {
                    f.story_seen = true;
                } else if f.story_seen {
                    f.launch();
                }
            }
            Page::Paused => {
                if on(KeyCode::Escape) {
                    f.page = Page::Title;
                } else if on(KeyCode::Enter) || on(KeyCode::KeyP) {
                    f.page = Page::Flying;
                } else if on(KeyCode::KeyR) {
                    f.launch();
                }
            }
            Page::Flying => {
                if on(KeyCode::Escape) || on(KeyCode::KeyP) {
                    f.page = Page::Paused;
                } else if on(KeyCode::KeyR) {
                    f.launch();
                }
            }
        }
    }
    f.was_demo = demo;
    if demo || f.page != Page::Paused {
        f.seconds += dt;
    }
    if !demo && f.page == Page::Flying && !talking {
        if on(KeyCode::KeyL) {
            f.hide_lead = !f.hide_lead;
        }
        let mut controls = Controls::read(&keys, &mouse);
        // A click on Take flight (or Space on the menu) isn't a shot.
        controls.fire &= f.course_time > 0. || on(KeyCode::KeyF);
        f.step(dt, controls);
    }
    let t = if demo { clock.in_moment } else { f.seconds };
    view.demo = demo;
    view.shot = t;
    view.object_time = if demo {
        DemoMoment::ALL
            .iter()
            .take_while(|m| **m != *moment)
            .map(|m| m.duration_secs())
            .sum::<f32>()
            + t
    } else {
        f.seconds
    };
    view.plane_visible = true;
    let look =
        |eye: Vec3, target: Vec3| Transform::from_translation(eye).looking_at(target, Vec3::Y);
    let intro = (!demo && matches!(f.page, Page::Title | Page::Results | Page::Story))
        || (demo && matches!(*moment, DemoMoment::TitleCard | DemoMoment::EndCard));
    if intro {
        let eye = Vec3::new(
            -1.4 + 1.85 * (t * 0.13).sin(),
            8.45 + 0.34 * (t * 0.32).sin(),
            20.5 + 0.8 * (t * 0.18).cos(),
        );
        let cam = look(eye, Vec3::new(-0.9, 5.45, 0.));
        view.camera = cam;
        let offset = Vec3::new(1.65, -0.12 + 0.11 * (t * 1.44).sin(), -5.43);
        let yaw = 2.12 + 0.09 * (t * 0.6).sin();
        view.plane = Transform::from_translation(eye + cam.rotation * offset).with_rotation(
            cam.rotation
                * Quat::from_euler(EulerRot::YXZ, yaw, -0.085, -0.18 + 0.085 * (t * 1.25).sin()),
        );
    } else if !demo || *moment == DemoMoment::FlightReveal {
        let z = if demo {
            START - (START - END) * (t / 20.).clamp(0., 1.)
        } else {
            f.next_z
        };
        let pos = route(z)
            + if demo {
                Vec3::new(1.2 * (0.94 * t).sin(), 1.4 + 1.6 * (t * 0.74).cos(), 0.)
            } else {
                f.offset.extend(0.)
            };
        let tangent = course_direction(z);
        view.plane = if demo {
            let level = look(pos, pos + tangent);
            level.with_rotation(level.rotation * Quat::from_rotation_z(0.38 * (t * 1.13).sin()))
        } else {
            f.pose()
        };
        let mut eye = pos - 6.2 * tangent + Vec3::Y * 2.12;
        if demo {
            eye += Vec3::new(
                (t * 0.57).sin() * 3.6,
                3.1 * (1. - t / 4.).max(0.),
                1.6 * (t * 0.7).cos(),
            );
        } else {
            eye += Vec3::new(
                -f.vel.x * 0.09,
                -0.115 * f.vel.y,
                (f.throttle() - 0.33) * 1.4,
            );
        }
        view.camera = look(eye, pos + Vec3::Y * 0.62 + tangent * 3.8);
        if !demo {
            // Keep the horizon readable, even through a complete roll.
            view.camera.rotation *= Quat::from_rotation_z(0.075 * f.bank.sin());
        }
    } else {
        view.plane_visible = false;
        view.camera = match *moment {
            DemoMoment::GingerbreadCollapse => {
                let a = 1.2 - t * 0.082;
                let pulse = (-3.8 * (t - 3.25).max(0.)).exp() * if t > 3.25 { 1. } else { 0. };
                let r = 11.25 + 2.1 * (t * 0.37).cos();
                look(
                    HOUSE + Vec3::new(a.sin() * r, 4.85 + 2.1 * (t * 0.24).sin(), a.cos() * r),
                    HOUSE
                        + Vec3::Y
                            * (3.35 - 1.8 * ((t - 3.3) / 2.).clamp(0., 1.)
                                + pulse * 0.28 * (t * 45.).sin()),
                )
            }
            DemoMoment::RhythmEncounter => {
                let pos = Vec3::new(1.9 * (t * 0.79).sin(), 6.55 + 0.48 * (t * 1.27).cos(), 15.);
                view.plane_visible = true;
                view.plane = Transform::from_translation(pos)
                    .with_rotation(Quat::from_rotation_z(0.2 * (t * 1.1).sin()));
                look(
                    Vec3::new(1.1 * (t * 0.58).sin(), 8.5, 21.6),
                    Vec3::new(0., 7.65, 2.),
                )
            }
            DemoMoment::SourPatchBeat => {
                let a = t * 0.057 - 0.85;
                look(
                    MILL + Vec3::new(18.5 * a.sin(), 4.3 + 1.2 * (t * 0.23).sin(), 18.5 * a.cos()),
                    MILL + Vec3::new(-0.9, 6.95, 1.),
                )
            }
            DemoMoment::MarketCrash => {
                let a = -0.88 + t * 0.103;
                look(
                    Vec3::new(21. * a.sin(), 16. + 0.6 * t, 3. + 21. * a.cos()),
                    Vec3::new(1., 0.4, 2.),
                )
            }
            _ => view.camera,
        }
    }
}

#[derive(QueryData)]
#[query_data(mutable)]
pub struct Moving<'w> {
    transform: &'w mut Transform,
    visibility: &'w mut Visibility,
    plane: Option<&'w Plane>,
    prop: Option<&'w Propeller>,
    rotor: Option<&'w Rotor>,
    balloon: Option<&'w Balloon>,
    gate: Option<&'w Gate>,
    bead: Option<&'w GateBead>,
    sky: Option<&'w Sky>,
    ripples: Option<&'w Ripples>,
    camera: Option<&'w ValleyCamera>,
}
use bevy::ecs::query::QueryData;
pub fn animate(
    view: Res<Presentation>,
    f: Res<Flight>,
    mut actors: Query<
        Moving,
        Or<(
            With<Plane>,
            With<Propeller>,
            With<Rotor>,
            With<Balloon>,
            With<Gate>,
            With<GateBead>,
            With<Sky>,
            With<Ripples>,
            With<ValleyCamera>,
        )>,
    >,
) {
    let t = view.object_time;
    let rings = !view.demo && matches!(f.page, Page::Flying | Page::Paused);
    for mut actor in &mut actors {
        let tr = &mut actor.transform;
        if actor.camera.is_some() {
            **tr = view.camera;
        }
        if actor.sky.is_some() {
            tr.translation = view.camera.translation;
        }
        if actor.plane.is_some() {
            **tr = view.plane;
            *actor.visibility = if view.plane_visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if actor.prop.is_some() {
            tr.rotation = Quat::from_rotation_z(if rings { f.prop_angle } else { t * 28. });
        }
        if let Some(rotor) = actor.rotor {
            tr.rotation = rotor.0 * Quat::from_rotation_z(-0.61 * t);
        }
        if let Some(b) = actor.balloon {
            tr.translation = b.base
                + Vec3::new(
                    1.5 * (b.phase + t * 0.14).sin(),
                    1.1 * (t * 0.65 + b.phase).sin(),
                    0.,
                );
        }
        if actor.ripples.is_some() {
            tr.translation.z = 0.28 * (t * 0.81).sin();
        }
        if let Some(i) = actor.gate.map(|g| g.0).or_else(|| actor.bead.map(|b| b.0)) {
            *actor.visibility = if rings && i >= f.passed {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            tr.rotation = Quat::from_rotation_z(t * 0.39 + PI * i as f32 / 5.);
            if actor.bead.is_some() {
                tr.scale = Vec3::splat(1.02 + 0.22 * (TAU * t * 1.25).sin());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_ring_scores_once_and_restart_clears_the_run() {
        let mut f = Flight::default();
        f.launch();
        for i in 0..COUNT {
            f.next_z = gate(i).z + 0.1;
            f.offset = Vec2::new(OFFSETS[i].0, OFFSETS[i].1);
            f.step(1. / 30., Controls::default());
            assert_eq!(f.hit, i + 1);
        }
        f.next_z = END + 0.1;
        f.step(0.1, Controls::default());
        assert_eq!(f.page, Page::Results);
        f.launch();
        assert_eq!((f.hit, f.best), (0, COUNT));
    }
    #[test]
    fn pause_halts_movement() {
        let mut f = Flight::default();
        f.launch();
        f.page = Page::Paused;
        f.step(
            0.1,
            Controls {
                fire: true,
                throttle: 1.,
                ..default()
            },
        );
        assert_eq!(f.next_z, START);
        for i in 0..COUNT {
            assert!(gate(i).y - RADIUS > 2.);
        }
    }
    fn launched() -> Flight {
        let mut f = Flight::default();
        f.launch();
        f
    }

    #[test]
    fn real_keys_are_independent_and_cancel_opposites() {
        use KeyCode::*;
        let mut keys = ButtonInput::default();
        let mut mouse = ButtonInput::default();
        for key in [ShiftRight, KeyW, KeyA, KeyE] {
            keys.press(key);
        }
        let c = Controls::read(&keys, &mouse);
        assert_eq!(
            (c.throttle, c.pitch, c.roll, c.slide, c.fire),
            (1., 1., -1., 1., false)
        );
        for key in [ControlLeft, KeyS, KeyD, KeyQ] {
            keys.press(key);
        }
        mouse.press(MouseButton::Left);
        let c = Controls::read(&keys, &mouse);
        assert_eq!(
            (c.throttle, c.pitch, c.roll, c.slide, c.fire),
            (0., 0., 0., 0., true)
        );
    }
    #[test]
    fn throttle_persists_and_both_limits_work() {
        let mut f = launched();
        f.step(
            2.,
            Controls {
                throttle: 1.,
                ..default()
            },
        );
        assert_eq!(f.speed, MAX_SPEED);
        f.step(0.5, default());
        assert_eq!(f.speed, MAX_SPEED);
        f.step(
            3.,
            Controls {
                throttle: -1.,
                ..default()
            },
        );
        assert_eq!(f.speed, MIN_SPEED);
        f.step(0.2, default());
        assert_eq!(f.speed, MIN_SPEED);
        f.launch();
        assert_eq!(f.speed, CRUISE);
    }
    #[test]
    fn full_roll_flips_then_levels_and_rudder_never_rolls() {
        for sign in [-1., 1.] {
            let mut f = launched();
            let roll = Controls {
                roll: sign,
                ..default()
            };
            f.step(0.8, roll);
            assert!(f.pose().up().dot(Vec3::Y) < -0.92);
            f.step(0.84, roll);
            assert!(f.pose().up().dot(Vec3::Y) > 0.92);
            f.step(1., default());
            assert!(f.bank.abs() < 0.005);
            f.launch();
            f.step(
                0.4,
                Controls {
                    slide: sign,
                    pitch: -sign,
                    ..default()
                },
            );
            assert!(f.offset.x * sign > 1. && f.offset.y * sign < -1.);
            assert!(f.bank.abs() < 0.001);
        }
    }
    #[test]
    fn pause_freezes_projectiles_and_retry_clears_them() {
        let mut f = launched();
        f.step(
            0.14,
            Controls {
                fire: true,
                ..default()
            },
        );
        let p = f.volley.bolts[0].position;
        let time = f.course_time;
        f.page = Page::Paused;
        f.step(
            2.,
            Controls {
                fire: true,
                ..default()
            },
        );
        assert_eq!(p, f.volley.bolts[0].position);
        assert_eq!(time, f.course_time);
        f.launch();
        assert!(f.volley.bolts.iter().all(|b| b.life == 0.));
        assert_eq!(f.volley.score(), 0);
    }
    #[test]
    fn all_rings_are_reachable_with_keyboard_inputs_at_different_frame_rates() {
        for fps in [30, 60, 120] {
            let mut f = launched();
            for _ in 0..(fps * 24) {
                let aim = OFFSETS.get(f.passed).copied().unwrap_or_default();
                let delta = Vec2::from(aim) - f.offset - f.vel * 0.12;
                f.step(
                    1. / fps as f32,
                    Controls {
                        slide: delta.x.signum(),
                        pitch: delta.y.signum(),
                        ..default()
                    },
                );
                if f.page == Page::Results {
                    break;
                }
            }
            assert_eq!(f.hit, COUNT);
            assert_eq!(f.page, Page::Results);
        }
    }
}
