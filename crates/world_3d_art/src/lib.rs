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
mod bear;
mod bomber;
mod blast;
mod contrails;
mod interceptors;
pub use interceptors::Pursuit;
pub use coating::{Landscape, Shelter};
mod coating;
mod dissolve;
mod toffee;
pub use bomber::{Bomber, CaramelImpact};
mod skirmish;
pub use air::{AirBattle, AirState};
mod airframe;
mod campaign;
mod chase;
mod confection;
mod effects;
mod evening;
mod flight;
mod geometry;
mod hud;
mod landscape;
mod opening;
mod sprinkles;
mod storybook;
pub use storybook::{chapter_of, StoryShot};
mod village;

/// Terrain height of Billy's valley at (x, z), and the river's centre line;
/// `physics_destruction` uses these so debris lands on the real ground.
pub use landscape::{ground, river};
/// The windmill and the demo collapse house; physics_destruction places the
/// Sour Patch Kids laborers and the candy nuke around them.
pub use village::{HOUSE, MILL};

pub use campaign::{CampaignView, HouseTargets};
use flight::Presentation;
pub use flight::{Finish, Flight, Page, READY_SECS};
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
        evening::install(app);
        storybook::install(app);
        bomber::install(app);
        interceptors::install(app);
        contrails::install(app);
        blast::install(app);
        coating::install(app);
        dissolve::install(app);
        app.init_resource::<Flight>()
            .init_resource::<CampaignView>()
            .init_resource::<HouseTargets>()
            .init_resource::<Presentation>()
            .init_resource::<GameMode>()
            .init_resource::<DemoMoment>()
            .insert_resource(GlobalAmbientLight {
                color: rgb(0xb3b9ef),
                brightness: 515.,
                ..default()
            })
            .insert_resource(ClearColor(rgb(landscape::VEIL)))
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
                    storybook::stage,
                    bomber::stage,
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
        Name::new("Last light over the valley"),
        confection::KeyLight(true),
        DirectionalLight {
            color: rgb(0xffbc83),
            illuminance: 6950.,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-26., 13.2, -32.).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 11.,
            maximum_distance: 69.,
            ..default()
        }
        .build(),
    ));
    commands.spawn((
        Name::new("Blue hour skylight"),
        confection::KeyLight(false),
        DirectionalLight {
            color: rgb(0xa9c2ff),
            illuminance: 4370.,
            ..default()
        },
        Transform::from_xyz(16., 31., 27.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Name::new("Valley camera"),
        ValleyCamera,
        Camera3d::default(),
        IsDefaultUiCamera,
        Projection::Perspective(PerspectiveProjection {
            fov: 52f32.to_radians(),
            far: 1400.,
            ..default()
        }),
        ColorGrading {
            global: ColorGradingGlobal {
                post_saturation: 0.89,
                exposure: 0.015,
                ..default()
            },
            ..default()
        },
        DistanceFog {
            color: rgb(landscape::VEIL),
            falloff: FogFalloff::Linear {
                start: 24.,
                end: 142.,
            },
            ..default()
        },
        Bloom {
            intensity: 0.075,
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
