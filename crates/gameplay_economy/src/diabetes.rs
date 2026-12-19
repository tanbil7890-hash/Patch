//! Diabetes blood-sugar lose condition and glycemic balance systems.
//!
//! Writes directly to `shared_core::BloodSugarLevel` (`0.0 = healthy`,
//! `1.0 = critical diabetes / lose condition`) and emits `NarrativeCue`
//! transitions with hysteresis so `audio_narrative` never gets spammed.

use bevy::prelude::*;
use shared_core::{
    BloodSugarLevel, DialogueActive, FlightVelocity, GameMode, GingerbreadDestroyedEvent,
    NarrativeCue,
};

/// Normalized `BloodSugarLevel` thresholds.
pub const ELEVATED_THRESHOLD: f32 = 0.30;
pub const WARNING_THRESHOLD: f32 = 0.55;
pub const WARNING_HYSTERESIS_RESET: f32 = 0.45;
pub const CRITICAL_THRESHOLD: f32 = 0.80;
pub const CRITICAL_HYSTERESIS_RESET: f32 = 0.70;
pub const GAME_OVER_THRESHOLD: f32 = 1.00;
/// Cap during DemoMode so the 2-minute stage tour hits critical tension
/// without soft-locking on a Game Over screen.
pub const DEMO_CRITICAL_CAP: f32 = 0.94;

/// Passive metabolic recovery per second when calm.
pub const BASE_CLEARANCE_PER_SEC: f32 = 0.008;
/// Additional clearance per second scaled by `FlightVelocity` (flying burns sugar).
pub const FLIGHT_CARDIO_SCALE: f32 = 0.0012;
pub const MAX_FLIGHT_CARDIO_PER_SEC: f32 = 0.035;
/// Ambient sugar dust inhaled whenever a gingerbread structure collapses.
pub const GINGERBREAD_DUST_SPIKE: f32 = 0.08;
/// Blood-sugar relief from one Bitter Tea / Insulin dose.
pub const BITTER_TEA_RELIEF: f32 = 0.26;
/// Starting healthy blood sugar (~110 mg/dL).
pub const STARTING_SUGAR_LEVEL: f32 = 0.08;
pub const STARTING_BITTER_TEA_DOSES: u32 = 2;

/// Clinical-feeling severity bands mapped from `BloodSugarLevel(0.0..=1.0)`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GlycemicBand {
    #[default]
    Stable,
    Elevated,
    Warning,
    Critical,
    GameOver,
}

impl GlycemicBand {
    pub fn from_level(level: f32) -> Self {
        if level >= GAME_OVER_THRESHOLD {
            Self::GameOver
        } else if level >= CRITICAL_THRESHOLD {
            Self::Critical
        } else if level >= WARNING_THRESHOLD {
            Self::Warning
        } else if level >= ELEVATED_THRESHOLD {
            Self::Elevated
        } else {
            Self::Stable
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stable => "STEADY",
            Self::Elevated => "ELEVATED",
            Self::Warning => "HIGH SUGAR",
            Self::Critical => "CRITICAL",
            Self::GameOver => "DIABETIC CRISIS",
        }
    }
}

/// Convert normalized `BloodSugarLevel(0.0..=1.0)` into readable `mg/dL`
/// (`85 mg/dL` fasting baseline -> `400 mg/dL` crisis).
pub fn level_to_mg_dl(level: f32) -> u32 {
    let clamped = level.clamp(0.0, 1.2);
    (85.0 + clamped * 315.0).round() as u32
}

/// Message sent by gameplay systems whenever an event spikes blood sugar.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct SugarSpikeEvent {
    pub amount: f32,
    pub cause: String,
}

/// Message sent when the player lowers blood sugar (Bitter Tea, flow state, etc.).
#[derive(Message, Debug, Clone, PartialEq)]
pub struct SugarReliefEvent {
    pub amount: f32,
    pub source: String,
}

/// Message emitted when the player resets after a Diabetes Game Over in Full mode.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartRunRequested;

/// Tracks glycemic status, hysteresis flags, Bitter Tea inventory, and cause of crisis.
#[derive(Resource, Debug, Clone)]
pub struct DiabetesState {
    pub band: GlycemicBand,
    pub peak_level: f32,
    pub bitter_tea_doses: u32,
    pub last_cause: String,
    pub warning_sent: bool,
    pub critical_sent: bool,
    pub game_over_sent: bool,
    pub pulse_timer: f32,
}

