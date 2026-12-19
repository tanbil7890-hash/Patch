mod capture;
mod courier_audio;
mod narrative;
mod valley_assets;
use bevy::prelude::*;
use shared_core::config::PROJECT_NAME;

fn main() -> AppExit {
    App::new()
        .insert_resource(shared_core::GameMode::from_args())
        .init_resource::<gameplay_economy::DemoOnlyEconomy>()
        .add_systems(
            Update,
            |flight: Res<world_3d_art::Flight>, mut hud: ResMut<gameplay_economy::DemoOnlyEconomy>| {
                hud.hidden = flight.hidden;
            },
        )
        .add_plugins(
            DefaultPlugins
                .set(valley_assets::plugin())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: PROJECT_NAME.into(),
                        resolution: bevy::window::WindowResolution::new(1440, 810)
                            .with_scale_factor_override(1.0),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((
            shared_core::SharedCorePlugin,
            shared_core::DemoDirectorPlugin,
        ))
        .add_plugins((
            world_3d_art::World3dArtPlugin,
            audio_narrative::AudioNarrativePlugin,
            gameplay_economy::GameplayEconomyPlugin,
            physics_destruction::PhysicsDestructionPlugin,
        ))
        .add_plugins((
            narrative::StoryMode,
            courier_audio::CourierAudio,
            capture::CapturePlugin,
            presentation::PresentationPlugin,
        ))
        .run()
}
