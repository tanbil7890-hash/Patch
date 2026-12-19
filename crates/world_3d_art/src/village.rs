//! The scenery is composed in metres. +Z is the storefront side of every building.
use super::{geometry::*, landscape::*};
use bevy::prelude::*;
use shared_core::config::DEMO_SEED;
use std::f32::consts::{PI, TAU};

pub fn model(server: &AssetServer, name: &str) -> WorldAssetRoot {
    WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(format!("valley/{name}.glb"))))
}
#[derive(Component)]
pub struct Rotor(pub Quat);
#[derive(Component)]
pub struct Balloon {
    pub base: Vec3,
    pub phase: f32,
}
#[derive(Component)]
pub struct Fragment(pub usize);
pub const HOUSE: Vec3 = Vec3::new(-9.4, 1.03, -7.0);
pub const HOUSE_YAW: f32 = 0.56;
pub const MILL: Vec3 = Vec3::new(10.9, 1.17, -5.5);
pub const MILL_YAW: f32 = -0.48;

pub fn village(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut dice = Dice(DEMO_SEED ^ 0x3414);
    let mut bakery = Batch::default();
    let mut candy = Batch::default();
    let mut trim = Batch::default();
    let mut house_sites = vec![HOUSE, MILL];
    let orientation = Quat::from_rotation_y(MILL_YAW);
    commands.spawn((
        crate::coating::Landscape,
        model(&server, "windmill"),
        Transform::from_translation(MILL).with_rotation(orientation),
    ));
    commands.spawn((
        crate::coating::Landscape,
        model(&server, "rotor"),
        Transform::from_translation(MILL + orientation * Vec3::new(0., 8.6, 3.5))
            .with_rotation(orientation),
        Rotor(orientation),
    ));
    for i in 0..5 {
        commands.spawn((
            crate::coating::Landscape,
            model(&server, &format!("crumble{i}")),
            Transform::from_translation(HOUSE).with_rotation(Quat::from_rotation_y(HOUSE_YAW)),
            Fragment(i),
        ));
    }
    for side in [-1., 1.] {
        for (i, z0) in [
            -66., -55., -42., -32., -21., -15., -5., 5., 15., 25., 36., 46., 56., 67.,
        ]
        .iter()
        .enumerate()
        {
            let z = z0 + side * 1.2 + dice.range(-1., 1.);
            let x = river(z) + side * (12.7 + dice.range(-0.3, 1.3));
            let turn = -side * dice.range(0.58, 1.22);
            let scale = dice.range(0.85, 1.18);
            let pos = ground_at(x, z);
            if house_sites.iter().any(|s| s.distance(pos) < 8.2) {
                continue;
            }
            let p = pos + Vec3::Y * 0.15;
            house_sites.push(p);
            let name = if (i % 3 == 0) ^ (side > 0.) {
                "bakery"
            } else {
                "cottage"
            };
            commands.spawn((
                crate::coating::Landscape,
                model(&server, name),
                Transform::from_translation(p)
                    .with_scale(Vec3::splat(scale))
                    .with_rotation(Quat::from_rotation_y(turn)),
            ));
            // A little row of iced stepping stones from each front door.
            for j in 0..5 {
                let step = Vec3::new(x, 0., z)
                    + Quat::from_rotation_y(turn) * Vec3::Z * (2.3 * scale + j as f32 * 0.6);
                bakery.sweet(
                    ground_at(step.x, step.z) + Vec3::Y * 0.033,
                    Vec3::new(0.53, 0.086, 0.25),
                    Quat::from_rotation_y(turn),
                    pigment(0xffe6aa),
                    10,
                );
            }
        }
    }
    for (i, &p) in house_sites.iter().enumerate() {
        // Rounded foundations bury the seams between sloping sponge and flat biscuit walls.
        let r = if i == 1 { 4.4 } else { 3.7 };
        bakery.sweet(
            p - Vec3::Y * 0.32,
            Vec3::new(r + 0.23, 0.39, r),
            Quat::IDENTITY,
            pigment(0xdaa268),
            24,
        );
        bakery.sweet(
            p - Vec3::Y * 0.15,
            Vec3::new(r, 0.18, r * 0.94),
            Quat::IDENTITY,
            pigment(0xffdda5),
            24,
        );
    }
    for z in [-51., -25., 3.4, 28., 52.] {
        bridge(&mut bakery, &mut candy, z);
    }
    // Individually varied fir groves. Leave sightlines along the river and around doors.
    for j in 0..193 {
        let z = dice.range(-82., 84.);
        let side = if j % 2 == 0 { 1. } else { -1. };
        let x = river(z) + side * dice.range(10., 45.);
        let p = ground_at(x, z);
        if house_sites.iter().any(|site| site.distance(p) < 4.9) {
            continue;
        }
        let scale = dice.range(0.58, 1.54);
        let slope = (ground(x + 0.5, z) - ground(x - 0.5, z)).abs()
            + (ground(x, z + 0.5) - ground(x, z - 0.5)).abs();
        if slope > 1.18 {
            continue;
        }
        let sink = 0.12 + 0.29 * slope;
        commands.spawn((
            crate::coating::Landscape,
            model(&server, "tree"),
            Transform::from_translation(p - Vec3::Y * sink)
                .with_rotation(Quat::from_rotation_y(dice.range(0., TAU)))
                .with_scale(Vec3::splat(scale)),
        ));
    }
    for side in [-1., 1.] {
        for j in 0..17 {
            let z = -67. + j as f32 * 8.2 + side * 0.9;
            let x = river(z) + side * 5.42;
            if [-51., -25., 3.4, 28., 52.]
                .iter()
                .any(|a| (z - *a).abs() < 2.6)
            {
                continue;
            }
            let p = ground_at(x, z);
            if j % 3 == 0 {
                lollipop(
                    &mut candy,
                    p,
                    dice.range(0.72, 1.23),
                    side,
                    dice.pick(&[0xae5368, 0x629e9d, 0xd39174]),
                );
            } else {
                commands.spawn((
                    crate::coating::Landscape,
                    model(&server, "cane"),
                    Transform::from_translation(p - Vec3::Y * 0.1)
                        .with_scale(Vec3::splat(dice.range(0.66, 1.08)))
                        .with_rotation(Quat::from_rotation_y(if side < 0. {
                            0.28
                        } else {
                            PI - 0.28
                        })),
                ));
            }
        }
    }
    for _ in 0..570 {
        let z = dice.range(-75., 75.);
        let side = dice.pick(&[-1., 1.]);
        let d = if dice.unit() < 0.4 {
            dice.range(4.65, 5.7)
        } else {
            dice.range(9.1, 25.)
        };
        let x = river(z) + d * side;
        let p = ground_at(x, z);
        if house_sites.iter().any(|s| s.distance(p) < 3.3) {
            continue;
        }
        let scale = dice.range(0.45, 1.28);
        let base = dice.pick(&[0x446777, 0x508187, 0x5e9290, 0x8fa68f]);
        for j in -1..=1 {
            let h = scale * dice.range(0.22, 0.59);
            trim.sweet(
                p + Vec3::new(j as f32 * scale * 0.3, h * 0.28, 0.),
                Vec3::new(h * 0.79, h, h * 0.95),
                Quat::from_rotation_z(-0.4 * j as f32),
                pigment(base),
                7,
            );
        }
        let dot = dice.pick(&[0xff6e73, 0xf69d4c, 0xffeca3, 0xf7bbdf, 0xfdf6eb]);
        for i in 0..3 {
            let p =
                p + Vec3::new((i as f32 - 1.) * 0.26, 0.36 + dice.range(-0.08, 0.12), 0.11) * scale;
            trim.sweet(
                p,
                Vec3::new(0.135, 0.19, 0.14) * scale,
                Quat::from_rotation_z(dice.range(-0.75, 0.75)),
                pigment(dot),
                7,
            );
        }
    }
    for _ in 0..1350 {
        let z = dice.range(-70., 70.);
        let x = path(z, dice.pick(&[-1., 1.])) + dice.range(-1.5, 1.5);
        let q = Quat::from_rotation_y(dice.range(-PI, PI));
        let hue = dice.pick(&[0xfce7a9, 0xe29d60, 0xffeee0, 0xdc7966, 0xe9a36b]);
        bakery.box_at(
            ground_at(x, z) + Vec3::Y * 0.023,
            Vec3::new(0.17, 0.046, 0.067),
            q,
            hue,
        );
    }
    for (name, batch, roughness) in [
        ("Biscuit paths", bakery, 0.84),
        ("Rock candy", candy, 0.33),
        ("Jelly bean gardens", trim, 0.62),
    ] {
        commands.spawn((
            crate::coating::Landscape,
            Name::new(name),
            Mesh3d(meshes.add(batch.mesh())),
            MeshMaterial3d(mats.add(StandardMaterial {
                perceptual_roughness: roughness,
                ..default()
            })),
        ));
    }
    for (index, base) in [
        Vec3::new(-22., 17., -29.),
        Vec3::new(20., 20., -54.),
        Vec3::new(-33., 14., 31.),
        Vec3::new(32., 16., 57.),
    ]
    .iter()
    .enumerate()
    {
        commands.spawn((
            crate::Shelter,
            model(&server, "balloon"),
            Transform::from_translation(*base),
            Balloon {
                base: *base,
                phase: index as f32 * 2.27,
            },
        ));
    }
}

