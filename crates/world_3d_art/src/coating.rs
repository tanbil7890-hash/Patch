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
pub(super) struct Landscape;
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
            .add_systems(Update, glaze.after(crate::WorldUpdate));
    }
}

#[allow(clippy::too_many_arguments)]
fn glaze(
    mut commands: Commands,
    state: Res<Bomber>,
    roots: Query<(), With<Landscape>>,
    parents: Query<&ChildOf>,
    normal: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Without<Original>>,
    coated: Query<(Entity, &Original)>,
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
        for (id, base) in &coated {
            commands
                .entity(id)
                .remove::<(MeshMaterial3d<Frosted>, Original)>()
                .insert(MeshMaterial3d(base.0.clone()));
        }
        cache.clear();
        return;
    }
    let wave = if let Some(p) = state.impact {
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
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert((Original(base.0.clone()), MeshMaterial3d(handle.clone())));
    }
}
