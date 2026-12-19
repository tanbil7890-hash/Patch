//! Presentation shared with the campaign host. The flight and demo clocks
//! remain independent so spending time in a briefing cannot advance a run.
use crate::flight::{gate, route, Presentation, COUNT, START};
use crate::village::MILL;
use bevy::prelude::*;

#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct CampaignView {
    pub active: bool,
    pub chapter: usize,
    pub lock_controls: bool,
    pub battle: bool,
    pub market: bool,
    pub finale: bool,
    pub cleared: usize,
}

/// World-space min/max pairs for the currently standing gingerbread houses.
/// The host updates this from physics before WorldUpdate.
#[derive(Resource, Default)]
pub struct HouseTargets(pub Vec<(Vec3, Vec3)>);

// Offsets from the launch heading, then absolute height. Keep the same
// longitudinal spacing as Berry Bend and bend gently over the rooftops.
const MINT_MILL: [(f32, f32); COUNT] = [
    (0.5, 6.8),
    (1.6, 7.3),
    (4.25, 8.8),
    (6.4, 10.1),
    (5.1, 8.8),
    (2.5, 7.55),
    (-0.4, 6.6),
    (-0.9, 7.2),
    (1.7, 8.3),
];
const HONEYBELL: [(f32, f32); COUNT] = [
    (-0.7, 7.),
    (-1.5, 7.55),
    (0.2, 7.95),
    (3.9, 9.7),
    (5.3, 11.1),
    (2.5, 9.0),
    (0.8, 7.3),
    (3.95, 8.1),
    (6.9, 9.7),
];

pub(crate) fn ring(chapter: usize, i: usize) -> Vec3 {
    let (dx, y) = match chapter {
        1 => MINT_MILL[i],
        2 => HONEYBELL[i],
        _ => return gate(i),
    };
    Vec3::new(route(START).x + dx, y, gate(i).z)
}

// Sample at launch time too, so the beam always starts at the moving wing gun.
pub(crate) fn battle_plane(t: f32) -> Transform {
    Transform::from_xyz(1.9 * (t * 0.79).sin(), 6.55 + 0.48 * (t * 1.27).cos(), 15.)
        .with_rotation(Quat::from_rotation_z(0.2 * (t * 1.1).sin()))
}

impl CampaignView {
    pub(crate) fn locked(&self) -> bool {
        self.active && self.lock_controls
    }

    pub(crate) fn shot(&self, view: &mut Presentation) {
        let t = view.shot;
        let look = |eye, target| Transform::from_translation(eye).looking_at(target, Vec3::Y);
        let drift = (t * 0.17).sin();
        if self.battle {
            view.plane = battle_plane(t);
            view.camera = look(
                Vec3::new(0.75 * drift, 10.2, 26.5),
                Vec3::new(-0.75, 4.8, 2.),
            );
            return;
        }
        if self.market {
            view.plane_visible = false;
            // A slow overhead sweep along the river leaves the exchange in view.
            view.camera = look(
                Vec3::new(11. * (t * 0.11).sin(), 19.5 + 2. * drift, 21.),
                Vec3::new(0., 1.5, 0.),
            );
            return;
        }
        // The left third is reserved for the chapter card. Each departure
        // frames a different stretch of river, with a close pass for the finale.
        let (eye, target) = if self.finale {
            (
                Vec3::new(12. + 3. * drift, 13., 25.),
                Vec3::new(-3., 4., 0.),
            )
        } else {
            match self.chapter {
                1 => (MILL + Vec3::new(-17., 9. + drift, 15.), MILL + Vec3::Y * 5.),
                2 => (
                    Vec3::new(-13., 16., -25. + 3. * drift),
                    Vec3::new(1., 6., -45.),
                ),
                _ => (
                    Vec3::new(-3. + 2. * drift, 11., 44.),
                    Vec3::new(3., 5., 18.),
                ),
            }
        };
        view.camera = look(eye, target);
        let depth = if self.finale { 5.8 } else { 7.6 };
        let offset = Vec3::new(
            0.25 * depth + 0.26 * drift,
            0.4 + 0.23 * (1.1 * t).sin(),
            -depth,
        );
        let yaw = if self.finale {
            2.22
        } else {
            1.04 + 0.22 * self.chapter.min(2) as f32
        };
        view.plane = Transform::from_translation(view.camera.transform_point(offset))
            .with_rotation(
                view.camera.rotation
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        yaw + 0.11 * (0.62 * t).sin(),
                        0.04,
                        -0.18 + 0.16 * (0.9 * t).sin(),
                    ),
            );
    }
}
