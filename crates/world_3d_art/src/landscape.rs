//! Mint sponge terraces, a caramel ribbon, and distant iced mountains.
//! Terrain, chocolate paths, buildings and effects all sample the same height field.
use crate::geometry::*;
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use shared_core::config::DEMO_SEED;
use std::f32::consts::{PI, TAU};

pub fn river(z: f32) -> f32 {
    4.1 * (z * 0.074).sin() + 1.55 * (z * 0.134 + 0.35).sin()
}
fn half_width(z: f32) -> f32 {
    3.2 + 0.36 * (z * 0.28).cos()
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub fn path(z: f32, side: f32) -> f32 {
    river(z) + side * (7.35 + 0.55 * (z * 0.26 + side).sin())
}
pub fn ground(x: f32, z: f32) -> f32 {
    let d = (x - river(z)).abs() - half_width(z);
    let shelf = smooth((d + 0.65) / 2.);
    let mound = (0.16 * x + 0.11 * z).sin() + (0.27 * x - 0.08 * z).cos() + 0.72 * (z * 0.31).cos();
    let rough = smooth((d - 12.) / 20.);
    -0.52
        + shelf * (1.48 + 0.11 * mound)
        + rough * (5.8 + 2.4 * mound + 1.45 * (x * 0.37 + z * 0.19).sin())
}
pub fn ground_at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, ground(x, z), z)
}
fn normal(x: f32, z: f32) -> Vec3 {
    let e = 0.18;
    Vec3::new(
        ground(x - e, z) - ground(x + e, z),
        2. * e,
        ground(x, z - e) - ground(x, z + e),
    )
    .normalize()
}

#[derive(Component)]
pub struct Sky;
#[derive(Component)]
pub struct Ripples;

pub fn landscape(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut rng = Dice(DEMO_SEED ^ 0x1144);
    let matte = mats.add(StandardMaterial {
        perceptual_roughness: 0.89,
        ..default()
    });
    let mut terrain = Batch::default();
    let mint = pigment(0x528d91);
    let sun = pigment(0xa6bab0);
    // Extra resolution near the bank gives the ribbon a rounded piped-icing edge.
    terrain.patch(284, 424, |u, v| {
        let z = (v - 0.5) * 224.;
        let x = (u - 0.5) * 142.;
        let d = (x - river(z)).abs() - half_width(z);
        let n = normal(x, z);
        let patch = 0.44
            + 0.23 * (x * 0.55 + z * 0.22).sin()
            + 0.12 * (x * 1.65 - z * 0.54).cos()
            + rng.range(-0.034, 0.034);
        let mut color = mint.lerp(sun, patch) * n.y.powf(0.65);
        color = color.lerp(pigment(0x485b7f), smooth((d - 11.) / 20.) * 0.72);
        let cake = pigment(0x785053).lerp(pigment(0xc68e78), smooth(d * 3.5));
        color = cake
            .lerp(pigment(0xf3c5a8), smooth((d - 0.24) * 3.4))
            .lerp(color, smooth((d - 1.05) * 2.2));
        for side in [-1., 1.] {
            let edge = (x - path(z, side)).abs();
            let crumb = pigment(0xc2998b).lerp(pigment(0xf1cbb1), rng.unit() * 0.64);
            color = color.lerp(crumb, 1. - smooth((edge - 1.08) / 0.6));
        }
        (ground_at(x, z), n, color)
    });
    commands.spawn((
        Name::new("Pistachio sponge"),
        crate::coating::Landscape,
        Mesh3d(meshes.add(terrain.mesh())),
        MeshMaterial3d(matte.clone()),
    ));
    let mut syrup = Batch::default();
    syrup.patch(28, 320, |u, v| {
        let z = (v - 0.5) * 224.;
        let x = river(z) + (u - 0.5) * (half_width(z) + 0.6) * 2.;
        let r = (u * TAU * 3. + z * 0.21).sin();
        let shade = 0.5 + 0.18 * r + 0.28 * (u * PI).sin();
        (
            Vec3::new(x, 0.045 + 0.013 * r, z),
            Vec3::new(0.025 * r, 1., 0.014 * r).normalize(),
            pigment(0x664760).lerp(pigment(0xe49a73), shade),
        )
    });
    commands.spawn((
        Name::new("Salted caramel"),
        crate::coating::Landscape,
        Mesh3d(meshes.add(syrup.mesh())),
        MeshMaterial3d(mats.add(StandardMaterial {
            metallic: 0.05,
            perceptual_roughness: 0.31,
            reflectance: 0.43,
            ..default()
        })),
    ));
    let mut glints = Batch::default();
    for _ in 0..380 {
        let z = rng.range(-93., 93.);
        let x = river(z) + rng.range(-2.65, 2.65);
        glints.sweet(
            Vec3::new(x, 0.073, z),
            Vec3::new(0.023, 0.01, rng.range(0.09, 0.7)),
            Quat::from_rotation_y((river(z + 0.1) - river(z)) * 10.),
            pigment(0xffd1a3),
            6,
        );
    }
    commands.spawn((
        Name::new("Caramel highlights"),
        crate::coating::Landscape,
        Mesh3d(meshes.add(glints.mesh())),
        MeshMaterial3d(matte.clone()),
        NotShadowCaster,
        Ripples,
    ));
    let mut hills = Batch::default();
    // Fluted, partly dipped bonbons. An uneven drip contour keeps the sugar caps distinct.
    let palette = [0x805a78, 0xaa7a89, 0x816f99, 0x536586, 0x606388, 0x9d748e];
    for i in 0..57 {
        let a = TAU * i as f32 / 57.;
        let radius = rng.range(68., 99.);
        let pos = Vec3::new(radius * a.sin(), -6., radius * 1.24 * a.cos());
        // The valley opens into a saddle below the moon. Keep this notch
        // wide enough to frame the crescent throughout the title orbit.
        let gap = smooth((pos.normalize().dot(moon_axis()) - 0.78) / 0.16);
        let high = rng.range(19., 43.) * (1. - 0.56 * gap);
        let wide = rng.range(9., 21.);
        let tint = pigment(rng.pick(&palette));
        let phase = rng.range(0., TAU);
        hills.patch(42, 24, |u, v| {
            let a = u * TAU;
            let (s, c) = a.sin_cos();
            let t = v * 1.5706;
            let (h, r) = t.sin_cos();
            let flute = 1. + 0.035 * (a * 11. + phase).cos();
            let local = Vec3::new(
                c * wide * r.powf(0.78) * flute,
                high * h,
                s * wide * r.powf(0.78) * flute,
            );
            let n = Vec3::new(c * r, h * wide / high, s * r).normalize();
            let cap = 0.73 + 0.065 * (a * 5. + phase).cos() + 0.025 * (a * 13.).sin();
            let base = tint * (0.86 + 0.10 * (a * 11. + phase).cos() + 0.13 * h);
            let ch = base.lerp(pigment(0xdecbd4), smooth((h - cap) * 24.));
            (pos + local, n, ch)
        });
    }
    commands.spawn((
        Name::new("Nougat peaks"),
        crate::coating::Landscape,
        crate::battlefield::CourseBackdrop,
        Mesh3d(meshes.add(hills.mesh())),
        MeshMaterial3d(matte),
        NotShadowCaster,
    ));
    evening(&mut commands, &mut meshes, &mut mats, &mut rng);
}

