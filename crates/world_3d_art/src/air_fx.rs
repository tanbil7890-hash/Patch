//! Presentation only. All movement follows Skirmish time, including pauses.
use crate::{
    air::AirBattle,
    flight::Presentation,
    geometry::{pigment, Batch},
    skirmish::{BURST_LIFE, MAX_SHOTS},
    village::model,
    WorldUpdate,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};

const PILOTS: usize = 8;
const LINKS: usize = 5;
const FLAKES: usize = 19;
const BERRY: u32 = 0xf86489;
const MINT: u32 = 0x77e6dc;
const GOLD: u32 = 0xf9c979;
const ICING: u32 = 0xfff2d6;
const ALLY_SCALE: f32 = 1.45;

pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(Update, render.after(WorldUpdate));
}

#[derive(Component, Clone, Copy)]
enum Part {
    Aircraft(usize),
    Propeller(usize),
    Ribbon(usize, usize),
    Streak(usize),
    Flash(usize),
    Sprinkle(usize, usize),
}

#[derive(Resource)]
struct Streaks([Handle<Mesh>; 2]);

// Candy lacquer, wafer trim, swept tips and twin jelly engines. All six
// Glaze planes instance the same extra mesh over the original saucer.
fn fins() -> Mesh {
    let mut batch = Batch::default();
    for side in [-1., 1.] {
        batch.patch(26, 10, |u, v| {
            let (s, c) = (v * TAU * side).sin_cos();
            let thickness = 0.15 * (1. - 0.78 * u);
            let chord = 1.28 - 1.03 * u;
            let tip = u * u * u;
            let pos = Vec3::new(
                side * (0.83 + 2.72 * u),
                -0.30 + 0.16 * u + 0.38 * tip + c * thickness,
                0.05 + 1.33 * u + s * chord,
            );
            let normal =
                Vec3::new(-side * c * (0.06 + 0.42 * u * u), c, s * thickness / chord).normalize();
            let color = if s < -0.90 {
                GOLD
            } else if (0.68..0.76).contains(&u) || (0.82..0.88).contains(&u) {
                ICING
            } else if u > 0.9 || c < -0.1 {
                0x921345
            } else {
                BERRY
            };
            (pos, normal, pigment(color))
        });
        let x = side * 1.56;
        batch.sweet(
            Vec3::new(x, -0.18, 0.8),
            Vec3::new(0.37, 0.37, 1.05),
            Quat::IDENTITY,
            pigment(0x7d2542),
            12,
        );
        batch.sweet(
            Vec3::new(x + 0.2 * side, 0.39, 1.23),
            Vec3::new(0.12, 0.93, 0.53),
            Quat::from_rotation_z(-side * 0.4) * Quat::from_rotation_x(0.46),
            pigment(BERRY),
            10,
        );
        for (z, r, color) in [
            (1.48, 0.34, GOLD),
            (1.67, 0.288, 0x562139),
            (1.85, 0.218, ICING),
        ] {
            batch.candy(Vec3::new(x, -0.18, z), Vec3::new(r, r, 0.18), color);
        }
        batch.candy(
            Vec3::new(side * 3.50, 0.23, 1.38),
            Vec3::new(0.13, 0.14, 0.39),
            GOLD,
        );
    }
    batch.mesh()
}

// A single instanced tracer mesh per flavor. +Y points in the direction
// of flight and the brightest bead sits on the simulated contact point.
fn streak(hex: u32) -> Mesh {
    let mut b = Batch::default();
    let tint = pigment(hex);
    b.patch(8, 7, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let radius = 0.028 + 0.131 * v;
        let p = Vec3::new(c * radius, v - 1., s * radius);
        (p, Vec3::new(c, 0., s), tint * (0.52 + v * 1.95))
    });
    b.sweet(
        Vec3::ZERO,
        Vec3::new(0.235, 0.052, 0.235),
        Quat::IDENTITY,
        tint * 3. + pigment(ICING) * 1.2,
        8,
    );
    b.mesh()
}

