use bevy::prelude::*;
use shared_core::config::PROJECT_NAME;

fn main() {
    App::new()
        .insert_resource(shared_core::GameMode::from_args())
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: PROJECT_NAME.into(),
                ..default()
            }),
            ..default()
        }))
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
        .run();
}
