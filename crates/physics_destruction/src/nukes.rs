//! Candy nukes: the Glaze drop radioactive glaze bombs. A bomb whistles down,
//! hits, and a rose-gold cloud rises over a shockwave ring.
//!
//! * Demo: six scripted strikes. Only the market scene signals a caramel wave.
//! * Full game: every second Glaze wave (`NarrativeCue::GlazeWave`) drops one
//!   near the closest standing gingerbread house and sends a real `DestroyAt`.

use bevy::prelude::*;
use shared_core::{DemoClock, DemoMoment, DestroyAt, GameMode, NarrativeCue};

use crate::GroundHeight;
mod plume;

/// How long the bomb falls, seconds.
pub const FALL_SECS: f32 = 1.6;
/// Bomb starts this high above the target.
pub const DROP_HEIGHT: f32 = 70.0;
/// Seconds the cloud and ring live after impact.
pub const CLOUD_SECS: f32 = 7.0;
pub const BLAST_RADIUS: f32 = 10.0;
pub const BLAST_FORCE: f32 = 22.0;
/// Where the demo strike lands (the market-crash shot looks at (1, 0.4, 2)).
pub const DEMO_TARGET_XZ: Vec2 = Vec2::new(1.5, 2.5);
/// At most this many nukes alive at once (keeps the demo smooth).
pub const MAX_LIVE: usize = 3;

/// Ask for a nuke to land at `target` (y is snapped to the ground).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct NukeStrike {
    pub target: Vec3,
    /// Size of the blast and cloud (1.0 = normal). Distant demo strikes are
    /// bigger so they still read from across the valley.
    pub scale: f32,
}

impl NukeStrike {
    pub fn at(target: Vec3) -> Self {
        Self { target, scale: 1.0 }
    }
}

/// The demo's strike schedule: (moment, seconds into it, x/z, scale). Tuned
/// so the clouds land where the demo camera is looking, like a trailer.
pub const DEMO_STRIKES: [(DemoMoment, f32, Vec2, f32); 6] = [
    // "Those pink clouds to the east aren't clouds, are they."
    (DemoMoment::FlightReveal, 9.0, Vec2::new(-34.0, -74.0), 2.6),
    (DemoMoment::FlightReveal, 14.0, Vec2::new(38.0, -58.0), 2.2),
    // Right after the house folds, one lands behind it.
    (DemoMoment::GingerbreadCollapse, 6.0, Vec2::new(-13.4, -23.0), 1.3),
    // The market crash, three staggered strikes across the valley.
    (DemoMoment::MarketCrash, 1.2, Vec2::new(1.5, 2.5), 1.0),
    (DemoMoment::MarketCrash, 4.5, Vec2::new(15.0, -16.0), 1.2),
    (DemoMoment::MarketCrash, 8.0, Vec2::new(-17.0, 13.0), 1.3),
];

