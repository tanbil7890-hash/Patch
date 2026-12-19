//! The two airfields and outer counties beyond the original courier course.
//! Every tile shares the old terrain's edge samples, including the canal mouths.
use crate::{
    confection::CloudBank,
    geometry::{pigment, Batch, Dice},
    landscape::{ground, path, river, Sky},
    AirBattle, ValleyCamera,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, TAU};

mod counties;
pub(crate) use counties::district;

pub(crate) const OPEN_LIMIT: f32 = 1240.;
const INNER: f32 = 360.;
pub(crate) const OPEN_SKIRT: f32 = INNER + 4. * 340.;

pub(crate) fn floor(air: &crate::airframe::Airframe, p: Vec3) -> f32 {
    if air.levelled { 0.06 } else { elevation(p.x, p.z).max(0.) }
}

#[derive(Component)]
pub(crate) struct CourseBackdrop;

#[derive(Component)]
enum Outskirts {
    Shared,
    Patrol,
    County,
}

pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, build)
        .add_systems(PostUpdate, show.before(TransformSystems::Propagate));
}

type Scenery = Or<(With<Outskirts>, With<CourseBackdrop>, With<CloudBank>)>;

fn show(
    battle: Res<AirBattle>,
    view: Res<crate::Presentation>,
    mut previous: Local<(bool, bool)>,
    mut parts: Query<(&mut Visibility, Option<&Outskirts>), Scenery>,
    mut sky: Query<&mut Transform, With<Sky>>,
    mut camera: Query<(&mut DistanceFog, &mut Projection), With<ValleyCamera>>,
) {
    let open = battle.visible && battle.atlas.is_some();
    let state = (battle.visible, open);
    if *previous != state {
        *previous = state;
        for (mut visibility, outside) in &mut parts {
            let visible = match outside {
                Some(Outskirts::Shared) => battle.visible,
                Some(Outskirts::Patrol) => battle.visible && !open,
                Some(Outskirts::County) => open,
                None => !battle.visible,
            };
            *visibility = if visible { Visibility::Inherited } else { Visibility::Hidden };
        }
    } else if !open {
        return;
    }
    // Sky follows the eye in flight::animate. Even the inner painted hills
    // at radius 286 must clear the far corner when looking straight down.
    let high = view.camera.translation.y.max(0.);
    let scale = if open {
        high.hypot((OPEN_LIMIT + OPEN_SKIRT) * 1.43) / 280.
    } else if battle.visible { 4. } else { 1. };
    for mut dome in &mut sky {
        dome.scale = Vec3::splat(scale);
    }
    for (mut fog, mut projection) in &mut camera {
        if let Projection::Perspective(lens) = &mut *projection {
            lens.far = (scale * 345.).max(1400.);
        }
        let (start, end) = if open {
            (100. + high * 0.75, 600. + high * 1.62)
        } else if battle.visible { (70., 370.) } else { (24., 142.) };
        fog.falloff = FogFalloff::Linear { start, end };
    }
}

fn ease(t: f32) -> f32 {
    let s = t.clamp(0., 1.);
    s * s * (3. - 2. * s)
}

