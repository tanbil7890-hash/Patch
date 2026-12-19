//! Candy-valley presentation. Gameplay systems own the shared rhythm and physics state.
//! The optional courier course and the camera tour both work without those systems.
use bevy::render::view::{ColorGrading, ColorGradingGlobal};
use bevy::{light::CascadeShadowConfigBuilder, post_process::bloom::Bloom, prelude::*};
use shared_core::{DemoMoment, GameMode};

mod air;
mod air_fx;
mod air_hud;
mod atlas;
mod battlefield;
mod skirmish;
pub use air::{AirBattle, AirState};
mod airframe;
mod campaign;
mod chase;
mod confection;
mod effects;
mod flight;
mod geometry;
mod hud;
mod landscape;
mod opening;
mod sprinkles;
mod village;

/// Terrain height of Billy's valley at (x, z), and the river's centre line;
/// `physics_destruction` uses these so debris lands on the real ground.
pub use landscape::{ground, river};

pub use campaign::{CampaignView, HouseTargets};
use flight::Presentation;
pub use flight::{Finish, Flight, Page};
pub use hud::CampaignMenu;

/// Set campaign state before this set and read flight outcomes afterwards.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct WorldUpdate;

/// A courier run has its own short loop. Let players choose when to start the prologue.
pub fn narrative_enabled(
    mode: Res<GameMode>,
    flight: Res<Flight>,
    view: Res<CampaignView>,
) -> bool {
    *mode == GameMode::Demo || (flight.page == flight::Page::Story && !view.active)
}
use geometry::rgb;

pub struct World3dArtPlugin;
impl Plugin for World3dArtPlugin {
    fn build(&self, app: &mut App) {
        air::install(app);
        battlefield::install(app);
        air_fx::install(app);
        air_hud::install(app);
        app.init_resource::<Flight>()
            .init_resource::<CampaignView>()
            .init_resource::<HouseTargets>()
            .init_resource::<Presentation>()
            .init_resource::<GameMode>()
            .init_resource::<DemoMoment>()
            .insert_resource(GlobalAmbientLight {
                color: rgb(0xfff2f4),
                brightness: 468.,
                ..default()
            })
            .insert_resource(ClearColor(rgb(0xffdaaf)))
            .add_systems(
                Startup,
                (
                    lighting,
                    landscape::landscape,
                    village::village,
                    flight::hangar,
                    effects::prepare,
                    confection::decorations,
                    opening::setup,
                    hud::setup,
                    hud::sights,
                ),
            )
            .add_systems(
                PostUpdate,
                hud::update_sights
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Layout),
            )
            .add_systems(
                Update,
                (
                    hud::buttons,
                    flight::drive,
                    flight::animate,
                    effects::animate,
                    confection::light_cues,
                    hud::refresh,
                    opening::animate,
                )
                    .chain()
                    .in_set(WorldUpdate),
            );
    }
}

#[derive(Component)]
struct ValleyCamera;

fn lighting(mut commands: Commands) {
    commands.spawn((
        Name::new("Honey sunlight"),
        confection::KeyLight(true),
        DirectionalLight {
            color: rgb(0xffedd7),
            illuminance: 11_800.,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-26., 38., 22.).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 11.,
            maximum_distance: 69.,
            ..default()
        }
        .build(),
    ));
    commands.spawn((
        Name::new("Blueberry rim light"),
        confection::KeyLight(false),
        DirectionalLight {
            color: rgb(0xb7dfff),
            illuminance: 3600.,
            ..default()
        },
        Transform::from_xyz(15., 13., -30.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Name::new("Valley camera"),
        ValleyCamera,
        Camera3d::default(),
        IsDefaultUiCamera,
        Projection::Perspective(PerspectiveProjection {
            fov: 52f32.to_radians(),
            far: 600.,
            ..default()
        }),
        ColorGrading {
            global: ColorGradingGlobal {
                post_saturation: 1.17,
                exposure: 0.035,
                ..default()
            },
            ..default()
        },
        DistanceFog {
            color: rgb(0xc4dcf6),
            falloff: FogFalloff::Linear {
                start: 24.,
                end: 142.,
            },
            ..default()
        },
        Bloom {
            intensity: 0.045,
            ..Bloom::NATURAL
        },
        Transform::from_xyz(0., 8., 21.).looking_at(Vec3::new(0., 6., 0.), Vec3::Y),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plugin_can_register_without_a_window() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, World3dArtPlugin));
        assert!(app.world().contains_resource::<Flight>());
        assert!(app.world().contains_resource::<GlobalAmbientLight>());
    }
}
