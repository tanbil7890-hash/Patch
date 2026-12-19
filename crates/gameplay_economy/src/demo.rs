//! Demo Mode coordinator for `gameplay_economy`.
//!
//! Reacts cleanly to `shared_core::DemoMoment` transitions so the live 2-minute
//! presentation and 20-run soak test hit Moments #3 (Rhythm Encounter) and #5
//! (Market Crash + Blood-Sugar Spike) deterministically every single loop.

use bevy::prelude::*;
use shared_core::{
    config::DEMO_SEED, BloodSugarLevel, DemoClock, DemoMoment, ExitDemoRequested, GameMode,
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
        app.init_resource::<GameplayDemoTracker>().add_systems(
            Update,
            (
                sync_demo_moment_system.run_if(resource_equals(GameMode::Demo)),
                handle_exit_demo_system,
            ),
        );
    }
}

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
                combat.clear();
                combat.next_alien_index = 0;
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
                let crash_cue = market.trigger_demo_crash();
                cues.write(crash_cue);
                spikes.write(SugarSpikeEvent {
                    amount: 0.42,
                    cause: "Candy market panic + frosting fallout".to_string(),
                });
            }
            DemoMoment::EndCard => {
                combat.clear();
                market.terminal_open = false;
            }
        }
    }

    // Halfway through Moment #5, deliver the critical blood-sugar peak so judges clearly see
    // the consequence of the player's destruction and combat unfolding on the glucometer.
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
        combat.clear();
    }
}
