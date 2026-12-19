//! Narrative director: turns demo moments, gameplay cues and blood sugar into
//! music changes, sound effects, scenes and companion barks.
//!
//! The decision logic lives in [`Director`] (pure, unit tested); the Bevy
//! system around it only gathers inputs and writes messages.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use shared_core::{
    BloodSugarLevel, DemoClock, DemoMoment, GameMode, GingerbreadDestroyedEvent, NarrativeCue,
};

use crate::chapters::StoryProgress;
use crate::dialogue::{
    ensure_common, DialogueRunner, NarrativeSet, PlayBark, SceneFinished, StartScene,
};
use crate::story::StoryBook;
use crate::{NowPlaying, PlayMusic, PlaySfx, Sfx, TrackId};

/// The demo can never wait on `sour_patch_break` longer than this.
pub const HOLD_TIMEOUT_SECS: f32 = 60.0;
/// The scene that holds the demo clock during the Sour Patch Kids beat.
pub const HOLD_SCENE: &str = "sour_patch_break";
/// Blood sugar thresholds (hysteresis: re-arm below `SUGAR_REARM`).
pub const SUGAR_WARN: f32 = 0.7;
pub const SUGAR_CRITICAL: f32 = 0.9;
pub const SUGAR_REARM: f32 = 0.6;
/// A sugar warning plays at most once per this many seconds.
pub const SUGAR_WARN_COOLDOWN: f64 = 20.0;
/// Cue + level for the same event within this window count once.
pub const SUGAR_DEDUPE: f64 = 5.0;
pub const GINGERBREAD_BARK_COOLDOWN: f64 = 6.0;
pub const HIT_BARK_EVERY: u32 = 8;
pub const HIT_BARK_COOLDOWN: f64 = 4.0;
pub const MISS_BARK_COOLDOWN: f64 = 6.0;
/// Minimum gap between Glaze taunts (`bark_alien`).
pub const ALIEN_BARK_COOLDOWN: f64 = 7.0;
/// In demo mode, seconds into the rhythm encounter at which the Glaze taunt
/// (no gameplay crate has to send `GlazeWave` for the demo to have them).
pub const DEMO_ALIEN_TAUNTS: [f64; 2] = [11.0, 21.0];
/// The same scene / track requested twice within this window is sent once.
const REPEAT_WINDOW: f64 = 5.0;

/// Something the director wants done this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum DirectorAction {
    Music(Option<TrackId>),
    Sfx(Sfx),
    Scene(String),
    Bark(String),
}

/// What the director can see of the world when deciding.
#[derive(Debug, Clone, Copy, Default)]
pub struct DirectorView<'a> {
    pub book: Option<&'a StoryBook>,
    /// Root id of the scene on screen, if any.
    pub active_scene: Option<&'a str>,
    /// Track the music module reports as playing.
    pub now_playing: Option<TrackId>,
}

fn since(last: Option<f64>, now: f64) -> f64 {
    last.map_or(f64::INFINITY, |t| now - t)
}

/// Director state + decisions. A resource so other crates/tests can inspect it.
#[derive(Resource, Debug, Clone)]
pub struct Director {
    pub last_mode: Option<GameMode>,
    pub last_moment: Option<DemoMoment>,
    /// True while we hold `DemoClock` for the Sour Patch Kids scene.
    pub holding: bool,
    pub hold_timer: f32,
    /// Set when we need to write `DemoClock.hold` (true = hold, false = release).
    pub pending_hold: Option<bool>,
    pub hits: u32,
    pub misses: u32,
    last_hit_bark: Option<f64>,
    last_miss_bark: Option<f64>,
    last_gingerbread_bark: Option<f64>,
    last_alien_bark: Option<f64>,
    /// When the current demo moment started, and how many scripted taunts
    /// have played in it.
    moment_started: f64,
    demo_taunts_done: usize,
    last_sugar_warning: Option<f64>,
    last_sugar_critical: Option<f64>,
    last_scene: Option<(String, f64)>,
    last_music: Option<(Option<TrackId>, f64)>,
    pub sugar_warn_armed: bool,
    pub sugar_crit_armed: bool,
}

impl Default for Director {
    fn default() -> Self {
        Self {
            last_mode: None,
            last_moment: None,
            holding: false,
            hold_timer: 0.0,
            pending_hold: None,
            hits: 0,
            misses: 0,
            last_hit_bark: None,
            last_miss_bark: None,
            last_gingerbread_bark: None,
            last_alien_bark: None,
            moment_started: 0.0,
            demo_taunts_done: 0,
            last_sugar_warning: None,
            last_sugar_critical: None,
            last_scene: None,
            last_music: None,
            sugar_warn_armed: true,
            sugar_crit_armed: true,
        }
    }
}

impl Director {
    /// Request a track unless the scene about to start sets its own `@music`
    /// or the same track was just requested / is already playing.
    fn music(
        &mut self,
        track: TrackId,
        scene: Option<&str>,
        view: &DirectorView,
        now: f64,
        out: &mut Vec<DirectorAction>,
    ) {
        if let (Some(book), Some(id)) = (view.book, scene) {
            if book.scene(id).is_some_and(|s| s.music_cue().is_some()) {
                return;
            }
        }
        if view.now_playing == Some(track) {
            return;
        }
        if let Some((t, at)) = self.last_music {
            if t == Some(track) && now - at < REPEAT_WINDOW {
                return;
            }
        }
        self.last_music = Some((Some(track), now));
        out.push(DirectorAction::Music(Some(track)));
    }

