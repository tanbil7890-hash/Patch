//! A hidden aircraft in unranked flights. Everything here is scoped to a
//! single sortie, independent of campaign damage, progress, and the demo.
use crate::{
    battlefield, bear, flight::Presentation, ground, toffee, AirBattle, AirState, Flight, Page,
};
use bevy::prelude::*;

const SPREAD: f32 = 3.6;

#[derive(Default, Resource)]
pub struct Bomber {
    pub visible: bool,
    pub(crate) scripted: bool,
    pub selected: bool,
    pub(crate) gunning: bool,
    pub contrails: bool,
    pub wide: bool,
    pub drop_position: Option<Vec3>,
    pub impact: Option<Vec3>,
    pub age: f32,
    pub radius: f32,
    pub(crate) chord: bool,
    pub(crate) consumed_space: bool,
    velocity: Vec3,
    released: f32,
    max_radius: f32,
}

pub(super) fn surface(wide: bool, x: f32, z: f32) -> f32 {
    if wide {
        battlefield::soil(x, z)
    } else {
        ground(x, z)
    }
    .max(0.06)
}

fn reach(point: Vec3, wide: bool) -> f32 {
    // Include the outer skirt beyond the playable airfields and valley.
    let span = if wide {
        Vec2::splat(battlefield::OPEN_SKIRT)
    } else {
        Vec2::new(170., 185.)
    };
    (point.xz().abs() + span).length() + 9.
}

impl Bomber {
    pub(super) fn travel(&self) -> Vec3 {
        self.velocity.normalize_or(Vec3::NEG_Y)
    }

    pub fn flattened_at(&self, p: Vec3) -> bool {
        !self.scripted
            && self.visible
            && self.impact.is_some_and(|origin| {
                self.coated() || p.xz().distance_squared(origin.xz()) <= self.radius * self.radius
            })
    }

    pub fn coated(&self) -> bool {
        self.impact.is_some() && self.age >= SPREAD
    }

    pub(crate) fn ready(&self) -> bool {
        self.selected && self.drop_position.is_none() && self.impact.is_none()
    }

    pub(crate) fn hint(&self) -> &'static str {
        if self.ready() {
            if self.gunning {
                "Tu-95   ·   Tail guns firing   ·   Space   Drop nuke"
            } else {
                "Tu-95   ·   Auto gunners   ·   Space   Drop nuke"
            }
        } else if self.drop_position.is_some() {
            "Tu-95     ·     Bomb away"
        } else if !self.coated() {
            "Tu-95     ·     Shockwave"
        } else {
            "Tu-95     ·     Valley flattened     ·     R   Restart"
        }
    }

    pub(crate) fn controls(
        &mut self,
        f: &Flight,
        air: &AirBattle,
        keys: &ButtonInput<KeyCode>,
        allowed: bool,
    ) {
        use KeyCode::*;
        if self.scripted {
            return;
        }
        let wide = air.atlas.is_some();
        let active = allowed
            && (matches!(air.state, AirState::Off)
                || (wide && matches!(air.state, AirState::Flying | AirState::Paused)))
            && matches!(f.page, Page::Flying | Page::Paused);
        if !active || self.wide != wide || f.course_time == 0. {
            *self = Self::default();
        }
        self.visible = active;
        if !active {
            return;
        }
        self.wide = wide;
        let shift = keys.pressed(ShiftLeft) || keys.pressed(ShiftRight);
        self.chord &= shift;
        self.consumed_space &= keys.pressed(Space);
        if f.page != Page::Flying {
            return;
        }
        if shift && (keys.just_pressed(Digit5) || keys.just_pressed(Numpad5)) {
            self.selected = !self.selected;
            self.chord = true;
            self.consumed_space |= keys.pressed(Space);
        } else if self.selected && keys.just_pressed(Space) {
            self.consumed_space = true;
            if self.ready() {
                self.drop_position = Some(f.air.pos - Vec3::Y * 0.53);
                self.velocity = f.air.velocity * if wide { 2.4 } else { 1. };
                self.velocity.y = self.velocity.y.min(0.) - 0.95;
            }
        }
    }

    fn advance(&mut self, dt: f32) {
        if let Some(mut p) = self.drop_position {
            let steps = (dt * 120.).ceil().max(1.) as usize;
            let step = dt / steps as f32;
            for _ in 0..steps {
                self.released += step;
                self.velocity.y -= step * if self.wide { 21. } else { 10. };
                p += self.velocity * step;
                let floor = if self.wide {
                    battlefield::elevation(p.x, p.z)
                } else {
                    surface(false, p.x, p.z)
                };
                if p.y <= floor + 0.24 {
                    p.y = floor;
                    self.impact = Some(p);
                    self.max_radius = reach(p, self.wide);
                    self.drop_position = None;
                    return;
                }
            }
            self.drop_position = Some(p);
        } else if self.impact.is_some() {
            self.age += dt;
            let t = (self.age / SPREAD).min(1.);
            // A soft start keeps the nearby buildings in the moving front
            // long enough to see the syrup climb their walls.
            self.radius = if self.scripted {
                self.max_radius * t * (0.13 + 0.87 * t)
            } else {
                let local = if self.wide { 58. } else { 26. };
                local * self.age.min(SPREAD) + (self.max_radius - local * SPREAD) * t.powi(4)
            };
        }
    }
}

