//! Beat-synced 4-lane rhythm combat judge, candy weapons & lasers, and
//! World 1 color-targeting Glazer alien encounters.
//!
//! Reads `shared_core::SongPosition` and `shared_core::ActiveBeatmap` whenever
//! `audio_narrative` is driving playback, and falls back smoothly to a built-in
//! deterministic 128 BPM World 1 chart + internal clock so encounters always
//! remain playable and testable in isolation.

use bevy::prelude::*;
use shared_core::{
    config::DEMO_SEED, ActiveBeatmap, BeatNote, Beatmap, DialogueActive, GameMode, NarrativeCue,
    SongPosition,
};

use crate::diabetes::{DiabetesState, RestartRunRequested, SugarReliefEvent, SugarSpikeEvent};
use crate::market::{CandyMarket, CandySnackBuffEvent};
use crate::rng::SeededRng;

/// Hand-tuned symmetric hit windows (seconds).
pub const PERFECT_WINDOW_SECS: f64 = 0.055;
pub const GOOD_WINDOW_SECS: f64 = 0.115;
pub const BAD_WINDOW_SECS: f64 = 0.165;
/// Notes further past the judge line than this count as a Miss.
pub const MISS_AFTER_SECS: f64 = 0.165;
/// How far ahead (in seconds) notes scroll onto the rhythm highway.
pub const HIGHWAY_LOOKAHEAD_SECS: f64 = 1.8;
/// Count-in before beat 0 when using the internal fallback clock.
pub const FALLBACK_COUNTIN_SECS: f64 = -1.25;
/// Calibration clamp for live projector/audio latency (`[` and `]`).
pub const MAX_OFFSET_SECS: f64 = 0.15;
/// Maximum Color-Team weapon upgrade tier.
pub const MAX_WEAPON_TIER: u32 = 4;

pub const LANE_KEYS: [KeyCode; 4] = [KeyCode::KeyD, KeyCode::KeyF, KeyCode::KeyJ, KeyCode::KeyK];
pub const LANE_LABELS: [&str; 4] = ["D", "F", "J", "K"];

/// Candy colors mapped to the 4 rhythm lanes. Our heroes are every color;
/// the Glaze absurdly targets specific candy colors as "incorrect" on their
/// single-color pink chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CandyColor {
    CherryRed = 0,
    LemonYellow = 1,
    SourGreen = 2,
    BlueRaspberry = 3,
}

impl CandyColor {
    pub const ALL: [CandyColor; 4] = [
        Self::CherryRed,
        Self::LemonYellow,
        Self::SourGreen,
        Self::BlueRaspberry,
    ];

    pub const fn lane(self) -> u8 {
        self as u8
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::CherryRed => "Cherry Red",
            Self::LemonYellow => "Lemon Yellow",
            Self::SourGreen => "Sour Green",
            Self::BlueRaspberry => "Blue Raspberry",
        }
    }

    pub const fn key_label(self) -> &'static str {
        LANE_LABELS[self as usize]
    }
}

/// Player candy weapons & beat-synced lasers.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CandyWeapon {
    #[default]
    LicoriceLaser,
    SprinkleMinigun,
    RockCandyRifle,
    GumballCannon,
}

impl CandyWeapon {
    pub const ALL: [CandyWeapon; 4] = [
        Self::LicoriceLaser,
        Self::SprinkleMinigun,
        Self::RockCandyRifle,
        Self::GumballCannon,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::LicoriceLaser => "Licorice-Laser Beam",
            Self::SprinkleMinigun => "Sprinkle Minigun",
            Self::RockCandyRifle => "Rock-Candy Rifle",
            Self::GumballCannon => "Gumball Cannon",
        }
    }

    pub const fn fire_verb(self) -> &'static str {
        match self {
            Self::LicoriceLaser => "LICORICE LASER!",
            Self::SprinkleMinigun => "SPRINKLE BURST!",
            Self::RockCandyRifle => "ROCK-CANDY CRACK!",
            Self::GumballCannon => "GUMBALL CANNON!",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|w| *w == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Damage multipliers `(perfect_dmg, good_dmg, railgun_charge_gain)`.
    pub const fn stats(self) -> (f32, f32, f32) {
        match self {
            Self::LicoriceLaser => (13.0, 7.5, 0.16),
            Self::SprinkleMinigun => (11.0, 9.5, 0.13),
            Self::RockCandyRifle => (15.5, 6.5, 0.14),
            Self::GumballCannon => (14.0, 8.5, 0.15),
        }
    }
}

/// Emitted whenever a beat-synced candy gun, laser beam, railgun, or grenade fires.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct WeaponFireEvent {
    pub weapon: CandyWeapon,
    pub lane: u8,
    pub railgun_overcharge: bool,
    pub jawbreaker_grenade: bool,
    pub color_counter: bool,
    pub damage: f32,
}

/// World 1 color-targeting Glazer alien encounter templates.
#[derive(Debug, Clone, Copy)]
pub struct AlienTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub targeted_color: CandyColor,
    pub enemy_weapon: &'static str,
    pub max_hp: f32,
    pub bounty: f32,
    pub bpm: f64,
}