    /// Start a scene unless it is already on screen or was just started.
    fn scene(&mut self, id: &str, view: &DirectorView, now: f64, out: &mut Vec<DirectorAction>) {
        if view.active_scene == Some(id) {
            return;
        }
        if let Some((last, at)) = &self.last_scene {
            if last == id && now - at < REPEAT_WINDOW {
                return;
            }
        }
        self.last_scene = Some((id.to_string(), now));
        out.push(DirectorAction::Scene(id.to_string()));
    }

    fn force_scene(&mut self, id: &str, now: f64, out: &mut Vec<DirectorAction>) {
        self.last_scene = Some((id.to_string(), now));
        out.push(DirectorAction::Scene(id.to_string()));
    }

    /// Full game start (first frame in Full mode, or leaving the demo).
    pub fn start_full(&mut self, view: &DirectorView, now: f64, out: &mut Vec<DirectorAction>) {
        self.start_full_at("prologue", view, now, out);
    }

    /// Full game start at `scene` (the game reopening the Story page: the
    /// chapter system picks the scene, see `chapters::StoryProgress`).
    pub fn start_full_at(
        &mut self,
        scene: &str,
        view: &DirectorView,
        now: f64,
        out: &mut Vec<DirectorAction>,
    ) {
        self.release_hold_state();
        self.music(TrackId::Title, Some(scene), view, now, out);
        self.force_scene(scene, now, out);
    }

    /// A chapter scene or gate hint asked for by `StoryProgress` while the
    /// Story page is open.
    pub fn chapter_scene(&mut self, scene: &str, now: f64, out: &mut Vec<DirectorAction>) {
        self.force_scene(scene, now, out);
    }

    /// A new demo moment began.
    pub fn on_moment(
        &mut self,
        m: DemoMoment,
        view: &DirectorView,
        now: f64,
        out: &mut Vec<DirectorAction>,
    ) {
        // Moving on (timer, skip key, restart) always drops our hold;
        // shared_core's advance() already cleared DemoClock.hold.
        self.release_hold_state();
        self.moment_started = now;
        self.demo_taunts_done = 0;
        let scene = match m {
            DemoMoment::TitleCard => {
                self.music(TrackId::Title, Some("demo_title"), view, now, out);
                "demo_title"
            }
            DemoMoment::FlightReveal => {
                self.music(TrackId::Flight, Some("flight_reveal"), view, now, out);
                "flight_reveal"
            }
            DemoMoment::GingerbreadCollapse => "gingerbread_collapse",
            DemoMoment::RhythmEncounter => {
                self.hits = 0;
                self.misses = 0;
                self.music(TrackId::Battle, Some("rhythm_intro"), view, now, out);
                "rhythm_intro"
            }
            DemoMoment::SourPatchBeat => {
                self.music(TrackId::Lullaby, Some(HOLD_SCENE), view, now, out);
                self.holding = true;
                self.hold_timer = 0.0;
                self.pending_hold = Some(true);
                HOLD_SCENE
            }
            DemoMoment::MarketCrash => {
                self.music(TrackId::Crash, Some("market_crash"), view, now, out);
                out.push(DirectorAction::Sfx(Sfx::MarketSting));
                "market_crash"
            }
            DemoMoment::EndCard => {
                self.music(TrackId::End, Some("demo_end"), view, now, out);
                "demo_end"
            }
        };
        self.force_scene(scene, now, out);
    }

    fn release_hold_state(&mut self) {
        self.holding = false;
        self.hold_timer = 0.0;
        self.pending_hold = None;
    }

    /// Per-frame hold bookkeeping. `finished` = scenes that ended this frame.
    pub fn tick_hold(&mut self, dt: f32, finished: &[String]) {
        if !self.holding {
            return;
        }
        self.hold_timer += dt;
        let done = finished.iter().any(|f| f == HOLD_SCENE);
        if done || self.hold_timer >= HOLD_TIMEOUT_SECS {
            if !done {
                warn!("director: `{HOLD_SCENE}` ran past {HOLD_TIMEOUT_SECS} s; releasing the demo clock");
            }
            self.holding = false;
            self.pending_hold = Some(false);
        }
    }

    pub fn on_cue(
        &mut self,
        cue: &NarrativeCue,
        view: &DirectorView,
        now: f64,
        out: &mut Vec<DirectorAction>,
    ) {
        match cue {
            NarrativeCue::FlightStarted => out.push(DirectorAction::Bark("bark_flight".into())),
            NarrativeCue::GingerbreadCollapsed => self.gingerbread_bark(now, out),
            NarrativeCue::RhythmEncounterStarted => {
                self.hits = 0;
                self.misses = 0;
                self.music(TrackId::Battle, Some("rhythm_intro"), view, now, out);
                self.scene("rhythm_intro", view, now, out);
            }
            NarrativeCue::RhythmHit { perfect } => {
                out.push(DirectorAction::Sfx(if *perfect {
                    Sfx::HitPerfect
                } else {
                    Sfx::HitGood
                }));
                self.hits += 1;
                if self.hits.is_multiple_of(HIT_BARK_EVERY)
                    && since(self.last_hit_bark, now) >= HIT_BARK_COOLDOWN
                {
                    self.last_hit_bark = Some(now);
                    let pool = if *perfect {
                        "bark_hit_perfect"
                    } else {
                        "bark_hit"
                    };
                    out.push(DirectorAction::Bark(pool.into()));
                }
            }
            NarrativeCue::RhythmMiss => {
                out.push(DirectorAction::Sfx(Sfx::Miss));
                self.misses += 1;
                let worth_saying = self.misses == 1 || self.misses.is_multiple_of(4);
                if worth_saying && since(self.last_miss_bark, now) >= MISS_BARK_COOLDOWN {
                    self.last_miss_bark = Some(now);
                    out.push(DirectorAction::Bark("bark_miss".into()));
                }
            }
            NarrativeCue::RhythmEncounterWon => {
                out.push(DirectorAction::Sfx(Sfx::SlimeSplat));
                self.scene("rhythm_won", view, now, out);
            }
            NarrativeCue::RhythmEncounterLost => self.scene("rhythm_lost", view, now, out),
            NarrativeCue::GlazeWave => self.alien_bark(now, out),
            NarrativeCue::MarketCrash { .. } => {
                out.push(DirectorAction::Sfx(Sfx::MarketSting));
                out.push(DirectorAction::Bark("bark_market".into()));
            }
            NarrativeCue::SugarWarning => self.sugar_warning(view, now, out),
            NarrativeCue::SugarCritical => self.sugar_critical(view, now, out),
            NarrativeCue::DiabetesGameOver => self.force_scene("diabetes_game_over", now, out),
            NarrativeCue::PlayScene(id) => self.force_scene(id, now, out),
        }
    }

