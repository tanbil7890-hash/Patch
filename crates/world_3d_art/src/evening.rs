//! The sugar lamps stay lit long after the last ferry has gone.
use crate::{
    flight::Presentation,
    geometry::*,
    landscape::{ground_at, river},
};
use bevy::{
    gltf::{GltfMaterialName, GltfMeshName},
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use std::f32::consts::{PI, TAU};

pub fn install(app: &mut App) {
    app.add_systems(Startup, river_lights)
        .add_systems(Update, (enamel, drift.after(crate::WorldUpdate)));
}

// The same glTF material can occur in hundreds of scene instances. Tint
// the shared asset exactly once, leaving vertex paint and textures in place.
fn enamel(
    pieces: Query<
        (
            &GltfMaterialName,
            Option<&GltfMeshName>,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Added<GltfMaterialName>,
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut known: Local<std::collections::HashSet<AssetId<StandardMaterial>>>,
) {
    for (tag, mesh, material) in &pieces {
        let id = material.0.id();
        if known.contains(&id) {
            continue;
        }
        let Some(mut mat) = materials.get_mut(id) else {
            continue;
        };
        known.insert(id);
        // The wing piping, tail star and brass trim catch the last warm
        // light. The village uses the same icing name on a different mesh.
        let aircraft = mesh.is_some_and(|name| {
            matches!(
                name.0.as_str(),
                "Berry Express surfaces" | "Toffee propeller surfaces"
            )
        });
        let (hex, light) = match tag.0.as_str() {
            "Royal icing" if aircraft => (0xffedcd, [0.34, 0.25, 0.17]),
            "Spun brass" if aircraft => (0xeeb879, [0.185, 0.074, 0.028]),
            "Raspberry drop" if aircraft => (0xff6850, [1.9, 0.125, 0.048]),
            "Lamp light" | "Molten amber light" => (0xffcd86, [4.2, 1.75, 0.52]),
            "Lemon light" => (0xffcc7a, [2.9, 1.18, 0.36]),
            "Sky reflection" => (0x93dce1, [0.12, 0.41, 0.52]),
            "Mint glass" => (0x447785, [0.023, 0.062, 0.082]),
            "Strawberry lacquer" => (0xcd3951, [0.145, 0.011, 0.022]),
            "Spun brass" | "Honey brass" => (0xd7a775, [0.062, 0.032, 0.017]),
            "Royal icing" | "Sugar peaks" | "Vanilla" => (0xeddccc, [0.034, 0.025, 0.043]),
            "Roast cocoa" | "Cacao nib" | "Bittersweet" => (0x382637, [0.; 3]),
            "Glazed petrol" | "Petrol enamel" | "Deep mint" => (0x244058, [0.003, 0.008, 0.016]),
            "Cherry preserves" => (0x481c35, [0.; 3]),
            "Morello cherry" | "Cranberry glaze" => (0x73304d, [0.; 3]),
            "Strawberry" | "Strawberry silk" | "Glazed cherry" => (0xae546c, [0.; 3]),
            "Black cherry" => (0x572e4d, [0.; 3]),
            "Pistachio" | "Salt mint" | "Mint" => (0x629497, [0.; 3]),
            "Caramel biscuit" => (0x794942, [0.; 3]),
            "Spiced biscuit" | "Cinnamon" => (0x955c51, [0.; 3]),
            "Honey crumb" | "Baked wafer" | "Warm waffle" => (0xd39a75, [0.; 3]),
            "Waffle ridges" => (0xf4bc81, [0.152, 0.058, 0.018]),
            "Candied orange" => (0xe2ab79, [0.032, 0.012, 0.006]),
            "Watermelon silk" => (0xb67183, [0.; 3]),
            "Mint and meringue" => (0xb5c1de, [0.; 3]),
            "Twisted sugar" => (0xe6ced7, [0.; 3]),
            _ => continue,
        };
        mat.base_color = rgb(hex).with_alpha(mat.base_color.alpha());
        mat.emissive = LinearRgba::rgb(light[0], light[1], light[2]);
        let finish = if aircraft { 0.024 } else { 0.095 };
        mat.perceptual_roughness = (mat.perceptual_roughness + finish).clamp(0.32, 0.89);
    }
}

#[derive(Component)]
struct Float {
    home: Vec3,
    phase: f32,
    wick: bool,
}

fn river_lights(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut iron = Batch::default();
    let mut light = Batch::default();
    // Tiny toffee lamps beside the river. A bent hook holds each sugar
    // globe inside an open brass cage.
    for side in [-1., 1.] {
        for i in 0..12 {
            let z = -63. + i as f32 * 11.6 + side * 2.2;
            let foot = ground_at(river(z) + side * 6.45, z);
            let cap = foot + Vec3::Y * 2.55;
            let hook = cap - Vec3::X * side * 0.47;
            let wick = hook - Vec3::Y * 0.39;
            iron.rod(foot - Vec3::Y * 0.1, cap + Vec3::Y * 0.08, 0.049, 0x503951);
            iron.rod(foot, foot + Vec3::Y * 0.32, 0.116, 0x714555);
            iron.rod(cap, hook, 0.047, 0xb88157);
            iron.rod(hook, wick, 0.028, 0xc59a6c);
            iron.rod(
                cap - Vec3::Y * 0.37,
                hook + Vec3::X * side * 0.08,
                0.026,
                0x896051,
            );
            iron.candy(wick + Vec3::Y * 0.20, Vec3::new(0.20, 0.08, 0.20), 0xc48552);
            iron.candy(
                wick - Vec3::Y * 0.20,
                Vec3::new(0.14, 0.066, 0.14),
                0xac7159,
            );
            light.sweet(
                wick,
                Vec3::new(0.15, 0.205, 0.15),
                Quat::IDENTITY,
                Vec3::new(3.6, 1.54, 0.37),
                8,
            );
            // Keep the nearby street warm without lighting every distant light individually.
            if z.abs() < 9. {
                commands.spawn((
                    PointLight {
                        color: rgb(0xffbb75),
                        intensity: 5600.,
                        range: 5.6,
                        radius: 0.23,
                        ..default()
                    },
                    Transform::from_translation(wick),
                ));
            }
        }
    }
    let lamp = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    let brass = materials.add(StandardMaterial {
        metallic: 0.25,
        perceptual_roughness: 0.64,
        ..default()
    });
    commands.spawn((
        crate::Landscape, Name::new("The towpath"),
        Mesh3d(meshes.add(iron.mesh())),
        MeshMaterial3d(brass),
    ));
    commands.spawn((
        crate::Landscape, Name::new("Toffee lamps"),
        Mesh3d(meshes.add(light.mesh())),
        MeshMaterial3d(lamp.clone()),
        NotShadowCaster,
        NotShadowReceiver,
    ));

    // A fluted wafer cup, four candied petals, and a single flame.
    let mut cup = Batch::default();
    for i in 0..8 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 8.);
        cup.sweet(
            q * Vec3::X * 0.145,
            Vec3::new(0.137, 0.066, 0.085),
            q * Quat::from_rotation_z(PI * 0.13),
            pigment(if i % 2 == 0 { 0xeb8e7d } else { 0xbc607b }) * 0.8,
            7,
        );
    }
    cup.sweet(
        Vec3::Y * 0.085,
        Vec3::new(0.12, 0.146, 0.12),
        Quat::IDENTITY,
        Vec3::new(3.85, 1.54, 0.31),
        8,
    );
    cup.sweet(
        Vec3::Y * 0.205,
        Vec3::new(0.04, 0.07, 0.04),
        Quat::IDENTITY,
        Vec3::new(6., 3.9, 1.7),
        6,
    );
    // Broken bars of reflected light, slightly above the surface.
    for i in 0..5 {
        let k = i as f32;
        cup.sweet(
            Vec3::new(0., -0.056, 0.33 + k * 0.17),
            Vec3::new(0.175 - 0.025 * k, 0.008, 0.036),
            Quat::IDENTITY,
            Vec3::new(1.6, 0.62, 0.14) * (1. - k * 0.18),
            6,
        );
    }
    let mesh = meshes.add(cup.mesh());
    let mut random = Dice(0x4524b80d);
    for i in 0..33 {
        let z = -75. + i as f32 * 4.7 + random.range(-1.55, 1.55);
        commands.spawn((
            crate::Landscape, Mesh3d(mesh.clone()),
            MeshMaterial3d(lamp.clone()),
            Float {
                home: Vec3::new(river(z) + random.range(-2.1, 2.1), 0.142, z),
                phase: random.range(0., TAU),
                wick: true,
            },
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    // Glints are physical specks at different depths, never screen-space snow.
    let mut fleck = Batch::default();
    fleck.sweet(
        Vec3::ZERO,
        Vec3::new(0.024, 0.042, 0.024),
        Quat::IDENTITY,
        Vec3::new(2.6, 1.93, 1.32),
        5,
    );
    let mote = meshes.add(fleck.mesh());
    for _ in 0..108 {
        commands.spawn((
            crate::Landscape, Mesh3d(mote.clone()),
            MeshMaterial3d(lamp.clone()),
            Float {
                home: Vec3::new(
                    random.range(-14., 14.),
                    random.range(1.5, 12.),
                    random.range(-38., 36.),
                ),
                phase: random.range(0., TAU),
                wick: false,
            },
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}
fn drift(view: Res<Presentation>, mut floats: Query<(&Float, &mut Transform)>) {
    let t = view.object_time;
    for (item, mut tr) in &mut floats {
        let p = t * 0.47 + item.phase;
        if item.wick {
            tr.translation = item.home
                + Vec3::new(
                    0.29 * p.sin(),
                    0.012 * (p * 3.).sin(),
                    0.36 * (p * 0.85).cos(),
                );
            tr.rotation = Quat::from_rotation_y(0.15 + 0.27 * (p * 0.48).sin());
        } else {
            tr.translation = item.home
                + Vec3::new(
                    1.5 * p.sin(),
                    0.64 * (p * 0.74).cos(),
                    0.73 * (p * 0.44).sin(),
                );
            tr.scale = Vec3::splat((0.28 + 0.69 * (p * 1.25).cos()).max(0.025));
            tr.rotation = Quat::from_rotation_z(0.38 * p.sin());
        }
    }
}