pub const WORLD1_ALIENS: [AlienTemplate; 3] = [
    AlienTemplate {
        id: "w1_glazer_herald",
        name: "Glaze Herald Scout",
        subtitle: "Ruled Blue Raspberry 'incorrect' by squinting",
        targeted_color: CandyColor::BlueRaspberry,
        enemy_weapon: "Frosting Laser",
        max_hp: 195.0,
        bounty: 140.0,
        bpm: 128.0,
    },
    AlienTemplate {
        id: "w1_glazer_sorter",
        name: "Glaze Sorter Warden",
        subtitle: "Declared Sour Green a flavor of mistake",
        targeted_color: CandyColor::SourGreen,
        enemy_weapon: "Glaze Bomb",
        max_hp: 245.0,
        bounty: 220.0,
        bpm: 128.0,
    },
    AlienTemplate {
        id: "w1_glazer_overlord",
        name: "Plutonium Glaze Overlord",
        subtitle: "Enforces a one-color pink chart with frosting lasers",
        targeted_color: CandyColor::LemonYellow,
        enemy_weapon: "Frosting Laser Barrage",
        max_hp: 310.0,
        bounty: 350.0,
        bpm: 128.0,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitGrade {
    Perfect,
    Good,
    Bad,
    Miss,
}

impl HitGrade {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Perfect => "PERFECT",
            Self::Good => "GOOD",
            Self::Bad => "OFF-BEAT",
            Self::Miss => "MISS",
        }
    }

    pub const fn accuracy_weight(self) -> f32 {
        match self {
            Self::Perfect => 1.0,
            Self::Good => 0.72,
            Self::Bad => 0.30,
            Self::Miss => 0.0,
        }
    }

    pub const fn score_points(self) -> u64 {
        match self {
            Self::Perfect => 300,
            Self::Good => 175,
            Self::Bad => 50,
            Self::Miss => 0,
        }
    }
}

/// Pure hit-window judge. Returns `None` if the note is outside the catch window.
pub fn judge_timing_delta(delta_secs: f64) -> Option<HitGrade> {
    let abs = delta_secs.abs();
    if abs <= PERFECT_WINDOW_SECS {
        Some(HitGrade::Perfect)
    } else if abs <= GOOD_WINDOW_SECS {
        Some(HitGrade::Good)
    } else if abs <= BAD_WINDOW_SECS {
        Some(HitGrade::Bad)
    } else {
        None
    }
}

/// Cost to upgrade the Color-Team candy arsenal to the next tier.
pub fn weapon_upgrade_cost(current_tier: u32) -> f32 {
    150.0 * (current_tier.max(1) as f32)
}

