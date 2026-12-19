//! Keep Cargo runs, direct binaries, and the offline demo package on the same asset root.
use bevy::prelude::*;
use std::path::PathBuf;

pub fn plugin() -> AssetPlugin {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(directory) = exe.parent() {
            paths.push(directory.join("assets"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(cwd.join("assets"));
    }
    paths.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
    let root = paths
        .into_iter()
        .find(|path| path.join("valley/glider.glb").is_file())
        .unwrap_or_else(|| PathBuf::from("assets"));
    AssetPlugin {
        file_path: root.to_string_lossy().into_owned(),
        ..default()
    }
}
