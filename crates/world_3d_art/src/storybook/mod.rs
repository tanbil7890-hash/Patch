//! A separate stage for each chapter of World 1. Only the current set is
//! resident. Neither the tour nor a campaign briefing enters a story set.
use crate::{geometry::*, CampaignView, Flight, Page, Presentation};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;

mod infirmary;
mod meadow;
mod strike;
mod yard;

pub(super) fn install(app: &mut App) {
    app.init_resource::<StoryShot>().add_systems(
        Update,
        (strike::animate, infirmary::place_water).after(crate::WorldUpdate),
    );
}

const ORIGIN: Vec3 = Vec3::new(2304., 0., 0.);

#[derive(Resource, Default, Debug)]
pub struct StoryShot {
    pub scene: String,
    pub seconds: f32,
    pub line: usize,
    pub chapter: u8,
}

pub fn chapter_of(id: &str) -> u8 {
    match id {
        "prologue" | "gumdrop_flats" | "refinery_line" | "lemmy_wrappers" | "hint_ch1" => 1,
        "first_trade" | "glaze_posters" | "licorice_laser" | "laser_take" | "laser_sure"
        | "hint_ch2" => 2,
        "glaze_night_raid" | "old_tart_story" | "hint_ch3" => 3,
        "strike_vote" | "strike_market" | "strike_wait" | "strike_now" | "hint_ch4" => 4,
        "sugar_moon" | "world1_end" | "hint_ch5" | "hint_end" => 5,
        _ if id.starts_with("prologue_") => 1,
        _ if id.starts_with("ch2_") || id.starts_with("trade_") => 2,
        _ if id.starts_with("ch3_") => 3,
        _ if id.starts_with("ch4_") => 4,
        _ if id.starts_with("ch5_") => 5,
        _ => 0,
    }
}

pub(super) fn frame(shot: &StoryShot) -> (Vec3, Vec3, f32) {
    let (c, id, t) = (shot.chapter, shot.scene.as_str(), shot.seconds);
    match c {
        1 | 2 => meadow::shot(c, id, t),
        3 => infirmary::shot(c, id, t),
        4 => yard::shot(c, id, t),
        _ => strike::shot(id, t, shot.line),
    }
}

#[derive(Component)]
pub(super) struct Drift(f32);

fn setting(c: u8, set: &mut Batch, lights: &mut Batch) {
    let (ground, hills, cap) = match c {
        1 => (0xe5a9b7, 0x92759b, 0xffdfd6),
        2 => (0x75515a, 0x5f5577, 0xfad0a6),
        3 => (0x9b879d, 0x626283, 0xd8c4d7),
        4 => (0x896575, 0x736080, 0xf0baad),
        _ => (0x59455c, 0x383856, 0x9895c0),
    };
    let mut dice = Dice(0x25cc18a1 + c as u64);
    set.box_at(
        Vec3::new(0., -0.158, 0.),
        Vec3::new(275., 0.3, 275.),
        Quat::IDENTITY,
        ground,
    );
    for i in 0..48 {
        let angle = TAU * i as f32 / 48.;
        let center = Vec3::new(angle.cos(), 0., angle.sin()) * dice.range(69., 96.);
        let width = dice.range(8., 21.);
        let h = dice.range(7., 20.);
        let size = Vec3::new(width, h, width);
        set.sweet(center, size, Quat::IDENTITY, pigment(hills), 15);
        set.sweet(
            center + Vec3::Y * h * 0.39,
            size * Vec3::new(0.83, 0.64, 0.83),
            Quat::IDENTITY,
            pigment(cap),
            15,
        );
    }
    match c {
        1 | 2 => meadow::build(c, set, lights),
        3 => infirmary::build(c, set, lights),
        4 => yard::build(c, set, lights),
        _ => strike::build(set, lights),
    }
}

fn footlights(chapter: u8) -> &'static [(f32, f32, f32)] {
    match chapter {
        1 => &[
            (-4., 3., 3.),
            (5., 3., -6.),
            (10., 4., -21.),
            (15., 3., -21.),
        ],
        2 => &[
            (0., 4., 2.),
            (14., 3., 4.),
            (-13., 3., 5.),
            (31., 5., 3.),
            (-3., 3., 6.),
        ],
        3 => &[(0., 3.4, -1.4), (-21., 3.8, 3.8), (20., 2.7, 0.)],
        4 => &[
            (0., 4., 3.),
            (12., 3., 2.),
            (-15., 3., 3.),
            (22., 4., -9.),
            (-16., 5., -10.),
            (22., 4., -14.),
        ],
        _ => &[
            (0., 6.4, 5.1),
            (-4., 7.5, -7.8),
            (18., 3.4, 8.),
            (-18., 3.3, 6.),
            (14., 2.5, 11.),
        ],
    }
}