// The sky, crescent, stars and far ridges travel as one mesh centred on the
// viewer. This also keeps the night sky outside the entire playable map.
pub(super) const VEIL: u32 = 0x867ba1;
const MOON_RADIUS: f32 = 0.046;

fn moon_axis() -> Vec3 {
    Vec3::new(-0.28, 0.182, -1.).normalize()
}

fn sky_color(n: Vec3) -> Vec3 {
    let h = n.y.max(0.);
    let peach = n.dot(Vec3::new(-0.63, 0., -0.78)).max(0.).powi(4);
    let haze = pigment(VEIL).lerp(
        pigment(0xd4a5b1).lerp(pigment(0xffb37e), peach),
        smooth(h / 0.052),
    );
    // A very slight undulation keeps the bands of colour from looking flat.
    let bend = 0.009 * (n.x * 8. + n.z * 5.).sin() * smooth(h * 17.);
    let shade = haze
        .lerp(pigment(0x8477b3), smooth((h + bend - 0.034) / 0.129))
        .lerp(pigment(0x384a96), smooth((h - bend - 0.111) / 0.161))
        .lerp(pigment(0x192b64), smooth((h - 0.236) / 0.24))
        .lerp(pigment(0x111335), smooth((h - 0.42) / 0.58));
    let d2 = n.distance_squared(moon_axis());
    let halo = 0.13 * (-d2 * 60.).exp() + 0.29 * (-d2 * 360.).exp();
    shade + pigment(0xc0d8ff) * halo * smooth(h / 0.13)
}

