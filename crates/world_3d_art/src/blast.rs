//! Flight-only blast. Scripted raids keep the molasses front and story camera.
use crate::{
    geometry::{pigment, rgb, Batch, Dice},
    Bomber, Flight, Page,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, draw.after(crate::WorldUpdate));
}

#[derive(Component, Clone, Copy)]
enum Part {
    Casing,
    Core,
    Halo,
    Base,
    Pillar,
    Collar,
    Cap,
    Rim,
    Front,
    Wall,
    Sparks,
}
#[derive(Component)]
struct Pulse;

fn casing() -> Mesh {
    let mut b = Batch::default();
    b.sweet(
        Vec3::ZERO,
        Vec3::new(0.275, 0.275, 0.98),
        Quat::IDENTITY,
        pigment(0x485159),
        24,
    );
    for i in 0..4 {
        let q = Quat::from_rotation_z(TAU * i as f32 / 4. + 0.785);
        b.box_at(
            q * Vec3::new(0., 0.216, 0.67),
            Vec3::new(0.035, 0.42, 0.47),
            q,
            0x323640,
        );
    }
    for (z, r, c) in [
        (0.74, 0.375, 0x797873),
        (-0.52, 0.24, 0xd3ae64),
        (0.13, 0.28, 0x222834),
    ] {
        b.sweet(
            Vec3::Z * z,
            Vec3::new(r, r, 0.045),
            Quat::IDENTITY,
            pigment(c),
            24,
        );
    }
    b.mesh()
}