impl Default for DiabetesState {
    fn default() -> Self {
        Self {
            band: GlycemicBand::Stable,
            peak_level: STARTING_SUGAR_LEVEL,
            bitter_tea_doses: STARTING_BITTER_TEA_DOSES,
            last_cause: "Fasting baseline".to_string(),
            warning_sent: false,
            critical_sent: false,
            game_over_sent: false,
            pulse_timer: 0.0,
        }
    }
}

impl DiabetesState {
    pub fn reset(&mut self, blood_sugar: &mut BloodSugarLevel) {
        *self = Self::default();
        blood_sugar.0 = STARTING_SUGAR_LEVEL;
    }

    pub fn is_game_over(&self) -> bool {
        self.band == GlycemicBand::GameOver
    }
}

/// One frame of input to [`step_blood_sugar`].
#[derive(Debug, Clone, Copy, Default)]
pub struct SugarTick<'a> {
    /// Frame time, seconds.
    pub dt: f32,
    /// Player flight speed (m/s); flying burns sugar.
    pub flight_speed: f32,
    /// Dialogue on screen pauses spikes (outside the demo) and recovery.
    pub dialogue_active: bool,
    /// Demo mode caps the level below game over.
    pub demo_mode: bool,
    /// Sugar spikes this frame: (amount, cause).
    pub spikes: &'a [(f32, &'a str)],
    /// Sugar reliefs this frame.
    pub reliefs: &'a [f32],
}

/// Pure step function for blood-sugar dynamics so unit tests can verify every
/// threshold, hysteresis band, flight cardio burn, and lose condition without a window.
pub fn step_blood_sugar(
    level: &mut f32,
    state: &mut DiabetesState,
    tick: &SugarTick,
) -> Vec<NarrativeCue> {
    let SugarTick {
        dt,
        flight_speed,
        dialogue_active,
        demo_mode,
        spikes,
        reliefs,
    } = *tick;
    let mut cues = Vec::new();
    state.pulse_timer = (state.pulse_timer + dt.max(0.0)) % 60.0;

    if state.is_game_over() {
        return cues;
    }

    // Apply explicit reliefs (Bitter Tea / Insulin / rhythm cardio bonus) down to healthy fasting baseline.
    for &relief in reliefs {
        if relief > 0.0 {
            *level = (*level - relief).max(STARTING_SUGAR_LEVEL.min(*level));
        }
    }

    // The demo narrates the spikes as they happen. Full mode still pauses hazards.
    if demo_mode || !dialogue_active {
        for &(amount, cause) in spikes {
            if amount > 0.0 {
                *level += amount;
                if !cause.is_empty() {
                    state.last_cause = cause.to_string();
                }
            }
        }
    }

    if !dialogue_active {
        // Metabolic recovery + flight cardio burn.
        let cardio = (flight_speed.abs() * FLIGHT_CARDIO_SCALE).min(MAX_FLIGHT_CARDIO_PER_SEC);
        let clearance = (BASE_CLEARANCE_PER_SEC + cardio) * dt.max(0.0);
        // Only passively recover down to baseline so fasting stays around 85-100 mg/dL.
        if *level > STARTING_SUGAR_LEVEL {
            *level = (*level - clearance).max(STARTING_SUGAR_LEVEL);
        }
    }

    let max_cap = if demo_mode {
        DEMO_CRITICAL_CAP
    } else {
        GAME_OVER_THRESHOLD
    };
    *level = level.clamp(0.0, max_cap);

    if *level > state.peak_level {
        state.peak_level = *level;
    }

    // Threshold transitions with hysteresis.
    if *level < WARNING_HYSTERESIS_RESET {
        state.warning_sent = false;
    }
    if *level < CRITICAL_HYSTERESIS_RESET {
        state.critical_sent = false;
    }

    if *level >= GAME_OVER_THRESHOLD && !state.game_over_sent && !demo_mode {
        state.game_over_sent = true;
        state.critical_sent = true;
        state.warning_sent = true;
        cues.push(NarrativeCue::DiabetesGameOver);
    } else if *level >= CRITICAL_THRESHOLD && !state.critical_sent {
        state.critical_sent = true;
        state.warning_sent = true;
        cues.push(NarrativeCue::SugarCritical);
    } else if *level >= WARNING_THRESHOLD && !state.warning_sent {
        state.warning_sent = true;
        cues.push(NarrativeCue::SugarWarning);
    }

    state.band = GlycemicBand::from_level(*level);
    cues
}