/// Handcrafted, musical 4-lane beatmap for a World 1 Glazer encounter (128 BPM).
pub fn build_world1_beatmap(alien_index: usize) -> Beatmap {
    let template = WORLD1_ALIENS[alien_index % WORLD1_ALIENS.len()];
    let mut notes = Vec::new();

    let measures = match alien_index % 3 {
        0 => 10,
        1 => 12,
        _ => 14,
    };

    for bar in 0..measures {
        let base = (bar as f64) * 4.0;
        match (bar + alien_index) % 4 {
            0 => {
                notes.push(BeatNote {
                    beat: base + 0.0,
                    lane: 0,
                });
                notes.push(BeatNote {
                    beat: base + 1.0,
                    lane: 1,
                });
                notes.push(BeatNote {
                    beat: base + 2.0,
                    lane: 2,
                });
                notes.push(BeatNote {
                    beat: base + 3.0,
                    lane: 3,
                });
            }
            1 => {
                notes.push(BeatNote {
                    beat: base + 0.0,
                    lane: 3,
                });
                notes.push(BeatNote {
                    beat: base + 1.0,
                    lane: 2,
                });
                notes.push(BeatNote {
                    beat: base + 1.5,
                    lane: 1,
                });
                notes.push(BeatNote {
                    beat: base + 2.0,
                    lane: 0,
                });
                notes.push(BeatNote {
                    beat: base + 3.0,
                    lane: 2,
                });
            }
            2 => {
                notes.push(BeatNote {
                    beat: base + 0.0,
                    lane: 1,
                });
                notes.push(BeatNote {
                    beat: base + 0.5,
                    lane: 2,
                });
                notes.push(BeatNote {
                    beat: base + 1.5,
                    lane: 0,
                });
                notes.push(BeatNote {
                    beat: base + 2.0,
                    lane: 3,
                });
                notes.push(BeatNote {
                    beat: base + 3.0,
                    lane: 1,
                });
                notes.push(BeatNote {
                    beat: base + 3.5,
                    lane: 2,
                });
            }
            _ => {
                notes.push(BeatNote {
                    beat: base + 0.0,
                    lane: 0,
                });
                notes.push(BeatNote {
                    beat: base + 0.5,
                    lane: 1,
                });
                notes.push(BeatNote {
                    beat: base + 1.0,
                    lane: 2,
                });
                notes.push(BeatNote {
                    beat: base + 1.5,
                    lane: 3,
                });
                notes.push(BeatNote {
                    beat: base + 2.5,
                    lane: 2,
                });
                notes.push(BeatNote {
                    beat: base + 3.0,
                    lane: 1,
                });
            }
        }
    }

    Beatmap {
        name: template.id.to_string(),
        bpm: template.bpm,
        offset_secs: 0.0,
        notes,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteState {
    Pending,
    Hit(HitGrade),
    Missed,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncounterOutcome {
    Ongoing,
    Won,
    Lost,
}

/// Request to start a World 1 Glazer rhythm encounter.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartEncounterRequest {
    pub alien_index: usize,
    pub demo_auto_play: bool,
}

/// Outcome effects returned by pure judge helpers so systems can dispatch messages cleanly.
#[derive(Debug, Default)]
pub struct JudgeEffects {
    pub cues: Vec<NarrativeCue>,
    pub sugar_spike: Option<(f32, String)>,
    pub sugar_relief: Option<(f32, String)>,
    pub defeated_bounty: Option<(String, f32)>,
    pub weapon_fire: Option<WeaponFireEvent>,
}

/// Live state of an active rhythm encounter.
#[derive(Debug, Clone)]
pub struct ActiveEncounter {
    pub alien_index: usize,
    pub alien_name: String,
    pub alien_subtitle: String,
    pub targeted_color: CandyColor,
    pub enemy_weapon: String,
    pub alien_hp: f32,
    pub alien_max_hp: f32,
    pub bounty: f32,
    pub player_shield: f32,
    pub player_max_shield: f32,
    pub beatmap: Beatmap,
    pub using_fallback_chart: bool,
    pub note_states: Vec<NoteState>,
    pub local_clock_secs: f64,
    pub song_time_secs: f64,
    pub combo: u32,
    pub max_combo: u32,
    pub score: u64,
    pub perfects: u32,
    pub goods: u32,
    pub bads: u32,
    pub misses: u32,
    /// Caramel Railgun overcharge meter (`0.0..=1.0`).
    pub slime_charge: f32,
    pub last_judgment: Option<(HitGrade, f32)>,
    pub last_action_callout: String,
    pub slime_banner_timer: f32,
    pub muzzle_flash_timer: f32,
    pub lane_flash: [f32; 4],
    pub auto_play: bool,
    pub campaign: bool,
    // Preserve the exact source for clock validation after arranging its lanes.
    source_chart: Option<Beatmap>,
    pub auto_rng: SeededRng,
    pub outcome: EncounterOutcome,
    pub outcome_timer: f32,
}

impl ActiveEncounter {
    pub fn new(
        alien_index: usize,
        external_beatmap: Option<&Beatmap>,
        demo_auto_play: bool,
        seed: u64,
    ) -> Self {
        let template = WORLD1_ALIENS[alien_index % WORLD1_ALIENS.len()];
        let (beatmap, using_fallback_chart) = match external_beatmap {
            Some(map) if !map.notes.is_empty() => (map.clone(), false),
            _ => (build_world1_beatmap(alien_index), true),
        };
        let note_count = beatmap.notes.len();
        Self {
            alien_index: alien_index % WORLD1_ALIENS.len(),
            alien_name: template.name.to_string(),
            alien_subtitle: template.subtitle.to_string(),
            targeted_color: template.targeted_color,
            enemy_weapon: template.enemy_weapon.to_string(),
            alien_hp: template.max_hp,
            alien_max_hp: template.max_hp,
            bounty: template.bounty,
            player_shield: 100.0,
            player_max_shield: 100.0,
            beatmap,
            using_fallback_chart,
            note_states: vec![NoteState::Pending; note_count],
            local_clock_secs: FALLBACK_COUNTIN_SECS,
            song_time_secs: FALLBACK_COUNTIN_SECS,
            combo: 0,
            max_combo: 0,
            score: 0,
            perfects: 0,
            goods: 0,
            bads: 0,
            misses: 0,
            slime_charge: 0.0,
            last_judgment: None,
            last_action_callout: "FIRE D / F / J / K ON THE BEAT".to_string(),
            slime_banner_timer: 0.0,
            muzzle_flash_timer: 0.0,
            lane_flash: [0.0; 4],
            auto_play: demo_auto_play,
            campaign: false,
            source_chart: None,
            auto_rng: SeededRng::new(seed),
            outcome: EncounterOutcome::Ongoing,
            outcome_timer: 0.0,
        }
    }

    fn adopt_chart(&mut self, chart: &Beatmap, seconds: f64) {
        self.beatmap = chart.clone();
        if self.campaign {
            self.source_chart = Some(chart.clone());
            // Keep the score's beat grid. The scout teaches quarter notes,
            // the warden mirrors the lanes and the boss adds offbeat runs.
            let notes = &mut self.beatmap.notes;
            match self.alien_index {
                0 => notes.retain(|note| note.beat.fract() == 0.),
                1 => {
                    notes.retain(|note| note.beat.fract() == 0. || note.beat % 4. >= 2.);
                    for note in notes.iter_mut() {
                        note.lane = 3 - note.lane;
                    }
                }
                _ => {
                    for note in notes.iter_mut() {
                        // Shift every second bar to make the player cross hands.
                        if (note.beat / 4.) as u32 % 2 == 1 {
                            note.lane = (note.lane + 2) % 4;
                        }
                    }
                }
            }
            // A retry may reuse an already playing loop. Start on a bar so
            // the opening notes retain at least four beats of lead time.
            let bar = 240. / chart.bpm;
            let downbeat = (seconds.max(0.) / bar).floor() * 4.;
            for note in &mut self.beatmap.notes {
                note.beat += downbeat;
            }
        }
        self.note_states = vec![NoteState::Pending; self.beatmap.notes.len()];
        self.using_fallback_chart = false;
        self.song_time_secs = FALLBACK_COUNTIN_SECS;
    }

    fn window_scale(&self) -> f64 {
        if self.campaign {
            1.2
        } else {
            1.0
        }
    }

    pub fn accuracy_pct(&self) -> f32 {
        let judged = self.perfects + self.goods + self.bads + self.misses;
        if judged == 0 {
            return 100.0;
        }
        let weighted = (self.perfects as f32) * HitGrade::Perfect.accuracy_weight()
            + (self.goods as f32) * HitGrade::Good.accuracy_weight()
            + (self.bads as f32) * HitGrade::Bad.accuracy_weight();
        (weighted / judged as f32) * 100.0
    }

    /// Judge a lane input at `song_time` using the equipped candy weapon & tier.
    pub fn judge_lane_input(
        &mut self,
        lane: u8,
        song_time: f64,
        weapon: CandyWeapon,
        weapon_tier: u32,
    ) -> JudgeEffects {
        let mut effects = JudgeEffects::default();
        if self.outcome != EncounterOutcome::Ongoing || lane > 3 {
            return effects;
        }
        self.lane_flash[lane as usize] = 0.16;

        let mut best: Option<(usize, f64, HitGrade)> = None;
        for (idx, note) in self.beatmap.notes.iter().enumerate() {
            if note.lane != lane || self.note_states[idx] != NoteState::Pending {
                continue;
            }
            let delta = song_time - self.beatmap.note_time(note);
            if let Some(grade) = judge_timing_delta(delta / self.window_scale()) {
                match best {
                    None => best = Some((idx, delta.abs(), grade)),
                    Some((_, best_abs, _)) if delta.abs() < best_abs => {
                        best = Some((idx, delta.abs(), grade));
                    }
                    _ => {}
                }
            }
        }

        let Some((note_idx, _, grade)) = best else {
            return effects;
        };

        self.note_states[note_idx] = NoteState::Hit(grade);
        self.apply_grade(grade, lane, weapon, weapon_tier, &mut effects);
        effects
    }

    /// Mark any notes that scrolled past `MISS_AFTER_SECS` as Missed, and check end-of-chart.
    pub fn sweep_misses_and_finish(
        &mut self,
        song_time: f64,
        weapon: CandyWeapon,
        weapon_tier: u32,
    ) -> JudgeEffects {
        let mut effects = JudgeEffects::default();
        if self.outcome != EncounterOutcome::Ongoing {
            return effects;
        }

        let mut any_pending = false;
        for idx in 0..self.beatmap.notes.len() {
            if self.note_states[idx] != NoteState::Pending {
                continue;
            }
            let note = self.beatmap.notes[idx];
            let note_time = self.beatmap.note_time(&note);
            if song_time - note_time > MISS_AFTER_SECS * self.window_scale() {
                self.note_states[idx] = NoteState::Missed;
                self.apply_grade(HitGrade::Miss, note.lane, weapon, weapon_tier, &mut effects);
                if self.outcome != EncounterOutcome::Ongoing {
                    return effects;
                }
            } else {
                any_pending = true;
            }
        }

        if !any_pending && self.outcome == EncounterOutcome::Ongoing {
            if self.alien_hp <= 0.0 {
                self.finish_victory(&mut effects);
            } else {
                self.finish_defeat(&mut effects);
            }
        }

        effects
    }

    fn apply_grade(
        &mut self,
        grade: HitGrade,
        lane: u8,
        weapon: CandyWeapon,
        weapon_tier: u32,
        effects: &mut JudgeEffects,
    ) {
        self.last_judgment = Some((grade, 0.45));
        let (perfect_base, good_base, charge_gain) = weapon.stats();
        let tier_scale = 1.0 + (weapon_tier.saturating_sub(1) as f32) * 0.18;
        let color_counter = lane == self.targeted_color.lane();

        match grade {
            HitGrade::Perfect => {
                self.perfects += 1;
                self.combo += 1;
                self.max_combo = self.max_combo.max(self.combo);
                let combo_scale = 1.0 + (self.combo.min(20) as f32) * 0.035;
                let color_bonus = if color_counter { 1.35 } else { 1.0 };
                let mut dmg = perfect_base * tier_scale * combo_scale * color_bonus;
                let mut railgun_overcharge = false;
                let mut jawbreaker_grenade = false;

                self.slime_charge = (self.slime_charge + charge_gain * color_bonus).min(1.0);
                if self.slime_charge >= 1.0 {
                    // CARAMEL RAILGUN OVERCHARGE!
                    dmg += 28.0 * tier_scale;
                    self.slime_charge = 0.0;
                    self.slime_banner_timer = 1.1;
                    railgun_overcharge = true;
                    self.last_action_callout = "CARAMEL RAILGUN BEAM!!".to_string();
                } else if self.combo.is_multiple_of(8) {
                    // JAWBREAKER GRENADE on 8x streak + cardio sugar relief!
                    dmg += 16.0 * tier_scale;
                    jawbreaker_grenade = true;
                    self.slime_banner_timer = 0.85;
                    self.last_action_callout = "JAWBREAKER GRENADE!".to_string();
                    effects.sugar_relief = Some((0.025, "Rhythm laser cardio flow".to_string()));
                } else if color_counter {
                    self.last_action_callout = format!(
                        "{} COUNTERED FOR {}!",
                        weapon.fire_verb(),
                        self.targeted_color.label().to_uppercase()
                    );
                } else {
                    self.last_action_callout = weapon.fire_verb().to_string();
                }

                self.muzzle_flash_timer = 0.14;
                self.alien_hp = (self.alien_hp - dmg).max(0.0);
                self.score += grade.score_points() + (self.combo as u64) * 15;
                effects.cues.push(NarrativeCue::RhythmHit { perfect: true });
                effects.weapon_fire = Some(WeaponFireEvent {
                    weapon,
                    lane,
                    railgun_overcharge,
                    jawbreaker_grenade,
                    color_counter,
                    damage: dmg,
                });
            }
            HitGrade::Good => {
                self.goods += 1;
                self.combo += 1;
                self.max_combo = self.max_combo.max(self.combo);
                let combo_scale = 1.0 + (self.combo.min(20) as f32) * 0.02;
                let dmg = good_base * tier_scale * combo_scale;
                self.slime_charge = (self.slime_charge + charge_gain * 0.55).min(1.0);
                self.muzzle_flash_timer = 0.10;
                self.last_action_callout = weapon.fire_verb().to_string();
                self.alien_hp = (self.alien_hp - dmg).max(0.0);
                self.score += grade.score_points() + (self.combo as u64) * 8;
                effects
                    .cues
                    .push(NarrativeCue::RhythmHit { perfect: false });
                effects.weapon_fire = Some(WeaponFireEvent {
                    weapon,
                    lane,
                    railgun_overcharge: false,
                    jawbreaker_grenade: false,
                    color_counter,
                    damage: dmg,
                });
            }
            HitGrade::Bad => {
                self.bads += 1;
                self.combo = 0;
                self.alien_hp = (self.alien_hp - 3.0).max(0.0);
                self.score += grade.score_points();
                self.last_action_callout = "JAMMED SHOT -- OFF BEAT!".to_string();
                effects.sugar_spike = Some((0.02, "Off-beat glaze splash".to_string()));
            }
            HitGrade::Miss => {
                self.misses += 1;
                self.combo = 0;
                let damage = if self.campaign {
                    5. + self.alien_index as f32
                } else {
                    11.
                };
                self.player_shield = (self.player_shield - damage).max(0.0);
                self.last_action_callout =
                    format!("INCOMING {}!", self.enemy_weapon.to_uppercase());
                effects.cues.push(NarrativeCue::RhythmMiss);
                effects.sugar_spike = Some((
                    if self.campaign { 0.03 } else { 0.055 },
                    format!("{} {} hit", self.alien_name, self.enemy_weapon),
                ));
            }
        }

        if self.alien_hp <= 0.0 {
            self.finish_victory(effects);
        } else if self.player_shield <= 0.0 {
            self.finish_defeat(effects);
        }
    }

    fn finish_victory(&mut self, effects: &mut JudgeEffects) {
        self.outcome = EncounterOutcome::Won;
        self.outcome_timer = 2.6;
        self.slime_banner_timer = 1.8;
        self.last_action_callout = format!(
            "{} BLASTED! EVERY COLOR STANDS!",
            self.alien_name.to_uppercase()
        );
        effects.cues.push(NarrativeCue::RhythmEncounterWon);
        effects.defeated_bounty = Some((self.alien_name.clone(), self.bounty));
    }

    fn finish_defeat(&mut self, effects: &mut JudgeEffects) {
        self.outcome = EncounterOutcome::Lost;
        self.outcome_timer = 2.6;
        self.last_action_callout = "FROSTING OVERLOAD -- REGROUP!".to_string();
        effects.cues.push(NarrativeCue::RhythmEncounterLost);
        effects.sugar_spike = Some((
            0.08,
            format!("Overwhelmed by {} {}", self.alien_name, self.enemy_weapon),
        ));
    }
}

/// Top-level resource managing encounters, candy arsenal, color-team upgrades, and calibration.
#[derive(Resource, Debug)]
pub struct RhythmCombatState {
    pub active: Option<ActiveEncounter>,
    pub next_alien_index: usize,
    pub encounters_won: u32,
    pub encounters_lost: u32,
    pub equipped_weapon: CandyWeapon,
    pub weapon_tier: u32,
    /// User-adjustable latency offset in seconds (`[` / `]` keys).
    pub judge_offset_secs: f64,
}

impl Default for RhythmCombatState {
    fn default() -> Self {
        Self {
            active: None,
            next_alien_index: 0,
            encounters_won: 0,
            encounters_lost: 0,
            equipped_weapon: CandyWeapon::LicoriceLaser,
            weapon_tier: 1,
            judge_offset_secs: 0.0,
        }
    }
}

impl RhythmCombatState {
    pub fn start_encounter(
        &mut self,
        alien_index: usize,
        external_beatmap: Option<&Beatmap>,
        demo_auto_play: bool,
        seed: u64,
    ) {
        self.active = Some(ActiveEncounter::new(
            alien_index,
            external_beatmap,
            demo_auto_play,
            seed,
        ));
    }

    pub fn clear(&mut self) {
        self.active = None;
    }

    /// Purchase a Color-Team Weapon Upgrade using market cash.
    pub fn upgrade_weapon(&mut self, market: &mut CandyMarket) -> Result<u32, &'static str> {
        if self.weapon_tier >= MAX_WEAPON_TIER {
            return Err("Color-Team arsenal already at max tier");
        }
        let cost = weapon_upgrade_cost(self.weapon_tier);
        if market.cash + 1e-4 < cost {
            return Err("Not enough cash for weapon upgrade");
        }
        market.cash = (market.cash - cost).max(0.0);
        self.weapon_tier += 1;
        market.status_note = format!(
            "Upgraded Color-Team Arsenal to Mk.{} (-${cost:.0})!",
            self.weapon_tier
        );
        Ok(self.weapon_tier)
    }
}

pub struct RhythmCombatPlugin;

impl Plugin for RhythmCombatPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<StartEncounterRequest>()
            .add_message::<WeaponFireEvent>()
            .init_resource::<RhythmCombatState>()
            .add_systems(
                Update,
                (
                    rhythm_hotkeys_system.run_if(crate::hotkeys_enabled),
                    start_encounter_system.run_if(crate::combat_enabled),
                    apply_snack_buff_system.run_if(crate::combat_enabled),
                    rhythm_combat_update_system.run_if(crate::combat_enabled),
                    rhythm_restart_system,
                )
                    .chain()
                    .in_set(crate::Stage::Combat)
                    .in_set(crate::EconomyUpdate)
                    .run_if(crate::economy_enabled),
            );
    }
}

