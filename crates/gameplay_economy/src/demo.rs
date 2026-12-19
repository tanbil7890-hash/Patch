//! Demo Mode coordinator for `gameplay_economy`.
//!
//! Reacts cleanly to `shared_core::DemoMoment` transitions so the live 3-minute
//! presentation and 20-run soak test hit Moments #3 (Rhythm Encounter) and #5
//! (Market Crash + Blood-Sugar Spike) deterministically every single loop.

use bevy::prelude::*;
use shared_core::{
    config::DEMO_SEED, demo::ExitDemoRequested, BloodSugarLevel, DemoClock, DemoMoment, GameMode,
    NarrativeCue,
};

use crate::diabetes::{DiabetesState, SugarSpikeEvent};
use crate::market::CandyMarket;
use crate::rhythm::{RhythmCombatState, StartEncounterRequest};

#[derive(Resource, Debug, Default)]
pub struct GameplayDemoTracker {
    pub last_moment: Option<DemoMoment>,
    pub crash_aftershock_sent: bool,
}

pub struct GameplayDemoPlugin;

impl Plugin for GameplayDemoPlugin {
    fn build(&self, app: &mut App) {
        if !app
            .world()
            .contains_resource::<Messages<ExitDemoRequested>>()
        {
            app.add_message::<ExitDemoRequested>();
        }
        app.init_resource::<GameplayDemoTracker>().add_systems(
            Update,
            (
                sync_demo_moment_system.run_if(resource_equals(GameMode::Demo)),
                handle_exit_demo_system,
            )
                .in_set(crate::EconomyUpdate),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_demo_moment_system(
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    mut tracker: ResMut<GameplayDemoTracker>,
    mut market: ResMut<CandyMarket>,
    mut diabetes: ResMut<DiabetesState>,
    mut sugar: ResMut<BloodSugarLevel>,
    mut combat: ResMut<RhythmCombatState>,
    mut starts: MessageWriter<StartEncounterRequest>,
    mut spikes: MessageWriter<SugarSpikeEvent>,
    mut cues: MessageWriter<NarrativeCue>,
) {
    let entered = tracker.last_moment != Some(*moment);
    if entered {
        tracker.last_moment = Some(*moment);
        tracker.crash_aftershock_sent = false;

        match *moment {
            DemoMoment::TitleCard => {
                // Clean deterministic reset at the start of every demo loop (soak-test safe!).
                market.reset(DEMO_SEED);
                market.terminal_open = false;
                diabetes.reset(&mut sugar);
                // Each lap starts with stock gear and neutral calibration.
                // Lifetime totals are used to verify one win per demo lap.
                *combat = RhythmCombatState {
                    encounters_won: combat.encounters_won,
                    encounters_lost: combat.encounters_lost,
                    ..default()
                };
            }
            DemoMoment::FlightReveal => {
                market.terminal_open = false;
                combat.clear();
            }
            DemoMoment::GingerbreadCollapse => {
                market.terminal_open = false;
                combat.clear();
                // Ensure the market feels the gingerbread shock even if physics hasn't emitted yet.
                if market.houses_destroyed == 0 {
                    if let Some(cue) = market.apply_gingerbread_destruction() {
                        cues.write(cue);
                    }
                    spikes.write(SugarSpikeEvent {
                        amount: 0.14,
                        cause: "Gingerbread district collapse dust".to_string(),
                    });
                }
            }
            DemoMoment::RhythmEncounter => {
                market.terminal_open = false;
                // Auto-play by default for unattended soak runs; D/F/J/K takes live control instantly.
                starts.write(StartEncounterRequest {
                    alien_index: 0,
                    demo_auto_play: true,
                });
            }
            DemoMoment::SourPatchBeat => {
                // Clear combat & market panels so the quiet Sour Patch emotional beat breathes.
                combat.clear();
                market.terminal_open = false;
            }
            DemoMoment::MarketCrash => {
                combat.clear();
                // The narrative director already plays the sting on this transition.
                market.trigger_demo_crash();
                spikes.write(SugarSpikeEvent {
                    amount: 0.46,
                    cause: "Candy market panic + frosting fallout".to_string(),
                });
            }
            DemoMoment::EndCard => {
                combat.clear();
                market.terminal_open = false;
            }
        }
    }

    // Halfway through the market crash, deliver the critical blood-sugar peak so
    // the glucometer clearly shows the cost of the destruction and combat.
    if *moment == DemoMoment::MarketCrash
        && !tracker.crash_aftershock_sent
        && clock.in_moment >= 4.5
    {
        tracker.crash_aftershock_sent = true;
        spikes.write(SugarSpikeEvent {
            amount: 0.42, // must push past CRITICAL_THRESHOLD (0.80) so the critical cue fires; DEMO_CRITICAL_CAP still clamps
            cause: "Post-crash glycemic surge".to_string(),
        });
    }
}

fn handle_exit_demo_system(
    mut exits: MessageReader<ExitDemoRequested>,
    mut tracker: ResMut<GameplayDemoTracker>,
    mut market: ResMut<CandyMarket>,
    mut diabetes: ResMut<DiabetesState>,
    mut sugar: ResMut<BloodSugarLevel>,
    mut combat: ResMut<RhythmCombatState>,
) {
    if exits.read().next().is_some() {
        tracker.last_moment = None;
        tracker.crash_aftershock_sent = false;
        market.reset(DEMO_SEED.wrapping_add(1));
        market.terminal_open = false;
        diabetes.reset(&mut sugar);
        *combat = default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diabetes::{DiabetesPlugin, GlycemicBand};
    use bevy::ecs::message::Messages;
    use shared_core::{DialogueActive, SharedCorePlugin};

    #[test]
    fn narrated_crash_has_two_spikes_and_no_duplicate_sting_without_demo_director() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins((SharedCorePlugin, DiabetesPlugin, GameplayDemoPlugin))
            .init_resource::<DemoClock>()
            .init_resource::<CandyMarket>()
            .init_resource::<RhythmCombatState>()
            .add_message::<StartEncounterRequest>()
            .insert_resource(GameMode::Demo)
            .insert_resource(DemoMoment::MarketCrash)
            .insert_resource(DialogueActive(true))
            .insert_resource(BloodSugarLevel(0.01));

        // Allow a frame for each message to reach the independently scheduled reader.
        app.update();
        app.update();
        assert!(app.world().resource::<CandyMarket>().terminal_open);
        assert!((app.world().resource::<BloodSugarLevel>().0 - 0.47).abs() < 1e-5);
        assert!(app.world().resource::<Messages<NarrativeCue>>().is_empty());

        app.world_mut().resource_mut::<DemoClock>().in_moment = 4.5;
        app.update();
        app.update();
        let peak = app.world().resource::<BloodSugarLevel>().0;
        assert_eq!(GlycemicBand::from_level(peak), GlycemicBand::Critical);
        app.update();
        assert_eq!(app.world().resource::<BloodSugarLevel>().0, peak);

        app.insert_resource(GameMode::Full);
        app.world_mut().write_message(ExitDemoRequested);
        app.update();
        assert!(!app.world().resource::<CandyMarket>().terminal_open);
        assert_eq!(
            app.world().resource::<DiabetesState>().band,
            GlycemicBand::Stable
        );
    }
}
