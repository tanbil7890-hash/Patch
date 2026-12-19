//! Sour Patch Kids laborers: small sugar-coated gummy kids working the mill.
//! Haulers carry sugar sacks between the windmill door and a cart; stirrers
//! sway at the vats. During the demo's night-shift moment (`SourPatchBeat`)
//! everyone walks over and sits in a circle around a lantern on their break.
//!
//! Positions are around the windmill (`world_3d_art::MILL`), which the demo
//! camera circles during that moment.

use bevy::prelude::*;
use shared_core::{DemoMoment, GameMode};

use crate::GroundHeight;

/// How many kids work the mill.
pub const KID_COUNT: usize = 12;
/// Kid height in metres (village houses are ~4 m across).
pub const KID_HEIGHT: f32 = 0.95;
pub const WALK_SPEED: f32 = 1.6;
/// The five sour colours: red, orange, yellow, green, blue.
pub const COLORS: [(f32, f32, f32); 5] = [
    (0.91, 0.20, 0.23),
    (0.95, 0.55, 0.16),
    (0.96, 0.84, 0.23),
    (0.30, 0.76, 0.29),
    (0.18, 0.50, 0.88),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Hauler,
    Stirrer,
}

#[derive(Component, Debug, Clone)]
pub struct SourKid {
    pub index: usize,
    pub role: Role,
    pub color: usize,
    /// Where this kid works (stirrer spot, or the hauler's two ends).
    pub a: Vec2,
    pub b: Vec2,
    /// Where this kid sits on the night break.
    pub seat: Vec2,
    pub phase: f32,
    /// 0..1 progress along a->b->a for haulers.
    pub trip: f32,
    pub on_break: bool,
    pub sitting: bool,
}

#[derive(Component)]
pub struct KidPart {
    pub kind: PartKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Body,
    LegL,
    LegR,
    ArmL,
    ArmR,
    Sack,
}

/// The break-time lantern.
#[derive(Component)]
pub struct BreakLantern;

fn mill_xz() -> Vec2 {
    Vec2::new(world_3d_art::MILL.x, world_3d_art::MILL.z)
}

// Keep the circle on the level bank between the mill and the bridge.
fn lantern_xz() -> Vec2 {
    mill_xz() + Vec2::new(-2.5, 5.75)
}

/// Work layout for kid `i` (pure, deterministic).
pub fn layout(i: usize) -> (Role, Vec2, Vec2, Vec2) {
    let mill = mill_xz();
    let door = mill + Vec2::new(-1.2, 4.2);
    let cart = mill + Vec2::new(-4.8, 4.8);
    let circle = lantern_xz();
    let seat_angle = i as f32 / KID_COUNT as f32 * std::f32::consts::TAU;
    let seat = circle + Vec2::new(seat_angle.cos(), seat_angle.sin()) * 1.35;
    if i % 3 == 2 {
        let vat = mill + Vec2::new(3.2 + (i as f32 * 0.7) % 2.0, 3.0 + (i as f32 * 1.3) % 1.5);
        (Role::Stirrer, vat, vat, seat)
    } else {
        let lane = (i as f32 - 5.0) * 0.35;
        (
            Role::Hauler,
            door + Vec2::new(lane, 0.0),
            cart + Vec2::new(lane * 0.6, lane * 0.3),
            seat,
        )
    }
}

/// Position along a there-and-back trip (trip 0..1), and whether the sack is carried.
pub fn trip_pos(a: Vec2, b: Vec2, trip: f32) -> (Vec2, bool) {
    let t = trip.rem_euclid(1.0);
    if t < 0.5 {
        (a.lerp(b, t * 2.0), true) // door -> cart with a full sack
    } else {
        (b.lerp(a, (t - 0.5) * 2.0), false)
    }
}

