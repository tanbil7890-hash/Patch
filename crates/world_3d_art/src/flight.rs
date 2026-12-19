use super::{airframe::Airframe, chase::Chase, sprinkles::Volley};
use super::{geometry::*, landscape::*, village::*, ValleyCamera};
use crate::{campaign, CampaignView, HouseTargets};
use bevy::prelude::*;
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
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
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish {
    #[default]
    Delivered,
    Ground,
    Boundary,
}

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
    pub air: Airframe,
    pub chase: Chase,
    pub finish: Finish,
    pub prop_angle: f32,
    pub(crate) volley: Volley,
    pub(crate) chapter: usize,
    pub hide_lead: bool,
    pub course_time: f32,
    pub feedback: f32,
    pub clean: bool,
    pub hidden: bool,
    pub was_demo: bool,
    pub story_seen: bool,
    /// Seconds left on the "Get ready" beat between story dialogue and flying.
    pub ready: Option<f32>,
}

/// How long the "Get ready" beat lasts after story dialogue ends.
pub const READY_SECS: f32 = 3.0;
impl Flight {
    pub fn launch(&mut self) {
        *self = Flight {
            page: Page::Flying,
            air: Airframe::new(route(START)),
            hide_lead: self.hide_lead,
            best: self.best,
            seconds: self.seconds,
            chapter: self.chapter,
            ..default()
        };
    }
    pub fn pops(&self) -> usize {
        self.volley.score()
    }
    pub fn shots(&self) -> u32 {
        self.volley.fired
    }
    pub fn threat(&self) -> f32 {
        (0..crate::sprinkles::SAUCERS)
            .filter(|&i| !self.volley.popped[i])
            .map(|i| {
                (1. - self
                    .air
                    .pos
                    .distance(crate::sprinkles::saucer(i, self.course_time))
                    / 32.)
                    .clamp(0., 1.)
            })
            .fold(0., f32::max)
    }
    pub fn warning(&self) -> bool {
        let p = self.air.pos;
        p.x.abs() > 40. || p.z > 82. || (!self.air.heavy && p.y > 36.)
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
            self.volley.fire(&self.air.pose(), self.air.speed);
        }
        self.volley.step(self.course_time, dt);
        self.course_time += dt;
        self.feedback = (self.feedback - dt).max(0.);
        let old = self.air.pos;
        let (pitch, roll, rudder) = self.chase.guide(&self.air, c.pitch, c.roll, c.slide);
        self.air.advance(dt, c.throttle, pitch, roll, rudder);
        self.chase.follow(&self.air, dt);
        self.prop_angle = (self.prop_angle + dt * (18. + 36. * self.air.throttle)).rem_euclid(TAU);
        let p = self.air.pos;
        while self.passed < COUNT && p.z <= gate(self.passed).z && old.z > p.z {
            let target = campaign::ring(self.chapter, self.passed);
            let fraction = ((old.z - target.z) / (old.z - p.z)).clamp(0., 1.);
            self.clean = old.lerp(p, fraction).distance(target) < RADIUS;
            self.hit += usize::from(self.clean);
            self.passed += 1;
            self.feedback = 0.88;
        }
        let ground_contact = p.y <= (if self.air.levelled { 0. } else { ground(p.x, p.z).max(0.) }) + 0.77;
        if ground_contact || p.x.abs() > 56. || (!self.air.heavy && p.y > 49. && old.y <= 49.) || p.z > 96. || p.z <= END {
            self.finish = if ground_contact {
                Finish::Ground
            } else if p.z <= END {
                Finish::Delivered
            } else {
                Finish::Boundary
            };
            if self.finish == Finish::Delivered {
                self.best = self.hit.max(self.best);
            }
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
    pub fov: f32,
}
#[derive(Component)]
pub struct Plane;
#[derive(Component)]
pub struct Propeller;
#[derive(Component)]
pub struct Gate(usize);
#[derive(Component)]
pub struct GateBead(usize);
#[derive(Resource)]
pub struct GateMeshes([Handle<Mesh>; 3]);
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
pub fn gate(i: usize) -> Vec3 {
    let z = 55. - i as f32 * 13.8;
    route(z) + Vec3::new(OFFSETS[i].0, OFFSETS[i].1, 0.)
}
fn rope(color: u32) -> Mesh {
    let mut ring = Batch::default();
    // A twisted candy rope has physical depth. The white ribbon spirals along it.
    ring.patch(224, 14, |u, v| {
        let a = u * TAU;
        let b = v * TAU;
        let dir = Vec3::new(a.cos(), a.sin(), 0.);
        let n = dir * b.cos() + Vec3::Z * b.sin();
        let col = if (u * 18. + v).fract() > 0.48 {
            color
        } else {
            0xe6d5be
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
            pigment(0xefba78),
            8,
        );
    }
    ring.mesh()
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
    let styles = [0xc7617a, 0x539892, 0xd08a51].map(|color| meshes.add(rope(color)));
    let mesh = styles[0].clone();
    commands.insert_resource(GateMeshes(styles));
    let mat = mats.add(StandardMaterial {
        perceptual_roughness: 0.36,
        emissive: LinearRgba::rgb(0.12, 0.042, 0.018),
        cull_mode: None,
        ..default()
    });
    let center = meshes.add(Sphere::new(0.22).mesh().uv(12, 8));
    let gold = mats.add(StandardMaterial {
        base_color: rgb(0xf7cf88),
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
    motion: Res<AccumulatedMouseMotion>,
    mut cursor: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut flight_speed: ResMut<shared_core::FlightVelocity>,
    mut mode: ResMut<GameMode>,
    mut moment: ResMut<DemoMoment>,
    mut clock: ResMut<DemoClock>,
    dialogue: Option<Res<DialogueActive>>,
    campaign: Res<CampaignView>,
    targets: Res<HouseTargets>,
    mut damage: MessageWriter<shared_core::DestroyAt>,
    (mut flight, mut bomber): (ResMut<Flight>, ResMut<crate::Bomber>),
    mut view: ResMut<Presentation>,
    mut patrol: ResMut<crate::AirBattle>,
) {
    let f = &mut *flight;
    let dt = time.delta_secs().min(0.08);
    let mut demo = *mode == GameMode::Demo;
    let locked = !demo && campaign.locked();
    f.chapter = if !demo && campaign.active {
        campaign.chapter.min(2)
    } else {
        0
    };
    let talking = dialogue.is_some_and(|d| d.0);
    let on = |key| keys.just_pressed(key);
    if on(KeyCode::F1) && (demo || f.page == Page::Flying || campaign.battle) {
        f.hidden = !f.hidden;
    }
    if !demo && !campaign.active && patrol.controls(f, &keys) {
        // AirBattle owns its launch, pause and results keys.
    } else if locked {
        f.page = Page::Story;
    } else if f.was_demo && !demo {
        f.launch();
    } else if !demo {
        match f.page {
            Page::Title | Page::Results => {
                // Confirm opens Story at the title and retries a finished flight.
                let confirm = on(KeyCode::Enter) || on(KeyCode::Space);
                if f.page == Page::Title && confirm {
                    f.story_seen = false;
                    f.page = Page::Story;
                } else if confirm || on(KeyCode::KeyR) {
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
                    f.ready = None;
                    f.story_seen = false;
                    f.page = Page::Title;
                } else if talking {
                    f.story_seen = true;
                    f.ready = None;
                } else if f.story_seen {
                    // A short beat between the talking and the flying, so the
                    // switch doesn't land on the very next frame.
                    let left = f.ready.get_or_insert(READY_SECS);
                    *left -= dt;
                    let skippable = READY_SECS - *left > 0.5;
                    if *left <= 0.0 || (skippable && (on(KeyCode::Enter) || on(KeyCode::Space))) {
                        f.launch();
                    }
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
    bomber.controls(f, &patrol, &keys, !demo && !campaign.active && !talking);
    f.air.heavy = bomber.selected && bomber.visible;
    f.air.levelled = bomber.flattened_at(f.air.pos);
    f.was_demo = demo;
    if demo || f.page != Page::Paused {
        f.seconds += dt;
    }
    if !demo && !locked && f.page == Page::Flying && !talking {
        if on(KeyCode::KeyL) {
            f.hide_lead = !f.hide_lead;
        }
        let mut controls = Controls::read(&keys, &mouse);
        if bomber.chord {
            controls.throttle = -f32::from(u8::from(
                keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight),
            ));
        }
        if bomber.selected || bomber.consumed_space {
            controls.fire = keys.pressed(KeyCode::KeyF) || mouse.pressed(MouseButton::Left);
        }
        let orbit = keys.pressed(KeyCode::KeyC);
        let zoom = mouse.pressed(MouseButton::Right) || keys.pressed(KeyCode::KeyZ);
        f.chase
            .input(&f.air, dt, motion.delta, orbit, zoom, on(KeyCode::KeyM));
        // A click on Take flight (or Space on the menu) isn't a shot.
        controls.fire &= f.course_time > 0. || on(KeyCode::KeyF);
        if patrol.active() {
            patrol.fly(
                f,
                dt,
                [
                    controls.throttle,
                    controls.pitch,
                    controls.roll,
                    controls.slide,
                ],
                controls.fire,
            );
        } else {
            f.volley.houses.clear();
            if campaign.active {
                f.volley.houses.extend_from_slice(&targets.0);
            }
            f.step(dt, controls);
            for hit in f.volley.impacts.drain(..) {
                damage.write(hit);
            }
        }
    }
    let in_flight = !demo && !locked && f.page == Page::Flying && !talking;
    if let Ok((window, mut pointer)) = cursor.single_mut() {
        let locked =
            in_flight && window.focused && (f.chase.aim.is_some() || keys.pressed(KeyCode::KeyC));
        let grab = if locked {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        if pointer.grab_mode != grab {
            pointer.grab_mode = grab;
        }
        if pointer.visible == locked {
            pointer.visible = !locked;
        }
    }
    flight_speed.0 = if in_flight {
        f.air.speed
    } else if demo && *moment == DemoMoment::FlightReveal {
        (START - END) / 20.
    } else {
        0.
    };
    let t = if demo { clock.in_moment } else { f.seconds };
    view.fov = 52f32.to_radians();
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
    if demo && patrol.film(&mut view, *moment) {
        // The demo samples the same sky and interceptors as the playable sortie.
    } else if patrol.active() {
        patrol.view(f, &mut view);
    } else if locked {
        campaign.shot(&mut view);
    } else if intro {
        super::opening::shot(&mut view, *moment);
    } else if !demo {
        view.plane = f.air.pose();
        view.camera = f.chase.camera(&f.air);
        view.fov = f.chase.fov();
    } else {
        view.plane_visible = false;
        let reveal = |start: f32, duration: f32| {
            let u = ((t - start) / duration).clamp(0., 1.);
            u * u * (3. - 2. * u)
        };
        view.camera = match *moment {
            DemoMoment::GingerbreadCollapse => {
                // Ease out before the orbit would cross the next cottage roof.
                let travel = t.min(7.) + 2. * (1. - (-0.5 * (t - 7.).max(0.)).exp());
                let a = 1.2 - travel * 0.082;
                let pulse = (-3.8 * (t - 3.25).max(0.)).exp() * if t > 3.25 { 1. } else { 0. };
                let r = 11.25 + 2.1 * (travel * 0.37).cos();
                look(
                    HOUSE + Vec3::new(a.sin() * r, 4.85 + 2.1 * (travel * 0.24).sin(), a.cos() * r),
                    HOUSE
                        + Vec3::Y
                            * (3.35 - 1.8 * ((t - 3.3) / 2.).clamp(0., 1.)
                                + pulse * 0.28 * (t * 45.).sin()),
                )
            }
            DemoMoment::SourPatchBeat => {
                // Settle beside the bridge before the next roof can cross
                // the lantern, including when the dialogue outlasts the shot.
                let t = t.min(11.) + 5. * (1. - (-(t - 11.).max(0.) / 5.).exp());
                let a = t * 0.057 - 0.85;
                look(
                    MILL + Vec3::new(
                        18.5 * a.sin(),
                        4.3 + 1.2 * (t * 0.23).sin() + 2.5 * reveal(1., 5.4),
                        18.5 * a.cos(),
                    ),
                    // The camera follows the workers down to the lantern.
                    // Keep the seats above the dialogue as the orbit continues.
                    MILL + Vec3::new(-0.9, 6.95, 1.)
                        .lerp(Vec3::new(-2.5, 1.6, 5.75), reveal(1., 5.4)),
                )
            }
            DemoMoment::MarketCrash => {
                let a = -0.88 + t * 0.103;
                look(
                    Vec3::new(21. * a.sin(), 16. + 0.6 * t, 3. + 21. * a.cos()),
                    // Look up with the rising plume, then settle on the town.
                    Vec3::new(1., 0.4 + 6.4 * (reveal(2.8, 2.) - reveal(8., 2.)), 2.),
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
    mesh: Option<&'w mut Mesh3d>,
    bead: Option<&'w GateBead>,
    sky: Option<&'w Sky>,
    ripples: Option<&'w Ripples>,
    camera: Option<&'w ValleyCamera>,
    projection: Option<&'w mut Projection>,
}
use bevy::ecs::query::QueryData;
pub fn animate(
    view: Res<Presentation>,
    f: Res<Flight>,
    gate_meshes: Res<GateMeshes>,
    bomber: Res<crate::Bomber>,
    book: Res<crate::StoryShot>,
    patrol: Res<crate::AirBattle>,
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
    let rings = !patrol.active() && !view.demo && matches!(f.page, Page::Flying | Page::Paused);
    for mut actor in &mut actors {
        let tr = &mut actor.transform;
        if actor.camera.is_some() {
            **tr = view.camera;
            if let Some(mut projection) = actor.projection {
                if let Projection::Perspective(lens) = &mut *projection {
                    lens.fov = view.fov;
                }
            }
        }
        if actor.sky.is_some() {
            tr.translation = view.camera.translation;
            // The real Sugar Moon takes the crescent's place on strike night.
            tr.rotation = if book.chapter == 5 {
                Quat::from_rotation_y(PI)
            } else {
                Quat::IDENTITY
            };
        }
        if actor.plane.is_some() {
            **tr = view.plane;
            *actor.visibility = if view.plane_visible && !bomber.selected {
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
            if let Some(map) = patrol.atlas {
                if let Some((_, site)) = crate::atlas::SITES.get(i).filter(|_| !map.found(i)) {
                    // Face the approaching courier. Any bearing can earn the stamp.
                    let offset = view.camera.translation - *site;
                    **tr = Transform::from_translation(*site).looking_to(
                        Vec3::new(offset.x, 0., offset.z).normalize_or(Vec3::Z),
                        Vec3::Y,
                    );
                    tr.rotate_local_z(t * 0.24);
                    tr.scale = Vec3::splat(if actor.bead.is_some() {
                        if i == map.target {
                            6. + (t * 4.).sin()
                        } else {
                            2.
                        }
                    } else {
                        4.8
                    });
                    *actor.visibility = Visibility::Inherited;
                } else {
                    *actor.visibility = Visibility::Hidden;
                }
                continue;
            }
            tr.scale = Vec3::ONE;
            tr.translation = campaign::ring(f.chapter, i);
            if actor.gate.is_some() {
                if let Some(mut mesh) = actor.mesh {
                    let style = &gate_meshes.0[f.chapter];
                    if mesh.0 != *style {
                        mesh.0 = style.clone();
                    }
                }
            }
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
    fn chapters_allow_an_unassisted_level_delivery_and_keep_the_route_on_retry() {
        for (chapter, goal) in [2, 3, 4].into_iter().enumerate() {
            let mut f = launched();
            f.chapter = chapter;
            f.launch();
            assert_eq!(f.chapter, chapter);
            for _ in 0..1200 {
                f.step(1. / 60., Controls::default());
            }
            assert_eq!(f.finish, Finish::Delivered);
            assert_eq!(f.page, Page::Results);
            assert_eq!(f.passed, COUNT);
            assert!(f.hit >= goal, "chapter {chapter} only scored {}", f.hit);
        }
    }

    #[test]
    fn chapter_centers_score_and_stay_clear_of_ground() {
        for chapter in 1..=2 {
            let mut f = launched();
            f.chapter = chapter;
            for i in 0..COUNT {
                let p = campaign::ring(chapter, i);
                assert!(p.y - RADIUS > ground(p.x, p.z));
                assert_ne!(p, gate(i));
                f.air.pos = p + Vec3::Z * 0.1;
                f.step(1. / 30., Controls::default());
                assert_eq!(f.hit, i + 1);
            }
        }
    }
    #[test]
    fn every_ring_scores_once_and_restart_clears_the_run() {
        let mut f = Flight::default();
        f.launch();
        for i in 0..COUNT {
            f.air.pos = gate(i) + Vec3::Z * 0.1;
            f.step(1. / 30., Controls::default());
            assert_eq!(f.hit, i + 1);
        }
        f.air.pos.z = END + 0.1;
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
        assert_eq!(f.air.pos.z, START);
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
    fn both_keyboard_replays_clear_every_ring_without_auto_steering() {
        let rudder = [
            (0, 27, 1.),
            (84, 126, -1.),
            (192, 261, 1.),
            (417, 540, -1.),
            (720, 864, 1.),
            (963, 1056, -1.),
        ];
        let rolls = [
            (0, 15, 1.),
            (59, 83, -1.),
            (137, 148, 1.),
            (191, 217, 1.),
            (359, 378, -1.),
            (423, 442, -1.),
            (481, 509, -1.),
            (681, 707, 1.),
            (746, 763, 1.),
            (796, 823, 1.),
            (914, 932, -1.),
            (972, 1000, -1.),
        ];
        for use_rudder in [true, false] {
            let mut f = launched();
            for frame in 0..1500 {
                let tap = |pulses: &[(usize, usize, f32)]| {
                    pulses
                        .iter()
                        .find(|&&(a, b, _)| a <= frame && frame < b)
                        .map_or(0., |&(_, _, r)| r)
                };
                let pitch = if use_rudder {
                    frame < 15
                } else {
                    frame < 14 || (710..729).contains(&frame)
                };
                let input = Controls {
                    pitch: if pitch { 1. } else { 0. },
                    slide: if use_rudder { tap(&rudder) } else { 0. },
                    roll: if use_rudder { 0. } else { tap(&rolls) },
                    ..default()
                };
                f.step(1. / 60., input);
                if f.page == Page::Results {
                    break;
                }
            }
            assert_eq!(f.hit, COUNT);
            assert_eq!(f.finish, Finish::Delivered);
            assert_eq!(f.page, Page::Results);
        }
    }
    #[test]
    fn neutral_course_and_ground_contact() {
        let mut f = launched();
        let x = f.air.pos.x;
        f.step(3., default());
        assert!((f.air.pos.x - x).abs() < 0.001);
        f.step(
            5.,
            Controls {
                pitch: -1.,
                ..default()
            },
        );
        assert_eq!(f.finish, Finish::Ground);
        assert_eq!(f.page, Page::Results);
    }
}

#[cfg(test)]
mod victory_test {
    use super::{Controls, Flight, Page};
    use crate::air::{AirBattle, AirState};
    use bevy::prelude::*;

    // Follow the gold diamond. Outside its arc, turn toward a red contact.
    // A pressure on Ctrl gives the plane room to bank inside the patrol area.
    fn pointer(f: &Flight, b: &AirBattle) -> Vec2 {
        let plane = f.air.pose();
        let position = f.air.pos;
        let facing = plane.rotation * Vec3::NEG_Z;
        let rank = |p: Vec3| {
            let delta = p - position;
            delta.length() - 100. * facing.dot(delta.normalize_or_zero())
        };
        let lead = b.fight.lead(&plane, (f.air.speed * 2.4).min(30.));
        let mut target = lead.unwrap_or_else(|| {
            b.fight
                .pilots
                .iter()
                .filter(|p| !p.ally && p.hp > 0.)
                .map(|p| p.pose.translation)
                .min_by(|a, b| rank(*a).total_cmp(&rank(*b)))
                .unwrap()
        });
        if position.x.abs().max(position.z.abs()) > 233. {
            target = Vec3::Y * 44.;
        }
        let d = target - position;
        let current = Vec2::new(f.air.heading, f.air.pitch);
        let yaw = d.x.atan2(-d.z) - current.x;
        let pitch = d.y.atan2(d.x.hypot(d.z)).clamp(-0.45, 0.45);
        let pitch = if position.y < 30. {
            0.25
        } else if position.y > 79. {
            -0.24
        } else {
            pitch
        };
        // Lean the selector a little beyond the mark, compensating for the
        // time the aircraft takes to roll. Only mouse deltas enter the game.
        let offset = Vec2::new(
            1.45 * yaw.sin().atan2(yaw.cos()),
            1.17 * (pitch - current.y),
        );
        let prior = f.chase.aim.unwrap_or(current);
        ((current + offset - prior) * Vec2::new(1., -1.) / 0.0024).clamp_length_max(30.)
    }

    #[test]
    fn patrol_can_be_won_with_ordinary_mouse_and_keyboard_inputs() {
        use KeyCode::*;
        let mut battle = AirBattle::default();
        let mut flight = Flight::default();
        let mut keys = ButtonInput::default();
        let mouse = ButtonInput::<MouseButton>::default();
        let dt = 1. / 60.;
        for frame in 0..60 * 120 {
            keys.clear();
            if frame == 0 {
                keys.press(KeyA);
            } else if frame == 1 {
                keys.release(KeyA);
                keys.press(KeyM);
                keys.press(KeyF);
                keys.press(ControlLeft);
            } else if frame == 2 {
                keys.release(KeyM);
            }
            assert!(battle.controls(&mut flight, &keys));
            let motion = pointer(&flight, &battle);
            flight.chase.input(
                &flight.air,
                dt,
                motion,
                false,
                false,
                keys.just_pressed(KeyM),
            );
            let c = Controls::read(&keys, &mouse);
            battle.fly(
                &mut flight,
                dt,
                [c.throttle, c.pitch, c.roll, c.slide],
                c.fire,
            );
            if battle.state != AirState::Flying {
                break;
            }
        }
        let s = &battle.fight;
        assert_eq!(
            battle.state,
            AirState::Won,
            "{} enemies left, {} personal pops, shield {}, {:.2} seconds, {:?}, {}",
            s.remaining(),
            s.kills,
            s.health,
            s.elapsed,
            flight.air.pos,
            battle.reason
        );
        assert_eq!(flight.page, Page::Paused);
        assert_eq!(s.remaining(), 0);
        assert!(s.health > 0. && s.kills > 0 && s.volleys > 0);
        eprintln!(
            "Patrol complete in {:.2}s, {} pops, {:.0}% shield",
            s.elapsed, s.kills, s.health
        );
    }
}
#[cfg(test)]
mod survey_test {
    use super::{Controls, Flight};
    use crate::{
        air::{AirBattle, AirState},
        atlas::SITES,
    };
    use bevy::prelude::*;

    // Fly at cruise speed and move the heading selector toward the next
    // landmark. A shallow bank leaves room to level out before each stamp.
    fn mouse_delta(f: &Flight, site: Vec3, dt: f32) -> Vec2 {
        let p = f.air.pos;
        let d = site - p;
        let yaw_error = d.x.atan2(-d.z) - f.air.heading;
        let heading = f.air.heading + yaw_error.sin().atan2(yaw_error.cos()).clamp(-0.38, 0.38);
        let height = site.y.clamp(35., 44.) - p.y;
        let pitch = height.atan2(d.x.hypot(d.z).max(18.)).clamp(-0.22, 0.22);
        let selected = f.chase.aim.unwrap_or(Vec2::new(f.air.heading, f.air.pitch));
        let delta = (Vec2::new(heading, pitch) - selected) * Vec2::new(1., -1.);
        (delta / 0.0024).clamp_length_max(1500. * dt)
    }

    #[test]
    fn open_skies_collects_every_stamp_with_mouse_steering_alone() {
        for fps in [30, 60, 120] {
            let dt = 1. / fps as f32;
            let mut flight = Flight::default();
            let mut battle = AirBattle::default();
            let mut keys = ButtonInput::default();
            let mouse = ButtonInput::<MouseButton>::default();

            // This is a test timeout. The actual survey has no time limit.
            for frame in 0..120 * fps {
                keys.clear();
                match frame {
                    0 => keys.press(KeyCode::KeyO),
                    1 => {
                        keys.release(KeyCode::KeyO);
                        keys.press(KeyCode::KeyM);
                    }
                    2 => keys.release(KeyCode::KeyM),
                    _ => {}
                }
                assert!(battle.controls(&mut flight, &keys));
                let atlas = battle.atlas.as_ref().expect("O launches Open Skies");
                let before = atlas.count();
                let target = atlas.target;
                let (name, site) = SITES[target];
                assert!(!atlas.found(target), "Still guiding to {name}");
                let motion = mouse_delta(&flight, site, dt);
                flight.chase.input(
                    &flight.air,
                    dt,
                    motion,
                    false,
                    false,
                    keys.just_pressed(KeyCode::KeyM),
                );
                let c = Controls::read(&keys, &mouse);
                assert!(!c.fire);
                battle.fly(
                    &mut flight,
                    dt,
                    [c.throttle, c.pitch, c.roll, c.slide],
                    c.fire,
                );

                let atlas = battle.atlas.as_ref().unwrap();
                if atlas.count() != before {
                    assert_eq!(atlas.count(), before + 1);
                    assert!(atlas.found(target), "Expected the stamp at {name}");
                    // The plane can advance part of a frame after entering the radius.
                    assert!(
                        flight.air.pos.distance(site) <= 13. + 34. * dt,
                        "Stamped {name} from too far away at {:?}",
                        flight.air.pos
                    );
                }
                if battle.state != AirState::Flying {
                    break;
                }
            }

            let atlas = battle.atlas.as_ref().unwrap();
            assert_eq!(
                battle.state,
                AirState::Won,
                "{fps} Hz, {} stamps, target {}, position {:?}, {}",
                atlas.count(),
                SITES[atlas.target].0,
                flight.air.pos,
                battle.reason
            );
            assert_eq!(atlas.count(), SITES.len());
            assert!((0..SITES.len()).all(|i| atlas.found(i)));
            assert_eq!(battle.fight.volleys, 0);
            eprintln!(
                "Open Skies at {fps} Hz collected {} stamps in {:.2}s",
                atlas.count(),
                flight.course_time
            );
        }
    }
}
