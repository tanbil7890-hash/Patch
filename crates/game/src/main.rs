mod air_check;
mod bomber_check;
mod campaign;
mod capture;
mod courier_audio;
mod narrative;
mod presentation_check;
mod proof;
mod story_check;
mod takeover;
mod turboprop;
mod valley_assets;
use bevy::prelude::*;
use shared_core::config::PROJECT_NAME;

fn main() -> AppExit {
    App::new()
        .insert_resource(shared_core::GameMode::from_args())
        .init_resource::<gameplay_economy::DemoOnlyEconomy>()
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
            campaign::CampaignPlugin,
            narrative::StoryMode,
            courier_audio::CourierAudio,
            capture::CapturePlugin,
            presentation::PresentationPlugin,
            presentation_check::PresentationCheck,
        ))
        .run()
}