    fn alien_bark(&mut self, now: f64, out: &mut Vec<DirectorAction>) {
        if since(self.last_alien_bark, now) >= ALIEN_BARK_COOLDOWN {
            self.last_alien_bark = Some(now);
            out.push(DirectorAction::Bark("bark_alien".into()));
        }
    }

    /// Scripted Glaze taunts during the demo's rhythm encounter.
    pub fn tick_demo_taunts(
        &mut self,
        moment: Option<DemoMoment>,
        now: f64,
        out: &mut Vec<DirectorAction>,
    ) {
        if moment != Some(DemoMoment::RhythmEncounter) {
            return;
        }
        let t = now - self.moment_started;
        while self.demo_taunts_done < DEMO_ALIEN_TAUNTS.len()
            && t >= DEMO_ALIEN_TAUNTS[self.demo_taunts_done]
        {
            self.demo_taunts_done += 1;
            // Scripted taunts ignore the cooldown but still reset it.
            self.last_alien_bark = Some(now);
            out.push(DirectorAction::Bark("bark_alien".into()));
        }
    }

    pub fn on_gingerbread_destroyed(&mut self, now: f64, out: &mut Vec<DirectorAction>) {
        self.gingerbread_bark(now, out);
    }

    fn gingerbread_bark(&mut self, now: f64, out: &mut Vec<DirectorAction>) {
        if since(self.last_gingerbread_bark, now) >= GINGERBREAD_BARK_COOLDOWN {
            self.last_gingerbread_bark = Some(now);
            out.push(DirectorAction::Bark("bark_gingerbread".into()));
        }
    }

    /// Heartbeat sting + the sugar scene. If that scene is already on screen
    /// (cue and level fired together), a companion bark stands in for it.
    fn sugar_line(
        &mut self,
        scene: &str,
        view: &DirectorView,
        now: f64,
        out: &mut Vec<DirectorAction>,
    ) {
        out.push(DirectorAction::Sfx(Sfx::SugarWarning));
        // The demo market dialogue already includes the warning. Let its
        // last line play instead of replacing the scene during the spike.
        if self.last_moment == Some(DemoMoment::MarketCrash) {
            return;
        }
        if view.active_scene == Some(scene) {
            out.push(DirectorAction::Bark("bark_sugar".into()));
        } else {
            self.scene(scene, view, now, out);
        }
    }

    pub fn sugar_warning(&mut self, view: &DirectorView, now: f64, out: &mut Vec<DirectorAction>) {
        if since(self.last_sugar_warning, now) < SUGAR_WARN_COOLDOWN
            || since(self.last_sugar_critical, now) < SUGAR_DEDUPE
        {
            return;
        }
        self.last_sugar_warning = Some(now);
        self.sugar_line("sugar_warning", view, now, out);
    }

    pub fn sugar_critical(&mut self, view: &DirectorView, now: f64, out: &mut Vec<DirectorAction>) {
        if since(self.last_sugar_critical, now) < SUGAR_DEDUPE {
            return;
        }
        self.last_sugar_critical = Some(now);
        // A critical spike also counts as this window's warning.
        self.last_sugar_warning = Some(now);
        self.sugar_line("sugar_critical", view, now, out);
    }

    /// Watch the raw level with hysteresis.
    pub fn on_sugar_level(
        &mut self,
        level: f32,
        view: &DirectorView,
        now: f64,
        out: &mut Vec<DirectorAction>,
    ) {
        if !level.is_finite() {
            return;
        }
        if level < SUGAR_REARM {
            self.sugar_warn_armed = true;
            self.sugar_crit_armed = true;
            return;
        }
        if self.sugar_crit_armed && level >= SUGAR_CRITICAL {
            self.sugar_crit_armed = false;
            self.sugar_warn_armed = false;
            self.sugar_critical(view, now, out);
        } else if self.sugar_warn_armed && level >= SUGAR_WARN {
            self.sugar_warn_armed = false;
            self.sugar_warning(view, now, out);
        }
    }
}

#[derive(SystemParam)]
struct DirectorOut<'w> {
    music: MessageWriter<'w, PlayMusic>,
    sfx: MessageWriter<'w, PlaySfx>,
    scenes: MessageWriter<'w, StartScene>,
    barks: MessageWriter<'w, PlayBark>,
}

