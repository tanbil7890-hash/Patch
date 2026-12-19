//! Jacob's crate (taken over by Shloak): movement & flight, gingerbread
//! destruction, open-world chunk streaming, and the demo hooks for the
//! flight-reveal and gingerbread-collapse moments.
//!
//! Pure Rust physics (no physics library) so it builds everywhere, including
//! the Apple Silicon demo Mac.

use bevy::prelude::*;

pub mod debris;
pub mod demo_hooks;
pub mod destruction;
pub mod flight;
pub mod world;

/// System ordering inside this crate.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PhysicsSet {
    /// Read input / demo autopilot into `FlightInput`.
    Input,
    /// Integrate the player's movement.
    Movement,
    /// Break things and simulate debris.
    Destruction,
    /// Stream world chunks around the player.
    World,
    /// Camera follows the player.
    Camera,
}

/// What the player (or the demo autopilot) wants this frame.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct FlightInput {
    /// x = strafe (right +), y = forward (+).
    pub move_axis: Vec2,
    /// Up (+) / down (-).
    pub lift: f32,
    /// Yaw / pitch look delta this frame, radians.
    pub look: Vec2,
    pub boost: bool,
    /// Toggle between walking and flying this frame.
    pub toggle_flight: bool,
    /// Jump (walking).
    pub jump: bool,
}

/// True while the demo autopilot drives `FlightInput` (player input ignored).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Autopilot(pub bool);

/// Ground height of the world at (x, z). Written by `world`, used by
/// `flight` (landing/collision) and `debris` (resting on the ground).
/// Default is flat ground at y = 0.
#[derive(Resource, Clone)]
pub struct GroundHeight(pub fn(f32, f32) -> f32);

impl Default for GroundHeight {
    fn default() -> Self {
        GroundHeight(|_, _| 0.0)
    }
}

impl GroundHeight {
    pub fn at(&self, x: f32, z: f32) -> f32 {
        (self.0)(x, z)
    }
}

pub struct PhysicsDestructionPlugin;

impl Plugin for PhysicsDestructionPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .init_resource::<FlightInput>()
            .init_resource::<Autopilot>()
            .init_resource::<GroundHeight>()
            .configure_sets(
                Update,
                (
                    PhysicsSet::Input,
                    PhysicsSet::Movement,
                    PhysicsSet::Destruction,
                    PhysicsSet::World,
                    PhysicsSet::Camera,
                )
                    .chain(),
            )
            .add_plugins((
                flight::FlightPlugin,
                destruction::DestructionPlugin,
                debris::DebrisPlugin,
                world::WorldPlugin,
                demo_hooks::DemoHooksPlugin,
            ));
    }
}