#[derive(Component)]
struct Silver;
#[derive(Component)]
struct Prop(f32, f32);

pub(super) fn install(app: &mut App) {
    app.init_resource::<Bomber>()
        .add_message::<CaramelImpact>()
        .add_systems(Startup, (hangar, toffee::setup))
        .add_systems(Update, (render, toffee::animate).after(crate::WorldUpdate));
}

fn hangar(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let aluminum = materials.add(StandardMaterial {
        metallic: 0.34,
        perceptual_roughness: 0.42,
        cull_mode: None,
        ..default()
    });
    let blades = meshes.add(bear::rotor());
    commands
        .spawn((
            Name::new("Tu-95"),
            Silver,
            Mesh3d(meshes.add(bear::hull())),
            MeshMaterial3d(aluminum.clone()),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            for (i, hub) in bear::HUBS.into_iter().enumerate() {
                for side in [-1., 1.] {
                    p.spawn((
                        Prop(side, [0.0, 0.37, 1.12, 0.76][i]),
                        Mesh3d(blades.clone()),
                        MeshMaterial3d(aluminum.clone()),
                        Transform::from_translation(
                            hub - Vec3::Z * if side > 0. { 0.12 } else { 0. },
                        )
                        .with_scale(Vec3::new(side, 1., 1.)),
                    ));
                }
            }
        });
}

fn render(
    b: Res<Bomber>,
    f: Res<Flight>,
    v: Res<Presentation>,
    mut planes: Query<(&mut Visibility, &mut Transform), With<Silver>>,
    mut props: Query<(&Prop, &mut Transform), Without<Silver>>,
) {
    for (mut vis, mut plane) in &mut planes {
        if !b.selected || !b.visible || !v.plane_visible {
            *vis = Visibility::Hidden;
            return;
        }
        *vis = Visibility::Inherited;
        *plane = v.plane;
    }
    for (prop, mut t) in &mut props {
        t.rotation = Quat::from_rotation_z(
            prop.0 * f.prop_angle
                + prop.1
                + if prop.0 < 0. {
                    std::f32::consts::FRAC_PI_4
                } else {
                    0.
                },
        );
    }
}

// Physics signals the actual touchdown, including scripted Glaze strikes.
// The raid interlude uses the same scenery without modifying the save.
#[derive(Message, Clone, Copy)]
pub struct CaramelImpact(pub Vec3);