#[derive(SystemParam)]
struct DirectorInputs<'w, 's> {
    mode: Option<Res<'w, GameMode>>,
    moment: Option<Res<'w, DemoMoment>>,
    sugar: Option<Res<'w, BloodSugarLevel>>,
    now_playing: Option<Res<'w, NowPlaying>>,
    runner: Option<Res<'w, DialogueRunner>>,
    book: Option<Res<'w, StoryBook>>,
    cues: MessageReader<'w, 's, NarrativeCue>,
    gingerbread: MessageReader<'w, 's, GingerbreadDestroyedEvent>,
    finished: MessageReader<'w, 's, SceneFinished>,
    presenting: Option<Res<'w, shared_core::Presenting>>,
}

fn run_director(
    time: Res<Time>,
    mut director: ResMut<Director>,
    clock: Option<ResMut<DemoClock>>,
    mut progress: Option<ResMut<StoryProgress>>,
    mut inp: DirectorInputs,
    mut out: DirectorOut,
) {
    let now = time.elapsed_secs_f64();
    let dt = time.delta_secs();
    let finished: Vec<String> = inp.finished.read().map(|f| f.0.clone()).collect();
    let view = DirectorView {
        book: inp.book.as_deref(),
        active_scene: inp.runner.as_deref().and_then(|r| r.root_id()),
        now_playing: inp.now_playing.as_deref().and_then(|n| n.track),
    };
    let mode = inp.mode.as_deref().copied().unwrap_or_default();
    let mut actions = Vec::new();

    if director.last_mode != Some(mode) {
        director.last_mode = Some(mode);
        director.last_moment = None;
        if mode == GameMode::Full {
            // Chapter 1 starts at `prologue`; later opens of the Story page
            // resume the chapter, start the next one, or play a gate hint.
            let scene = progress
                .as_deref_mut()
                .map_or_else(|| "prologue".to_string(), StoryProgress::on_story_opened);
            director.start_full_at(&scene, &view, now, &mut actions);
            if let Some(mut clock) = clock {
                clock.hold = false;
            }
            flush(actions, &mut out);
            return;
        }
    }

    if crate::dialogue::presenter_title(mode, inp.moment.as_deref(), inp.presenting.as_deref()) {
        // Leave the slide clock to the presenter. Discard late gameplay
        // cues even on later frames so nothing restarts behind the paper.
        if director.last_moment != Some(DemoMoment::TitleCard) {
            director.last_moment = Some(DemoMoment::TitleCard);
            director.release_hold_state();
            out.music.write(PlayMusic(Some(TrackId::Title)));
        }
        inp.cues.clear();
        inp.gingerbread.clear();
        return;
    }
    if mode == GameMode::Demo {
        if let Some(moment) = inp.moment.as_deref().copied() {
            if director.last_moment != Some(moment) {
                director.last_moment = Some(moment);
                director.on_moment(moment, &view, now, &mut actions);
            }
        }
    }
    if mode == GameMode::Full {
        if let Some(p) = progress.as_deref_mut() {
            if let Some(scene) = p.poll_open(dt, view.active_scene) {
                director.chapter_scene(&scene, now, &mut actions);
            }
        }
    }
    if mode == GameMode::Demo {
        let moment = director.last_moment;
        director.tick_demo_taunts(moment, now, &mut actions);
    }
    director.tick_hold(dt, &finished);
    if let Some(h) = director.pending_hold.take() {
        if let Some(mut clock) = clock {
            clock.hold = h;
        }
    }

    for cue in inp.cues.read() {
        director.on_cue(cue, &view, now, &mut actions);
    }
    if inp.gingerbread.read().count() > 0 {
        director.on_gingerbread_destroyed(now, &mut actions);
    }
    if let Some(level) = inp.sugar.as_deref() {
        director.on_sugar_level(level.0, &view, now, &mut actions);
    }
    flush(actions, &mut out);
}

fn flush(actions: Vec<DirectorAction>, out: &mut DirectorOut) {
    for a in actions {
        match a {
            DirectorAction::Music(t) => {
                out.music.write(PlayMusic(t));
            }
            DirectorAction::Sfx(s) => {
                out.sfx.write(PlaySfx(s));
            }
            DirectorAction::Scene(id) => {
                out.scenes.write(StartScene(id));
            }
            DirectorAction::Bark(p) => {
                out.barks.write(PlayBark(p));
            }
        }
    }
}

pub struct NarrativeDirectorPlugin;

impl Plugin for NarrativeDirectorPlugin {
    fn build(&self, app: &mut App) {
        ensure_common(app);
        app.init_resource::<NowPlaying>()
            .init_resource::<Director>()
            .add_systems(Update, run_director.in_set(NarrativeSet::Director));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogue::DialoguePlugin;
    use crate::ui::DialogueUiPlugin;
    use shared_core::{DemoDirectorPlugin, DialogueActive};
    use std::collections::HashMap;
    use std::time::Duration;

    fn view() -> DirectorView<'static> {
        DirectorView::default()
    }

    fn scenes(a: &[DirectorAction]) -> Vec<&str> {
        a.iter()
            .filter_map(|x| match x {
                DirectorAction::Scene(s) => Some(s.as_str()),
                _ => None,
            })
            .collect()
    }

