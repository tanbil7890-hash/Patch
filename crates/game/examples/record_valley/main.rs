//! Capture a deterministic, presentation-length cut with the same title,
//! scene code and dialogue as the game. See tools/valley/record_tour.sh.
#[cfg(unix)]
#[path = "../../src/narrative.rs"]
mod narrative;
#[cfg(unix)]
#[path = "../../src/proof.rs"]
mod proof;
#[cfg(unix)]
mod record;
#[cfg(unix)]
#[path = "../../src/valley_assets.rs"]
mod valley_assets;

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("Tour recording uses a Unix named pipe. Use the game binary for interactive play.");
    std::process::ExitCode::FAILURE
}

#[cfg(unix)]
use bevy::prelude::*;
#[cfg(unix)]
use shared_core::config::PROJECT_NAME;

#[cfg(unix)]
fn main() -> AppExit {
    App::new()
        .insert_resource(shared_core::GameMode::from_args())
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
        .add_plugins(shared_core::SharedCorePlugin)
        .add_plugins((
            world_3d_art::World3dArtPlugin,
            physics_destruction::PhysicsDestructionPlugin,
        ))
        .add_plugins((narrative::StoryMode, record::RecordPlugin))
        .run()
}