fn strike_view(t: f32, at: Vec3) -> Transform {
    let ease = |start: f32, duration: f32| {
        let x = ((t - start) / duration).clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    let a = -0.72 + 0.086 * t.min(15.);
    let rise = ease(0., 4.5);
    let radius = 23. + rise * 17.;
    let eye = at + Vec3::new(a.sin() * radius, 14. + rise * 19., radius * a.cos());
    let target = at + Vec3::Y * (3.8 + 4.9 * ease(0., 1.8) - 7.5 * ease(2., 3.7));
    Transform::from_translation(eye).looking_at(target, Vec3::Y)
}

fn scripted(
    b: &mut Bomber,
    view: &mut Presentation,
    book: &crate::StoryShot,
    moment: shared_core::DemoMoment,
    event: Option<Vec3>,
    dt: f32,
) -> bool {
    use shared_core::DemoMoment;
    let raid = book.chapter == 3 && book.scene == "ch3_raid_sky";
    let market = view.demo && moment == DemoMoment::MarketCrash;
    let end = view.demo && moment == DemoMoment::EndCard;
    if !(raid || market || end) {
        if b.scripted {
            *b = default();
        }
        return false;
    }
    let point = Vec3::new(1.5, 0.1, 2.5);
    if !b.scripted {
        *b = Bomber {
            scripted: true,
            visible: true,
            ..default()
        };
        if raid {
            b.drop_position = Some(point + Vec3::Y * 14.);
            b.velocity = Vec3::NEG_Y * 3.;
        }
    }
    // A later strike must not uncover terrain behind the first wave.
    if let Some(p) = event.filter(|_| market && b.impact.is_none()) {
        b.impact = Some(p);
        b.drop_position = None;
        b.age = 0.;
        b.max_radius = reach(p, false);
    }
    b.advance(dt);
    if raid || market {
        view.camera = strike_view(if b.impact.is_some() { b.age } else { 0. }, point);
        view.fov = 53f32.to_radians();
        view.plane_visible = false;
    }
    true
}
pub(super) fn stage(
    mut impacts: MessageReader<CaramelImpact>,
    moment: Res<shared_core::DemoMoment>,
    book: Res<crate::StoryShot>,
    mut b: ResMut<Bomber>,
    f: Res<Flight>,
    time: Res<Time>,
    mut view: ResMut<Presentation>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let event = impacts.read().last().map(|x| x.0);
    let dt = time.delta_secs().min(0.25);
    if scripted(&mut b, &mut view, &book, *moment, event, dt) {
        return;
    }
    if !b.visible {
        return;
    }
    if !matches!(f.page, Page::Paused | Page::Flying) || view.demo {
        *b = default();
        return;
    }
    if f.page == Page::Flying {
        b.advance(time.delta_secs().min(0.08));
    }
    if !b.selected {
        return;
    }
    let mut eye = view.camera.translation;
    let plane = view.plane.translation;
    let mut target = eye + *view.camera.forward() * eye.distance(plane);
    // A higher chase view clears the long vertical stabilizer. Look-around
    // and zoom always take priority over the brief view of the splash.
    let offset = eye - plane;
    eye += offset * 0.23 + Vec3::Y * 1.65;
    target.y -= 0.12;
    if let Some(p) = b.drop_position.or(b.impact) {
        let enter = (b.released / 0.65).clamp(0., 1.);
        let exit = ((b.age - 1.25) / 1.65).clamp(0., 1.);
        let k = if keys.pressed(KeyCode::KeyC) {
            0.
        } else {
            enter * (1. - exit * exit * (3. - 2. * exit)) * (1. - f.chase.zoom)
        };
        let side = *view.camera.right();
        let scale = if b.wide { 2.3 } else { 1. };
        eye += k * scale * (Vec3::Y * 7. + side * 6.);
        target = target.lerp(p + Vec3::Y * (scale * 1.2), k * 0.75);
        if b.impact.is_some() && !keys.pressed(KeyCode::KeyC) {
            // Cross to the side under the single flash. The flight path
            // intersects the top of the plume, so a downward chase shot
            // would otherwise spend the whole reveal inside the cloud.
            let ease = |t: f32| {
                let s = t.clamp(0., 1.);
                s * s * (3. - 2. * s)
            };
            let show =
                ease(b.age / 0.13) * (1. - ease((b.age - 1.77) / 1.85)) * (1. - f.chase.zoom);
            let size = if b.wide { 1. } else { 0.54 };
            let dir = (b.velocity * Vec3::new(1., 0., 1.)).normalize_or(Vec3::NEG_Z);
            let across = dir.cross(Vec3::Y);
            let rise = 1. - (-b.age * 0.69).exp();
            let center = Vec3::new(p.x, 0., p.z);
            let wide = center
                + size
                    * (across * (52. + 38. * rise) - dir * (27. - 4. * rise)
                        + Vec3::Y * (20. + 20. * rise));
            eye = eye.lerp(wide, show);
            eye.y += size * 32. * show * (1. - show);
            target = target.lerp(center + size * Vec3::Y * (4. + 25. * rise), show);
        }
    }
    eye.y = eye.y.max(if b.flattened_at(eye) {
        1.1
    } else {
        surface(b.wide, eye.x, eye.z) + 1.1
    });
    if b.impact.is_some() && b.age < 1.7 {
        let shake = (1. - b.age / 1.7).powi(2);
        eye += shake * Vec3::new(0.15 * (73. * b.age).sin(), 0.21 * (53. * b.age).sin(), 0.);
    }
    let forward = (target - eye).normalize_or(Vec3::NEG_Z);
    if forward.y.abs() < 0.9999 {
        view.camera = Transform::from_translation(eye).looking_to(forward, Vec3::Y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_maps_reach_the_far_edge_and_retain_the_glaze() {
        for wide in [false, true] {
            let mut b = Bomber {
                wide,
                drop_position: Some(Vec3::new(6., 38., 44.)),
                velocity: Vec3::NEG_Z * 7.,
                ..default()
            };
            for _ in 0..400 {
                b.advance(1. / 60.);
            }
            assert!(b.coated());
            let p = b.impact.unwrap();
            assert!(p.z < 44. && p.y >= 0.);
            let extent = if wide { 397. } else { 112. };
            assert!(b.radius > p.xz().distance(Vec2::splat(-extent)));
            let full = b.radius;
            b.advance(0.08);
            assert_eq!(b.radius, full);
        }
    }
    #[test]
    fn only_new_space_after_a_valid_chord_drops_once() {
        use KeyCode::*;
        let mut f = Flight::default();
        f.launch();
        f.course_time = 1.;
        let air = AirBattle::default();
        let mut b = Bomber::default();
        let mut keys = ButtonInput::default();
        for k in [ShiftRight, Digit5, Space] {
            keys.press(k);
        }
        b.controls(&f, &air, &keys, false);
        assert!(!b.selected);
        b.controls(&f, &air, &keys, true);
        assert!(b.ready());
        keys.clear();
        b.controls(&f, &air, &keys, true);
        assert!(b.ready());
        keys.release(Space);
        keys.press(Space);
        b.controls(&f, &air, &keys, true);
        assert!(b.drop_position.is_some());
        for _ in 0..100 {
            b.advance(0.08);
        }
        b.controls(&f, &air, &keys, true);
        assert!(b.coated() && b.drop_position.is_none());
        f.launch();
        b.controls(&f, &air, &keys, true);
        assert!(!b.selected && !b.coated());
    }
}