fn heavens(sky: &mut Batch) {
    let moon = moon_axis();
    let east = moon.cross(Vec3::Y).normalize();
    let up = east.cross(moon);
    // Two circular arcs meet at the tips. The dark side is open to the sky,
    // leaving the same halo visible through the hollow part of the crescent.
    sky.patch(4, 64, |u, v| {
        let phase = 1.81_f32;
        let t = v * 2. - 1.;
        let (so, co) = (phase * t).sin_cos();
        let (si, ci) = ((PI - phase) * t).sin_cos();
        let edge = Vec2::new(-co, so);
        let inner = Vec2::new(-2. * phase.cos() - ci, si);
        let p = edge.lerp(inner, u) * MOON_RADIUS;
        let position = moon + Quat::from_axis_angle(-moon, 0.46) * (east * p.x + up * p.y);
        let light = pigment(0xe0eeff).lerp(pigment(0xffefd9), 1. - v) * (4.1 - u * 1.85);
        (position * 326., -moon, light)
    });

    let mut stars = Dice(0x3a22_c571);
    for i in 0..236 {
        // A few carefully spaced points above the village remain visible
        // from the title. All other stars are distributed over the hemisphere.
        let (az, h) = if i < 15 {
            (-1.03 + i as f32 * 0.082, stars.range(0.139, 0.291))
        } else {
            (stars.range(-PI, PI), stars.range(0.122, 0.995))
        };
        let r = (1. - h * h).sqrt();
        let dir = Vec3::new(az.sin() * r, h, -az.cos() * r);
        if dir.distance_squared(moon) < 0.009 {
            continue;
        }
        let x = dir.cross(Vec3::Y).normalize();
        let y = x.cross(dir);
        let size = stars.range(0.00077, 0.00188);
        let color = pigment(stars.pick(&[0xffebcd, 0xccdefe, 0xf8e8ff])) * stars.range(1.3, 2.9);
        sky.patch(7, 1, |u, v| {
            let (s, c) = (TAU * u).sin_cos();
            let p = dir + (x * c + y * s) * (size * v);
            (p * 329., -dir, color * (1. - 0.55 * v))
        });
    }
}

fn evening(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    rng: &mut Dice,
) {
    let mut sky = Batch::default();
    sky.patch(216, 134, |u, v| {
        let a = u * TAU;
        let (h, r) = ((v - 0.5) * PI).sin_cos();
        let n = Vec3::new(a.cos() * r, h, a.sin() * r);
        (n * 335., -n, sky_color(n))
    });
    // Layered silhouettes behind the iced peaks, fading back into the veil.
    for (layer, (radius, height, hue)) in [(304., 0.084, 0xa282a0), (286., 0.059, 0x866f94)]
        .into_iter()
        .enumerate()
    {
        sky.patch(400, 4, |u, v| {
            let a = TAU * u;
            let b = a + 4.1 * layer as f32;
            let slope = 0.018 * (b * 7.).sin()
                + 0.012 * (b * 18.).sin()
                + 0.007 * (b * 41.).cos()
                + 0.003 * (b * 79.).sin();
            let n = Vec3::new(a.sin(), v * (height + slope), -a.cos()).normalize();
            (n * radius, -n, pigment(VEIL).lerp(pigment(hue), v * v))
        });
    }
    heavens(&mut sky);
    let sky_mat = mats.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Name::new("Crescent over Caramel Valley"),
        Mesh3d(meshes.add(sky.mesh())),
        MeshMaterial3d(sky_mat.clone()),
        Sky,
        NotShadowCaster,
        NotShadowReceiver,
    ));

    // Wind-sheared ribbons of cloud. Leave the band containing the moon open.
    let mut clouds = Batch::default();
    for i in 0..28 {
        let base = i as f32 * 2.40;
        let width = rng.range(0.12, 0.48);
        let h = if i % 3 == 0 {
            rng.range(0.070, 0.093)
        } else {
            rng.range(0.245, 0.53)
        };
        let thick = rng.range(0.006, 0.024);
        let dist = rng.range(173., 227.);
        let shade = sky_color(Vec3::new(0., h, 1.).normalize());
        clouds.patch(36, 4, |u, v| {
            let a = base + width * (u - 0.5);
            let taper = (PI * u).sin().max(0.).powf(0.77);
            let swell = 0.93 + 0.18 * (21. * u).sin() + 0.1 * (45. * u + base).cos();
            let y = h + 0.005 * (u * 7. + base).sin() + v * thick * taper * swell;
            let dir = Vec3::new(a.cos(), y, a.sin()).normalize();
            let rose = pigment(0xf9bba5) * (0.72 - h);
            let tint = (shade * 0.74).lerp(rose, (1. - v).powi(3) * 0.62);
            (dir * dist, -dir, tint)
        });
    }
    commands.spawn((
        Name::new("Drifting dusk clouds"),
        crate::confection::CloudBank,
        Mesh3d(meshes.add(clouds.mesh())),
        MeshMaterial3d(sky_mat),
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn banks_and_paths_clear_the_water() {
        for i in -320..320 {
            let z = i as f32 * 0.29;
            assert!(ground(river(z), z) < 0.);
            for d in [-1., 1.] {
                assert!(ground(path(z, d), z) > 0.5);
            }
        }
    }
}
