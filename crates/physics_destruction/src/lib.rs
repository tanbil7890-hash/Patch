//! Real-physics gingerbread destruction, debris, candy nukes and the Sour
//! Patch Kids mill workers. The valley, village, flight and camera live in
//! `world_3d_art`; this crate adds what breaks and what moves on the ground.
//!
//! * `destruction`: gingerbread houses built from ~30-60 supported pieces that
//!   fracture under `shared_core::DestroyAt` (guns, lasers, glaze bombs) and
//!   collapse in a chain reaction; sends `GingerbreadDestroyedEvent` and
//!   `NarrativeCue::GingerbreadCollapsed` once per house.
//! * `debris`: rigid-body debris and sugar-dust particles resting on the
//!   valley terrain, with hard caps so the demo stays smooth.
//! * `nukes`: Glaze glaze-bomb strikes that land as real `DestroyAt` blasts.
//! * `laborers`: Sour Patch Kids hauling sugar at the windmill.
//!
//! Pure Rust physics (no physics library), so it builds everywhere, including
//! the Apple Silicon demo Mac.

use bevy::prelude::*;
use shared_core::GameMode;

pub mod debris;
pub mod destruction;
pub mod laborers;
pub mod nukes;

/// System ordering inside this crate.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PhysicsSet {
    /// Break things and simulate debris.
    Destruction,
}

/// Ground height of the world at (x, z). Defaults to the valley terrain
/// (`world_3d_art::ground`).
#[derive(Resource, Clone)]
pub struct GroundHeight(pub fn(f32, f32) -> f32);

impl Default for GroundHeight {
    fn default() -> Self {
        GroundHeight(world_3d_art::ground)
    }
}

impl GroundHeight {
    pub fn at(&self, x: f32, z: f32) -> f32 {
        (self.0)(x, z)
    }
}

/// Where the full game places destructible gingerbread houses: open ground
/// beside the river, clear of the village houses (which sit about 12.7 m
/// from the river) and the scripted demo house.
pub const HOUSE_SITES: [(f32, f32, f32); 6] = [
    // (z along the valley, side of the river, distance from the river)
    (-60.0, -1.0, 27.0),
    (-36.0, 1.0, 28.0),
    (-10.0, 1.0, 30.0),
    (12.0, -1.0, 29.0),
    (40.0, 1.0, 27.0),
    (62.0, -1.0, 28.0),
];

/// World transform of a destructible house site, facing the river.
pub fn house_site_transform(i: usize) -> Transform {
    let (z, side, dist) = HOUSE_SITES[i % HOUSE_SITES.len()];
    let x = world_3d_art::river(z) + side * dist;
    let y = world_3d_art::ground(x, z);
    Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(if side > 0.0 {
        -std::f32::consts::FRAC_PI_2
    } else {
        std::f32::consts::FRAC_PI_2
    }))
}

// Keep the player's damage state while the scripted demo is on screen.
// Detached pieces and dust no longer inherit visibility from their house.
type HouseVisual = Or<(
    With<destruction::GingerbreadHouse>,
    With<debris::Debris>,
    With<debris::Particle>,
)>;