fn blend(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

const EDGE_X: f32 = 71.;
const EDGE_Z: f32 = 112.;
const FIELD_Y: f32 = 3.6;
const CROSSING: f32 = 198.;

// Twelve candy orchards in the gaps between fields. Their distinct fruit
// colors give the pilot recognizable landmarks on either side of the valley.
const GROVES: [(f32, f32, u32); 12] = [
    (-110., -52., 0xb56882),
    (-126., 33., 0xd48967),
    (-154., 119., 0xd9ad8b),
    (-106., 244., 0xf9909b),
    (-255., 222., 0xac72b3),
    (-202., -242., 0xb95e79),
    (122., 50., 0xff9453),
    (134., -62., 0x836aa1),
    (148., -123., 0x36af99),
    (97., -261., 0xf79894),
    (218., -241., 0xec5571),
    (262., 264., 0xfbbc5b),
];

fn orchard(b: &mut Batch, cx: f32, cz: f32, color: u32) {
    for i in -2..=2 {
        for j in -1..=1 {
            let x = cx + 8. * i as f32;
            let z = cz + 9. * j as f32;
            let p = Vec3::new(x, soil(x, z), z);
            let crown = p + Vec3::Y * 3.8;
            b.rod(p - Vec3::Y, crown, 0.54, 0xffdfaa);
            let tint = pigment(color) * if (i + j) % 2 == 0 { 1.1 } else { 0.84 };
            b.sweet(crown, Vec3::new(3., 2.85, 3.), Quat::IDENTITY, tint, 8);
            b.sweet(
                crown + Vec3::new(0.82, 2.55, 0.),
                Vec3::new(1.32, 0.55, 0.8),
                Quat::from_rotation_z(0.52),
                pigment(0x37835c),
                6,
            );
        }
    }
}

// World coordinates of the airstrips. The western camp is rose and the eastern mint.
fn field(side: f32) -> (Vec3, Quat) {
    (
        Vec3::new(208. * side, FIELD_Y, 74. * side),
        Quat::from_rotation_y(-0.44 * side),
    )
}

fn local(x: f32, z: f32) -> Vec3 {
    let (center, yaw) = field(x.signum());
    yaw.inverse() * (Vec3::new(x, FIELD_Y, z) - center)
}

fn canal(z: f32) -> (f32, f32) {
    let t = ease((z.abs() - EDGE_Z) / 52.);
    let bend = 32. * (0.037 * z).sin() + 9. * (0.061 * z + 1.7).cos();
    let width = 9.2 + 2.6 * (0.092 * z).sin() + 4.8 * (0.026 * z).cos().powi(6);
    (
        blend(river(z), bend, t),
        blend(3.2 + 0.36 * (z * 0.28).cos(), width, t),
    )
}

fn road(x: f32) -> f32 {
    CROSSING + ease((x.abs() - 57.) / 80.) * (25. * (x * 0.023).sin() - 9. * (x * 0.051).cos())
}

fn margin(x: f32, z: f32) -> f32 {
    (x.abs() - EDGE_X).max(z.abs() - EDGE_Z)
}

pub(crate) fn soil(x: f32, z: f32) -> f32 {
    let extent = x.abs().max(z.abs());
    if extent >= INNER {
        return counties::land(x, z);
    }
    let edge = margin(x, z);
    if edge <= 0. {
        return ground(x, z);
    }
    let (spine, radius) = canal(z);
    let d = (x - spine).abs() - radius;
    let wave = 0.5
        + 0.2 * (0.044 * x + 0.029 * z).sin()
        + 0.18 * (0.038 * z - 0.028 * x).cos()
        + 0.12 * (0.085 * x + 0.057 * z).cos();
    let rim = ease((x.abs().max(z.abs()) - 274.) / 113.);
    let hills = 1.8 + wave.powi(2) * 15. + rim * (19. + wave * 38.);
    let mut y = blend(1.6, hills, ease((d - 3.) / 35.));
    let crossing = (z.abs() - CROSSING).abs().max(x.abs() - 52.);
    y = blend(1.6, y, ease((crossing - 6.) / 18.));
    let p = local(x, z).abs();
    let pad = (p.x - 36.).max(p.z - 58.);
    y = blend(FIELD_Y, y, ease(pad / 19.));
    y = blend(-0.52, y, ease((d + 0.6) / 2.2));
    if edge < 18. {
        y = blend(ground(x, z), y, ease(edge / 18.));
    }
    if extent > 310. {
        y = blend(y, counties::land(x, z), ease((extent - 310.) / (INNER - 310.)));
    }
    y
}

/// Surface under the plane, including the bridges, hangar roofs and control towers.
pub(crate) fn elevation(x: f32, z: f32) -> f32 {
    let mut y = soil(x, z).max(0.06);
    if x.abs().max(z.abs()) >= INNER {
        return counties::rooftops(x, z, y);
    }
    if (z.abs() - CROSSING).abs() <= 4.6 && (x - canal(CROSSING * z.signum()).0).abs() <= 20. {
        y = 3.1;
    }
    let p = local(x, z);
    if (p.x - 22.).abs() < 10. && p.z.abs() < 30. {
        y = FIELD_Y + 9.2;
    }
    if (p.x + 24.).abs() < 6.5 && (p.z + 32.).abs() < 6.5 {
        y = FIELD_Y + 18.;
    }
    if (p.x + 25.).abs() < 6. && (p.z - 17.).abs() < 12. {
        y = FIELD_Y + 10.;
    }
    for (cx, cz, _) in GROVES {
        if (cx - x).abs() > 20. || (cz - z).abs() > 13. {
            continue;
        }
        let tx = cx + ((x - cx) / 8.).round().clamp(-2., 2.) * 8.;
        let tz = cz + ((z - cz) / 9.).round().clamp(-1., 1.) * 9.;
        let d2 = (x - tx).powi(2) + (z - tz).powi(2);
        if d2 < 9. {
            y = y.max(soil(tx, tz) + 3.8 + (9. - d2).sqrt());
        }
    }
    y
}

fn meadow(x: f32, z: f32) -> (Vec3, Vec3, Vec3) {
    if x.abs().max(z.abs()) >= INNER - 0.001 {
        return counties::edge(x, z);
    }
    let y = soil(x, z);
    let e = 0.4;
    let normal = Vec3::new(
        soil(x - e, z) - soil(x + e, z),
        2. * e,
        soil(x, z - e) - soil(x, z + e),
    )
    .normalize();
    let (spine, radius) = canal(z);
    let d = (x - spine).abs() - radius;
    let tone = 0.47
        + 0.21 * (x * 0.11 - z * 0.048).sin()
        + 0.16 * (z * 0.087 + x * 0.045).sin()
        + 0.13 * (z * 0.26 + x * 0.15).cos();
    let mut color = pigment(0x38a897).lerp(pigment(0xb5da7e), tone);
    // Broad irregular parcels with alternating rows of citrus and berry crops.
    let a = x + 7. * (z * 0.059).sin();
    let b = z + 9. * (x * 0.026).cos();
    let parcel = (a.rem_euclid(55.) - 27.5)
        .abs()
        .max((b.rem_euclid(55.) - 27.5).abs());
    let crop = (a / 55.).floor() * 5. + (b / 55.).floor() * 7.;
    let field_mask = ease((26. - parcel) / 3.)
        * ease((x.abs() - 81.) / 21.)
        * ease((310. - x.abs().max(z.abs())) / 44.);
    let stripe = if crop.rem_euclid(2.) < 1. { b } else { a };
    let furrow = 0.83 + 0.17 * (stripe * 0.68).sin();
    let crop_color = match crop.rem_euclid(6.) as i32 {
        0 => 0xffb065,
        1 => 0x89c16f,
        2 => 0xf0ce67,
        3 => 0xe68395,
        4 => 0x6fcf98,
        _ => 0x91d9b2,
    };
    color = color.lerp(pigment(crop_color) * furrow, field_mask * 0.89);
    let bank = pigment(0xc68e78).lerp(pigment(0xf3c5a8), ease(d / 1.3));
    color = bank.lerp(color, ease((d - 1.5) / 1.8));
    let track = (d - 5.4).abs().min((z.abs() - road(x)).abs());
    let shoulder = ease((3.4 - track) / 1.85) * ease(d / 2.5);
    color = color.lerp(pigment(0xffdfa3), shoulder);
    let p = local(x, z).abs();
    color = color.lerp(pigment(0x72bd94), ease((39. - p.x).min(61. - p.z) / 5.));
    let shade = 0.61 + 0.39 * normal.y;
    color *= shade;
    // Blend the palette as well as the contours into the courier landscape.
    let outer = ease(margin(x, z) / 19.);
    if outer < 1. {
        let patch = 0.44 + 0.23 * (x * 0.55 + z * 0.22).sin() + 0.12 * (x * 1.65 - z * 0.54).cos();
        let meadow = pigment(0x528d91).lerp(pigment(0xa6bab0), patch) * normal.y.powf(0.65);
        let grass = meadow.lerp(pigment(0x485b7f), ease((d - 11.) / 20.) * 0.72);
        let road = ease((1.68 - (x - path(z, (x - spine).signum())).abs()) / 0.6);
        let edge = bank
            .lerp(grass, ease((d - 1.05) * 2.2))
            .lerp(pigment(0xd7ad99), road);
        color = edge.lerp(color, outer);
    }
    let mix = ease((x.abs().max(z.abs()) - 312.) / 48.);
    if mix > 0. {
        color = color.lerp(counties::color(x, z, y), mix);
    }
    (Vec3::new(x, y, z), normal, color)
}

// Retain the original resolution over the complete patrol zone.
fn axis(index: i32, f: f32, edge: f32) -> f32 {
    if index == 0 {
        return (f - 0.5) * 2. * edge;
    }
    let t = if index < 0 { 1. - f } else { f };
    let raw = edge + t * (397. - edge);
    index as f32 * if raw <= 310. { raw } else { blend(310., INNER, (raw - 310.) / 87.) }
}

fn canals(batch: &mut Batch, side: f32) {
    batch.patch(16, 174, |u, v| {
        let z = axis(side as i32, v, EDGE_Z);
        let (spine, radius) = canal(z);
        let x = spine + (2. * u - 1.) * (radius + 0.5);
        let ripple = (u * TAU * 3. + z * 0.21).sin();
        let light = 0.5 + ripple * 0.16 + 0.24 * (u * TAU * 0.5).sin();
        let syrup = pigment(0x664760).lerp(pigment(0xe49a73), light);
        let teal = pigment(0x117c99).lerp(pigment(0x4de1d1), light);
        let color = syrup.lerp(teal, ease((z.abs() - EDGE_Z) / 24.));
        (Vec3::new(x, 0.045 + 0.013 * ripple, z), Vec3::Y, color)
    });
}

fn bridge(b: &mut Batch, side: f32) {
    let z = side * CROSSING;
    let origin = Vec3::new(canal(z).0, 1.75, z);
    b.box_at(origin, Vec3::new(40., 0.6, 8.6), Quat::IDENTITY, 0x974b32);
    for i in -9..=9 {
        let x = i as f32 * 2.07;
        b.box_at(
            origin + Vec3::new(x, 0.33, 0.),
            Vec3::new(1.97, 0.28, 8.3),
            Quat::IDENTITY,
            if i % 2 == 0 { 0xe09358 } else { 0xf2be72 },
        );
    }
    for dir in [-1., 1.] {
        let edge = origin + Vec3::new(0., 1.38, dir * 4.06);
        b.rod(edge - Vec3::X * 20., edge + Vec3::X * 20., 0.25, 0xffedca);
        for j in -4..=4 {
            let p = edge + Vec3::X * (j as f32 * 4.85);
            b.rod(p - Vec3::Y * 3.9, p, 0.43, 0xbe3951);
            b.candy(p, Vec3::splat(0.54), 0xffecb4);
        }
    }
}

fn airfield(b: &mut Batch, side: f32) {
    let (base, rot) = field(side);
    let at = |x, y, z| base + rot * Vec3::new(x, y, z);
    let glaze = if side > 0. { 0x138c8f } else { 0xd5345d };
    let cream = 0xffefc9;
    let caramel = 0xb9653b;
    let cocoa = 0x663945;
    // Chocolate runway with a wafer apron, illuminated threshold and center line.
    b.box_at(at(14., 0., 0.), Vec3::new(26., 0.19, 69.), rot, 0xe9b572);
    b.box_at(at(-3., 0., 0.), Vec3::new(18., 0.34, 106.), rot, cocoa);
    for i in -6..=6 {
        b.box_at(
            at(-3., 0.21, i as f32 * 6.7),
            Vec3::new(0.76, 0.12, 3.65),
            rot,
            cream,
        );
    }
    for dir in [-1., 1.] {
        for i in -3..=3 {
            b.box_at(
                at(-3. + i as f32 * 1.82, 0.21, 48. * dir),
                Vec3::new(0.9, 0.12, 6.),
                rot,
                cream,
            );
        }
        let x = -3. + dir * 8.5;
        b.box_at(at(x, 0.21, 0.), Vec3::new(0.34, 0.1, 105.), rot, 0xffc041);
        for i in -6..=6 {
            b.candy(at(x, 0.41, i as f32 * 8.6), Vec3::splat(0.48), 0xffe589);
        }
    }
    for i in -1..=1 {
        let z = 21. * i as f32;
        // Wafer hangar walls with dark recessed bays and a striped barrel roof.
        b.box_at(at(22., 2.6, z), Vec3::new(17., 5.2, 15.), rot, caramel);
        b.box_at(at(13.4, 2., z), Vec3::new(0.45, 4., 11.6), rot, 0x513347);
        for rib in -2..=2 {
            b.box_at(
                at(13.1, 3., z + rib as f32 * 2.1),
                Vec3::new(0.26, 1.05, 1.7),
                rot,
                0xffd26a,
            );
        }
        for slice in -3..=3 {
            let off = slice as f32 * 2.58;
            b.patch(1, 12, |u, v| {
                let (s, c) = ((v - 0.5) * std::f32::consts::PI).sin_cos();
                (
                    at(22. + off + (u - 0.5) * 2.58, 5.1 + 4. * c, z + 7.86 * s),
                    rot * Vec3::new(0., 7.86 * c, 4. * s).normalize(),
                    pigment(if slice % 2 == 0 { glaze } else { cream }),
                )
            });
        }
        for sign in [-1., 1.] {
            b.sweet(
                at(22. + 8.55 * sign, 5., z),
                Vec3::new(0.45, 4., 7.76),
                rot,
                pigment(cream),
                14,
            );
        }
    }
    // Pair of sugar silos, topped with candied cherries.
    for z in [11., 23.] {
        b.rod(at(-25., -0.2, z), at(-25., 7., z), 4.5, caramel);
        for i in 0..3 {
            let y = 0.55 + i as f32 * 2.44;
            b.rod(at(-25., y, z), at(-25., y + 1.23, z), 4.6, cream);
        }
        b.candy(at(-25., 6.8, z), Vec3::new(4.76, 3., 4.76), glaze);
        b.candy(at(-25., 9.8, z), Vec3::splat(0.8), 0xf23449);
    }
    // Tower, wraparound glass and roof beacon.
    let tower = |y| at(-24., y, -32.);
    for i in 0..6 {
        let y = i as f32 * 1.68;
        b.rod(
            tower(y),
            tower(y + 1.68),
            3.3,
            if i % 2 == 0 { cream } else { glaze },
        );
    }
    for (y, h, r, hex) in [
        (10., 0.7, 5.5, cocoa),
        (10.7, 3., 4.8, 0x3c8196),
        (13.7, 0.6, 5.5, cream),
    ] {
        b.rod(tower(y), tower(y + h), r, hex);
    }
    b.candy(tower(14.2), Vec3::new(5.6, 2.15, 5.6), glaze);
    b.candy(tower(16.8), Vec3::splat(1.12), 0xffcc41);
}

fn horizon(hills: &mut Batch, clouds: &mut Batch) {
    let mut rng = Dice(0x85cd_7192);
    let drops = [0xe18294, 0xf8b56c, 0xa886b8, 0x64a9af, 0xbc91cf, 0xd36380];
    for i in 0..72 {
        let theta = TAU * i as f32 / 72.;
        let dir = Vec3::new(theta.cos(), 0., theta.sin());
        let base = dir * (rng.range(367., 414.) / dir.abs().max_element());
        let wide = rng.range(22., 44.);
        let high = rng.range(61., 115.);
        let tint = pigment(rng.pick(&drops));
        hills.patch(28, 12, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (y, radius) = (v * FRAC_PI_2).sin_cos();
            let r = wide * radius.max(0.).powf(0.8) * (1. + 0.04 * (u * TAU * 9.).cos());
            let p = base + Vec3::new(r * c, high * y, r * s);
            let normal = Vec3::new(c * radius, y * wide / high, s * radius).normalize();
            let edge = 0.75 + 0.08 * (u * TAU * 5. + theta).sin();
            let icing = ease((y - edge) * 18.);
            (
                p,
                normal,
                tint.lerp(pigment(0xffecd0), icing) * (0.68 + 0.32 * y),
            )
        });
    }
    for i in 0..58 {
        let a = i as f32 * 2.40;
        let distance = rng.range(183., 435.);
        let center = Vec3::new(distance * a.cos(), rng.range(95., 157.), distance * a.sin());
        let scale = rng.range(0.6, 1.45);
        let turn = Quat::from_rotation_y(rng.range(-0.7, 0.7));
        for j in -2..=2 {
            let k = j as f32;
            let r = scale * (12. - 2.8 * k.abs()) * rng.range(0.83, 1.18);
            let p = center + turn * Vec3::new(k * scale * 9., r * 0.58, 0.);
            clouds.sweet(
                p,
                Vec3::new(1.52 * r, r, r * 0.93),
                turn,
                pigment(0xfff7f4) * 1.45,
                10,
            );
        }
    }
}

fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let sponge = materials.add(StandardMaterial {
        perceptual_roughness: 0.9,
        ..default()
    });
    let gloss = materials.add(StandardMaterial {
        perceptual_roughness: 0.36,
        ..default()
    });
    let mut tile = |name: &'static str, mesh: Batch, material: &Handle<StandardMaterial>, kind| {
        let mut entity = commands.spawn((
            Name::new(name),
            kind,
            Mesh3d(meshes.add(mesh.mesh())),
            MeshMaterial3d(material.clone()),
            Visibility::Hidden,
            NotShadowCaster,
        ));
        if name != "High cotton" { entity.insert(crate::coating::Landscape); }
        if name == "Beacon villages" {
            // Batch origins are at the world origin. Cull by the actual
            // bounds of each settlement tile well beyond the haze instead.
            entity.insert(bevy::camera::visibility::VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: 1250.0..1250.0,
                use_aabb: true,
            });
        }
    };
    for ix in -1..=1 {
        for iz in -1..=1 {
            if ix == 0 && iz == 0 {
                continue;
            }
            let mut terrain = Batch::default();
            terrain.patch(
                if ix == 0 { 284 } else { 98 },
                if iz == 0 { 424 } else { 88 },
                |u, v| meadow(axis(ix, u, EDGE_X), axis(iz, v, EDGE_Z)),
            );
            tile("Sponge fields", terrain, &sponge, Outskirts::Shared);
        }
    }
    let mut trees = Batch::default();
    for (x, z, fruit) in GROVES {
        orchard(&mut trees, x, z, fruit);
    }
    tile("Sugar orchards", trees, &sponge, Outskirts::Shared);
    let mut water = Batch::default();
    let mut bridges = Batch::default();
    for side in [-1., 1.] {
        canals(&mut water, side);
        bridge(&mut bridges, side);
        let mut buildings = Batch::default();
        airfield(&mut buildings, side);
        tile("Long wafer airfield", buildings, &sponge, Outskirts::Shared);
    }
    tile("Mintwater canal", water, &gloss, Outskirts::Shared);
    tile("Biscuit crossings", bridges, &sponge, Outskirts::Shared);
    let mut hills = Batch::default();
    let mut clouds = Batch::default();
    horizon(&mut hills, &mut clouds);
    tile("Candy drop range", hills, &sponge, Outskirts::Patrol);
    tile("High cotton", clouds, &sponge, Outskirts::Shared);
    counties::build(|name, mesh, kind| tile(name, mesh, &sponge, kind));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_course_seams_and_runways() {
        for side in [-1., 1.] {
            for i in 0..=120 {
                let t = (i as f32 - 60.) / 60.;
                for (x, z) in [(EDGE_X * side, EDGE_Z * t), (EDGE_X * t, EDGE_Z * side)] {
                    assert_eq!(soil(x, z), ground(x, z));
                }
            }
            let (base, yaw) = field(side);
            for z in -50..=50 {
                let p = base + yaw * Vec3::new(-3., 0., z as f32);
                assert!((elevation(p.x, p.z) - FIELD_Y).abs() < 0.001);
            }
        }
    }
}
