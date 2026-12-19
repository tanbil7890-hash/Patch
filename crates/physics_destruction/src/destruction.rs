//! TODO: being written. The public API below is the contract other modules
//! (world, demo_hooks) call; keep these signatures.
use bevy::prelude::*;

/// A gingerbread house root entity. Its pieces are children.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct GingerbreadHouse {
    /// Number of pieces it was built with.
    pub pieces_total: u32,
    /// Pieces still standing.
    pub pieces_standing: u32,
    /// Set once the house has collapsed (event already sent).
    pub collapsed: bool,
}

impl GingerbreadHouse {
    /// 1.0 = untouched, 0.0 = rubble.
    pub fn integrity(&self) -> f32 {
        if self.pieces_total == 0 {
            0.0
        } else {
            self.pieces_standing as f32 / self.pieces_total as f32
        }
    }
}

/// Shared meshes/materials for houses (created once at startup).
#[derive(Resource, Debug, Default, Clone)]
pub struct HouseAssets {}

/// Spawn one gingerbread house at `transform`, varied by `seed`.
/// Works headless: if `assets` holds no handles, pieces get no mesh.
pub fn spawn_house(commands: &mut Commands, _assets: &HouseAssets, transform: Transform, _seed: u64) -> Entity {
    commands
        .spawn((transform, Visibility::default(), GingerbreadHouse::default()))
        .id()
}

pub struct DestructionPlugin;

impl Plugin for DestructionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HouseAssets>();
    }
}