fn sync_destructible_houses(
    mut commands: Commands,
    mode: Res<GameMode>,
    mut previous: Local<Option<GameMode>>,
    assets: Res<destruction::HouseAssets>,
    mut visuals: Query<(&mut Visibility, Has<destruction::GingerbreadHouse>), HouseVisual>,
) {
    if *previous == Some(*mode) {
        return;
    }
    *previous = Some(*mode);
    let full = *mode == GameMode::Full;
    let mut placed = false;
    for (mut visibility, is_house) in &mut visuals {
        placed |= is_house;
        *visibility = if full {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if full && !placed {
        for i in 0..HOUSE_SITES.len() {
            destruction::spawn_house(
                &mut commands,
                &assets,
                house_site_transform(i),
                0xB15C_0000 + i as u64,
            );
        }
    }
}

// The paused physics readers must not pick up a demonstration blast on
// the next frame, even when a player takes control immediately.
fn discard_demo_impacts(
    mut hits: ResMut<Messages<shared_core::DestroyAt>>,
    mut collapses: ResMut<Messages<destruction::CollapseHouse>>,
    mut bursts: ResMut<Messages<debris::DebrisBurst>>,
) {
    hits.clear();
    collapses.clear();
    bursts.clear();
}

/// Winning a rhythm fight brings down the Glaze-held gingerbread house
/// nearest the camera: a licorice-laser hit at its base. (The fights are a
/// HUD game with no world position, so the house closest to the view stands in
/// for "the one the Glazers were holding".)
fn knock_down_house_on_win(
    mode: Res<GameMode>,
    mut last_mode: Local<GameMode>,
    mut cues: MessageReader<shared_core::NarrativeCue>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    houses: Query<(&Transform, &destruction::GingerbreadHouse)>,
    mut hits: MessageWriter<shared_core::DestroyAt>,
) {
    // A win can arrive late in Update, after this reader ran. Ignore that
    // final demo frame too, without consuming cues for any other reader.
    let previous = std::mem::replace(&mut *last_mode, *mode);
    if *mode == GameMode::Demo || previous == GameMode::Demo {
        cues.clear();
        return;
    }
    let wins = cues
        .read()
        .filter(|c| matches!(c, shared_core::NarrativeCue::RhythmEncounterWon))
        .count();
    if wins == 0 {
        return;
    }
    let eye = cameras
        .iter()
        .next()
        .map(|t| t.translation())
        .unwrap_or(Vec3::ZERO);
    if let Some(base) = nearest_standing_house(
        eye,
        houses.iter().map(|(t, h)| (t.translation, h.collapsed)),
    ) {
        hits.write(shared_core::DestroyAt {
            position: base + Vec3::Y * 1.0,
            radius: 6.0,
            force: 14.0,
        });
    }
}

/// Position of the closest house that hasn't collapsed yet.
pub fn nearest_standing_house(
    eye: Vec3,
    houses: impl Iterator<Item = (Vec3, bool)>,
) -> Option<Vec3> {
    houses
        .filter(|(_, collapsed)| !collapsed)
        .map(|(p, _)| p)
        .min_by(|a, b| a.distance_squared(eye).total_cmp(&b.distance_squared(eye)))
}

pub struct PhysicsDestructionPlugin;

impl Plugin for PhysicsDestructionPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .init_resource::<GroundHeight>()
            .configure_sets(
                Update,
                PhysicsSet::Destruction.run_if(resource_equals(GameMode::Full)),
            )
            .add_plugins((
                destruction::DestructionPlugin,
                debris::DebrisPlugin,
                nukes::NukePlugin,
                laborers::LaborersPlugin,
            ))
            .add_systems(
                Update,
                (sync_destructible_houses, knock_down_house_on_win)
                    .chain()
                    .after(world_3d_art::WorldUpdate)
                    .before(PhysicsSet::Destruction),
            )
            .add_systems(
                Last,
                discard_demo_impacts.run_if(resource_equals(GameMode::Demo)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_standing_house_skips_collapsed() {
        let houses = [
            (Vec3::new(1.0, 0.0, 0.0), true),
            (Vec3::new(5.0, 0.0, 0.0), false),
            (Vec3::new(9.0, 0.0, 0.0), false),
        ];
        assert_eq!(
            nearest_standing_house(Vec3::ZERO, houses.into_iter()),
            Some(Vec3::new(5.0, 0.0, 0.0))
        );
        assert_eq!(
            nearest_standing_house(Vec3::ZERO, [(Vec3::ONE, true)].into_iter()),
            None
        );
    }

    #[test]
    fn winning_a_fight_damages_the_nearest_house() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .add_plugins(PhysicsDestructionPlugin);
        app.update();
        app.world_mut()
            .write_message(shared_core::NarrativeCue::RhythmEncounterWon);
        let mut standing_before = 0;
        for (_, h) in app
            .world_mut()
            .query::<(Entity, &destruction::GingerbreadHouse)>()
            .iter(app.world())
        {
            standing_before += h.pieces_standing;
        }
        for _ in 0..30 {
            app.update();
        }
        let mut standing_after = 0;
        for (_, h) in app
            .world_mut()
            .query::<(Entity, &destruction::GingerbreadHouse)>()
            .iter(app.world())
        {
            standing_after += h.pieces_standing;
        }
        assert!(
            standing_after < standing_before,
            "{standing_after} !< {standing_before}"
        );
    }

    #[test]
    fn house_sites_sit_on_valley_ground() {
        for i in 0..HOUSE_SITES.len() {
            let t = house_site_transform(i);
            let g = world_3d_art::ground(t.translation.x, t.translation.z);
            assert!((t.translation.y - g).abs() < 1e-3);
            assert!(t.translation.is_finite());
        }
    }

    #[test]
    fn sites_are_spread_apart() {
        for i in 0..HOUSE_SITES.len() {
            for j in (i + 1)..HOUSE_SITES.len() {
                let d = house_site_transform(i)
                    .translation
                    .distance(house_site_transform(j).translation);
                assert!(d > 15.0, "sites {i} and {j} only {d} m apart");
            }
        }
    }

    #[test]
    fn demo_takeover_creates_sites_once_and_preserves_full_damage() {
        fn houses(app: &mut App, visibility: Visibility) -> Vec<(Entity, u32)> {
            let world = app.world_mut();
            let mut q = world.query::<(Entity, &destruction::GingerbreadHouse, &Visibility)>();
            let mut sites: Vec<_> = q
                .iter(world)
                .map(|(e, house, v)| {
                    assert_eq!(*v, visibility);
                    (e, house.pieces_standing)
                })
                .collect();
            sites.sort_by_key(|&(entity, _)| entity);
            sites
        }
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Demo)
            .add_plugins(PhysicsDestructionPlugin);
        app.update();
        assert!(houses(&mut app, Visibility::Hidden).is_empty());

        app.insert_resource(GameMode::Full);
        app.update();
        let initial = houses(&mut app, Visibility::Inherited);
        assert_eq!(initial.len(), HOUSE_SITES.len());
        app.world_mut()
            .write_message(destruction::CollapseHouse(initial[0].0));
        app.update();
        let damaged = houses(&mut app, Visibility::Inherited);
        assert!(damaged[0].1 < initial[0].1);

        app.insert_resource(GameMode::Demo);
        app.world_mut()
            .write_message(shared_core::NarrativeCue::RhythmEncounterWon);
        app.world_mut()
            .write_message(destruction::CollapseHouse(initial[1].0));
        app.world_mut().write_message(shared_core::DestroyAt {
            position: house_site_transform(2).translation,
            radius: 8.0,
            force: 50.0,
        });
        app.update();
        assert_eq!(houses(&mut app, Visibility::Hidden), damaged);
        let world = app.world_mut();
        let mut debris = world.query_filtered::<&Visibility, With<debris::Debris>>();
        assert!(debris.iter(world).next().is_some());
        assert!(debris.iter(world).all(|v| *v == Visibility::Hidden));

        // A late cue posted after the reader ran must stay in the demo.
        app.world_mut()
            .write_message(shared_core::NarrativeCue::RhythmEncounterWon);
        app.insert_resource(GameMode::Full);
        app.update();
        let restored = houses(&mut app, Visibility::Inherited);
        assert_eq!(restored.len(), initial.len());
        // The damaged house can resume its own staggered fall.
        assert_eq!(restored[0].0, damaged[0].0);
        assert_eq!(restored[1..], damaged[1..]);
    }

    #[test]
    fn full_mode_spawns_houses_demo_mode_does_not() {
        for (mode, want) in [(GameMode::Full, HOUSE_SITES.len()), (GameMode::Demo, 0)] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(mode)
                .add_plugins(PhysicsDestructionPlugin);
            for _ in 0..5 {
                app.update();
            }
            let n = app
                .world_mut()
                .query::<&destruction::GingerbreadHouse>()
                .iter(app.world())
                .count();
            assert_eq!(n, want, "{mode:?}");
        }
    }
}
