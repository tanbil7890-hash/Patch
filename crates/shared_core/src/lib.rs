//! Shared config, events and components. Add new cross-crate types here FIRST,
//! push to `main`, then announce in team chat (Skeleton-First Rule).
pub mod config;

use bevy::prelude::*;

/// Emitted on every rhythm-grid beat.
#[derive(Event, Debug, Clone, Copy)]
pub struct BeatEvent {
    pub index: u64,
}

/// Player flight speed (drives macOS fan modulation).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct FlightVelocity(pub f32);

/// 0.0 = healthy, 1.0 = critical diabetes (lose condition).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct BloodSugarLevel(pub f32);

#[derive(Event, Debug, Clone, Copy)]
pub struct GingerbreadDestroyedEvent {
    pub position: Vec3,
}

/// Full game vs. quick guided demo (see PROJECT_PLAN.md section 8).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    #[default]
    Full,
    Demo,
}

impl GameMode {
    pub fn from_args() -> Self {
        if std::env::args().any(|a| a == "--demo") {
            GameMode::Demo
        } else {
            GameMode::Full
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_mode_is_full() {
        assert_eq!(GameMode::default(), GameMode::Full);
    }
}