#[derive(Component, Debug, Clone, Copy)]
pub struct Bomb {
    pub target: Vec3,
    pub t: f32,
    pub scale: f32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudPart {
    Flash,
    Stem,
    Cap,
    Ring,
}

#[derive(Component, Debug, Clone)]
pub struct Cloud {
    pub part: CloudPart,
    pub age: f32,
    pub origin: Vec3,
    pub scale: f32,
    pub material: Option<Handle<StandardMaterial>>,
}

#[derive(Resource, Default)]
struct NukeAssets {
    bomb: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    sphere: Option<Handle<Mesh>>,
    cap: Option<Handle<Mesh>>,
    stem: Option<Handle<Mesh>>,
    ring: Option<Handle<Mesh>>,
}

#[derive(Resource, Default)]
struct NukeState {
    // None is live gameplay. All active effects belong to this one shot.
    last_moment: Option<DemoMoment>,
    demo_fired: usize,
    waves: u32,
}

// A skip, restart or takeover can cut through a fall. Retire the old shot
// before counting live effects, advancing physics or emitting an impact.
fn change_shot(
    mut commands: Commands,
    mode: Option<Res<GameMode>>,
    moment: Option<Res<DemoMoment>>,
    mut state: ResMut<NukeState>,
    bombs: Query<Entity, With<Bomb>>,
    clouds: Query<(Entity, &Cloud)>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut impacts: ResMut<Messages<world_3d_art::CaramelImpact>>,
) {
    let current = (mode.as_deref() == Some(&GameMode::Demo))
        .then(|| moment.as_deref().copied().unwrap_or_default());
    if current == state.last_moment {
        return;
    }
    state.last_moment = current;
    state.demo_fired = 0;
    impacts.clear();
    for entity in &bombs {
        commands.entity(entity).despawn();
    }
    for (entity, cloud) in &clouds {
        if let (Some(h), Some(m)) = (&cloud.material, materials.as_mut()) {
            m.remove(h);
        }
        commands.entity(entity).despawn();
    }
}

/// Bomb height above the target at time t (accelerating fall). 1 at t=0, 0 at impact.
pub fn fall_fraction(t: f32) -> f32 {
    let u = (t / FALL_SECS).clamp(0.0, 1.0);
    1.0 - u * u
}

/// Cloud shape over time (0..CLOUD_SECS): (stem height, cap height, cap radius, ring radius, alpha).
pub fn cloud_shape(age: f32) -> (f32, f32, f32, f32, f32) {
    let a = age.max(0.0);
    let rise = 1.0 - (-a * 0.9).exp();
    let stem_h = 13.0 * rise;
    let cap_y = 2.0 + 14.0 * rise;
    let cap_r = 2.0 + 5.5 * (1.0 - (-a * 1.3).exp());
    let ring_r = 2.0 + 26.0 * (1.0 - (-a * 2.2).exp());
    let fade_start = CLOUD_SECS - 2.5;
    let alpha = if a < fade_start {
        0.92
    } else {
        (0.92 * (1.0 - (a - fade_start) / 2.5)).max(0.0)
    };
    (stem_h, cap_y, cap_r, ring_r, alpha)
}

fn setup_assets(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let mut a = NukeAssets::default();
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        a.bomb = Some((
            meshes.add(Capsule3d::new(0.55, 1.6)),
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.98, 0.55, 0.75),
                perceptual_roughness: 0.25,
                emissive: LinearRgba::rgb(0.6, 0.15, 0.35),
                ..default()
            }),
        ));
        a.cap = Some(meshes.add(plume::cap()));
        a.sphere = Some(meshes.add(Sphere::new(1.0)));
        a.stem = Some(meshes.add(Cylinder::new(1.0, 1.0)));
        a.ring = Some(meshes.add(Torus {
            minor_radius: 0.08,
            major_radius: 1.0,
        }));
    }
    commands.insert_resource(a);
}

fn cloud_material(
    materials: &mut Option<ResMut<Assets<StandardMaterial>>>,
    part: CloudPart,
) -> Option<Handle<StandardMaterial>> {
    let m = materials.as_mut()?;
    let (base, glow) = match part {
        CloudPart::Flash => (
            Color::srgba(1.0, 0.97, 0.9, 0.95),
            LinearRgba::rgb(8.0, 6.0, 5.0),
        ),
        CloudPart::Stem => (
            Color::srgba(0.89, 0.47, 0.25, 0.82),
            LinearRgba::rgb(0.45, 0.105, 0.045),
        ),
        CloudPart::Cap => (Color::WHITE, LinearRgba::BLACK),
        CloudPart::Ring => (
            Color::srgba(1.0, 0.9, 0.95, 0.85),
            LinearRgba::rgb(1.2, 0.8, 1.0),
        ),
    };
    Some(m.add(StandardMaterial {
        base_color: base,
        emissive: glow,
        perceptual_roughness: 0.95,
        alpha_mode: AlphaMode::Blend,
        unlit: matches!(part, CloudPart::Flash | CloudPart::Ring | CloudPart::Cap),
        ..default()
    }))
}