fn bridge(cake: &mut Batch, sweets: &mut Batch, z: f32) {
    let x = river(z);
    let point = |u: f32| Vec3::new(x + u, 1.07 + 0.98 * (1. - (u / 6.4).powi(2)), z);
    for i in -13..=13 {
        let u = i as f32 * 0.47;
        let p = point(u);
        let q = Quat::from_rotation_z(-u * 0.048);
        cake.box_at(
            p,
            Vec3::new(0.45, 0.29, 2.62),
            q,
            if i % 2 == 0 { 0x925868 } else { 0xbc816b },
        );
        for side in [-1., 1.] {
            let j = p + Vec3::Z * (1.23 * side);
            cake.box_at(j - Vec3::Y * 0.23, Vec3::new(0.49, 0.32, 0.25), q, 0x604052);
            if i % 3 == 0 {
                sweets.rod(j, j + Vec3::Y * 0.89, 0.097, 0xf9e2b2);
                sweets.candy(j + Vec3::Y * 0.92, Vec3::splat(0.17), 0xbb6c70);
            }
            if i < 13 {
                let end = point(u + 0.47) + Vec3::Z * (1.23 * side);
                sweets.rod(
                    j + Vec3::Y * 0.76,
                    end + Vec3::Y * 0.76,
                    0.083,
                    if i % 2 == 0 { 0xffead4 } else { 0xf24850 },
                );
            }
        }
    }
}
fn lollipop(b: &mut Batch, base: Vec3, scale: f32, side: f32, col: u32) {
    let center = base + Vec3::Y * 3.4 * scale;
    let rot = Quat::from_rotation_y(-side * 0.55) * Quat::from_rotation_z(side * 0.12);
    b.rod(base, center, 0.081 * scale, 0xffebc1);
    b.sweet(
        center,
        Vec3::new(0.86, 0.86, 0.174) * scale,
        rot,
        pigment(col),
        22,
    );
    for s in [-1., 1.] {
        let pos = |i: i32| {
            let a = i as f32 * 0.24;
            let r = 0.046 + a * 0.047;
            center
                + rot
                    * Vec3::new(
                        r * a.cos(),
                        r * a.sin(),
                        s * 0.166 * (1. - (r / 0.9).powi(2)).sqrt(),
                    )
                    * scale
        };
        for j in 0..65 {
            b.rod(pos(j), pos(j + 1), 0.071 * scale, 0xfff1da);
        }
    }
}
