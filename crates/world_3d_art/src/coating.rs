//! A temporary material on landscape meshes. The courier, HUD, rings, sky,
//! actors and flight effects keep their original colours and remain readable.
use crate::Bomber;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use std::collections::HashMap;

#[derive(Component)]
pub struct Landscape;

/// Non-combatants and balloons leave the flight area during the blast.
/// The raid in Story and the demo both keep their authored cast.
#[derive(Component)]
pub struct Shelter;
fn shelter(
    b: Res<Bomber>,
    mut last: Local<bool>,
    mut actors: Query<&mut Visibility, With<Shelter>>,
) {
    let away = b.visible && !b.scripted && (b.drop_position.is_some() || b.impact.is_some());
    if away != *last {
        *last = away;
        for mut vis in &mut actors {
            *vis = if away {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
    }
}
#[derive(Component)]
struct Original(Handle<StandardMaterial>);

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
struct Caramel {
    #[uniform(100)]
    wave: Vec4,
}
impl MaterialExtension for Caramel {
    fn fragment_shader() -> ShaderRef {
        "shaders/caramel.wesl".into()
    }
}
type Frosted = ExtendedMaterial<StandardMaterial, Caramel>;

pub(super) fn install(app: &mut App) {
    if app.is_plugin_added::<AssetPlugin>() {
        app.add_plugins(MaterialPlugin::<Frosted>::default())
            .add_systems(Startup, plain)
            .add_systems(
                Update,
                (glaze, advance_floor, shelter).after(crate::WorldUpdate),
            );
    }
}

#[allow(clippy::too_many_arguments)]
fn glaze(
    mut commands: Commands,
    state: Res<Bomber>,
    roots: Query<(), With<Landscape>>,
    parents: Query<&ChildOf>,
    normal: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Without<Original>>,
    coated: Query<(Entity, &Original, Has<MeshMaterial3d<Frosted>>)>,
    bases: Res<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<Frosted>>,
    mut cache: Local<HashMap<AssetId<StandardMaterial>, Handle<Frosted>>>,
    mut last: Local<Vec4>,
) {
    // Warm the forward shader while the sweet is still in the air.
    let active = state.visible
        && (state.selected
            || state.drop_position.is_some()
            || state.impact.is_some()
            || state.scripted);
    if !active {
        if cache.is_empty() {
            return;
        }
        for (id, base, _) in &coated {
            commands
                .entity(id)
                .remove::<(MeshMaterial3d<Frosted>, Original)>()
                .insert(MeshMaterial3d(base.0.clone()));
        }
        cache.clear();
        return;
    }
    // Once the front reaches the horizon, stop drawing the original meshes
    // entirely. Original stores the exact material to restore on restart.
    let cleared = !state.scripted && state.coated();
    if cleared {
        for (id, _, drawn) in &coated {
            if drawn {
                commands.entity(id).remove::<MeshMaterial3d<Frosted>>();
            }
        }
    }
    let wave = if let Some(p) = state.impact.filter(|_| !state.scripted) {
        Vec4::new(p.x, p.z, state.radius, -1.)
    } else if let Some(p) = state.impact {
        Vec4::new(p.x, p.z, state.radius, if state.coated() { 1. } else { 0. })
    } else {
        Vec4::new(0., 0., -10., 0.)
    };
    if wave != *last {
        *last = wave;
        for handle in cache.values() {
            if let Some(mut material) = materials.get_mut(handle) {
                material.extension.wave = wave;
            }
        }
    }
    for (entity, base) in &normal {
        if !roots.contains(entity)
            && !parents
                .iter_ancestors(entity)
                .any(|ancestor| roots.contains(ancestor))
        {
            continue;
        }
        let Some(src) = bases.get(&base.0) else {
            continue;
        };
        let handle = cache.entry(base.0.id()).or_insert_with(|| {
            materials.add(Frosted {
                base: src.clone(),
                extension: Caramel { wave },
            })
        });
        let mut entity = commands.entity(entity);
        entity
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(Original(base.0.clone()));
        if !cleared {
            entity.insert(MeshMaterial3d(handle.clone()));
        }
    }
}

// The shock front exposes a new, flat surface at the flight solver's datum.
// Its world-space pattern stays fixed while the visible radius expands.
#[derive(Component)]
struct Plain;

fn plain(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Frosted>>,
) {
    commands.spawn((
        Plain,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(2., 2.))),
        MeshMaterial3d(mats.add(Frosted {
            base: StandardMaterial {
                perceptual_roughness: 0.97,
                ..default()
            },
            extension: Caramel {
                wave: Vec4::new(0., 0., 0., -2.),
            },
        })),
        Transform::default(),
        bevy::light::NotShadowCaster,
        Visibility::Hidden,
    ));
}

fn advance_floor(
    state: Res<Bomber>,
    mut mats: ResMut<Assets<Frosted>>,
    mut field: Query<(&MeshMaterial3d<Frosted>, &mut Transform, &mut Visibility), With<Plain>>,
) {
    for (handle, mut tf, mut vis) in &mut field {
        let Some(p) = state
            .impact
            .filter(|_| state.visible && !state.scripted && state.radius > 0.)
        else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        tf.set_if_neq(Transform::from_xyz(p.x, 0.06, p.z).with_scale(Vec3::new(
            state.radius + 0.1,
            1.,
            state.radius + 0.1,
        )));
        let wave = Vec4::new(p.x, p.z, state.radius, -2.);
        if mats.get(handle).is_some_and(|m| m.extension.wave != wave) {
            if let Some(mut m) = mats.get_mut(handle) {
                m.extension.wave = wave;
            }
        }
    }
}
