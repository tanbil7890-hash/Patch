//! Askar's crate (`Comp 3`): Rhythm combat judge & World 1 nuclear candy alien
//! encounters, Candy Trading Stock Market simulation & UI, and Diabetes
//! blood-sugar lose condition.

use bevy::prelude::*;

pub mod demo;
pub mod diabetes;
pub mod market;
pub mod rhythm;
pub mod rng;
pub mod ui;

pub struct GameplayEconomyPlugin;

impl Plugin for GameplayEconomyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin).add_plugins((
            diabetes::DiabetesPlugin,
            market::MarketPlugin,
            rhythm::RhythmCombatPlugin,
            demo::GameplayDemoPlugin,
            ui::GameplayUiPlugin,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_core::{
        BloodSugarLevel, DemoClock, DemoDirectorPlugin, DemoMoment, GameMode,
        GingerbreadDestroyedEvent, NarrativeCue, SharedCorePlugin,
    };
    use std::time::Duration;

    const BANNED_AI_WORDS: [&str; 9] = [
        "delve",
        "tapestry",
        "testament",
        "a symphony of",
        "in the realm of",
        "embark",
        "unwavering",
        "a beacon of",
        "navigate the complexities",
    ];

    #[test]
    fn headless_smoke_test_boots_full_and_demo_modes() {
        for mode in [GameMode::Full, GameMode::Demo] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(mode)
                .add_plugins((SharedCorePlugin, DemoDirectorPlugin, GameplayEconomyPlugin));

            for _ in 0..10 {
                app.update();
            }

            assert!(app.world().contains_resource::<market::CandyMarket>());
            assert!(app.world().contains_resource::<diabetes::DiabetesState>());
            assert!(app.world().contains_resource::<rhythm::RhythmCombatState>());
        }
    }

    #[test]
    fn gingerbread_collapse_cascades_into_market_and_blood_sugar() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .add_plugins((SharedCorePlugin, GameplayEconomyPlugin));

        app.update();
        let initial_gngr = app
            .world()
            .resource::<market::CandyMarket>()
            .commodities[market::CommodityId::Gngr.index()]
            .price;
        let initial_sugar = app.world().resource::<BloodSugarLevel>().0;

        app.world_mut().write_message(GingerbreadDestroyedEvent {
            position: Vec3::new(10.0, 0.0, -4.0),
        });
        // Two frames so the sugar dust event propagates into BloodSugarLevel.
        app.update();
        app.update();

        let after_gngr = app
            .world()
            .resource::<market::CandyMarket>()
            .commodities[market::CommodityId::Gngr.index()]
            .price;
        let after_sugar = app.world().resource::<BloodSugarLevel>().0;

        assert!(after_gngr < initial_gngr * 0.86, "GNGR should plunge after collapse");
        assert!(after_sugar > initial_sugar, "sugar dust should raise blood sugar");
    }

    #[test]
    fn demo_mode_soak_test_twenty_full_loops_without_crash_or_drift() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Demo)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(50),
            ))
            .add_plugins((SharedCorePlugin, DemoDirectorPlugin, GameplayEconomyPlugin));

        let mut saw_rhythm_active = false;
        let mut saw_market_open = false;
        let mut saw_high_sugar = false;

        // 20 loops * ~123s = ~2460s => ~50,000 steps; fast in headless ECS!
        for _ in 0..52_000 {
            app.update();

            let moment = *app.world().resource::<DemoMoment>();
            if moment == DemoMoment::RhythmEncounter
                && app.world().resource::<rhythm::RhythmCombatState>().active.is_some()
            {
                saw_rhythm_active = true;
            }
            if moment == DemoMoment::MarketCrash
                && app.world().resource::<market::CandyMarket>().terminal_open
            {
                saw_market_open = true;
            }
            let sugar = app.world().resource::<BloodSugarLevel>().0;
            assert!(sugar.is_finite() && (0.0..=1.0).contains(&sugar));
            if sugar >= diabetes::CRITICAL_THRESHOLD {
                saw_high_sugar = true;
            }

            if app.world().resource::<DemoClock>().loops >= 20 {
                break;
            }
        }

        let loops = app.world().resource::<DemoClock>().loops;
        assert!(loops >= 20, "expected 20 completed demo loops, got {loops}");
        assert!(saw_rhythm_active, "demo should run rhythm encounter");
        assert!(saw_market_open, "demo should open market crash board");
        assert!(saw_high_sugar, "demo should spike blood sugar into critical band");
        // Demo must never soft-lock into GameOver.
        assert!(!app.world().resource::<diabetes::DiabetesState>().is_game_over());
    }

    #[test]
    fn copy_contains_zero_banned_ai_tell_words() {
        let mut samples: Vec<String> = Vec::new();
        for alien in rhythm::WORLD1_ALIENS {
            samples.push(alien.name.to_lowercase());
            samples.push(alien.subtitle.to_lowercase());
        }
        let mut m = market::CandyMarket::new(shared_core::config::DEMO_SEED);
        let _ = m.apply_gingerbread_destruction();
        let _ = m.apply_gingerbread_destruction();
        let _ = m.apply_gingerbread_destruction();
        m.apply_alien_defeated("Isotope Gummy Scout", 140.0);
        m.apply_sugar_panic();
        let _ = m.trigger_demo_crash();
        for h in &m.headlines {
            samples.push(h.to_lowercase());
        }
        for c in market::CommodityId::ALL {
            samples.push(c.name().to_lowercase());
            samples.push(c.sector().to_lowercase());
        }

        for text in &samples {
            for banned in BANNED_AI_WORDS {
                assert!(
                    !text.contains(banned),
                    "found banned AI-tell '{banned}' in '{text}'"
                );
            }
        }
    }

    #[derive(Resource, Default)]
    struct SeenCues(Vec<NarrativeCue>);

    fn collect_cues(mut reader: MessageReader<NarrativeCue>, mut seen: ResMut<SeenCues>) {
        for cue in reader.read() {
            seen.0.push(cue.clone());
        }
    }

    #[test]
    fn narrative_cues_flow_on_rhythm_and_market_events() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .init_resource::<SeenCues>()
            .add_plugins((SharedCorePlugin, GameplayEconomyPlugin))
            .add_systems(Update, collect_cues);

        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 0,
                demo_auto_play: true,
            });
        app.update();
        app.update();

        let seen = &app.world().resource::<SeenCues>().0;
        assert!(seen.contains(&NarrativeCue::RhythmEncounterStarted));
    }
}