fn launch_strikes(
    mut commands: Commands,
    mut strikes: MessageReader<NukeStrike>,
    ground: Option<Res<GroundHeight>>,
    assets: Option<Res<NukeAssets>>,
    falling: Query<(), With<Bomb>>,
    clouds: Query<&Cloud>,
) {
    // A falling object becomes four effects. Only the cap counts the plume.
    let mut live_count =
        falling.iter().count() + clouds.iter().filter(|c| c.part == CloudPart::Cap).count();
    for s in strikes.read() {
        if live_count >= MAX_LIVE || !s.target.is_finite() {
            continue;
        }
        live_count += 1;
        let g = ground
            .as_deref()
            .map(|g| g.at(s.target.x, s.target.z))
            .unwrap_or(s.target.y);
        let target = Vec3::new(s.target.x, g, s.target.z);
        let mut e = commands.spawn((
            Bomb { target, t: 0.0, scale: s.scale.clamp(0.3, 4.0) },
            Transform::from_translation(target + Vec3::Y * DROP_HEIGHT)
                .with_scale(Vec3::splat(1.4)),
            Visibility::default(),
        ));
        if let Some((mesh, mat)) = assets.as_deref().and_then(|a| a.bomb.clone()) {
            e.insert((Mesh3d(mesh), MeshMaterial3d(mat)));
        }
    }
}

fn fall_bombs(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<NukeState>,
    mut bombs: Query<(Entity, &mut Bomb, &mut Transform)>,
    mut hits: MessageWriter<DestroyAt>,
    mut impacts: MessageWriter<world_3d_art::CaramelImpact>,
    assets: Option<Res<NukeAssets>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let dt = time.delta_secs().min(1.0 / 20.0);
    for (e, mut bomb, mut tf) in &mut bombs {
        bomb.t += dt;
        let h = DROP_HEIGHT * fall_fraction(bomb.t);
        tf.translation = bomb.target + Vec3::Y * h;
        tf.rotation = Quat::from_rotation_z(0.15 * (bomb.t * 9.0).sin());
        if bomb.t >= FALL_SECS {
            commands.entity(e).despawn();
            hits.write(DestroyAt {
                position: bomb.target + Vec3::Y * 0.8,
                radius: BLAST_RADIUS * bomb.scale,
                force: BLAST_FORCE,
            });
            if state.last_moment == Some(DemoMoment::MarketCrash) {
                impacts.write(world_3d_art::CaramelImpact(bomb.target));
            }
            for part in [
                CloudPart::Flash,
                CloudPart::Stem,
                CloudPart::Cap,
                CloudPart::Ring,
            ] {
                let material = cloud_material(&mut materials, part);
                let mesh = assets.as_deref().and_then(|a| match part {
                    CloudPart::Flash => a.sphere.clone(),
                    CloudPart::Cap => a.cap.clone(),
                    CloudPart::Stem => a.stem.clone(),
                    CloudPart::Ring => a.ring.clone(),
                });
                let mut c = commands.spawn((
                    Cloud {
                        part,
                        age: 0.0,
                        origin: bomb.target,
                        scale: bomb.scale,
                        material: material.clone(),
                    },
                    Transform::from_translation(bomb.target).with_scale(Vec3::splat(0.01)),
                    Visibility::default(),
                ));
                if let (Some(mesh), Some(material)) = (mesh, material) {
                    c.insert((Mesh3d(mesh), MeshMaterial3d(material)));
                }
            }
        }
    }
}

