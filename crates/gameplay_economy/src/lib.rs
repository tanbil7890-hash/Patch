//! Gameplay systems: the beat-synced rhythm combat judge and World 1 candy
//! alien encounters, the candy trading stock market and its UI, and the
//! blood-sugar lose condition.

use bevy::prelude::*;

pub mod demo;
pub mod diabetes;
pub mod market;
pub mod rhythm;
pub mod rng;
pub mod ui;

/// The host selects one activity before EconomyUpdate. Demo and standalone
/// games continue to use their own controls and the demo director.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CampaignActivity {
    #[default]
    Off,
    Flight,
    Market,
    Battle,
}

#[derive(Resource, Default)]
pub struct DemoOnlyEconomy {
    pub hidden: bool,
    pub campaign: CampaignActivity,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EconomyUpdate;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Stage {
    Board,
    Combat,
    Sugar,
}

fn activity(
    host: Option<&DemoOnlyEconomy>,
    mode: shared_core::GameMode,
) -> Option<CampaignActivity> {
    host.filter(|_| mode == shared_core::GameMode::Full)
        .map(|h| h.campaign)
}

fn hotkeys_enabled(show: Option<Res<shared_core::Presenting>>) -> bool {
    !show.is_some_and(|s| s.active && s.slides_on_screen)
}

fn economy_enabled(hosted: Option<Res<DemoOnlyEconomy>>, mode: Res<shared_core::GameMode>) -> bool {
    activity(hosted.as_deref(), *mode) != Some(CampaignActivity::Off)
}

fn market_enabled(hosted: Option<Res<DemoOnlyEconomy>>, mode: Res<shared_core::GameMode>) -> bool {
    matches!(
        activity(hosted.as_deref(), *mode),
        None | Some(CampaignActivity::Market)
    )
}

fn combat_enabled(hosted: Option<Res<DemoOnlyEconomy>>, mode: Res<shared_core::GameMode>) -> bool {
    matches!(
        activity(hosted.as_deref(), *mode),
        None | Some(CampaignActivity::Battle)
    )
}

fn campaign_terminal(
    host: Option<Res<DemoOnlyEconomy>>,
    mode: Res<shared_core::GameMode>,
    mut market: ResMut<market::CandyMarket>,
) {
    if let Some(activity) = activity(host.as_deref(), *mode) {
        let show = activity == CampaignActivity::Market;
        if market.terminal_open != show {
            market.terminal_open = show;
        }
    }
}

pub struct GameplayEconomyPlugin;

impl Plugin for GameplayEconomyPlugin {
    fn build(&self, app: &mut App) {
        // Resolve orders and combat before applying their sugar effects so
        // changing pages after the set never drops a last-frame hit.
        app.configure_sets(Update, (Stage::Board, Stage::Combat, Stage::Sugar).chain())
            .add_systems(
                Update,
                campaign_terminal.in_set(EconomyUpdate).before(Stage::Board),
            );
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
    fn hosted_full_leaves_courier_input_alone_and_hides_the_demo_hud_on_exit() {
        fn check_panels(app: &mut App, display: Display) {
            let world = app.world_mut();
            let mut panels = world.query_filtered::<&Node, With<ui::EconomyPanel>>();
            assert_eq!(panels.iter(world).count(), 4);
            assert!(panels.iter(world).all(|node| node.display == display));
        }

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<DemoOnlyEconomy>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(200),
            ))
            .add_plugins((DemoDirectorPlugin, GameplayEconomyPlugin));
        app.update();
        let initial_ticks = app.world().resource::<market::CandyMarket>().tick_count;
        for key in [KeyCode::KeyE, KeyCode::KeyM, KeyCode::KeyC, KeyCode::KeyQ] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
        }
        app.update();
        app.insert_resource(ButtonInput::<KeyCode>::default());
        for _ in 0..3 {
            app.update();
        }
        check_panels(&mut app, Display::None);
        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        assert!(combat.active.is_none());
        assert_eq!(combat.equipped_weapon, rhythm::CandyWeapon::default());
        let market = app.world().resource::<market::CandyMarket>();
        assert!(!market.terminal_open);
        assert_eq!(market.cash, market::STARTING_CASH);
        assert_eq!(market.tick_count, initial_ticks);