#[allow(clippy::too_many_arguments)]
fn rhythm_hotkeys_system(
    host: Option<Res<crate::DemoOnlyEconomy>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mode: Res<GameMode>,
    dialogue: Res<DialogueActive>,
    diabetes: Res<DiabetesState>,
    mut combat: ResMut<RhythmCombatState>,
    mut market: ResMut<CandyMarket>,
    mut starts: MessageWriter<StartEncounterRequest>,
) {
    let Some(keys) = keys else { return };

    let activity = crate::activity(host.as_deref(), *mode);
    if let Some(activity) = activity {
        if activity == crate::CampaignActivity::Battle {
            if !dialogue.0 && !diabetes.is_game_over() && keys.just_pressed(KeyCode::KeyH) {
                if let Some(enc) = combat.active.as_mut() {
                    if enc.outcome == EncounterOutcome::Ongoing {
                        enc.auto_play = !enc.auto_play;
                    }
                }
            }
        } else if activity != crate::CampaignActivity::Market {
            return;
        }
    }

    if activity != Some(crate::CampaignActivity::Market) {
        if keys.just_pressed(KeyCode::BracketLeft) {
            combat.judge_offset_secs =
                (combat.judge_offset_secs - 0.005).clamp(-MAX_OFFSET_SECS, MAX_OFFSET_SECS);
        }
        if keys.just_pressed(KeyCode::BracketRight) {
            combat.judge_offset_secs =
                (combat.judge_offset_secs + 0.005).clamp(-MAX_OFFSET_SECS, MAX_OFFSET_SECS);
        }
    }
    if dialogue.0 || diabetes.is_game_over() || activity == Some(crate::CampaignActivity::Battle) {
        return;
    }

    // Cycle candy guns & lasers (`Q` or `Tab`).
    if keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::Tab) {
        combat.equipped_weapon = combat.equipped_weapon.next();
        market.status_note = format!(
            "Equipped {} (Mk.{})",
            combat.equipped_weapon.name(),
            combat.weapon_tier
        );
    }

    // Buy a Color-Team Weapon Upgrade (`U`).
    if keys.just_pressed(KeyCode::KeyU) {
        if let Err(err) = combat.upgrade_weapon(&mut market) {
            market.status_note = err.to_string();
        }
    }

    if activity.is_some() || *mode == GameMode::Demo {
        return;
    }

    if keys.just_pressed(KeyCode::KeyE) && combat.active.is_none() {
        let next = combat.next_alien_index;
        starts.write(StartEncounterRequest {
            alien_index: next,
            demo_auto_play: false,
        });
    }
}

