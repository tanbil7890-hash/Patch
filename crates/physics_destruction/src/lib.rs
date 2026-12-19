//! Jacob's crate (taken over by Shloak): real-physics gingerbread destruction
//! and debris. Flight, camera, landscape and village are Billy's
//! (`world_3d_art`); this crate only adds what breaks.
//!
//! * `destruction`: gingerbread houses built from ~30-60 supported pieces that
//!   fracture under `shared_core::DestroyAt` (guns, lasers, glaze bombs) and
//!   collapse in a chain reaction; sends `GingerbreadDestroyedEvent` and
//!   `NarrativeCue::GingerbreadCollapsed` once per house.
//! * `debris`: rigid-body debris and sugar-dust particles resting on Billy's
//!   terrain, with hard caps so the demo stays smooth.
//!
//! Pure Rust physics (no physics library), so it builds everywhere, including
//! the Apple Silicon demo Mac.

use bevy::prelude::*;
use shared_core::GameMode;

pub mod debris;
pub mod destruction;

/// System ordering inside this crate.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PhysicsSet {
    /// Break things and simulate debris.
    Destruction,
}

/// Ground height of the world at (x, z). Defaults to Billy's valley terrain.
#[derive(Resource, Clone)]
pub struct GroundHeight(pub fn(f32, f32) -> f32);

impl Default for GroundHeight {
    fn default() -> Self {
        GroundHeight(world_3d_art::ground)
    }
}

impl GroundHeight {
    pub fn at(&self, x: f32, z: f32) -> f32 {
        (self.0)(x, z)
    }
}

/// Where the full game places destructible gingerbread houses: open ground
/// beside the river, clear of Billy's village houses (which sit about 12.7 m
/// from the river) and his scripted demo house.
pub const HOUSE_SITES: [(f32, f32, f32); 6] = [
    // (z along the valley, side of the river, distance from the river)
    (-60.0, -1.0, 27.0),
    (-36.0, 1.0, 28.0),
    (-10.0, 1.0, 30.0),
    (12.0, -1.0, 29.0),
    (40.0, 1.0, 27.0),
    (62.0, -1.0, 28.0),
];

/// World transform of a destructible house site, facing the river.
pub fn house_site_transform(i: usize) -> Transform {
    let (z, side, dist) = HOUSE_SITES[i % HOUSE_SITES.len()];
    let x = world_3d_art::river(z) + side * dist;
    let y = world_3d_art::ground(x, z);
    Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(if side > 0.0 {
        -std::f32::consts::FRAC_PI_2
    } else {
        std::f32::consts::FRAC_PI_2
    }))
}

fn spawn_destructible_houses(
    mut commands: Commands,
    mode: Option<Res<GameMode>>,
    assets: Res<destruction::HouseAssets>,
) {
    // The live demo uses Billy's scripted collapse; keep it uncluttered.
    if mode.as_deref() == Some(&GameMode::Demo) {
        return;
    }
    for i in 0..HOUSE_SITES.len() {
        destruction::spawn_house(&mut commands, &assets, house_site_transform(i), 0xB15C_0000 + i as u64);
    }
}

pub struct PhysicsDestructionPlugin;

impl Plugin for PhysicsDestructionPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .init_resource::<GroundHeight>()
            .configure_sets(Update, PhysicsSet::Destruction)
            .add_plugins((destruction::DestructionPlugin, debris::DebrisPlugin))
            .add_systems(
                PostStartup,
                spawn_destructible_houses,
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn house_sites_sit_on_billys_ground() {
        for i in 0..HOUSE_SITES.len() {
            let t = house_site_transform(i);
            let g = world_3d_art::ground(t.translation.x, t.translation.z);
            assert!((t.translation.y - g).abs() < 1e-3);
            assert!(t.translation.is_finite());
        }
    }

    #[test]
    fn sites_are_spread_apart() {
        for i in 0..HOUSE_SITES.len() {
            for j in (i + 1)..HOUSE_SITES.len() {
                let d = house_site_transform(i).translation.distance(house_site_transform(j).translation);
                assert!(d > 15.0, "sites {i} and {j} only {d} m apart");
            }
        }
    }

    #[test]
    fn full_mode_spawns_houses_demo_mode_does_not() {
        for (mode, want) in [(GameMode::Full, HOUSE_SITES.len()), (GameMode::Demo, 0)] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(mode)
                .add_plugins(PhysicsDestructionPlugin);
            for _ in 0..5 {
                app.update();
            }
            let n = app
                .world_mut()
                .query::<&destruction::GingerbreadHouse>()
                .iter(app.world())
                .count();
            assert_eq!(n, want, "{mode:?}");
        }
    }
}