/// Shared meshes and materials for every kid.
struct KidLook {
    body: Handle<Mesh>,
    leg: Handle<Mesh>,
    arm: Handle<Mesh>,
    sack_mesh: Handle<Mesh>,
    /// One sugar material per entry in [`COLORS`].
    mats: Vec<Handle<StandardMaterial>>,
    sack_mat: Handle<StandardMaterial>,
}

fn spawn_kids(
    mut commands: Commands,
    ground: Option<Res<GroundHeight>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let g = |p: Vec2| ground.as_deref().map(|g| g.at(p.x, p.y)).unwrap_or(0.0);
    let mut look: Option<KidLook> = None;
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let sugar = |m: &mut Assets<StandardMaterial>, (r, gr, b): (f32, f32, f32)| {
            m.add(StandardMaterial {
                base_color: Color::srgb(r, gr, b),
                // Sanded sugar: very rough, a touch of sheen.
                perceptual_roughness: 0.92,
                reflectance: 0.35,
                ..default()
            })
        };
        let mats = COLORS.iter().map(|c| sugar(&mut materials, *c)).collect();
        let sack = materials.add(StandardMaterial {
            base_color: Color::srgb(0.97, 0.95, 0.9),
            perceptual_roughness: 1.0,
            ..default()
        });
        look = Some(KidLook {
            body: meshes.add(Capsule3d::new(0.19, 0.34)),
            leg: meshes.add(Capsule3d::new(0.06, 0.2)),
            arm: meshes.add(Capsule3d::new(0.05, 0.2)),
            sack_mesh: meshes.add(Cuboid::new(0.34, 0.28, 0.24)),
            mats,
            sack_mat: sack,
        });
        // Lantern for the night break.
        let circle = lantern_xz();
        commands.spawn((
            BreakLantern,
            Mesh3d(meshes.add(Sphere::new(0.16))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.85, 0.5),
                emissive: LinearRgba::rgb(6.0, 3.6, 1.2),
                ..default()
            })),
            Transform::from_xyz(circle.x, g(circle) + 0.25, circle.y),
            PointLight {
                intensity: 25_000.0,
                range: 9.0,
                color: Color::srgb(1.0, 0.8, 0.5),
                ..default()
            },
            Visibility::Hidden,
        ));
    }
    for i in 0..KID_COUNT {
        let (role, a, b, seat) = layout(i);
        let color = (i * 2 + i / 5) % COLORS.len();
        let start = a;
        let mut kid = commands.spawn((
            world_3d_art::Shelter,
            SourKid {
                index: i,
                role,
                color,
                a,
                b,
                seat,
                phase: i as f32 * 0.73,
                trip: (i as f32 * 0.37) % 1.0,
                on_break: false,
                sitting: false,
            },
            Transform::from_xyz(start.x, g(start), start.y),
            Visibility::default(),
        ));
        if let Some(KidLook {
            body,
            leg,
            arm,
            sack_mesh,
            mats,
            sack_mat,
        }) = look.as_ref()
        {
            let mat = mats[color].clone();
            kid.with_children(|p| {
                let s = KID_HEIGHT / 0.95;
                p.spawn((
                    KidPart {
                        kind: PartKind::Body,
                    },
                    Mesh3d(body.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.0, 0.58 * s, 0.0),
                ));
                p.spawn((
                    KidPart {
                        kind: PartKind::LegL,
                    },
                    Mesh3d(leg.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(-0.09, 0.16 * s, 0.0),
                ));
                p.spawn((
                    KidPart {
                        kind: PartKind::LegR,
                    },
                    Mesh3d(leg.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.09, 0.16 * s, 0.0),
                ));
                p.spawn((
                    KidPart {
                        kind: PartKind::ArmL,
                    },
                    Mesh3d(arm.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(-0.24, 0.62 * s, 0.0)
                        .with_rotation(Quat::from_rotation_z(0.5)),
                ));
                p.spawn((
                    KidPart {
                        kind: PartKind::ArmR,
                    },
                    Mesh3d(arm.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.24, 0.62 * s, 0.0)
                        .with_rotation(Quat::from_rotation_z(-0.5)),
                ));
                p.spawn((
                    KidPart {
                        kind: PartKind::Sack,
                    },
                    Mesh3d(sack_mesh.clone()),
                    MeshMaterial3d(sack_mat.clone()),
                    Transform::from_xyz(0.0, 1.0 * s, 0.0),
                    Visibility::Hidden,
                ));
            });
        }
    }
}

fn work(
    time: Res<Time>,
    mode: Option<Res<GameMode>>,
    moment: Option<Res<DemoMoment>>,
    ground: Option<Res<GroundHeight>>,
    mut kids: Query<(&mut SourKid, &mut Transform, Option<&Children>)>,
    mut parts: Query<(&KidPart, &mut Transform, Option<&mut Visibility>), Without<SourKid>>,
    mut lantern: Query<&mut Visibility, (With<BreakLantern>, Without<KidPart>)>,
) {
    let dt = time.delta_secs().min(1.0 / 20.0);
    let night = mode.as_deref() == Some(&GameMode::Demo)
        && moment.as_deref() == Some(&DemoMoment::SourPatchBeat);
    for mut v in &mut lantern {
        *v = if night {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (mut kid, mut tf, children) in &mut kids {
        kid.phase += dt;
        kid.on_break = night;
        let here = Vec2::new(tf.translation.x, tf.translation.z);
        let (goal, carrying, walking) = if kid.on_break {
            let d = kid.seat - here;
            if d.length() > 0.05 {
                (here + d.clamp_length_max(WALK_SPEED * dt), false, true)
            } else {
                (kid.seat, false, false)
            }
        } else if kid.role == Role::Hauler {
            let len = kid.a.distance(kid.b).max(0.5) * 2.0;
            kid.trip = (kid.trip + WALK_SPEED * dt / len) % 1.0;
            let (p, c) = trip_pos(kid.a, kid.b, kid.trip);
            // Ease back onto the route after a break.
            let d = p - here;
            let next = if d.length() > 0.6 {
                here + d.clamp_length_max(WALK_SPEED * dt)
            } else {
                p
            };
            (next, c, true)
        } else {
            let d = kid.a - here;
            (
                here + d.clamp_length_max(WALK_SPEED * dt),
                false,
                d.length() > 0.05,
            )
        };
        kid.sitting = kid.on_break && !walking;
        let facing = if kid.sitting {
            lantern_xz() - kid.seat
        } else {
            goal - here
        };
        let gy = ground
            .as_deref()
            .map(|g| g.at(goal.x, goal.y))
            .unwrap_or(0.0);
        let bob = if walking {
            (kid.phase * 9.0).sin().abs() * 0.05
        } else {
            0.0
        };
        let sit_drop = if kid.sitting { -0.18 } else { 0.0 };
        tf.translation = Vec3::new(goal.x, gy + bob + sit_drop, goal.y);
        if facing.length_squared() > 1e-4 {
            tf.rotation = Quat::from_rotation_y(f32::atan2(facing.x, facing.y));
        }
        let swing = if walking {
            (kid.phase * 9.0).sin() * 0.6
        } else {
            0.0
        };
        let stir = if kid.role == Role::Stirrer && !kid.on_break {
            (kid.phase * 2.4).sin() * 0.7
        } else {
            0.0
        };
        let breathe = if kid.sitting {
            (kid.phase * 1.4 + kid.index as f32).sin() * 0.03
        } else {
            0.0
        };
        for child in children.into_iter().flat_map(|c| c.iter()) {
            let Ok((part, mut ptf, vis)) = parts.get_mut(child) else {
                continue;
            };
            match part.kind {
                PartKind::LegL => {
                    ptf.rotation = Quat::from_rotation_x(if kid.sitting { -1.4 } else { swing })
                }
                PartKind::LegR => {
                    ptf.rotation = Quat::from_rotation_x(if kid.sitting { -1.4 } else { -swing })
                }
                PartKind::ArmL => {
                    ptf.rotation = if carrying {
                        Quat::from_rotation_z(2.7)
                    } else {
                        Quat::from_rotation_z(0.5) * Quat::from_rotation_x(-swing + stir)
                    }
                }
                PartKind::ArmR => {
                    ptf.rotation = if carrying {
                        Quat::from_rotation_z(-2.7)
                    } else {
                        Quat::from_rotation_z(-0.5) * Quat::from_rotation_x(swing + stir)
                    }
                }
                PartKind::Body => ptf.scale = Vec3::new(1.0, 1.0 + breathe, 1.0),
                PartKind::Sack => {
                    if let Some(mut v) = vis {
                        *v = if carrying {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        };
                    }
                }
            }
        }
    }
}

pub struct LaborersPlugin;

impl Plugin for LaborersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_kids)
            .add_systems(Update, work);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn trip_goes_out_full_and_back_empty() {
        let (a, b) = (Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert_eq!(trip_pos(a, b, 0.0), (a, true));
        assert!((trip_pos(a, b, 0.5).0 - b).length() < 1e-4);
        assert!(!trip_pos(a, b, 0.75).1);
        assert!((trip_pos(a, b, 0.75).0 - Vec2::new(5.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn lantern_and_work_paths_stay_out_of_the_river_and_bridge() {
        for i in 0..KID_COUNT {
            let (_, a, b, seat) = layout(i);
            assert!(seat.y < 2.0, "seat {i} intersects the bridge");
            for (start, end) in [(a, b), (a, seat), (b, seat)] {
                for step in 0..=12 {
                    let p = start.lerp(end, step as f32 / 12.);
                    assert!(
                        world_3d_art::ground(p.x, p.y) > 0.25,
                        "worker {i} in water at {p:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn layout_has_haulers_and_stirrers_with_distinct_seats() {
        let roles: Vec<_> = (0..KID_COUNT).map(|i| layout(i).0).collect();
        assert!(roles.contains(&Role::Hauler) && roles.contains(&Role::Stirrer));
        for i in 0..KID_COUNT {
            for j in (i + 1)..KID_COUNT {
                assert!(layout(i).3.distance(layout(j).3) > 0.5);
            }
        }
    }

    fn app(moment: DemoMoment) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Demo)
            .insert_resource(moment)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                1.0 / 60.0,
            )))
            .add_plugins(crate::PhysicsDestructionPlugin);
        app
    }

    #[test]
    fn kids_work_on_the_ground_then_sit_on_night_break() {
        let mut app = app(DemoMoment::FlightReveal);
        for _ in 0..300 {
            app.update();
        }
        let ground = world_3d_art::ground;
        let kids: Vec<(SourKid, Transform)> = app
            .world_mut()
            .query::<(&SourKid, &Transform)>()
            .iter(app.world())
            .map(|(k, t)| (k.clone(), *t))
            .collect();
        assert_eq!(kids.len(), KID_COUNT);
        for (_, t) in &kids {
            let g = ground(t.translation.x, t.translation.z);
            assert!(
                (t.translation.y - g).abs() < 0.1,
                "kid floating/sunk: {} vs {g}",
                t.translation.y
            );
        }
        app.world_mut().insert_resource(DemoMoment::SourPatchBeat);
        for _ in 0..(60 * 15) {
            app.update();
        }
        let sitting = app
            .world_mut()
            .query::<&SourKid>()
            .iter(app.world())
            .filter(|k| k.sitting)
            .count();
        assert_eq!(sitting, KID_COUNT, "everyone should be on break");
        app.world_mut().insert_resource(DemoMoment::MarketCrash);
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(
            app.world_mut()
                .query::<&SourKid>()
                .iter(app.world())
                .filter(|k| k.sitting)
                .count(),
            0
        );
    }
}