fn start_encounter_system(
    host: Option<Res<crate::DemoOnlyEconomy>>,
    mode: Res<GameMode>,
    mut starts: MessageReader<StartEncounterRequest>,
    active_beatmap: Res<ActiveBeatmap>,
    mut combat: ResMut<RhythmCombatState>,
    mut market: ResMut<CandyMarket>,
    mut cues: MessageWriter<NarrativeCue>,
) {
    let campaign = crate::activity(host.as_deref(), *mode).is_some();
    for req in starts.read().copied() {
        if campaign && (combat.active.is_some() || req.alien_index >= WORLD1_ALIENS.len()) {
            continue;
        }
        let seed = DEMO_SEED.wrapping_add((req.alien_index as u64 + 1) * 97);
        combat.start_encounter(
            req.alien_index,
            if campaign {
                None
            } else {
                active_beatmap.0.as_ref()
            },
            !campaign && req.demo_auto_play,
            seed,
        );
        if campaign {
            combat.next_alien_index = req.alien_index;
        }
        if let Some(enc) = combat.active.as_mut() {
            if campaign {
                enc.campaign = true;
                enc.beatmap.notes.clear();
                enc.note_states.clear();
                if std::mem::take(&mut market.packed_snack) {
                    enc.player_max_shield += 25.;
                    enc.player_shield = enc.player_max_shield;
                }
            }
            market.apply_color_targeting(enc.targeted_color.label());
        }
        cues.write(NarrativeCue::RhythmEncounterStarted);
        // A wave of Glazers arrives with every encounter: the narrative answers
        // with a color-purity taunt (bark_alien).
        cues.write(NarrativeCue::GlazeWave);
    }
}

