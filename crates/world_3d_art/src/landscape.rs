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
    let mint = pigment(0x57bc96);
    let sun = pigment(0xbbde85);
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
        color = color.lerp(pigment(0x32958d), smooth((d - 11.) / 20.) * 0.72);
        let cake = pigment(0x99452c).lerp(pigment(0xefaa62), smooth(d * 3.5));
        color = cake
            .lerp(pigment(0xffedbb), smooth((d - 0.24) * 3.4))
            .lerp(color, smooth((d - 1.05) * 2.2));
        for side in [-1., 1.] {
            let edge = (x - path(z, side)).abs();
            let crumb = pigment(0xf1bb78).lerp(pigment(0xffde95), rng.unit() * 0.64);
            color = color.lerp(crumb, 1. - smooth((edge - 1.08) / 0.6));
        }
        (ground_at(x, z), n, color)
    });
    commands.spawn((
        Name::new("Pistachio sponge"),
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
            pigment(0x99421f).lerp(pigment(0xfc9f39), shade),
        )
    });
    commands.spawn((
        Name::new("Salted caramel"),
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
            pigment(0xffdf89),
            6,
        );
    }
    commands.spawn((
        Name::new("Caramel highlights"),
        Mesh3d(meshes.add(glints.mesh())),
        MeshMaterial3d(matte.clone()),
        NotShadowCaster,
        Ripples,
    ));
    let mut hills = Batch::default();
    // Fluted, partly dipped bonbons. An uneven drip contour keeps the sugar caps distinct.
    let palette = [0xd2838e, 0xe9af7b, 0xc795c4, 0x6ca4ac, 0x808cb0, 0xdd768d];
    for i in 0..57 {
        let a = TAU * i as f32 / 57.;
        let radius = rng.range(68., 99.);
        let pos = Vec3::new(radius * a.sin(), -6., radius * 1.24 * a.cos());
        let high = rng.range(19., 43.);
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
            let ch = base.lerp(pigment(0xffe9d4), smooth((h - cap) * 24.));
            (pos + local, n, ch)
        });
    }
    commands.spawn((
        Name::new("Nougat peaks"),
        crate::battlefield::CourseBackdrop,
        Mesh3d(meshes.add(hills.mesh())),
        MeshMaterial3d(matte),
        NotShadowCaster,
    ));
    let mut sky = Batch::default();
    let sun_direction = Vec3::new(-0.44, 0.31, -1.).normalize();
    sky.patch(160, 82, |u, v| {
        let a = u * TAU;
        let lat = (v - 0.5) * PI;
        let n = Vec3::new(a.cos() * lat.cos(), lat.sin(), a.sin() * lat.cos());
        let top = smooth((n.y + 0.06) / 0.6);
        let shade = pigment(0xffecce)
            .lerp(pigment(0x85e3fb), smooth((n.y + 0.12) * 3.5))
            .lerp(pigment(0x378fe9), top)
            * 1.42;
        let light = n.dot(sun_direction).max(0.);
        let sky_color = shade
            + pigment(0xffca75)
                * (0.24 * light.powi(14) + 1.5 * light.powi(180) + 4.0 * light.powi(990));
        (n * 335., -n, sky_color)
    });
    let sky_mat = mats.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Name::new("Sherbet sky"),
        Mesh3d(meshes.add(sky.mesh())),
        MeshMaterial3d(sky_mat.clone()),
        Sky,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    let mut clouds = Batch::default();
    for i in 0..30 {
        let a = i as f32 * 2.40;
        let radius = rng.range(132., 167.);
        let p = Vec3::new(a.cos() * radius, rng.range(19., 64.), a.sin() * radius);
        let rot = Quat::from_rotation_y(-a - PI * 0.5);
        let scale = rng.range(0.57, 1.5);
        for j in -3..=3i32 {
            let k = j as f32;
            let r = scale * (7. - 1.27 * k.abs()) * rng.range(0.86, 1.21);
            let pos = p + rot * Vec3::new(k * 4.6 * scale, 0.41 * r, 0.);
            clouds.sweet(
                pos,
                Vec3::new(r * 1.42, r, r),
                rot,
                pigment(0xfff5ee) * 2.05,
                14,
            );
        }
    }
    commands.spawn((
        Name::new("Whipped cream clouds"),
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