    fn barks(a: &[DirectorAction]) -> Vec<&str> {
        a.iter()
            .filter_map(|x| match x {
                DirectorAction::Bark(s) => Some(s.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn glaze_taunts_rate_limited_and_scripted_in_demo() {
        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_cue(&NarrativeCue::GlazeWave, &view(), 0.0, &mut out);
        d.on_cue(&NarrativeCue::GlazeWave, &view(), 3.0, &mut out);
        d.on_cue(&NarrativeCue::GlazeWave, &view(), 8.0, &mut out);
        assert_eq!(barks(&out), vec!["bark_alien", "bark_alien"]);

        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_moment(DemoMoment::RhythmEncounter, &view(), 100.0, &mut out);
        out.clear();
        for i in 0..=300 {
            d.tick_demo_taunts(
                Some(DemoMoment::RhythmEncounter),
                100.0 + i as f64 * 0.1,
                &mut out,
            );
        }
        assert_eq!(barks(&out).len(), DEMO_ALIEN_TAUNTS.len());
        // Other moments never taunt.
        let mut out = Vec::new();
        d.on_moment(DemoMoment::SourPatchBeat, &view(), 200.0, &mut out);
        out.clear();
        d.tick_demo_taunts(Some(DemoMoment::SourPatchBeat), 260.0, &mut out);
        assert!(barks(&out).is_empty());
    }

    #[test]
    fn every_moment_maps_to_its_scene_and_music() {
        let expect = [
            (DemoMoment::TitleCard, "demo_title", Some(TrackId::Title)),
            (
                DemoMoment::FlightReveal,
                "flight_reveal",
                Some(TrackId::Flight),
            ),
            (
                DemoMoment::GingerbreadCollapse,
                "gingerbread_collapse",
                None,
            ),
            (
                DemoMoment::RhythmEncounter,
                "rhythm_intro",
                Some(TrackId::Battle),
            ),
            (
                DemoMoment::SourPatchBeat,
                "sour_patch_break",
                Some(TrackId::Lullaby),
            ),
            (
                DemoMoment::MarketCrash,
                "market_crash",
                Some(TrackId::Crash),
            ),
            (DemoMoment::EndCard, "demo_end", Some(TrackId::End)),
        ];
        for (m, scene, track) in expect {
            let mut d = Director::default();
            let mut out = Vec::new();
            d.on_moment(m, &view(), 0.0, &mut out);
            assert_eq!(scenes(&out), vec![scene], "{m:?}");
            let music: Vec<_> = out
                .iter()
                .filter_map(|x| match x {
                    DirectorAction::Music(t) => Some(*t),
                    _ => None,
                })
                .collect();
            assert_eq!(
                music,
                track.map(Some).into_iter().collect::<Vec<_>>(),
                "{m:?}"
            );
            assert_eq!(d.holding, m == DemoMoment::SourPatchBeat);
        }
        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_moment(DemoMoment::MarketCrash, &view(), 0.0, &mut out);
        assert!(out.contains(&DirectorAction::Sfx(Sfx::MarketSting)));
    }

    #[test]
    fn scene_music_directive_wins_over_director_music() {
        let book = StoryBook::parse("== demo_title\n@music title\n* x\n").unwrap();
        let v = DirectorView {
            book: Some(&book),
            ..default()
        };
        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_moment(DemoMoment::TitleCard, &v, 0.0, &mut out);
        assert_eq!(out, vec![DirectorAction::Scene("demo_title".into())]);
    }

    #[test]
    fn music_not_restarted_when_already_playing() {
        let v = DirectorView {
            now_playing: Some(TrackId::Battle),
            ..default()
        };
        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_cue(&NarrativeCue::RhythmEncounterStarted, &v, 0.0, &mut out);
        assert_eq!(out, vec![DirectorAction::Scene("rhythm_intro".into())]);
    }

    #[test]
    fn hold_released_on_finish_or_timeout() {
        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_moment(DemoMoment::SourPatchBeat, &view(), 0.0, &mut out);
        assert_eq!(d.pending_hold.take(), Some(true));
        d.tick_hold(1.0, &["rhythm_intro".into()]);
        assert!(d.holding, "other scenes finishing don't release");
        d.tick_hold(1.0, &[HOLD_SCENE.into()]);
        assert!(!d.holding);
        assert_eq!(d.pending_hold.take(), Some(false));

        d.on_moment(DemoMoment::SourPatchBeat, &view(), 100.0, &mut out);
        d.pending_hold.take();
        for _ in 0..59 {
            d.tick_hold(1.0, &[]);
        }
        assert!(d.holding);
        d.tick_hold(1.0, &[]);
        assert!(!d.holding, "60 s safety timeout");
        assert_eq!(d.pending_hold, Some(false));

        // moving on drops the hold without touching the clock
        d.on_moment(DemoMoment::SourPatchBeat, &view(), 200.0, &mut out);
        d.on_moment(DemoMoment::MarketCrash, &view(), 201.0, &mut out);
        assert!(!d.holding);
        assert_eq!(d.pending_hold, None);
    }

    #[test]
    fn rhythm_hits_bark_every_eighth_and_rate_limited() {
        let mut d = Director::default();
        let mut out = Vec::new();
        for i in 0..16 {
            d.on_cue(
                &NarrativeCue::RhythmHit { perfect: true },
                &view(),
                i as f64 * 0.5,
                &mut out,
            );
        }
        assert_eq!(
            out.iter()
                .filter(|a| **a == DirectorAction::Sfx(Sfx::HitPerfect))
                .count(),
            16
        );
        // hit 8 at t=3.5 barks; hit 16 at t=7.5 is 4 s later -> barks
        assert_eq!(barks(&out), vec!["bark_hit_perfect", "bark_hit_perfect"]);
        out.clear();
        for i in 0..8 {
            d.on_cue(
                &NarrativeCue::RhythmHit { perfect: false },
                &view(),
                7.6 + i as f64 * 0.1,
                &mut out,
            );
        }
        assert!(barks(&out).is_empty(), "too soon after the last hit bark");
        assert!(out.contains(&DirectorAction::Sfx(Sfx::HitGood)));
        out.clear();
        for i in 0..8 {
            d.on_cue(
                &NarrativeCue::RhythmHit { perfect: false },
                &view(),
                20.0 + i as f64,
                &mut out,
            );
        }
        assert_eq!(barks(&out), vec!["bark_hit"]);
    }

    #[test]
    fn misses_bark_occasionally() {
        let mut d = Director::default();
        let mut out = Vec::new();
        for i in 0..12 {
            d.on_cue(&NarrativeCue::RhythmMiss, &view(), i as f64 * 2.0, &mut out);
        }
        assert_eq!(
            out.iter()
                .filter(|a| **a == DirectorAction::Sfx(Sfx::Miss))
                .count(),
            12
        );
        let n = barks(&out).len();
        assert!((2..=4).contains(&n), "{n} miss barks");
    }

    #[test]
    fn cue_table() {
        let mut d = Director::default();
        let mut out = Vec::new();
        let v = view();
        d.on_cue(&NarrativeCue::FlightStarted, &v, 0.0, &mut out);
        d.on_cue(&NarrativeCue::GingerbreadCollapsed, &v, 0.0, &mut out);
        d.on_gingerbread_destroyed(1.0, &mut out); // rate limited
        d.on_gingerbread_destroyed(7.0, &mut out);
        d.on_cue(&NarrativeCue::RhythmEncounterWon, &v, 8.0, &mut out);
        d.on_cue(&NarrativeCue::RhythmEncounterLost, &v, 9.0, &mut out);
        d.on_cue(
            &NarrativeCue::MarketCrash {
                commodity: "taffy".into(),
                percent_drop: 40.0,
            },
            &v,
            10.0,
            &mut out,
        );
        d.on_cue(&NarrativeCue::DiabetesGameOver, &v, 11.0, &mut out);
        d.on_cue(
            &NarrativeCue::PlayScene("prologue".into()),
            &v,
            12.0,
            &mut out,
        );
        assert_eq!(
            barks(&out),
            vec![
                "bark_flight",
                "bark_gingerbread",
                "bark_gingerbread",
                "bark_market"
            ]
        );
        assert_eq!(
            scenes(&out),
            vec![
                "rhythm_won",
                "rhythm_lost",
                "diabetes_game_over",
                "prologue"
            ]
        );
        assert!(out.contains(&DirectorAction::Sfx(Sfx::SlimeSplat)));
        assert!(out.contains(&DirectorAction::Sfx(Sfx::MarketSting)));
    }

    #[test]
    fn repeated_scene_requests_collapse() {
        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_moment(DemoMoment::RhythmEncounter, &view(), 0.0, &mut out);
        d.on_cue(
            &NarrativeCue::RhythmEncounterStarted,
            &view(),
            1.0,
            &mut out,
        );
        assert_eq!(scenes(&out), vec!["rhythm_intro"]);
        assert_eq!(
            out.iter()
                .filter(|a| matches!(a, DirectorAction::Music(_)))
                .count(),
            1
        );
        let active = DirectorView {
            active_scene: Some("rhythm_intro"),
            ..default()
        };
        d.on_cue(
            &NarrativeCue::RhythmEncounterStarted,
            &active,
            30.0,
            &mut out,
        );
        assert_eq!(scenes(&out), vec!["rhythm_intro"], "already on screen");
    }

    #[test]
    fn sugar_cues_cooldown_and_dedupe_with_level() {
        let mut d = Director::default();
        let mut out = Vec::new();
        d.on_cue(&NarrativeCue::SugarWarning, &view(), 0.0, &mut out);
        d.on_sugar_level(0.75, &view(), 1.0, &mut out); // same event via level
        d.on_cue(&NarrativeCue::SugarWarning, &view(), 10.0, &mut out); // cooldown
        assert_eq!(scenes(&out), vec!["sugar_warning"]);
        assert_eq!(
            out.iter()
                .filter(|a| **a == DirectorAction::Sfx(Sfx::SugarWarning))
                .count(),
            1
        );
        d.on_cue(&NarrativeCue::SugarWarning, &view(), 21.0, &mut out);
        assert_eq!(scenes(&out), vec!["sugar_warning", "sugar_warning"]);

        out.clear();
        d.on_sugar_level(0.95, &view(), 30.0, &mut out);
        d.on_cue(&NarrativeCue::SugarCritical, &view(), 31.0, &mut out);
        assert_eq!(scenes(&out), vec!["sugar_critical"]);
    }

    #[test]
    fn sugar_level_hysteresis() {
        let mut d = Director::default();
        let mut out = Vec::new();
        let mut t = 0.0;
        let mut feed = |d: &mut Director, l: f32, out: &mut Vec<DirectorAction>| {
            t += 30.0; // past every cooldown
            d.on_sugar_level(l, &view(), t, out);
        };
        feed(&mut d, 0.5, &mut out);
        feed(&mut d, 0.69, &mut out);
        assert!(out.is_empty());
        feed(&mut d, 0.71, &mut out);
        assert_eq!(scenes(&out), vec!["sugar_warning"]);
        feed(&mut d, 0.65, &mut out);
        feed(&mut d, 0.72, &mut out);
        assert_eq!(scenes(&out).len(), 1, "no re-arm above 0.6");
        feed(&mut d, 0.91, &mut out);
        assert_eq!(scenes(&out), vec!["sugar_warning", "sugar_critical"]);
        feed(&mut d, 0.95, &mut out);
        assert_eq!(scenes(&out).len(), 2);
        feed(&mut d, 0.5, &mut out);
        feed(&mut d, 0.75, &mut out);
        assert_eq!(scenes(&out).len(), 3, "re-armed below 0.6");
        feed(&mut d, f32::NAN, &mut out);
        assert_eq!(scenes(&out).len(), 3);
    }

    #[test]
    fn demo_crash_warns_once_without_interrupting_the_narrator() {
        let mut d = Director {
            last_moment: Some(DemoMoment::MarketCrash),
            ..default()
        };
        let mut out = Vec::new();
        let v = DirectorView {
            active_scene: Some("market_crash"),
            ..default()
        };
        d.on_cue(&NarrativeCue::SugarCritical, &v, 4.6, &mut out);
        d.on_sugar_level(0.85, &v, 4.6, &mut out);
        assert!(matches!(
            out.as_slice(),
            [DirectorAction::Sfx(Sfx::SugarWarning)]
        ));
    }

    #[test]
    fn sugar_scene_plays_even_over_another_scene() {
        let mut d = Director::default();
        let mut out = Vec::new();
        let v = DirectorView {
            active_scene: Some("market_crash"),
            ..default()
        };
        d.on_cue(&NarrativeCue::SugarWarning, &v, 0.0, &mut out);
        assert_eq!(scenes(&out), vec!["sugar_warning"]);
        let v = DirectorView {
            active_scene: Some("sugar_critical"),
            ..default()
        };
        d.on_cue(&NarrativeCue::SugarCritical, &v, 30.0, &mut out);
        assert_eq!(scenes(&out), vec!["sugar_warning"], "already on screen");
        assert_eq!(barks(&out), vec!["bark_sugar"]);
    }

    #[test]
    fn full_start_plays_prologue() {
        let mut d = Director::default();
        let mut out = Vec::new();
        d.start_full(&view(), 0.0, &mut out);
        assert_eq!(scenes(&out), vec!["prologue"]);
        assert!(out.contains(&DirectorAction::Music(Some(TrackId::Title))));
    }

    // ---- Bevy headless ----

    #[derive(Resource, Default)]
    struct Log {
        started: Vec<String>,
        finished: Vec<String>,
        max_hold_secs: f32,
        hold_secs: f32,
    }

    fn record(
        time: Res<Time>,
        mut log: ResMut<Log>,
        mut s: MessageReader<StartScene>,
        mut f: MessageReader<SceneFinished>,
        clock: Option<Res<DemoClock>>,
    ) {
        log.started.extend(s.read().map(|x| x.0.clone()));
        log.finished.extend(f.read().map(|x| x.0.clone()));
        if clock.is_some_and(|c| c.hold) {
            log.hold_secs += time.delta_secs();
            log.max_hold_secs = log.max_hold_secs.max(log.hold_secs);
        } else {
            log.hold_secs = 0.0;
        }
    }

    fn app(mode: GameMode) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .insert_resource(mode)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(50),
            ))
            .add_plugins(DemoDirectorPlugin)
            .add_plugins((DialoguePlugin, DialogueUiPlugin, NarrativeDirectorPlugin))
            .init_resource::<Log>()
            .add_systems(Update, record.after(NarrativeSet::Ui));
        app
    }

    #[test]
    fn presenter_title_cancels_held_scene_and_discards_late_cues() {
        let mut app = app(GameMode::Demo);
        app.world_mut()
            .resource_mut::<shared_core::Presenting>()
            .active = true;
        app.insert_resource(DemoMoment::SourPatchBeat);
        app.update();
        app.world_mut()
            .write_message(PlayBark("bark_flight".into()));
        app.update();
        assert!(app.world().resource::<Director>().holding);
        assert_eq!(app.world().resource::<DialogueRunner>().queued_barks(), 1);

        // End during the night shift, followed by an event from the old shot.
        app.world_mut()
            .resource_mut::<shared_core::Presenting>()
            .slides_on_screen = true;
        app.insert_resource(DemoMoment::TitleCard);
        app.world_mut()
            .write_message(NarrativeCue::RhythmEncounterWon);
        app.update();
        let world = app.world();
        assert!(!world.resource::<Director>().holding);
        assert_eq!(world.resource::<Director>().pending_hold, None);
        assert!(
            world.resource::<DemoClock>().hold,
            "the presentation owns this hold"
        );
        assert_eq!(world.resource::<Log>().finished, [HOLD_SCENE.to_owned()]);
        let music = world
            .resource::<Messages<PlayMusic>>()
            .iter_current_update_messages();
        assert_eq!(
            music.copied().collect::<Vec<_>>(),
            [PlayMusic(Some(TrackId::Title))]
        );

        let book = crate::story::builtin_story();
        let mut runner = app.world_mut().resource_mut::<DialogueRunner>();
        runner.play_bark(&book, "bark_flight", &mut Vec::new());
        assert!(runner.bark.is_some());
        app.world_mut()
            .write_message(StartScene("market_crash".into()));
        app.world_mut().write_message(PlayBark("bark_hit".into()));
        app.world_mut().write_message(NarrativeCue::SugarCritical);
        app.update();
        let world = app.world();
        let runner = world.resource::<DialogueRunner>();
        assert!(!runner.is_active() && !world.resource::<DialogueActive>().0);
        assert!(runner.bark.is_none() && runner.queued_barks() == 0);
        assert_eq!(
            world
                .resource::<Messages<PlayMusic>>()
                .iter_current_update_messages()
                .count(),
            0
        );
        assert_eq!(
            world
                .resource::<Messages<crate::PlayVoiceBlip>>()
                .iter_current_update_messages()
                .count(),
            0
        );

        app.world_mut()
            .resource_mut::<shared_core::Presenting>()
            .slides_on_screen = false;
        app.insert_resource(DemoMoment::FlightReveal);
        app.update();
        assert_eq!(
            app.world().resource::<DialogueRunner>().root_id(),
            Some("flight_reveal")
        );
    }

    #[test]
    fn presenter_restart_clears_fading_end_card_without_suppressing_regular_demo() {
        let mut app = app(GameMode::Demo);
        app.world_mut()
            .resource_mut::<shared_core::Presenting>()
            .active = true;
        app.insert_resource(DemoMoment::EndCard);
        app.update();
        app.update();
        assert!(app.world().resource::<crate::ui::UiAnim>().card_alpha > 0.);
        app.insert_resource(DemoMoment::TitleCard);
        app.update();
        assert!(app
            .world()
            .resource::<crate::ui::UiAnim>()
            .last_card
            .is_empty());
        assert!(!app.world().resource::<DialogueActive>().0);

        let mut regular = self::app(GameMode::Demo);
        regular.update();
        assert_eq!(
            regular.world().resource::<DialogueRunner>().root_id(),
            Some("demo_title")
        );
    }

    #[test]
    fn demo_tour_twice_headless() {
        let mut app = app(GameMode::Demo);
        let mut steps = 0;
        // Each tour is ~172 s plus any time sour_patch_break holds it.
        while app.world().resource::<DemoClock>().loops < 2 && steps < 20 * 600 {
            app.update();
            steps += 1;
        }
        let loops = app.world().resource::<DemoClock>().loops;
        assert!(loops >= 2, "only {loops} loops in {steps} steps");
        let log = app.world().resource::<Log>();
        let mut count: HashMap<&str, usize> = HashMap::new();
        for s in &log.started {
            *count.entry(s.as_str()).or_default() += 1;
        }
        for scene in [
            "demo_title",
            "flight_reveal",
            "gingerbread_collapse",
            "rhythm_intro",
            "sour_patch_break",
            "market_crash",
            "demo_end",
        ] {
            assert!(
                count.get(scene).copied().unwrap_or(0) >= 2,
                "{scene}: {count:?}"
            );
        }
        assert!(!log.started.contains(&"prologue".to_string()));
        assert!(log.finished.iter().filter(|f| *f == HOLD_SCENE).count() >= 2);
        assert!(log.max_hold_secs <= HOLD_TIMEOUT_SECS + 1.0);
        assert!(!app.world().resource::<DemoClock>().hold);
    }

    #[test]
    fn hold_times_out_if_scene_never_finishes() {
        // A sour_patch_break that would take forever in full mode (no auto):
        // force Full-mode style waiting by never advancing (demo auto is on,
        // so use a huge pause instead).
        let book = StoryBook::parse("== sour_patch_break\n(pause 60)\n(pause 60)\n").unwrap();
        let mut app = app(GameMode::Demo);
        app.insert_resource(book);
        app.insert_resource(DemoMoment::SourPatchBeat);
        let mut held = false;
        for _ in 0..(70 * 20) {
            app.update();
            held |= app.world().resource::<DemoClock>().hold;
        }
        assert!(held, "the clock was held");
        assert_ne!(
            *app.world().resource::<DemoMoment>(),
            DemoMoment::SourPatchBeat,
            "timeout released it"
        );
    }

    #[test]
    fn full_mode_starts_prologue() {
        let mut app = app(GameMode::Full);
        for _ in 0..10 {
            app.update();
        }
        let log = app.world().resource::<Log>();
        assert_eq!(log.started, vec!["prologue".to_string()]);
        assert!(app.world().resource::<DialogueActive>().0);
        assert_eq!(
            app.world().resource::<DialogueRunner>().root_id(),
            Some("prologue")
        );
    }

    #[test]
    fn cues_reach_dialogue_headless() {
        let mut app = app(GameMode::Full);
        app.update();
        app.world_mut()
            .write_message(NarrativeCue::PlayScene("rhythm_won".into()));
        app.world_mut().write_message(GingerbreadDestroyedEvent {
            position: Vec3::ZERO,
        });
        app.world_mut().resource_mut::<BloodSugarLevel>().0 = 0.8;
        for _ in 0..5 {
            app.update();
        }
        let log = app.world().resource::<Log>();
        assert!(log.started.contains(&"rhythm_won".to_string()));
        assert!(log.finished.contains(&"prologue".to_string()), "replaced");
        assert!(!app.world().resource::<Director>().sugar_warn_armed);
    }

    #[test]
    fn leaving_demo_starts_full_game() {
        let mut app = app(GameMode::Demo);
        for _ in 0..20 {
            app.update();
        }
        *app.world_mut().resource_mut::<GameMode>() = GameMode::Full;
        for _ in 0..5 {
            app.update();
        }
        let log = app.world().resource::<Log>();
        assert_eq!(log.started.first().map(String::as_str), Some("demo_title"));
        assert_eq!(log.started.last().map(String::as_str), Some("prologue"));
    }
}