fn apply_snack_buff_system(
    mut buffs: MessageReader<CandySnackBuffEvent>,
    mut combat: ResMut<RhythmCombatState>,
) {
    for buff in buffs.read() {
        if let Some(enc) = combat.active.as_mut() {
            enc.player_shield =
                (enc.player_shield + buff.shield_restore).min(enc.player_max_shield);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rhythm_combat_update_system(
    time: Res<Time>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    dialogue: Res<DialogueActive>,
    diabetes: Res<DiabetesState>,
    song_pos: Res<SongPosition>,
    active_beatmap: Res<ActiveBeatmap>,
    mut combat: ResMut<RhythmCombatState>,
    mut market: ResMut<CandyMarket>,
    mut cues: MessageWriter<NarrativeCue>,
    mut spikes: MessageWriter<SugarSpikeEvent>,
    mut reliefs: MessageWriter<SugarReliefEvent>,
    mut fires: MessageWriter<WeaponFireEvent>,
) {
    let dt = time.delta_secs();
    let offset = combat.judge_offset_secs;
    let weapon = combat.equipped_weapon;
    let weapon_tier = combat.weapon_tier;

    let Some(enc) = combat.active.as_mut() else {
        return;
    };

    // Decay UI flash timers even during dialogue.
    for flash in &mut enc.lane_flash {
        *flash = (*flash - dt).max(0.0);
    }
    if enc.muzzle_flash_timer > 0.0 {
        enc.muzzle_flash_timer = (enc.muzzle_flash_timer - dt).max(0.0);
    }
    if let Some((_, timer)) = &mut enc.last_judgment {
        *timer -= dt;
        if *timer <= 0.0 {
            enc.last_judgment = None;
        }
    }
    if enc.slime_banner_timer > 0.0 {
        enc.slime_banner_timer = (enc.slime_banner_timer - dt).max(0.0);
    }

    if enc.outcome != EncounterOutcome::Ongoing {
        enc.outcome_timer -= dt;
        if enc.outcome_timer <= 0.0 {
            let won = enc.outcome == EncounterOutcome::Won;
            combat.active = None;
            if won {
                combat.encounters_won = combat.encounters_won.saturating_add(1);
                combat.next_alien_index = (combat.next_alien_index + 1) % WORLD1_ALIENS.len();
            } else {
                combat.encounters_lost = combat.encounters_lost.saturating_add(1);
            }
        }
        return;
    }

    if diabetes.is_game_over() {
        return;
    }

    // During a cut the previous track may still be playing, and the clock
    // and chart can refresh on different frames. Never judge that old time.
    let song_time = if song_pos.playing {
        let Some(chart) = active_beatmap.0.as_ref() else {
            return;
        };
        if chart.notes.is_empty()
            || !song_pos.seconds.is_finite()
            || !song_pos.bpm.is_finite()
            || !chart.bpm.is_finite()
            || chart.bpm <= 0.
            || (chart.bpm - song_pos.bpm).abs() > 1e-6
            || (enc.campaign && (chart.name != "battle_w1" || (chart.bpm - 128.).abs() > 1e-6))
            || (!enc.using_fallback_chart
                && chart != enc.source_chart.as_ref().unwrap_or(&enc.beatmap))
        {
            return;
        }
        if enc.using_fallback_chart {
            if enc.campaign
                && chart
                    .notes
                    .iter()
                    .any(|n| n.lane >= 4 || !n.beat.is_finite())
            {
                return;
            }
            if enc.campaign && song_pos.seconds > 3.0 && enc.local_clock_secs < 0. {
                // Give a new playback request time to replace a stale battle clock.
                enc.local_clock_secs += f64::from(dt);
                return;
            }
            enc.adopt_chart(chart, song_pos.seconds);
        }
        let t = song_pos.seconds + offset;
        // Audio continues during dialogue. Ignore elapsed notes without
        // damage, rewards or sound effects. Allow the normal late window
        // when joining a chart already in progress.
        if dialogue.0 || enc.song_time_secs == FALLBACK_COUNTIN_SECS {
            let cutoff = if dialogue.0 {
                t
            } else {
                t - MISS_AFTER_SECS * enc.window_scale()
            };
            for (state, note) in enc.note_states.iter_mut().zip(&enc.beatmap.notes) {
                if *state == NoteState::Pending && enc.beatmap.note_time(note) <= cutoff {
                    *state = NoteState::Skipped;
                }
            }
        }
        t
    } else {
        // Only the standalone encounter owns a pausable local clock.
        if enc.campaign || dialogue.0 || !enc.using_fallback_chart {
            return;
        }
        enc.local_clock_secs += f64::from(dt);
        enc.local_clock_secs + offset
    };
    enc.song_time_secs = song_time;
    if dialogue.0 {
        return;
    }

    let mut all_effects = Vec::new();

    // Live keyboard input (D/F/J/K) immediately takes over from demo auto-play.
    if let Some(keys) = keys {
        for (lane, key) in LANE_KEYS.into_iter().enumerate() {
            if keys.just_pressed(key) {
                enc.auto_play = false;
                all_effects.push(enc.judge_lane_input(lane as u8, song_time, weapon, weapon_tier));
            }
        }
    }

    // Deterministic demo auto-play for unattended soak tests & stage safety.
    if enc.auto_play && enc.outcome == EncounterOutcome::Ongoing {
        let mut lanes_to_hit = Vec::new();
        for (idx, note) in enc.beatmap.notes.iter().enumerate() {
            if enc.note_states[idx] != NoteState::Pending {
                continue;
            }
            let note_time = enc.beatmap.note_time(note);
            // A 200 ms demo step can cross the entire input window. Each
            // pending note is consumed once, at its own chart time.
            if note_time <= song_time {
                let jitter = (enc.auto_rng.next_signed_f32() as f64) * 0.048;
                let synthetic_time = note_time + jitter;
                lanes_to_hit.push((note.lane, synthetic_time));
            }
        }
        for (lane, hit_time) in lanes_to_hit {
            all_effects.push(enc.judge_lane_input(lane, hit_time, weapon, weapon_tier));
        }
    }

    all_effects.push(enc.sweep_misses_and_finish(song_time, weapon, weapon_tier));

    for effect in all_effects {
        for cue in effect.cues {
            cues.write(cue);
        }
        if let Some((amount, cause)) = effect.sugar_spike {
            spikes.write(SugarSpikeEvent { amount, cause });
        }
        if let Some((amount, source)) = effect.sugar_relief {
            reliefs.write(SugarReliefEvent { amount, source });
        }
        if let Some((alien_name, bounty)) = effect.defeated_bounty {
            market.apply_alien_defeated(&alien_name, bounty);
        }
        if let Some(fire) = effect.weapon_fire {
            fires.write(fire);
        }
    }
}

fn rhythm_restart_system(
    mut restarts: MessageReader<RestartRunRequested>,
    mut combat: ResMut<RhythmCombatState>,
) {
    if restarts.read().next().is_some() {
        *combat = RhythmCombatState::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_windows_classify_perfect_good_bad_and_outside() {
        assert_eq!(judge_timing_delta(0.0), Some(HitGrade::Perfect));
        assert_eq!(judge_timing_delta(0.050), Some(HitGrade::Perfect));
        assert_eq!(judge_timing_delta(-0.055), Some(HitGrade::Perfect));
        assert_eq!(judge_timing_delta(0.080), Some(HitGrade::Good));
        assert_eq!(judge_timing_delta(-0.115), Some(HitGrade::Good));
        assert_eq!(judge_timing_delta(0.145), Some(HitGrade::Bad));
        assert_eq!(judge_timing_delta(-0.165), Some(HitGrade::Bad));
        assert_eq!(judge_timing_delta(0.200), None);
        assert_eq!(judge_timing_delta(-0.300), None);
    }

    #[test]
    fn perfect_hits_fire_lasers_railgun_grenades_and_defeat_glazer() {
        let mut enc = ActiveEncounter::new(0, None, false, DEMO_SEED);
        let note_times: Vec<(u8, f64)> = enc
            .beatmap
            .notes
            .iter()
            .map(|n| (n.lane, enc.beatmap.note_time(n)))
            .collect();

        let mut won_cue = false;
        let mut bounty_paid = false;
        let mut saw_railgun = false;
        let mut saw_color_counter = false;
        for (lane, t) in note_times {
            if enc.outcome != EncounterOutcome::Ongoing {
                break;
            }
            let fx = enc.judge_lane_input(lane, t, CandyWeapon::LicoriceLaser, 1);
            if fx.cues.contains(&NarrativeCue::RhythmEncounterWon) {
                won_cue = true;
            }
            if fx.defeated_bounty.is_some() {
                bounty_paid = true;
            }
            if let Some(fire) = fx.weapon_fire {
                if fire.railgun_overcharge {
                    saw_railgun = true;
                }
                if fire.color_counter {
                    saw_color_counter = true;
                }
            }
        }

        assert_eq!(enc.outcome, EncounterOutcome::Won);
        assert!(won_cue);
        assert!(bounty_paid);
        assert!(saw_railgun, "expected Caramel Railgun overcharge beam");
        assert!(
            saw_color_counter,
            "expected targeted candy-color counter hit"
        );
        assert!(enc.max_combo >= 8);
        assert!((enc.accuracy_pct() - 100.0).abs() < 1e-4);
    }

    #[test]
    fn missed_notes_trigger_glazer_frosting_laser_and_can_defeat_player() {
        let mut enc = ActiveEncounter::new(0, None, false, DEMO_SEED);
        let fx = enc.sweep_misses_and_finish(100.0, CandyWeapon::SprinkleMinigun, 1);
        assert_eq!(enc.outcome, EncounterOutcome::Lost);
        assert!(enc.misses > 0);
        assert_eq!(enc.combo, 0);
        assert!(fx.cues.contains(&NarrativeCue::RhythmMiss));
        assert!(fx.cues.contains(&NarrativeCue::RhythmEncounterLost));
        assert!(fx.sugar_spike.is_some());
    }

    #[test]
    fn color_team_weapon_upgrade_spends_cash_and_scales_damage() {
        let mut combat = RhythmCombatState::default();
        let mut market = CandyMarket::new(DEMO_SEED);
        let start_cash = market.cash;

        let new_tier = combat.upgrade_weapon(&mut market).expect("upgrade to Mk.2");
        assert_eq!(new_tier, 2);
        assert!((market.cash - (start_cash - 150.0)).abs() < 1e-3);

        let mut enc1 = ActiveEncounter::new(0, None, false, DEMO_SEED);
        let mut enc2 = ActiveEncounter::new(0, None, false, DEMO_SEED);
        let note = enc1.beatmap.notes[0];
        let t = enc1.beatmap.note_time(&note);
        let fx1 = enc1.judge_lane_input(note.lane, t, CandyWeapon::RockCandyRifle, 1);
        let fx2 = enc2.judge_lane_input(note.lane, t, CandyWeapon::RockCandyRifle, 2);
        assert!(fx2.weapon_fire.unwrap().damage > fx1.weapon_fire.unwrap().damage);
    }

    fn demo_judge() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, shared_core::SharedCorePlugin))
            .init_resource::<DiabetesState>()
            .init_resource::<CandyMarket>()
            .init_resource::<RhythmCombatState>()
            .add_message::<SugarSpikeEvent>()
            .add_message::<SugarReliefEvent>()
            .add_message::<WeaponFireEvent>()
            .add_systems(Update, rhythm_combat_update_system);
        app.world_mut()
            .resource_mut::<RhythmCombatState>()
            .start_encounter(0, None, true, DEMO_SEED);
        app.world_mut().insert_resource(SongPosition {
            playing: true,
            bpm: 128.0,
            ..default()
        });
        app
    }

    fn current(app: &App) -> &ActiveEncounter {
        app.world()
            .resource::<RhythmCombatState>()
            .active
            .as_ref()
            .unwrap()
    }

    #[test]
    fn stale_flight_clock_cannot_grade_or_skip_battle_notes() {
        let mut app = demo_judge();
        app.world_mut().resource_mut::<SongPosition>().seconds = 35.0;
        app.update(); // no chart yet
        app.world_mut().resource_mut::<SongPosition>().bpm = 100.0;
        app.world_mut()
            .insert_resource(ActiveBeatmap(Some(build_world1_beatmap(0))));
        app.update(); // chart arrived before the clock changed
        let enc = current(&app);
        assert!(enc.using_fallback_chart);
        assert!(enc.note_states.iter().all(|&n| n == NoteState::Pending));
        assert_eq!(enc.player_shield, 100.0);

        app.world_mut().insert_resource(SongPosition {
            playing: true,
            bpm: 128.0,
            ..default()
        });
        app.update();
        assert_eq!(current(&app).perfects, 1);
        app.world_mut()
            .resource_mut::<ActiveBeatmap>()
            .0
            .as_mut()
            .unwrap()
            .name = "other".into();
        app.world_mut().resource_mut::<SongPosition>().seconds = 8.0;
        app.update();
        assert_eq!(current(&app).perfects, 1);
        assert_eq!(current(&app).misses, 0);
    }

    #[test]
    fn locked_notes_are_skipped_and_autoplay_handles_two_hundred_ms_steps() {
        let mut app = demo_judge();
        app.world_mut()
            .insert_resource(ActiveBeatmap(Some(build_world1_beatmap(0))));
        app.world_mut().resource_mut::<DialogueActive>().0 = true;
        for step in 0..=20 {
            app.world_mut().resource_mut::<SongPosition>().seconds = step as f64 / 5.0;
            app.update();
        }
        let enc = current(&app);
        assert_eq!(enc.song_time_secs, 4.0);
        assert!(enc.note_states.contains(&NoteState::Skipped));
        assert_eq!((enc.perfects, enc.misses), (0, 0));
        app.world_mut().resource_mut::<DialogueActive>().0 = false;
        for step in 21..=70 {
            app.world_mut().resource_mut::<SongPosition>().seconds = step as f64 / 5.0;
            app.update();
            if current(&app).outcome != EncounterOutcome::Ongoing {
                break;
            }
        }
        assert_eq!(current(&app).misses, 0);
        assert_eq!(current(&app).outcome, EncounterOutcome::Won);
    }

    #[test]
    fn external_beatmap_overrides_fallback_when_present() {
        let custom = Beatmap {
            name: "custom_shloak_chart".to_string(),
            bpm: 128.0,
            offset_secs: 0.0,
            notes: vec![
                BeatNote { beat: 1.0, lane: 0 },
                BeatNote { beat: 2.0, lane: 3 },
            ],
        };
        let enc = ActiveEncounter::new(0, Some(&custom), false, DEMO_SEED);
        assert_eq!(enc.beatmap.name, "custom_shloak_chart");
        assert_eq!(enc.beatmap.notes.len(), 2);
        assert!(!enc.using_fallback_chart);
    }
}