fn prepare(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let wings = meshes.add(fins());
    let lacquer = mats.add(StandardMaterial {
        perceptual_roughness: 0.33,
        metallic: 0.07,
        cull_mode: None,
        ..default()
    });
    let luminous = mats.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    for i in 0..PILOTS {
        let ally = i >= 6;
        commands
            .spawn((
                Part::Aircraft(i),
                Name::new(if ally {
                    "Berry escort"
                } else {
                    "Glaze interceptor"
                }),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .with_children(|aircraft| {
                if ally {
                    aircraft.spawn((
                        model(&assets, "glider"),
                        Transform::default(),
                        NotShadowCaster,
                    ));
                    aircraft.spawn((
                        Part::Propeller(i),
                        model(&assets, "propeller"),
                        Transform::from_xyz(0., 0., -1.25),
                        Visibility::Inherited,
                        NotShadowCaster,
                    ));
                } else {
                    aircraft.spawn((
                        model(&assets, "glaze"),
                        Transform::from_rotation(Quat::from_rotation_y(PI)),
                        NotShadowCaster,
                    ));
                    aircraft.spawn((
                        Mesh3d(wings.clone()),
                        MeshMaterial3d(lacquer.clone()),
                        NotShadowCaster,
                    ));
                }
            });
    }

    let streaks = [meshes.add(streak(BERRY)), meshes.add(streak(MINT))];
    let thread = meshes.add(Cylinder::new(1., 1.).mesh().resolution(6));
    let bead = meshes.add(Sphere::new(1.).mesh().uv(8, 5));
    let colors = [BERRY, MINT, GOLD, ICING, 0xfa6ec2, 0x7e51ed].map(|hex| {
        let c = pigment(hex) * 1.6;
        mats.add(StandardMaterial {
            unlit: true,
            base_color: Color::linear_rgb(c.x, c.y, c.z),
            ..default()
        })
    });
    let mut spawn = |part, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>| {
        commands.spawn((
            part,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    };
    for i in 0..MAX_SHOTS {
        spawn(Part::Streak(i), &streaks[0], &luminous);
    }
    for i in 0..PILOTS {
        for tip in 0..2 {
            for link in 0..LINKS {
                spawn(
                    Part::Ribbon(2 * i + tip, link),
                    &thread,
                    &colors[usize::from(i >= 6)],
                );
            }
        }
        // No pilot can pop more than once. Eight simultaneous showers suffice.
        spawn(Part::Flash(i), &bead, &colors[3]);
        for j in 0..FLAKES {
            spawn(Part::Sprinkle(i, j), &bead, &colors[j % colors.len()]);
        }
    }
    commands.insert_resource(Streaks(streaks));
}

#[derive(Default)]
struct Trails {
    tip: [[Vec3; LINKS + 1]; PILOTS * 2],
    visible: bool,
    last: f32,
}

impl Trails {
    fn sample(&mut self, battle: &AirBattle) {
        let now = battle.fight.elapsed;
        let dt = now - self.last;
        let reset = !self.visible || !(0.0..=0.25).contains(&dt);
        let blend = 1. - (-16. * dt.max(0.)).exp();
        for (i, p) in battle.fight.pilots.iter().enumerate() {
            for (j, side) in [-1., 1.].into_iter().enumerate() {
                let trail = &mut self.tip[2 * i + j];
                let wing = if p.ally {
                    Vec3::new(side * 1.74, 0.55, -0.17) * ALLY_SCALE
                } else {
                    Vec3::new(side * 3.50, 0.23, 1.55)
                };
                let tip = p.pose.transform_point(wing);
                if reset || trail[0].distance_squared(tip) > 20. * 20. {
                    trail.fill(tip);
                } else {
                    for k in (1..=LINKS).rev() {
                        trail[k] = trail[k].lerp(trail[k - 1], blend);
                    }
                    trail[0] = tip;
                }
            }
        }
        self.last = now;
        self.visible = true;
    }
}

fn sprinkle(center: Vec3, q: f32, j: usize) -> Transform {
    let seed = j as f32;
    let angle = seed * 2.39996;
    let y = (seed + 0.5) * 2. / FLAKES as f32 - 1.;
    let radius = (1. - y * y).sqrt();
    let direction = Vec3::new(radius * angle.cos(), y, radius * angle.sin());
    let reach = 4.4 + 0.85 * (j % 4) as f32;
    let p = center + direction * (0.7 + reach * q * (2. - q)) + Vec3::Y * (2.1 * q - 3.6 * q * q);
    Transform::from_translation(p)
        .with_rotation(Quat::from_euler(
            EulerRot::ZYX,
            angle + q * 8.,
            q * 4.,
            seed,
        ))
        .with_scale(Vec3::new(0.20, 0.64, 0.20) * (1. - q * q).max(0.001))
}

fn ribbon(points: &[Vec3; LINKS + 1], k: usize) -> Option<Transform> {
    let (a, b) = (points[k], points[k + 1]);
    let delta = b - a;
    let length = delta.length();
    if length < 0.015 {
        return None;
    }
    let width = 0.061 * (1. - k as f32 / LINKS as f32);
    Some(
        Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, delta / length))
            .with_scale(Vec3::new(width, length + width, width)),
    )
}

fn render(
    battle: Res<AirBattle>,
    view: Res<Presentation>,
    streaks: Res<Streaks>,
    mut trails: Local<Trails>,
    mut objects: Query<(&Part, &mut Transform, &mut Visibility, Option<&mut Mesh3d>)>,
) {
    if !battle.visible || battle.atlas.is_some() {
        if trails.visible {
            for (_, _, mut visibility, _) in &mut objects {
                if *visibility != Visibility::Hidden {
                    *visibility = Visibility::Hidden;
                }
            }
            trails.visible = false;
        }
        return;
    }
    trails.sample(&battle);
    let flight = &battle.fight;
    let live = |i: usize| flight.pilots.get(i).filter(|p| p.hp > 0.);
    let muzzle = view.plane.transform_point(Vec3::new(0., -0.29, -0.6));
    for (part, mut pose, mut visibility, mesh) in &mut objects {
        let next = match *part {
            Part::Aircraft(i) => live(i).map(|p| {
                let scale = if p.ally { ALLY_SCALE } else { 1. };
                p.pose.with_scale(Vec3::splat(scale))
            }),
            Part::Propeller(i) => live(i).map(|_| {
                Transform::from_xyz(0., 0., -1.25)
                    .with_rotation(Quat::from_rotation_z(flight.elapsed * 54. + i as f32))
            }),
            Part::Ribbon(tip, k) => live(tip / 2).and_then(|_| ribbon(&trails.tip[tip], k)),
            Part::Streak(i) => flight.shots.get(i).map(|s| {
                if let Some(mut mesh) = mesh {
                    let wanted = &streaks.0[usize::from(s.ally)];
                    if mesh.0 != *wanted {
                        mesh.0 = wanted.clone();
                    }
                }
                let axis = s.velocity.normalize_or(Vec3::Y);
                let length = if s.ally {
                    // Avoid painting the tail through the courier at launch.
                    6.8_f32.min(muzzle.distance(s.pos).max(0.45))
                } else {
                    5.2
                };
                let width = if s.ally { 0.9 } else { 1.3 };
                Transform::from_translation(s.pos)
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, axis))
                    .with_scale(Vec3::new(width, length, width))
            }),
            Part::Flash(i) => flight.bursts.get(i).filter(|b| b.age < 0.21).map(|b| {
                let q = b.age / 0.21;
                Transform::from_translation(b.pos)
                    .with_scale(Vec3::splat(0.04 + 2.5 * (1. - q * q)))
            }),
            Part::Sprinkle(i, j) => flight
                .bursts
                .get(i)
                .map(|b| sprinkle(b.pos, (b.age / BURST_LIFE).clamp(0., 1.), j)),
        };
        let show = if let Some(next) = next {
            if *pose != next {
                *pose = next;
            }
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != show {
            *visibility = show;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbons_follow_the_two_world_points_even_in_a_climb() {
        let mut points = [Vec3::ZERO; LINKS + 1];
        assert!(ribbon(&points, 0).is_none());
        points[1] = Vec3::new(-1., 5., 2.);
        let segment = ribbon(&points, 0).unwrap();
        assert!(segment.translation.distance(points[1] * 0.5) < 0.0001);
        assert!((segment.rotation * Vec3::Y).dot(points[1].normalize()) > 0.999);
        assert!(segment.scale.y >= points[1].length());
    }

    #[test]
    fn confetti_disperse_and_shrink() {
        for i in 0..FLAKES {
            let start = sprinkle(Vec3::ZERO, 0., i);
            let end = sprinkle(Vec3::ZERO, 1., i);
            assert!(end.translation.length() > start.translation.length());
            assert!(end.scale.length() < start.scale.length() * 0.01);
        }
    }
}
