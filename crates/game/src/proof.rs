//! Give the two scripted keyboard tests a fixed-size render target. Keep the
//! primary window and input systems alive, but don't depend on its swapchain.
use bevy::{
    camera::RenderTarget,
    prelude::*,
    render::{
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::Screenshot,
    },
};
use shared_core::GameMode;
use std::env;

#[derive(Resource)]
pub struct ProofTarget(Handle<Image>);

impl ProofTarget {
    pub fn shot(&self) -> Screenshot {
        Screenshot::image(self.0.clone())
    }
}

pub fn install(app: &mut App) {
    if app.world().get_resource::<GameMode>() == Some(&GameMode::Demo) {
        return;
    }
    if env::var_os("PATCH_CAMPAIGN_TEST").is_some() || env::var_os("PATCH_AIR_TEST").is_some() {
        app.add_systems(PostStartup, redirect);
    }
}

fn redirect(
    mut commands: Commands,
    cameras: Query<Entity, With<Camera3d>>,
    mut images: ResMut<Assets<Image>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(camera) = cameras.single() else {
        error!(
            "Offscreen QA requires one 3D camera, found {}",
            cameras.iter().count()
        );
        exit.write(AppExit::error());
        return;
    };
    let mut image = Image::new_target_texture(1440, 810, TextureFormat::Bgra8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(image);
    // The default UI fallback considers window targets only. Keep all HUD
    // roots on the original 3D camera, including roots created mid-test.
    commands.entity(camera).insert((
        RenderTarget::Image(target.clone().into()),
        IsDefaultUiCamera,
    ));
    commands.insert_resource(ProofTarget(target));
    info!("Offscreen QA ready at 1440x810 with the game HUD");
}