fn grow_clouds(
    mut commands: Commands,
    time: Res<Time>,
    mut clouds: Query<(Entity, &mut Cloud, &mut Transform)>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let dt = time.delta_secs().min(1.0 / 20.0);
    for (e, mut c, mut tf) in &mut clouds {
        c.age += dt;
        if c.age >= CLOUD_SECS {
            if let (Some(h), Some(m)) = (c.material.as_ref(), materials.as_mut()) {
                m.remove(h);
            }
            commands.entity(e).despawn();
            continue;
        }
        let (stem_h, cap_y, cap_r, ring_r, alpha) = cloud_shape(c.age);
        let o = c.origin;
        let (pos, scale, a) = match c.part {
            CloudPart::Flash => {
                let r = 1.0 + 9.0 * (c.age / 0.35).min(1.0);
                let fa = (1.0 - c.age / 0.6).max(0.0);
                (o + Vec3::Y * 1.0, Vec3::splat(r), fa)
            }
            CloudPart::Stem => (
                o + Vec3::Y * stem_h * 0.5,
                Vec3::new(1.1, stem_h.max(0.01), 1.1),
                alpha,
            ),
            CloudPart::Cap => (
                o + Vec3::Y * cap_y,
                Vec3::new(cap_r, cap_r * 0.62, cap_r),
                alpha,
            ),
            CloudPart::Ring => (
                o + Vec3::Y * 0.4,
                Vec3::new(ring_r, 1.0 + ring_r * 0.05, ring_r),
                alpha * (1.0 - c.age / CLOUD_SECS),
            ),
        };
        // Scale the whole plume about its ground point.
        tf.translation = o + (pos - o) * c.scale;
        tf.scale = scale * c.scale;
        if let (Some(h), Some(m)) = (c.material.as_ref(), materials.as_mut()) {
            if let Some(mut mat) = m.get_mut(h) {
                mat.base_color.set_alpha(a);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn trigger_strikes(
    clock: Option<Res<DemoClock>>,
    mut state: ResMut<NukeState>,
    mut cues: MessageReader<NarrativeCue>,
    mut was_demo: Local<bool>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    houses: Query<(&Transform, &crate::destruction::GingerbreadHouse)>,
    mut strikes: MessageWriter<NukeStrike>,
) {
    if let Some(moment) = state.last_moment {
        *was_demo = true;
        cues.clear();
        let Some(clock) = clock.as_deref() else { return };
        // Fire every scheduled strike for this moment whose time has come.
        let due: Vec<_> = DEMO_STRIKES
            .iter()
            .filter(|(m, _, _, _)| *m == moment)
            .collect();
        while state.demo_fired < due.len() && clock.in_moment >= due[state.demo_fired].1 {
            let (_, _, xz, scale) = *due[state.demo_fired];
            state.demo_fired += 1;
            strikes.write(NukeStrike {
                target: Vec3::new(xz.x, 0.0, xz.y),
                scale,
            });
        }
        return;
    }
    // The last rhythm cue may have arrived after our reader on the demo frame.
    if std::mem::take(&mut *was_demo) {
        cues.clear();
    }
    let waves = cues
        .read()
        .filter(|c| matches!(c, NarrativeCue::GlazeWave))
        .count() as u32;
    for _ in 0..waves {
        state.waves += 1;
        if state.waves.is_multiple_of(2) {
            let eye = cameras
                .iter()
                .next()
                .map(|t| t.translation())
                .unwrap_or(Vec3::ZERO);
            let target = crate::nearest_standing_house(
                eye,
                houses.iter().map(|(t, h)| (t.translation, h.collapsed)),
            )
            .map(|p| p + Vec3::new(3.0, 0.0, 2.0))
            .unwrap_or(Vec3::new(DEMO_TARGET_XZ.x, 0.0, DEMO_TARGET_XZ.y));
            strikes.write(NukeStrike::at(target));
        }
    }
}

pub struct NukePlugin;

impl Plugin for NukePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<NukeStrike>()
            .add_message::<world_3d_art::CaramelImpact>()
            .init_resource::<NukeState>()
            .add_systems(Startup, setup_assets)
            .add_systems(
                Update,
                (change_shot, trigger_strikes, launch_strikes, fall_bombs, grow_clouds)
                    .chain()
                    .before(crate::PhysicsSet::Destruction),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn fall_starts_high_and_lands() {
        assert!((fall_fraction(0.0) - 1.0).abs() < 1e-6);
        assert!(fall_fraction(FALL_SECS) < 1e-6);
        assert!(fall_fraction(FALL_SECS * 0.5) > fall_fraction(FALL_SECS * 0.9));
    }

    #[test]
    fn cloud_rises_grows_and_fades() {
        let (s0, c0, r0, g0, a0) = cloud_shape(0.0);
        let (s1, c1, r1, g1, _) = cloud_shape(3.0);
        let (_, _, _, _, a2) = cloud_shape(CLOUD_SECS);
        assert!(s1 > s0 && c1 > c0 && r1 > r0 && g1 > g0);
        assert!(a0 > 0.8 && a2 <= 1e-4);
    }

    fn app(mode: GameMode) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(mode)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                1.0 / 60.0,
            )))
            .add_plugins(crate::PhysicsDestructionPlugin);
        app.update();
        app
    }

    #[test]
    fn consecutive_frames_respect_the_limit_through_the_plume() {
        let mut app = app(GameMode::Full);
        for _ in 0..180 {
            app.world_mut()
                .write_message(NukeStrike::at(Vec3::ZERO));
            app.update();
            let falling = app.world_mut().query::<&Bomb>().iter(app.world()).count();
            let plumes = app
                .world_mut()
                .query::<&Cloud>()
                .iter(app.world())
                .filter(|c| c.part == CloudPart::Cap)
                .count();
            assert!(falling + plumes <= MAX_LIVE);
        }
    }

    #[test]
    fn strike_lands_blasts_once_and_cleans_up() {
        let mut app = app(GameMode::Full);
        app.world_mut()
            .write_message(NukeStrike::at(Vec3::new(0.0, 50.0, 0.0)));
        let mut blasts = 0;
        let mut saw_cloud = false;
        for _ in 0..(60 * 10) {
            app.update();
            blasts += app
                .world()
                .resource::<Messages<DestroyAt>>()
                .iter_current_update_messages()
                .count();
            saw_cloud |= app.world_mut().query::<&Cloud>().iter(app.world()).count() == 4;
        }
        assert_eq!(blasts, 1);
        assert!(saw_cloud);
        assert_eq!(
            app.world_mut().query::<&Cloud>().iter(app.world()).count(),
            0
        );
        assert_eq!(
            app.world_mut().query::<&Bomb>().iter(app.world()).count(),
            0
        );
    }

    fn bombs_dropped_during(moment: DemoMoment, secs: f32) -> usize {
        let mut app = app(GameMode::Demo);
        app.world_mut().insert_resource(moment);
        app.world_mut().insert_resource(DemoClock {
            in_moment: 0.0,
            hold: true,
            loops: 0,
        });
        let mut seen = std::collections::HashSet::new();
        for i in 0..(secs * 60.0) as usize {
            app.world_mut().resource_mut::<DemoClock>().in_moment = i as f32 / 60.0;
            app.update();
            for (e, _) in app.world_mut().query::<(Entity, &Bomb)>().iter(app.world()) {
                seen.insert(e);
            }
        }
        seen.len()
    }

    #[test]
    fn demo_schedule_fires_every_strike_once() {
        for moment in [
            DemoMoment::FlightReveal,
            DemoMoment::GingerbreadCollapse,
            DemoMoment::MarketCrash,
        ] {
            let want = DEMO_STRIKES.iter().filter(|(m, ..)| *m == moment).count();
            let secs = moment.duration_secs();
            assert_eq!(bombs_dropped_during(moment, secs), want, "{moment:?}");
        }
        assert_eq!(bombs_dropped_during(DemoMoment::SourPatchBeat, 10.0), 0);
    }

    #[test]
    fn skip_and_takeover_retire_the_old_shot_before_touchdown() {
        let mut app = app(GameMode::Demo);
        app.world_mut().insert_resource(DemoMoment::FlightReveal);
        app.world_mut().insert_resource(DemoClock {
            in_moment: 9.0,
            ..default()
        });
        let mut blasts = 0;
        for _ in 0..105 {
            app.update();
            blasts += app.world().resource::<Messages<DestroyAt>>()
                .iter_current_update_messages().count();
            assert!(app.world().resource::<Messages<world_3d_art::CaramelImpact>>().is_empty());
        }
        assert_eq!(blasts, 0, "discard_demo_impacts must clear damage in Last");
        assert_eq!(app.world_mut().query::<&Cloud>().iter(app.world()).count(), 4);
        app.world_mut().resource_mut::<DemoClock>().in_moment = 14.0;
        app.update();
        assert_eq!(app.world_mut().query::<&Bomb>().iter(app.world()).count(), 1);

        // Skip while the first cloud and the second falling sweet are both live.
        app.world_mut().insert_resource(DemoMoment::MarketCrash);
        app.world_mut().resource_mut::<DemoClock>().in_moment = 1.2;
        app.update();
        assert_eq!(app.world_mut().query::<&Cloud>().iter(app.world()).count(), 0);
        assert_eq!(app.world_mut().query::<&Bomb>().iter(app.world()).count(), 1);
        let mut waves = 0;
        for _ in 0..105 {
            app.update();
            for impact in app.world().resource::<Messages<world_3d_art::CaramelImpact>>()
                .iter_current_update_messages()
            {
                assert_eq!(impact.0.xz(), DEMO_TARGET_XZ);
                waves += 1;
            }
        }
        assert_eq!(waves, 1);
        app.world_mut().resource_mut::<DemoClock>().in_moment = 4.5;
        app.update();
        assert_eq!(app.world_mut().query::<&Bomb>().iter(app.world()).count(), 1);
        app.world_mut().insert_resource(GameMode::Full);
        for _ in 0..105 {
            app.update();
            assert!(app.world().resource::<Messages<DestroyAt>>().is_empty());
            assert!(app.world().resource::<Messages<world_3d_art::CaramelImpact>>().is_empty());
        }
        assert_eq!(app.world_mut().query::<&Cloud>().iter(app.world()).count(), 0);
        assert_eq!(app.world_mut().query::<&Bomb>().iter(app.world()).count(), 0);
    }

    #[test]
    fn scaled_strike_grows_a_bigger_cloud() {
        let mut app = app(GameMode::Full);
        app.world_mut().write_message(NukeStrike {
            target: Vec3::ZERO,
            scale: 2.0,
        });
        for _ in 0..(60 * 4) {
            app.update();
        }
        let cap = app
            .world_mut()
            .query::<(&Cloud, &Transform)>()
            .iter(app.world())
            .find(|(c, _)| c.part == CloudPart::Cap)
            .map(|(_, t)| t.translation.y)
            .unwrap();
        assert!(cap > 20.0, "cap only at {cap}");
    }

    #[test]
    fn every_second_glaze_wave_nukes_in_full_game() {
        let mut app = app(GameMode::Full);
        let mut strikes = 0;
        let mut blasts = 0;
        for _ in 0..4 {
            app.world_mut().write_message(NarrativeCue::GlazeWave);
            app.update();
            strikes += app.world_mut().query::<&Bomb>().iter(app.world()).count();
            for _ in 0..200 {
                app.update();
                blasts += app.world().resource::<Messages<DestroyAt>>()
                    .iter_current_update_messages().count();
                assert!(app.world().resource::<Messages<world_3d_art::CaramelImpact>>().is_empty());
            }
        }
        assert_eq!(strikes, 2);
        assert_eq!(blasts, 2);
    }
}