pub struct DiabetesPlugin;

impl Plugin for DiabetesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SugarSpikeEvent>()
            .add_message::<SugarReliefEvent>()
            .add_message::<RestartRunRequested>()
            .init_resource::<DiabetesState>()
            .add_systems(
                Startup,
                init_starting_blood_sugar.run_if(crate::economy_enabled),
            )
            .add_systems(
                Update,
                (
                    gingerbread_sugar_dust_system,
                    update_blood_sugar_system,
                    game_over_restart_input_system,
                )
                    .chain()
                    .in_set(crate::Stage::Sugar)
                    .in_set(crate::EconomyUpdate)
                    .run_if(crate::economy_enabled),
            );
    }
}

fn init_starting_blood_sugar(mut sugar: ResMut<BloodSugarLevel>) {
    if sugar.0 <= 0.0 {
        sugar.0 = STARTING_SUGAR_LEVEL;
    }
}

fn gingerbread_sugar_dust_system(
    mut collapsed: MessageReader<GingerbreadDestroyedEvent>,
    mut spikes: MessageWriter<SugarSpikeEvent>,
) {
    let count = collapsed.read().count();
    if count > 0 {
        spikes.write(SugarSpikeEvent {
            amount: GINGERBREAD_DUST_SPIKE * (count as f32).min(3.0),
            cause: "Inhaled gingerbread fallout dust".to_string(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn update_blood_sugar_system(
    host: Option<Res<crate::DemoOnlyEconomy>>,
    time: Res<Time>,
    mode: Res<GameMode>,
    dialogue: Res<DialogueActive>,
    flight: Res<FlightVelocity>,
    mut sugar: ResMut<BloodSugarLevel>,
    mut state: ResMut<DiabetesState>,
    mut spike_reader: MessageReader<SugarSpikeEvent>,
    mut relief_reader: MessageReader<SugarReliefEvent>,
    mut cues: MessageWriter<NarrativeCue>,
) {
    let spike_events: Vec<SugarSpikeEvent> = spike_reader.read().cloned().collect();
    let spike_refs: Vec<(f32, &str)> = spike_events
        .iter()
        .map(|s| (s.amount, s.cause.as_str()))
        .collect();
    let reliefs: Vec<f32> = relief_reader.read().map(|r| r.amount).collect();

    let emitted = step_blood_sugar(
        &mut sugar.0,
        &mut state,
        &SugarTick {
            dt: time.delta_secs(),
            flight_speed: match crate::activity(host.as_deref(), *mode) {
                None | Some(crate::CampaignActivity::Flight) => flight.0,
                _ => 0.,
            },
            dialogue_active: dialogue.0,
            demo_mode: *mode == GameMode::Demo,
            spikes: &spike_refs,
            reliefs: &reliefs,
        },
    );

    for cue in emitted {
        cues.write(cue);
    }
}

fn game_over_restart_input_system(
    host: Option<Res<crate::DemoOnlyEconomy>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mode: Res<GameMode>,
    mut state: ResMut<DiabetesState>,
    mut sugar: ResMut<BloodSugarLevel>,
    mut restart_writer: MessageWriter<RestartRunRequested>,
) {
    if host.is_some() || *mode != GameMode::Full || !state.is_game_over() {
        return;
    }
    let Some(keys) = keys else { return };
    if keys.just_pressed(KeyCode::KeyR) {
        state.reset(&mut sugar);
        restart_writer.write(RestartRunRequested);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mg_dl_mapping_is_monotonic_and_clinically_readable() {
        assert_eq!(level_to_mg_dl(0.0), 85);
        assert!(level_to_mg_dl(WARNING_THRESHOLD) >= 250);
        assert!(level_to_mg_dl(CRITICAL_THRESHOLD) >= 330);
        assert_eq!(level_to_mg_dl(1.0), 400);
    }

    #[test]
    fn thresholds_emit_cues_once_with_hysteresis() {
        let mut level = STARTING_SUGAR_LEVEL;
        let mut state = DiabetesState::default();

        // Cross into warning band.
        let cues = step_blood_sugar(
            &mut level,
            &mut state,
            &SugarTick {
                dt: 0.016,
                spikes: &[(0.52, "Surplus taffy binge")],
                ..Default::default()
            },
        );
        assert_eq!(cues, vec![NarrativeCue::SugarWarning]);
        assert_eq!(state.band, GlycemicBand::Warning);

        // Staying in warning band does NOT re-emit warning.
        let cues = step_blood_sugar(
            &mut level,
            &mut state,
            &SugarTick {
                dt: 0.016,
                ..Default::default()
            },
        );
        assert!(cues.is_empty());

        // Cross into critical band.
        let cues = step_blood_sugar(
            &mut level,
            &mut state,
            &SugarTick {
                dt: 0.016,
                spikes: &[(0.28, "Nuclear candy fallout")],
                ..Default::default()
            },
        );
        assert_eq!(cues, vec![NarrativeCue::SugarCritical]);
        assert_eq!(state.band, GlycemicBand::Critical);

        // Drop below warning hysteresis reset using Bitter Tea, then spike again.
        let _ = step_blood_sugar(
            &mut level,
            &mut state,
            &SugarTick {
                dt: 0.016,
                reliefs: &[0.50],
                ..Default::default()
            },
        );
        assert!(!state.warning_sent);
        assert!(!state.critical_sent);

        let cues = step_blood_sugar(
            &mut level,
            &mut state,
            &SugarTick {
                dt: 0.016,
                spikes: &[(0.30, "Second sugar spike")],
                ..Default::default()
            },
        );
        assert_eq!(cues, vec![NarrativeCue::SugarWarning]);
    }

    #[test]
    fn hitting_one_triggers_game_over_in_full_mode_but_caps_in_demo_mode() {
        let mut demo_level = 0.70;
        let mut demo_state = DiabetesState::default();
        let demo_cues = step_blood_sugar(
            &mut demo_level,
            &mut demo_state,
            &SugarTick {
                dt: 0.016,
                demo_mode: true,
                spikes: &[(0.60, "Demo crash spike")],
                ..Default::default()
            },
        );
        assert!((demo_level - DEMO_CRITICAL_CAP).abs() < 1e-4);
        assert_eq!(demo_state.band, GlycemicBand::Critical);
        assert_eq!(demo_cues, vec![NarrativeCue::SugarCritical]);

        let mut full_level = 0.70;
        let mut full_state = DiabetesState::default();
        let full_cues = step_blood_sugar(
            &mut full_level,
            &mut full_state,
            &SugarTick {
                dt: 0.016,
                spikes: &[(0.40, "Unchecked frosting overload")],
                ..Default::default()
            },
        );
        assert!((full_level - 1.0).abs() < 1e-4);
        assert_eq!(full_state.band, GlycemicBand::GameOver);
        assert_eq!(full_cues, vec![NarrativeCue::DiabetesGameOver]);
        assert_eq!(full_state.last_cause, "Unchecked frosting overload");
    }

    #[test]
    fn flight_velocity_accelerates_glycemic_recovery() {
        let mut idle_level = 0.50;
        let mut idle_state = DiabetesState::default();
        let mut flying_level = 0.50;
        let mut flying_state = DiabetesState::default();

        for _ in 0..60 {
            step_blood_sugar(
                &mut idle_level,
                &mut idle_state,
                &SugarTick {
                    dt: 1.0 / 60.0,
                    ..Default::default()
                },
            );
            step_blood_sugar(
                &mut flying_level,
                &mut flying_state,
                &SugarTick {
                    dt: 1.0 / 60.0,
                    flight_speed: 25.0,
                    ..Default::default()
                },
            );
        }
        assert!(
            flying_level < idle_level - 0.01,
            "expected flight cardio burn: flying={flying_level} idle={idle_level}"
        );
    }

    #[test]
    fn dialogue_active_pauses_sugar_spikes() {
        let mut level = 0.40;
        let mut state = DiabetesState::default();
        let cues = step_blood_sugar(
            &mut level,
            &mut state,
            &SugarTick {
                dt: 0.5,
                dialogue_active: true,
                spikes: &[(0.70, "Cutscene hazard")],
                ..Default::default()
            },
        );
        assert!((level - 0.40).abs() < 1e-5);
        assert!(cues.is_empty());
    }
}