// A private, distant stage leaves the entire playable valley untouched.
// Hiding scenery by recursive despawn also releases chapter-specific meshes.
pub fn stage(
    mut commands: Commands,
    mut view: ResMut<Presentation>,
    flight: Res<Flight>,
    campaign: Res<CampaignView>,
    mut book: ResMut<StoryShot>,
    mut previous: Local<(u8, Option<Entity>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut drift: Query<(&Drift, &mut Transform)>,
) {
    let chapter = if !view.demo && flight.page == Page::Story && !campaign.active {
        chapter_of(&book.scene)
    } else {
        0
    };
    book.chapter = chapter;
    if previous.0 != chapter {
        if let Some(id) = previous.1.take() {
            commands.entity(id).despawn();
        }
        previous.0 = chapter;
        if chapter > 0 {
            let mut set = Batch::default();
            let mut lights = Batch::default();
            setting(chapter, &mut set, &mut lights);
            let scenic = materials.add(StandardMaterial {
                perceptual_roughness: 0.78,
                cull_mode: None,
                ..default()
            });
            let glow = materials.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                ..default()
            });
            let mut root = commands.spawn((
                Name::new("World 1"),
                Transform::from_translation(ORIGIN),
                Visibility::Inherited,
            ));
            previous.1 = Some(root.id());
            root.with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(set.mesh())),
                    MeshMaterial3d(scenic.clone()),
                ));
                p.spawn((
                    Mesh3d(meshes.add(lights.mesh())),
                    MeshMaterial3d(glow.clone()),
                    NotShadowCaster,
                ));
                for &(x, y, z) in footlights(chapter) {
                    p.spawn((
                        PointLight {
                            color: rgb(0xffbe7b),
                            range: 8.5,
                            intensity: 17500.,
                            radius: 0.48,
                            ..default()
                        },
                        Transform::from_xyz(x, y, z),
                    ));
                }
                let mut dust = Batch::default();
                let mut d = Dice(0xa13f8c);
                for _ in 0..117 {
                    let at = Vec3::new(d.range(-32., 32.), d.range(-0.4, 14.), d.range(-17., 18.));
                    let size = d.range(0.011, 0.033);
                    dust.sweet(
                        at,
                        Vec3::splat(size),
                        Quat::IDENTITY,
                        Vec3::new(1.8, 1.15, 0.85),
                        5,
                    );
                }
                let dust = meshes.add(dust.mesh());
                for angle in [0., 2.1, 4.2] {
                    p.spawn((
                        Drift(angle),
                        Mesh3d(dust.clone()),
                        MeshMaterial3d(glow.clone()),
                        NotShadowCaster,
                    ));
                }
                if chapter == 3 {
                    infirmary::water(p, &mut meshes, scenic.clone());
                }
                if chapter == 5 {
                    strike::props(p, &mut meshes, scenic, glow);
                }
            });
        }
    }
    if chapter == 0 {
        return;
    }
    let (eye, target, fov) = frame(&book);
    view.camera = Transform::from_translation(ORIGIN + eye).looking_at(ORIGIN + target, Vec3::Y);
    view.plane_visible = false;
    view.fov = fov.to_radians();
    for (phase, mut tr) in &mut drift {
        let t = phase.0 + view.object_time * 0.25;
        tr.rotation = Quat::from_rotation_y(phase.0);
        tr.translation = Vec3::new(1.3 * t.sin(), 1.1 * (1.3 * t).cos(), 0.7 * t.cos());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_world_scene_has_a_finite_camera_above_the_stage() {
        let scripts = [
            include_str!("../../../../assets/story/world1.story"),
            include_str!("../../../../assets/story/world1_ch2.story"),
            include_str!("../../../../assets/story/world1_ch3.story"),
            include_str!("../../../../assets/story/world1_ch4.story"),
            include_str!("../../../../assets/story/world1_ch5.story"),
            include_str!("../../../../assets/story/hints.story"),
        ];
        let mut seen = [false; 5];
        for id in scripts
            .iter()
            .flat_map(|file| file.lines().filter_map(|s| s.strip_prefix("== ")))
        {
            let chapter = chapter_of(id);
            assert!((1..=5).contains(&chapter), "unrouted {id}");
            seen[chapter as usize - 1] = true;
            for (seconds, line) in [(0., 0), (4., 2), (16., 8), (90., 22), (600., 50)] {
                let (eye, target, fov) = frame(&StoryShot {
                    scene: id.into(),
                    seconds,
                    line,
                    chapter,
                });
                assert!(
                    eye.is_finite()
                        && eye.y > 0.
                        && target.is_finite()
                        && eye.distance(target) > 0.25,
                    "{id}: {eye:?} -> {target:?}"
                );
                assert!((15.0..=85.0).contains(&fov), "{id}: {fov}");
            }
        }
        assert!(seen.into_iter().all(|x| x));
    }
}