fn shell(rng: &mut Dice, part: Part) -> Mesh {
    let mut b = Batch::default();
    let palette = [0x514650, 0x857168, 0xbfa188, 0xe2c4a6];
    let count = match part {
        Part::Front => 144,
        Part::Wall => 96,
        Part::Sparks => 175,
        _ => 88,
    };
    for i in 0..count {
        let t = i as f32 / count as f32;
        let a = TAU * t;
        let (s, c) = a.sin_cos();
        let dir = Vec3::new(c, 0., s);
        let size = rng.range(0.74, 1.24);
        let (p, scale, color) = match part {
            Part::Front => (dir, Vec3::new(0.033, 0.022, 0.033), 0xffdda3),
            Part::Wall => (
                dir * rng.range(0.89, 1.),
                Vec3::new(0.072, 0.145, 0.072) * size,
                rng.pick(&palette),
            ),
            Part::Sparks => (
                dir * rng.range(0.18, 1.) + Vec3::Y * rng.range(0.1, 1.),
                Vec3::new(0.003, 0.018, 0.003) * size,
                0xffb360,
            ),
            Part::Pillar => {
                let w = 0.12 + 0.23 * (2. * t - 1.).abs().powi(3);
                let offset = Vec3::new((a * 9.).cos(), 0., (a * 9.).sin());
                (
                    offset * (w * 0.74) + Vec3::Y * t,
                    Vec3::new(w, 0.105, w) * size,
                    rng.pick(&palette),
                )
            }
            Part::Rim | Part::Collar | Part::Base => {
                let p = dir * rng.range(0.72, 0.92) + Vec3::Y * rng.range(-0.06, 0.06);
                (p, Vec3::new(0.225, 0.19, 0.225) * size, rng.pick(&palette))
            }
            _ => {
                let (s, c) = (a * 6.8).sin_cos();
                let r = t.sqrt() * 0.86;
                let y = (1. - r * r).sqrt();
                let pos = Vec3::new(c * r, y * 0.58 - 0.135, s * r);
                let color = if t < 0.30 {
                    rng.pick(&[0xffedd2, 0xddbb9a, 0xc8b29e])
                } else {
                    rng.pick(&palette)
                };
                (pos, Vec3::splat(0.24 * size), color)
            }
        };
        if matches!(part, Part::Sparks | Part::Front) {
            b.sweet(p, scale, Quat::IDENTITY, pigment(color), 7);
        } else {
            // Correlated lobes break up the silhouette without changing
            // the topology every frame. Each has a cool self-shadow.
            let phase = i as f32 * 5.13;
            let base = pigment(color);
            b.patch(18, 10, |u, v| {
                let (s, c) = (TAU * u).sin_cos();
                let (y, r) = ((v - 0.5) * std::f32::consts::PI).sin_cos();
                let n = Vec3::new(r * c, y, r * s);
                let turbulence = (5. * n.x + 3.3 * n.y + phase).sin() * (6.5 * n.z - 3. * y).cos()
                    + 0.55 * (11. * n.y + phase).sin() * (9. * n.z - 6. * n.x).sin();
                let q = p + scale * n * (1. + 0.155 * turbulence);
                (q, n, base * (0.75 + 0.32 * y + 0.18 * turbulence))
            });
        }
    }
    b.mesh()
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut rng = Dice(0x75312);
    use Part::*;
    for part in [
        Casing, Core, Halo, Base, Pillar, Collar, Cap, Rim, Front, Wall, Sparks,
    ] {
        let mesh = match part {
            Casing => casing(),
            Core | Halo => Sphere::new(1.).mesh().uv(32, 20),
            other => shell(&mut rng, other),
        };
        let mat = StandardMaterial {
            alpha_mode: if matches!(part, Casing | Pillar | Cap | Rim) {
                AlphaMode::Opaque
            } else {
                AlphaMode::Blend
            },
            unlit: matches!(part, Core | Halo | Sparks | Front),
            metallic: if matches!(part, Casing) { 0.54 } else { 0. },
            cull_mode: None,
            ..default()
        };
        commands.spawn((
            part,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mats.add(mat)),
            NotShadowCaster,
            Visibility::Hidden,
        ));
    }
    commands.spawn((
        Pulse,
        Node {
            position_type: PositionType::Absolute,
            width: vw(100.),
            height: vh(100.),
            ..default()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(8),
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[allow(clippy::type_complexity)]
fn draw(
    b: Res<Bomber>,
    f: Res<Flight>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut shapes: Query<
        (
            &Part,
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Without<Pulse>,
    >,
    mut flash: Query<(&mut Visibility, &mut BackgroundColor), With<Pulse>>,
    mut live: Local<bool>,
) {
    let active = b.visible
        && !b.scripted
        && (b.drop_position.is_some() || (b.impact.is_some() && b.age < 22.));
    if !active && !*live {
        return;
    }
    *live = active;
    let t = b.age;
    let fade = 1. - smooth((t - 11.) / 11.);
    let k = if b.wide { 1. } else { 0.54 };
    let lit = active && b.impact.is_some() && f.page == Page::Flying;
    for (mut v, mut color) in &mut flash {
        // One warm pulse. No repeated flashes or strobing.
        let amount = if lit {
            0.94 * (1. - smooth((t - 0.085) / 0.53)) + 0.19 * (1. - smooth(t / 1.54))
        } else {
            0.
        };
        *v = if amount > 0.001 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        color.0 = Color::srgba(1., 0.954, 0.835, amount.min(0.978));
    }
    use Part::*;
    for (part, mut tf, mut vis, handle) in &mut shapes {
        *vis = Visibility::Hidden;
        if !active {
            continue;
        }
        if matches!(part, Casing) {
            if let Some(pos) = b.drop_position {
                *tf = Transform::from_translation(pos)
                    .looking_to(b.travel(), Vec3::Y)
                    .with_scale(Vec3::splat(k * 1.3));
                *vis = Visibility::Inherited;
            }
            continue;
        }
        let Some(at) = b.impact else { continue };
        let point = Vec3::new(at.x, 0.06, at.z);
        let heat = (-t * 0.83).exp();
        let rise = 1. - (-0.69 * t).exp();
        let top = k * (4. + 39. * rise + 1.47 * t);
        let w = k * (4. + 20. * (1. - (-t).exp()) + 0.95 * t);
        let ring = b.radius;
        let shock = 1. - smooth((t - 1.35) / 1.65);
        let (height, scale, alpha, hot) = match part {
            Core => (
                k * (2.5 + t * 3.),
                Vec3::splat(k * (3. + 20. * (1. - (-t * 2.8).exp()))),
                1. - smooth((t - 0.21) / 1.7),
                heat * 6.,
            ),
            Halo => (
                k * 3.,
                Vec3::splat(k * (6. + 35. * (1. - (-t * 2.3).exp()))),
                0.35 * (1. - smooth(t / 1.77)),
                heat * 2.8,
            ),
            Base => (
                k * 0.3,
                Vec3::new(w * 1.7, k * 23., w * 1.7),
                0.76 * (1. - smooth(t / 7.)),
                heat * 0.22,
            ),
            Pillar => (0., Vec3::new(w, top, w), fade, heat * 0.75),
            Cap => (top, Vec3::new(w, w * 0.91, w), fade, heat * 0.69),
            Rim => (top, Vec3::new(w, w * 1.14, w), fade, heat * 0.95),
            Collar => (
                top * 0.66,
                Vec3::new(w * 0.72, w * 0.34, w * 0.72),
                0.79 * fade,
                heat * 0.4,
            ),
            Front => (k * 0.2, Vec3::new(ring, k * 39., ring), shock, 2.8 * shock),
            Wall => (
                0.,
                Vec3::new(ring * 0.94, k * 39., ring * 0.94),
                0.68 * shock,
                heat * 0.75,
            ),
            Sparks => (
                0.,
                Vec3::new(w * 2., k * (3. + 32. * (t * 1.25).sin().max(0.)), w * 2.),
                1. - smooth((t - 0.78) / 1.35),
                2.1,
            ),
            Casing => unreachable!(),
        };
        if alpha < 0.002 || scale.x < 0.01 {
            continue;
        }
        *vis = Visibility::Inherited;
        *tf = Transform::from_translation(point + Vec3::Y * height)
            .with_rotation(Quat::from_rotation_y(if matches!(part, Rim | Pillar) {
                t * 0.15
            } else {
                -t * 0.045
            }))
            .with_scale(scale);
        if let Some(mut mat) = mats.get_mut(handle) {
            if matches!(part, Pillar | Cap | Rim) {
                // Keep Z writes on through the reveal so the underside
                // cannot show through the front of a billow.
                mat.alpha_mode = if alpha >= 0.995 {
                    AlphaMode::Opaque
                } else {
                    AlphaMode::Blend
                };
            }
            mat.base_color = if matches!(part, Core | Halo) {
                rgb(0xffb246)
            } else {
                Color::WHITE
            }
            .with_alpha(alpha);
            mat.emissive = LinearRgba::rgb(hot, hot * 0.32, hot * 0.059);
        }
    }
}