        app.insert_resource(GameMode::Demo)
            .insert_resource(DemoMoment::MarketCrash);
        app.update();
        app.update();
        check_panels(&mut app, Display::Flex);
        assert!(app.world().resource::<market::CandyMarket>().terminal_open);
        app.world_mut().resource_mut::<DemoOnlyEconomy>().hidden = true;
        app.update();
        check_panels(&mut app, Display::None);
        app.world_mut().resource_mut::<DemoOnlyEconomy>().hidden = false;
        app.update();
        check_panels(&mut app, Display::Flex);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        check_panels(&mut app, Display::None);
        app.update(); // Allow the independent demo exit reader to consume the message.
        assert!(!app.world().resource::<market::CandyMarket>().terminal_open);
    }

    fn campaign_app(page: CampaignActivity) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(DemoOnlyEconomy {
                campaign: page,
                ..default()
            })
            .insert_resource(GameMode::Full)
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(200),
            ))
            .add_plugins((DemoDirectorPlugin, GameplayEconomyPlugin));
        app.update();
        app
    }

    fn tap(app: &mut App, keys: &[KeyCode]) {
        let mut input = ButtonInput::default();
        for &key in keys {
            input.press(key);
        }
        app.insert_resource(input);
        app.update();
        app.insert_resource(ButtonInput::<KeyCode>::default());
    }

    fn visible_panels(app: &mut App) -> usize {
        let world = app.world_mut();
        let mut panels = world.query_filtered::<&Node, With<ui::EconomyPanel>>();
        panels
            .iter(world)
            .filter(|p| p.display == Display::Flex)
            .count()
    }

    #[test]
    fn campaign_routes_only_the_current_pages_controls_and_panels() {
        use KeyCode::*;
        let mut app = campaign_app(CampaignActivity::Flight);
        let ticks = app.world().resource::<market::CandyMarket>().tick_count;
        tap(
            &mut app,
            &[KeyM, KeyE, KeyC, KeyI, KeyQ, KeyU, KeyB, KeyH, BracketLeft],
        );
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(visible_panels(&mut app), 0);
        let board = app.world().resource::<market::CandyMarket>();
        assert!(board.tick_count > ticks && !board.terminal_open && !board.packed_snack);
        assert_eq!(board.cash, market::STARTING_CASH);
        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        assert!(combat.active.is_none());
        assert_eq!(combat.judge_offset_secs, 0.);
        assert_eq!(combat.equipped_weapon, rhythm::CandyWeapon::default());

        app.world_mut().resource_mut::<DemoOnlyEconomy>().campaign = CampaignActivity::Market;
        tap(&mut app, &[KeyM, KeyE, KeyC, KeyB, Digit2]);
        assert_eq!(visible_panels(&mut app), 2);
        let board = app.world().resource::<market::CandyMarket>();
        assert!(board.terminal_open && board.packed_snack);
        assert_eq!(board.holdings[1], 1);
        let remaining = board.cash;
        tap(&mut app, &[KeyC, KeyI]);
        assert_eq!(
            app.world().resource::<market::CandyMarket>().cash,
            remaining
        );
        assert_eq!(
            app.world()
                .resource::<diabetes::DiabetesState>()
                .bitter_tea_doses,
            1
        );
        assert!(app
            .world()
            .resource::<rhythm::RhythmCombatState>()
            .active
            .is_none());

        app.world_mut().resource_mut::<DemoOnlyEconomy>().campaign = CampaignActivity::Battle;
        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 0,
                demo_auto_play: false,
            });
        tap(&mut app, &[KeyM, KeyC, KeyU, KeyQ, KeyB, KeyI]);
        assert_eq!(visible_panels(&mut app), 2);
        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        assert_eq!(combat.active.as_ref().unwrap().player_shield, 125.);
        assert_eq!(combat.equipped_weapon, rhythm::CandyWeapon::default());
        let board = app.world().resource::<market::CandyMarket>();
        assert_eq!(board.cash, remaining);
        assert!(!board.terminal_open && !board.packed_snack);
        app.world_mut().resource_mut::<DemoOnlyEconomy>().hidden = true;
        app.update();
        assert_eq!(visible_panels(&mut app), 0);
    }

    #[test]
    fn campaign_cannot_restart_the_host_on_r() {
        let mut app = campaign_app(CampaignActivity::Market);
        app.world_mut().write_message(diabetes::SugarSpikeEvent {
            amount: 1.1,
            cause: "test".into(),
        });
        app.update();
        tap(&mut app, &[KeyCode::KeyR]);
        assert!(app
            .world()
            .resource::<diabetes::DiabetesState>()
            .is_game_over());
        assert_eq!(visible_panels(&mut app), 2);
    }

    fn enter_battle(app: &mut App, alien_index: usize) {
        use shared_core::{ActiveBeatmap, BeatNote, Beatmap, SongPosition};
        let req = rhythm::StartEncounterRequest {
            alien_index,
            demo_auto_play: false,
        };
        app.world_mut().write_message(req);
        app.world_mut().write_message(req);
        app.insert_resource(SongPosition {
            playing: true,
            bpm: 100.,
            seconds: 35.,
            ..default()
        });
        app.insert_resource(ActiveBeatmap(Some(Beatmap {
            name: "battle_w1".into(),
            bpm: 128.,
            offset_secs: 0.,
            notes: (8..88)
                .map(|i| BeatNote {
                    lane: (i % 4) as u8,
                    beat: i as f64,
                })
                .collect(),
        })));
        app.update();
        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        let enc = combat.active.as_ref().unwrap();
        assert!(enc.using_fallback_chart && !enc.auto_play);
        assert_eq!(enc.misses, 0);
        app.insert_resource(SongPosition {
            playing: true,
            bpm: 128.,
            ..default()
        });
        app.update();
    }

    #[test]
    fn campaign_assist_is_optional_and_credits_three_unique_wins() {
        let mut app = campaign_app(CampaignActivity::Battle);
        app.init_resource::<SeenCues>()
            .add_systems(Update, collect_cues.after(EconomyUpdate));
        for alien in 0..3 {
            enter_battle(&mut app, alien);
            let enc = app
                .world()
                .resource::<rhythm::RhythmCombatState>()
                .active
                .as_ref()
                .unwrap();
            assert!(!enc.using_fallback_chart && !enc.auto_play);
            let key = rhythm::LANE_KEYS[enc.beatmap.notes[0].lane as usize];
            app.world_mut()
                .resource_mut::<shared_core::SongPosition>()
                .seconds = 3.75;
            tap(&mut app, &[key]);
            assert_eq!(
                app.world()
                    .resource::<rhythm::RhythmCombatState>()
                    .active
                    .as_ref()
                    .unwrap()
                    .perfects,
                1
            );
            tap(&mut app, &[KeyCode::KeyH]);
            for i in 1..=125 {
                app.world_mut()
                    .resource_mut::<shared_core::SongPosition>()
                    .seconds = 3.75 + i as f64 * 0.2;
                app.update();
            }
            let combat = app.world().resource::<rhythm::RhythmCombatState>();
            assert!(combat.active.is_none());
            assert_eq!(
                (combat.encounters_won, combat.encounters_lost),
                (alien as u32 + 1, 0)
            );
        }
        let cues = &app.world().resource::<SeenCues>().0;
        assert_eq!(
            cues.iter()
                .filter(|c| **c == NarrativeCue::RhythmEncounterStarted)
                .count(),
            3
        );
        assert_eq!(
            cues.iter()
                .filter(|c| **c == NarrativeCue::RhythmEncounterWon)
                .count(),
            3
        );
    }

    #[test]
    fn campaign_idle_player_loses_exactly_once() {
        let mut app = campaign_app(CampaignActivity::Battle);
        enter_battle(&mut app, 0);
        for i in 1..=140 {
            app.world_mut()
                .resource_mut::<shared_core::SongPosition>()
                .seconds = i as f64 * 0.2;
            app.update();
        }
        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        assert!(combat.active.is_none());
        assert_eq!((combat.encounters_won, combat.encounters_lost), (0, 1));
    }

    #[test]
    fn gingerbread_collapse_cascades_into_market_and_blood_sugar() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .add_plugins((SharedCorePlugin, GameplayEconomyPlugin));

        app.update();
        let initial_gngr = app.world().resource::<market::CandyMarket>().commodities
            [market::CommodityId::Gngr.index()]
        .price;
        let initial_sugar = app.world().resource::<BloodSugarLevel>().0;

        app.world_mut().write_message(GingerbreadDestroyedEvent {
            position: Vec3::new(10.0, 0.0, -4.0),
        });
        // Two frames so the sugar dust event propagates into BloodSugarLevel.
        app.update();
        app.update();

        let after_gngr = app.world().resource::<market::CandyMarket>().commodities
            [market::CommodityId::Gngr.index()]
        .price;
        let after_sugar = app.world().resource::<BloodSugarLevel>().0;

        assert!(
            after_gngr < initial_gngr * 0.86,
            "GNGR should plunge after collapse"
        );
        assert!(
            after_sugar > initial_sugar,
            "sugar dust should raise blood sugar"
        );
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

        // 20 loops of the ~3 minute tour at 50 ms steps, plus headroom.
        let steps = (DemoMoment::total_tour_secs() * 20.0 / 0.05 * 1.1) as usize;
        for _ in 0..steps {
            app.update();

            let moment = *app.world().resource::<DemoMoment>();
            if moment == DemoMoment::RhythmEncounter
                && app
                    .world()
                    .resource::<rhythm::RhythmCombatState>()
                    .active
                    .is_some()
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
        assert!(
            saw_high_sugar,
            "demo should spike blood sugar into critical band"
        );
        // Demo must never soft-lock into GameOver.
        assert!(!app
            .world()
            .resource::<diabetes::DiabetesState>()
            .is_game_over());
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

        app.update();
        let blue_before = app.world().resource::<market::CandyMarket>().commodities
            [market::CommodityId::Fizz.index()]
        .price;

        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 0,
                demo_auto_play: true,
            });
        app.update();
        app.update();

        let seen = &app.world().resource::<SeenCues>().0;
        assert!(seen.contains(&NarrativeCue::RhythmEncounterStarted));
        assert!(
            seen.contains(&NarrativeCue::GlazeWave),
            "starting a Glazer wave must emit NarrativeCue::GlazeWave"
        );

        let blue_after = app.world().resource::<market::CandyMarket>().commodities
            [market::CommodityId::Fizz.index()]
        .price;
        assert!(
            blue_after < blue_before * 0.92,
            "targeting Blue Raspberry should dip BLUE index: before={blue_before}, after={blue_after}"
        );
    }

    #[test]
    fn hot_adopts_external_beatmap_and_skips_already_past_notes() {
        use shared_core::{ActiveBeatmap, BeatNote, Beatmap, SongPosition};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ))
            .add_plugins((SharedCorePlugin, GameplayEconomyPlugin));

        // Start encounter with no external beatmap yet (falls back initially).
        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 0,
                demo_auto_play: false,
            });
        app.update();
        assert!(
            app.world()
                .resource::<rhythm::RhythmCombatState>()
                .active
                .as_ref()
                .unwrap()
                .using_fallback_chart
        );

        // Next frame: song is already playing at 1.5s and the `ActiveBeatmap` arrives.
        app.world_mut().resource_mut::<SongPosition>().playing = true;
        app.world_mut().resource_mut::<SongPosition>().seconds = 1.5;
        app.world_mut().resource_mut::<SongPosition>().bpm = 120.0;
        app.world_mut().resource_mut::<ActiveBeatmap>().0 = Some(Beatmap {
            name: "late_arrival".to_string(),
            bpm: 120.0, // 0.5s per beat
            offset_secs: 0.0,
            notes: vec![
                BeatNote { beat: 0.0, lane: 0 }, // 0.0s (past -> Skipped)
                BeatNote { beat: 2.0, lane: 1 }, // 1.0s (past -> Skipped)
                BeatNote { beat: 5.0, lane: 2 }, // 2.5s (future -> Pending)
            ],
        });
        app.update();

        let enc = app
            .world()
            .resource::<rhythm::RhythmCombatState>()
            .active
            .as_ref()
            .unwrap();
        assert!(!enc.using_fallback_chart);
        assert_eq!(enc.beatmap.name, "late_arrival");
        assert_eq!(enc.note_states[0], rhythm::NoteState::Skipped);
        assert_eq!(enc.note_states[1], rhythm::NoteState::Skipped);
        assert_eq!(enc.note_states[2], rhythm::NoteState::Pending);
        assert_eq!(
            enc.misses, 0,
            "already-past notes must be Skipped, not Missed"
        );
    }

    #[test]
    fn surplus_candy_and_bitter_tea_fallback_chain() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ))
            .add_plugins((SharedCorePlugin, GameplayEconomyPlugin));

        // Start encounter and damage shield so we can verify snack shield restore.
        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 0,
                demo_auto_play: false,
            });
        app.update();
        app.world_mut()
            .resource_mut::<rhythm::RhythmCombatState>()
            .active
            .as_mut()
            .unwrap()
            .player_shield = 40.0;

        // Spike sugar high first so Bitter Tea relief is clearly observable.
        app.world_mut().resource_mut::<BloodSugarLevel>().0 = 0.70;
        app.world_mut()
            .write_message(market::MarketOrderEvent::ConsumeSurplusCandy);
        app.update();
        app.update();

        let shield = app
            .world()
            .resource::<rhythm::RhythmCombatState>()
            .active
            .as_ref()
            .unwrap()
            .player_shield;
        assert!(
            (shield - 65.0).abs() < 1e-3,
            "expected +25 shield, got {shield}"
        );
        assert!(app.world().resource::<BloodSugarLevel>().0 > 0.80);

        // Give 1 INSL share so we can test: 2 doses -> 1 INSL share -> emergency cash.
        let insl_idx = market::CommodityId::Insl.index();
        app.world_mut()
            .resource_mut::<market::CandyMarket>()
            .buy(insl_idx, 1)
            .unwrap();
        let start_doses = app
            .world()
            .resource::<diabetes::DiabetesState>()
            .bitter_tea_doses;
        assert_eq!(start_doses, 2);

        // 1st & 2nd tea consume Bitter Tea doses.
        for expected_left in [1, 0] {
            app.world_mut().resource_mut::<BloodSugarLevel>().0 = 0.70;
            app.world_mut()
                .write_message(market::MarketOrderEvent::RedeemBitterTea);
            app.update();
            app.update();
            assert_eq!(
                app.world()
                    .resource::<diabetes::DiabetesState>()
                    .bitter_tea_doses,
                expected_left
            );
            assert!(app.world().resource::<BloodSugarLevel>().0 < 0.50);
        }

        // 3rd tea consumes the INSL share.
        app.world_mut().resource_mut::<BloodSugarLevel>().0 = 0.70;
        app.world_mut()
            .write_message(market::MarketOrderEvent::RedeemBitterTea);
        app.update();
        app.update();
        assert_eq!(
            app.world().resource::<market::CandyMarket>().holdings[insl_idx],
            0
        );
        assert!(app.world().resource::<BloodSugarLevel>().0 < 0.50);

        // 4th tea falls back to emergency cash purchase.
        let cash_before = app.world().resource::<market::CandyMarket>().cash;
        let insl_price = app.world().resource::<market::CandyMarket>().commodities[insl_idx].price;
        app.world_mut().resource_mut::<BloodSugarLevel>().0 = 0.70;
        app.world_mut()
            .write_message(market::MarketOrderEvent::RedeemBitterTea);
        app.update();
        app.update();
        let cash_after = app.world().resource::<market::CandyMarket>().cash;
        assert!(
            (cash_after - (cash_before - insl_price)).abs() < 1e-2,
            "expected emergency INSL purchase of {insl_price}, cash {cash_before} -> {cash_after}"
        );
        assert!(app.world().resource::<BloodSugarLevel>().0 < 0.50);
    }

    #[test]
    fn dialogue_active_pauses_market_rhythm_and_blood_sugar() {
        use shared_core::DialogueActive;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(100),
            ))
            .add_plugins((SharedCorePlugin, GameplayEconomyPlugin));

        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 0,
                demo_auto_play: false,
            });
        app.update();

        app.world_mut().resource_mut::<DialogueActive>().0 = true;
        let ticks_before = app.world().resource::<market::CandyMarket>().tick_count;
        let sugar_before = app.world().resource::<BloodSugarLevel>().0;
        let clock_before = app
            .world()
            .resource::<rhythm::RhythmCombatState>()
            .active
            .as_ref()
            .unwrap()
            .local_clock_secs;

        app.world_mut().write_message(diabetes::SugarSpikeEvent {
            amount: 0.40,
            cause: "Paused cutscene spike".to_string(),
        });
        for _ in 0..20 {
            app.update();
        }

        assert_eq!(
            app.world().resource::<market::CandyMarket>().tick_count,
            ticks_before,
            "market ticks should pause while DialogueActive"
        );
        assert!(
            (app.world().resource::<BloodSugarLevel>().0 - sugar_before).abs() < 1e-5,
            "blood sugar spikes should pause while DialogueActive"
        );
        let enc = app
            .world()
            .resource::<rhythm::RhythmCombatState>()
            .active
            .as_ref()
            .unwrap();
        assert!(
            (enc.local_clock_secs - clock_before).abs() < 1e-5,
            "rhythm clock should pause while DialogueActive"
        );
        assert_eq!(enc.misses, 0);
    }

    #[test]
    fn exit_demo_requested_resets_market_diabetes_and_combat() {
        use shared_core::demo::ExitDemoRequested;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Demo)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(50),
            ))
            .add_plugins((SharedCorePlugin, DemoDirectorPlugin, GameplayEconomyPlugin));

        // Starting the tour with a campaign loadout must not change its tuning.
        {
            let mut combat = app.world_mut().resource_mut::<rhythm::RhythmCombatState>();
            combat.weapon_tier = 3;
            combat.judge_offset_secs = 0.04;
            combat.encounters_won = 2;
        }
        app.update();
        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        assert_eq!(combat.weapon_tier, 1);
        assert!(combat.judge_offset_secs.abs() < 1e-6);
        assert_eq!(combat.encounters_won, 2);

        // Advance into rhythm encounter & dirty market/sugar state.
        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 0,
                demo_auto_play: false,
            });
        app.world_mut().resource_mut::<BloodSugarLevel>().0 = 0.85;
        app.world_mut()
            .resource_mut::<market::CandyMarket>()
            .terminal_open = true;
        app.world_mut().resource_mut::<market::CandyMarket>().cash = 123.0;
        app.update();

        app.world_mut()
            .resource_mut::<rhythm::RhythmCombatState>()
            .weapon_tier = 3;
        // Simulate Escape leaving demo mode.
        *app.world_mut().resource_mut::<GameMode>() = GameMode::Full;
        app.world_mut().write_message(ExitDemoRequested);
        app.update();

        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        assert_eq!(combat.weapon_tier, 1);
        assert!(combat.active.is_none());
        assert!(!app.world().resource::<market::CandyMarket>().terminal_open);
        assert!(
            (app.world().resource::<market::CandyMarket>().cash - market::STARTING_CASH).abs()
                < 1e-3
        );
        assert!(
            (app.world().resource::<BloodSugarLevel>().0 - diabetes::STARTING_SUGAR_LEVEL).abs()
                < 1e-4
        );
        assert!(app
            .world()
            .resource::<demo::GameplayDemoTracker>()
            .last_moment
            .is_none());
    }

    #[test]
    fn restart_run_requested_resets_all_gameplay_state_after_game_over() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameMode::Full)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ))
            .add_plugins((SharedCorePlugin, GameplayEconomyPlugin));

        app.world_mut()
            .write_message(rhythm::StartEncounterRequest {
                alien_index: 1,
                demo_auto_play: false,
            });
        app.world_mut().resource_mut::<market::CandyMarket>().cash = 42.0;
        app.world_mut()
            .resource_mut::<rhythm::RhythmCombatState>()
            .weapon_tier = 3;
        app.world_mut()
            .resource_mut::<rhythm::RhythmCombatState>()
            .encounters_won = 2;
        app.world_mut().write_message(diabetes::SugarSpikeEvent {
            amount: 1.5,
            cause: "Test diabetic crisis".to_string(),
        });
        app.update();
        app.update();
        assert!(app
            .world()
            .resource::<diabetes::DiabetesState>()
            .is_game_over());

        // Reset via RestartRunRequested (same path as pressing [R] on Game Over).
        let mut d_state = diabetes::DiabetesState::default();
        d_state.reset(&mut app.world_mut().resource_mut::<BloodSugarLevel>());
        app.world_mut().insert_resource(d_state);
        app.world_mut().write_message(diabetes::RestartRunRequested);
        app.update();

        assert!(!app
            .world()
            .resource::<diabetes::DiabetesState>()
            .is_game_over());
        assert!(
            (app.world().resource::<BloodSugarLevel>().0 - diabetes::STARTING_SUGAR_LEVEL).abs()
                < 1e-4
        );
        assert!(
            (app.world().resource::<market::CandyMarket>().cash - market::STARTING_CASH).abs()
                < 1e-3
        );
        let combat = app.world().resource::<rhythm::RhythmCombatState>();
        assert!(combat.active.is_none());
        assert_eq!(combat.weapon_tier, 1);
        assert_eq!(combat.encounters_won, 0);
    }
}
