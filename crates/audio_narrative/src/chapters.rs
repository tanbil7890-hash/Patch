//! Chapter progression for the full game (never active in the demo).
//!
//! World 1 is split into five chapters. The story files chain straight through
//! with `-> goto` (`lemmy_wrappers -> ch2_start`, ...). In the full game the
//! dialogue runner is told to stop before the next chapter's start scene
//! ([`DialogueRunner::stop_before`]), so the chain ends there and the next
//! chapter stays locked behind a gameplay [`Gate`] (fly a while, win a rhythm
//! fight, knock down gingerbread, or just play). Once the gate is met the
//! Story page starts that held scene. Chapter 5 has a second gate in the middle:
//! after `sugar_moon` the player has to win a fight before `ch5_cable`. That is
//! modelled as its own table entry, "5b" (`number: 5, part: 2`), so the table
//! has six entries and every entry has exactly one gate after it. The last
//! entry's gate is [`Gate::End`]: World 1 is over.
//!
//! Every gate also opens by itself after [`GATE_FALLBACK_SECS`] of play, so a
//! broken gameplay system can never soft-lock the story.
//!
//! How it runs:
//! * [`track_story_progress`] is in plain `Update` ([`ChapterSet::Track`],
//!   after the dialogue), with no run condition. It counts gate progress even
//!   while the Story page is closed and `NarrativeSet::Director` is not
//!   running, and it notices when a chapter ends (dialogue [`SceneChainEnded`]
//!   held at the next chapter's start, or `world1_end` played out).
//! * [`apply_stop_before`] ([`ChapterSet::Barrier`], ungated, right before the
//!   dialogue) keeps the runner's `stop_before` list up to date, and sets its
//!   `hold_scene` to the gate hint so the hint plays the moment the chain is
//!   held (the game leaves the Story page as soon as the dialogue stops, so
//!   the hint has to follow in the same frame). Both are empty in the demo,
//!   when gates are off, and after World 1.
//! * Gates can be switched off ([`StoryProgress::gates_enabled`]); then the
//!   story plays straight through as written. `PATCH_STORY_TEST=1` (the game's
//!   end-to-end story check) switches them off.
//! * Starting scenes is the director's job (`NarrativeSet::Director`, which the
//!   game only runs while the Story page is open). When the page opens it asks
//!   [`StoryProgress::on_story_opened`] what to play: the chapter (resumed at
//!   the scene the player was in), the next chapter if its gate is met, or a
//!   short hint from `assets/story/hints.story`. While the page stays open it
//!   calls [`StoryProgress::poll_open`] each frame.
//!
//! Progress is not saved between runs.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use bevy::prelude::*;
use shared_core::{FlightVelocity, GameMode, GingerbreadDestroyedEvent, NarrativeCue};

use crate::dialogue::{
    ensure_common, DialogueRunner, NarrativeSet, SceneChainEnded, CHARS_PER_SEC,
};
use crate::story::{Statement, StoryBook, DEFAULT_AUTO_SECS};

/// Any gate opens by itself after this much play once it starts counting.
pub const GATE_FALLBACK_SECS: f32 = 240.0;
/// `FlightVelocity` above this (m/s) counts as flying.
pub const FLY_MIN_SPEED: f32 = 3.0;
/// With the Story page open and nothing on screen for this long, the director
/// restarts the chapter (it was interrupted) or shows the gate hint.
pub const RESUME_IDLE_SECS: f32 = 1.5;
/// Longest frame step the gate clock accepts (a hitch or a debugger pause
/// shouldn't open a gate).
pub const MAX_GATE_DT: f32 = 0.25;
/// Played when the Story page opens after World 1 is over.
pub const FINAL_HINT_SCENE: &str = "hint_end";
/// Playtime estimate: one rhythm encounter is about one loop of the battle
/// track (32 bars at 128 BPM = 60 s).
pub const RHYTHM_FIGHT_EST_SECS: f32 = 60.0;
/// Playtime estimate: flying to a gingerbread house and knocking it down.
pub const COLLAPSE_EST_SECS: f32 = 20.0;
/// Playtime estimate: reading a choice menu and picking.
pub const CHOICE_EST_SECS: f32 = 3.0;

/// What has to happen before the next chapter unlocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gate {
    /// Fly (speed above [`FLY_MIN_SPEED`]) for this many seconds in total.
    FlyFor { secs: f32 },
    /// Win this many rhythm encounters (`NarrativeCue::RhythmEncounterWon`).
    WinRhythm { count: u32 },
    /// Knock down this many gingerbread houses.
    Collapse { count: u32 },
    /// Just play for this long.
    PlayFor { secs: f32 },
    /// Nothing comes after: the story is over.
    End,
}

impl Gate {
    /// Rough least time a player needs to meet the gate (playtime estimate).
    pub fn min_secs(self) -> f32 {
        match self {
            Gate::FlyFor { secs } | Gate::PlayFor { secs } => secs.max(0.0),
            Gate::WinRhythm { count } => count as f32 * RHYTHM_FIGHT_EST_SECS,
            Gate::Collapse { count } => count as f32 * COLLAPSE_EST_SECS,
            Gate::End => 0.0,
        }
    }
}

/// One entry of the chapter table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chapter {
    /// Chapter number shown to the player (1..=5).
    pub number: u8,
    /// 1 for a whole chapter; chapter 5 has a part 2 after its middle gate.
    pub part: u8,
    pub title: &'static str,
    /// Scene started when this entry begins (or after a page reopen with no
    /// resume point).
    pub start_scene: &'static str,
    /// The entry is done when one of these scenes plays to its end.
    pub end_scenes: &'static [&'static str],
    /// What unlocks the next entry.
    pub gate: Gate,
    /// Played when the Story page opens while `gate` is still locked.
    pub hint_scene: &'static str,
}

impl Chapter {
    /// "Chapter 2 · The Caramel Mill"
    pub fn label(&self) -> String {
        format!("Chapter {} \u{b7} {}", self.number, self.title)
    }
}

/// World 1, in order. Index into this with [`StoryProgress::chapter`].
pub const CHAPTERS: &[Chapter] = &[
    Chapter {
        number: 1,
        part: 1,
        title: "Gumdrop Flats",
        start_scene: "prologue",
        end_scenes: &["lemmy_wrappers"],
        gate: Gate::FlyFor { secs: 60.0 },
        hint_scene: "hint_ch1",
    },
    Chapter {
        number: 2,
        part: 1,
        title: "The Caramel Mill",
        start_scene: "ch2_start",
        end_scenes: &["laser_take", "laser_sure"],
        gate: Gate::WinRhythm { count: 1 },
        hint_scene: "hint_ch2",
    },
    Chapter {
        number: 3,
        part: 1,
        title: "After the Raid",
        start_scene: "ch3_start",
        end_scenes: &["old_tart_story"],
        gate: Gate::Collapse { count: 2 },
        hint_scene: "hint_ch3",
    },
    Chapter {
        number: 4,
        part: 1,
        title: "The Sorting Yard",
        start_scene: "ch4_start",
        end_scenes: &["strike_now", "strike_wait", "strike_market"],
        gate: Gate::PlayFor { secs: 180.0 },
        hint_scene: "hint_ch4",
    },
    Chapter {
        number: 5,
        part: 1,
        title: "Strike Night",
        start_scene: "ch5_start",
        end_scenes: &["sugar_moon"],
        gate: Gate::WinRhythm { count: 1 },
        hint_scene: "hint_ch5",
    },
    Chapter {
        number: 5,
        part: 2,
        title: "Strike Night",
        start_scene: "ch5_cable",
        end_scenes: &["world1_end"],
        gate: Gate::End,
        hint_scene: FINAL_HINT_SCENE,
    },
];

/// Counts toward one gate. Pure; see the unit tests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateTracker {
    pub gate: Gate,
    /// Seconds since the gate started counting (drives `PlayFor` and the fallback).
    pub elapsed: f32,
    /// Seconds spent flying.
    pub flown: f32,
    pub wins: u32,
    pub collapses: u32,
}

impl GateTracker {
    pub fn new(gate: Gate) -> Self {
        Self {
            gate,
            elapsed: 0.0,
            flown: 0.0,
            wins: 0,
            collapses: 0,
        }
    }

    /// Advance the clock. `speed` is `FlightVelocity` (m/s).
    pub fn tick(&mut self, dt: f32, speed: f32) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_GATE_DT)
        } else {
            0.0
        };
        self.elapsed += dt;
        if speed.is_finite() && speed.abs() > FLY_MIN_SPEED {
            self.flown += dt;
        }
    }

    pub fn add_wins(&mut self, n: u32) {
        self.wins = self.wins.saturating_add(n);
    }

    pub fn add_collapses(&mut self, n: u32) {
        self.collapses = self.collapses.saturating_add(n);
    }

    /// 0..1 toward the real goal (not counting the fallback timer).
    pub fn goal_progress(&self) -> f32 {
        let ratio = |have: f32, need: f32| if need <= 0.0 { 1.0 } else { have / need };
        let p = match self.gate {
            Gate::FlyFor { secs } => ratio(self.flown, secs),
            Gate::PlayFor { secs } => ratio(self.elapsed, secs),
            Gate::WinRhythm { count } => ratio(self.wins as f32, count as f32),
            Gate::Collapse { count } => ratio(self.collapses as f32, count as f32),
            Gate::End => 0.0,
        };
        p.clamp(0.0, 1.0)
    }

    /// The fallback timer has run out.
    pub fn timed_out(&self) -> bool {
        self.gate != Gate::End && self.elapsed >= GATE_FALLBACK_SECS
    }

    pub fn met(&self) -> bool {
        self.gate != Gate::End && (self.goal_progress() >= 1.0 || self.timed_out())
    }

    /// 0..1 shown to the player: 1 once met, else the real goal progress.
    pub fn progress(&self) -> f32 {
        if self.met() {
            1.0
        } else {
            self.goal_progress()
        }
    }

    /// What is left to do, in a few words ("fly 34 / 60 s").
    pub fn describe(&self) -> String {
        match self.gate {
            Gate::FlyFor { secs } => {
                format!("fly {:.0} / {:.0} s", self.flown.min(secs).floor(), secs)
            }
            Gate::PlayFor { secs } => {
                format!("play {:.0} / {:.0} s", self.elapsed.min(secs).floor(), secs)
            }
            Gate::WinRhythm { count } => {
                format!("win a rhythm fight ({} / {count})", self.wins.min(count))
            }
            Gate::Collapse { count } => {
                format!(
                    "knock down gingerbread ({} / {count})",
                    self.collapses.min(count)
                )
            }
            Gate::End => "World 1 complete".to_string(),
        }
    }
}

/// Where the full game's story is. Lives for the whole run (not saved).
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct StoryProgress {
    /// True in `GameMode::Full`. Nothing here changes in the demo.
    pub active: bool,
    /// Index into [`CHAPTERS`] (0..=5; 5 is chapter 5 part 2).
    pub chapter: usize,
    /// The current entry's end scene has played; its gate is counting.
    pub scene_done: bool,
    /// 0..1 toward the gate (1 once unlocked).
    pub gate_progress: f32,
    /// The gate is met: the next chapter starts next time the page is open.
    pub unlocked: bool,
    /// World 1 is over (`world1_end` played).
    pub finished: bool,
    pub tracker: GateTracker,
    /// Scene the player was last in during this chapter (resumed on reopen).
    pub resume_scene: Option<String>,
    /// Root id of the chapter scene we last started.
    pub playing_root: Option<String>,
    /// The gate hint has played since the page opened / the chapter ended.
    pub hint_shown: bool,
    /// Seconds the open Story page has had nothing on screen.
    pub idle_secs: f32,
    /// False = no gates: chapters chain straight through (story test runs).
    pub gates_enabled: bool,
}

impl Default for StoryProgress {
    fn default() -> Self {
        Self {
            active: false,
            chapter: 0,
            scene_done: false,
            gate_progress: 0.0,
            unlocked: false,
            finished: false,
            tracker: GateTracker::new(CHAPTERS[0].gate),
            resume_scene: None,
            playing_root: None,
            hint_shown: false,
            idle_secs: 0.0,
            gates_enabled: true,
        }
    }
}

impl StoryProgress {
    pub fn current(&self) -> &'static Chapter {
        CHAPTERS
            .get(self.chapter)
            .unwrap_or(&CHAPTERS[CHAPTERS.len() - 1])
    }

    /// "Chapter 2 · The Caramel Mill"
    pub fn indicator(&self) -> String {
        self.current().label()
    }

    /// Indicator plus what the gate still needs, for a small UI line.
    pub fn status_line(&self) -> String {
        if self.finished {
            return "World 1 \u{b7} complete".to_string();
        }
        if !self.scene_done {
            return self.indicator();
        }
        if self.unlocked {
            return format!("{} \u{b7} next chapter is ready", self.indicator());
        }
        format!(
            "{} \u{b7} next: {}",
            self.indicator(),
            self.tracker.describe()
        )
    }

    fn is_hint(id: &str) -> bool {
        id == FINAL_HINT_SCENE || CHAPTERS.iter().any(|c| c.hint_scene == id)
    }

    /// Scenes the dialogue may not jump into right now (the starts of every
    /// later chapter). Empty when gates are off or World 1 is over.
    pub fn stop_before(&self) -> Vec<String> {
        if !self.active || !self.gates_enabled || self.finished {
            return Vec::new();
        }
        CHAPTERS
            .iter()
            .skip(self.chapter + 1)
            .map(|c| c.start_scene.to_string())
            .collect()
    }

    /// A dialogue chain stopped (`held` = it stopped instead of jumping into
    /// that scene). Returns true if that finished the chapter.
    pub fn on_chain_ended(&mut self, last: &str, completed: bool, held: Option<&str>) -> bool {
        if !completed || self.scene_done || self.finished {
            return false;
        }
        let ch = self.current();
        let next_start = CHAPTERS.get(self.chapter + 1).map(|c| c.start_scene);
        let done = match held {
            Some(h) => Some(h) == next_start,
            None => ch.end_scenes.contains(&last),
        };
        if !done {
            return false;
        }
        self.scene_done = true;
        self.resume_scene = None;
        self.playing_root = None;
        // A held chain goes straight into the hint (the runner's hold_scene).
        self.hint_shown = held.is_some();
        self.tracker = GateTracker::new(ch.gate);
        if ch.gate == Gate::End {
            self.finished = true;
        }
        self.refresh();
        true
    }

    /// Feed one frame of gameplay into the gate (only counts once the
    /// chapter's scene is done).
    pub fn track(&mut self, dt: f32, speed: f32, wins: u32, collapses: u32) {
        if !self.scene_done || self.finished {
            return;
        }
        self.tracker.tick(dt, speed);
        self.tracker.add_wins(wins);
        self.tracker.add_collapses(collapses);
        self.refresh();
    }

    fn refresh(&mut self) {
        self.unlocked = !self.finished && self.tracker.met();
        self.gate_progress = self.tracker.progress();
    }

    /// Remember where the player is inside the chapter's scenes. With gates
    /// off the story runs straight into later chapters; follow it there.
    pub fn note_runner(&mut self, root: Option<&str>, scene: Option<&str>) {
        if self.finished {
            return;
        }
        if let Some(scene) = scene {
            let later = CHAPTERS
                .iter()
                .enumerate()
                .skip(self.chapter + 1)
                .find(|(_, c)| c.start_scene == scene)
                .map(|(i, _)| i);
            if let Some(i) = later {
                // Only reachable this way when the gate didn't hold the chain.
                self.chapter = i;
                self.scene_done = false;
                self.unlocked = false;
                self.gate_progress = 0.0;
                self.tracker = GateTracker::new(self.current().gate);
                self.hint_shown = false;
                if let Some(root) = root {
                    self.playing_root = Some(root.to_string());
                }
            }
        }
        if self.scene_done {
            return;
        }
        if let (Some(root), Some(scene)) = (root, scene) {
            if self.playing_root.as_deref() == Some(root)
                && self.resume_scene.as_deref() != Some(scene)
            {
                self.resume_scene = Some(scene.to_string());
            }
        }
    }

    /// Move to the next entry if the gate is met. Returns its start scene.
    pub fn advance(&mut self) -> Option<&'static str> {
        if !(self.scene_done && self.unlocked)
            || self.finished
            || self.chapter + 1 >= CHAPTERS.len()
        {
            return None;
        }
        self.chapter += 1;
        let ch = self.current();
        self.scene_done = false;
        self.unlocked = false;
        self.gate_progress = 0.0;
        self.tracker = GateTracker::new(ch.gate);
        self.resume_scene = None;
        self.hint_shown = false;
        self.playing_root = Some(ch.start_scene.to_string());
        Some(ch.start_scene)
    }

    fn resume(&mut self) -> String {
        let id = self
            .resume_scene
            .clone()
            .unwrap_or_else(|| self.current().start_scene.to_string());
        self.playing_root = Some(id.clone());
        id
    }

    /// The Story page just opened (the director's full-game start). Returns
    /// the scene to play.
    pub fn on_story_opened(&mut self) -> String {
        self.active = true;
        self.idle_secs = 0.0;
        self.hint_shown = false;
        if self.finished {
            self.hint_shown = true;
            return FINAL_HINT_SCENE.to_string();
        }
        if !self.scene_done {
            return self.resume();
        }
        if let Some(start) = self.advance() {
            return start.to_string();
        }
        self.hint_shown = true;
        self.current().hint_scene.to_string()
    }

    /// Each frame while the Story page is open. `on_screen` is the root id of
    /// the scene the dialogue runner is playing. Returns a scene to start.
    pub fn poll_open(&mut self, dt: f32, on_screen: Option<&str>) -> Option<String> {
        let story_on_screen = on_screen.is_some_and(|id| !Self::is_hint(id));
        if self.scene_done && self.unlocked && !story_on_screen {
            if let Some(start) = self.advance() {
                self.idle_secs = 0.0;
                return Some(start.to_string());
            }
        }
        if on_screen.is_some() {
            self.idle_secs = 0.0;
            return None;
        }
        self.idle_secs += if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if self.idle_secs < RESUME_IDLE_SECS {
            return None;
        }
        self.idle_secs = 0.0;
        if self.finished {
            return None;
        }
        if !self.scene_done {
            // Something replaced the chapter scene: pick it back up.
            return Some(self.resume());
        }
        if !self.hint_shown {
            self.hint_shown = true;
            return Some(self.current().hint_scene.to_string());
        }
        None
    }
}

/// Where the chapter systems run. Never give these sets a run condition.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChapterSet {
    /// Before `NarrativeSet::Dialogue`: [`apply_stop_before`].
    Barrier,
    /// After `NarrativeSet::Dialogue`: [`track_story_progress`].
    Track,
}

/// Keep `DialogueRunner::stop_before` in step with the chapter (ungated, so a
/// runner the game just reset gets its list back before it plays anything).
pub fn apply_stop_before(
    mode: Option<Res<GameMode>>,
    progress: Res<StoryProgress>,
    runner: Option<ResMut<DialogueRunner>>,
) {
    let Some(mut runner) = runner else {
        return;
    };
    let full = mode.as_deref().copied().unwrap_or_default() == GameMode::Full;
    let want = if full {
        progress.stop_before()
    } else {
        Vec::new()
    };
    let hold = (!want.is_empty()).then(|| progress.current().hint_scene.to_string());
    if runner.stop_before != want {
        runner.stop_before = want;
    }
    if runner.hold_scene != hold {
        runner.hold_scene = hold;
    }
}

/// Counts gates and notices chapter ends. Ungated: runs on every page.
#[allow(clippy::too_many_arguments)]
pub fn track_story_progress(
    time: Res<Time>,
    mode: Option<Res<GameMode>>,
    velocity: Option<Res<FlightVelocity>>,
    runner: Option<Res<DialogueRunner>>,
    mut progress: ResMut<StoryProgress>,
    mut ended: MessageReader<SceneChainEnded>,
    mut cues: MessageReader<NarrativeCue>,
    mut houses: MessageReader<GingerbreadDestroyedEvent>,
) {
    let full = mode.as_deref().copied().unwrap_or_default() == GameMode::Full;
    if !full {
        ended.clear();
        cues.clear();
        houses.clear();
        if progress.active {
            progress.active = false;
        }
        return;
    }
    if !progress.active {
        progress.active = true;
    }
    for e in ended.read() {
        if progress.on_chain_ended(&e.last, e.completed, e.held.as_deref()) {
            info!(
                "story: {} done; next chapter after: {:?}",
                progress.indicator(),
                progress.current().gate
            );
        }
    }
    let mut wins = 0u32;
    let mut collapse_cues = 0u32;
    for cue in cues.read() {
        match cue {
            NarrativeCue::RhythmEncounterWon => wins += 1,
            NarrativeCue::GingerbreadCollapsed => collapse_cues += 1,
            _ => {}
        }
    }
    // Destruction sends both a cue and an event per house: count each house once.
    let collapses = collapse_cues.max(houses.read().count() as u32);
    let speed = velocity.as_deref().map_or(0.0, |v| v.0);
    let was_unlocked = progress.unlocked;
    progress.track(time.delta_secs(), speed, wins, collapses);
    if progress.unlocked && !was_unlocked {
        info!(
            "story: next chapter unlocked (after {})",
            progress.indicator()
        );
    }
    if let Some(r) = runner.as_deref() {
        progress.note_runner(r.root_id(), r.scene_id());
    }
}

pub struct ChapterPlugin;

impl Plugin for ChapterPlugin {
    fn build(&self, app: &mut App) {
        ensure_common(app);
        let story_test = std::env::var("PATCH_STORY_TEST").as_deref() == Ok("1");
        if !app.world().contains_resource::<StoryProgress>() {
            app.insert_resource(StoryProgress {
                gates_enabled: !story_test,
                ..default()
            });
        }
        app.configure_sets(
            Update,
            (
                ChapterSet::Barrier
                    .after(NarrativeSet::Director)
                    .before(NarrativeSet::Dialogue),
                ChapterSet::Track
                    .after(NarrativeSet::Dialogue)
                    .before(NarrativeSet::Ui),
            ),
        )
        .add_systems(Update, apply_stop_before.in_set(ChapterSet::Barrier))
        .add_systems(Update, track_story_progress.in_set(ChapterSet::Track));
    }
}

// ---------------------------------------------------------------------------
// Playtime estimate
// ---------------------------------------------------------------------------

/// Seconds to read one scene at [`CHARS_PER_SEC`] typing plus
/// [`DEFAULT_AUTO_SECS`] per line to read and advance; pauses at face value;
/// [`CHOICE_EST_SECS`] per choice menu.
pub fn scene_read_secs(book: &StoryBook, id: &str) -> f32 {
    let Some(scene) = book.scene(id) else {
        return 0.0;
    };
    scene
        .statements
        .iter()
        .map(|st| match st {
            Statement::Line(l) => {
                l.display_text().chars().count() as f32 / CHARS_PER_SEC + DEFAULT_AUTO_SECS
            }
            Statement::Pause(s) => *s,
            Statement::Choices(_) => CHOICE_EST_SECS,
            Statement::Goto(_) => 0.0,
        })
        .sum()
}

fn exits(book: &StoryBook, id: &str) -> Vec<String> {
    let Some(scene) = book.scene(id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for st in &scene.statements {
        match st {
            Statement::Goto(t) => out.push(t.clone()),
            Statement::Choices(cs) => out.extend(cs.iter().map(|c| c.target.clone())),
            _ => {}
        }
    }
    out
}

/// Shortest path (by reading time) from `from` to any of `to`, following
/// gotos and choices only. Returns the scenes on the path, `from` first.
pub fn shortest_read_path(book: &StoryBook, from: &str, to: &[&str]) -> Option<Vec<String>> {
    // Dijkstra on millisecond costs (integers keep the heap simple).
    let cost = |id: &str| (scene_read_secs(book, id) * 1000.0).round() as u64;
    book.scene(from)?;
    let mut best: HashMap<String, u64> = HashMap::new();
    let mut prev: HashMap<String, String> = HashMap::new();
    let mut heap = BinaryHeap::new();
    best.insert(from.to_string(), cost(from));
    heap.push(Reverse((cost(from), from.to_string())));
    while let Some(Reverse((d, id))) = heap.pop() {
        if best.get(&id).is_some_and(|b| *b < d) {
            continue;
        }
        if to.contains(&id.as_str()) {
            let mut path = vec![id.clone()];
            let mut at = id;
            while let Some(p) = prev.get(&at) {
                path.push(p.clone());
                at = p.clone();
            }
            path.reverse();
            return Some(path);
        }
        for next in exits(book, &id) {
            if book.scene(&next).is_none() {
                continue;
            }
            let nd = d + cost(&next);
            if best.get(&next).is_none_or(|b| nd < *b) {
                best.insert(next.clone(), nd);
                prev.insert(next.clone(), id.clone());
                heap.push(Reverse((nd, next)));
            }
        }
    }
    None
}

/// How long the shortest full-game run through World 1 takes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaytimeEstimate {
    /// Reading time per chapter table entry (same order as [`CHAPTERS`]).
    pub reading_secs: Vec<f32>,
    /// Least time to meet each gate.
    pub gate_secs: Vec<f32>,
    /// Scenes read, in order.
    pub path: Vec<String>,
    /// An entry whose start can't reach its end (None = all fine).
    pub broken: Option<String>,
}

impl PlaytimeEstimate {
    pub fn reading_total(&self) -> f32 {
        self.reading_secs.iter().sum()
    }

    pub fn gates_total(&self) -> f32 {
        self.gate_secs.iter().sum()
    }

    pub fn total(&self) -> f32 {
        self.reading_total() + self.gates_total()
    }
}

/// Shortest path from `prologue` to `world1_end` through every chapter, plus
/// the gate minimums between chapters.
pub fn estimate_playtime(book: &StoryBook) -> PlaytimeEstimate {
    let mut est = PlaytimeEstimate::default();
    for ch in CHAPTERS {
        match shortest_read_path(book, ch.start_scene, ch.end_scenes) {
            Some(path) => {
                est.reading_secs
                    .push(path.iter().map(|id| scene_read_secs(book, id)).sum());
                est.path.extend(path);
            }
            None => {
                est.reading_secs.push(0.0);
                if est.broken.is_none() {
                    est.broken = Some(format!(
                        "chapter {} part {}: `{}` can't reach {:?}",
                        ch.number, ch.part, ch.start_scene, ch.end_scenes
                    ));
                }
            }
        }
        est.gate_secs.push(ch.gate.min_secs());
    }
    est
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogue::{DialoguePlugin, StartScene};
    use crate::director::{Director, NarrativeDirectorPlugin};
    use crate::story::{builtin_story, STORY_FILES};
    use crate::ui::DialogueUiPlugin;
    use shared_core::{DemoClock, DemoDirectorPlugin, DialogueActive};
    use std::collections::{HashSet, VecDeque};
    use std::time::Duration;

    // ---- gate logic ----

    #[test]
    fn fly_gate_counts_only_fast_flight() {
        let mut t = GateTracker::new(Gate::FlyFor { secs: 10.0 });
        for _ in 0..100 {
            t.tick(0.1, 2.9); // hovering
        }
        assert_eq!(t.goal_progress(), 0.0);
        assert!(!t.met());
        for _ in 0..50 {
            t.tick(0.1, -12.0); // fast, any direction
        }
        assert!(
            (t.goal_progress() - 0.5).abs() < 1e-3,
            "{}",
            t.goal_progress()
        );
        for _ in 0..51 {
            t.tick(0.1, 8.0);
        }
        assert!(t.met());
        assert_eq!(t.progress(), 1.0);
        t.tick(0.1, f32::NAN);
        t.tick(f32::INFINITY, 10.0);
        assert!(t.elapsed.is_finite() && t.flown.is_finite());
    }

    #[test]
    fn win_and_collapse_gates_count_events() {
        let mut w = GateTracker::new(Gate::WinRhythm { count: 2 });
        w.add_wins(1);
        assert!(!w.met());
        assert!((w.progress() - 0.5).abs() < 1e-6);
        w.add_wins(1);
        assert!(w.met());

        let mut c = GateTracker::new(Gate::Collapse { count: 2 });
        c.add_collapses(1);
        assert!(!c.met());
        c.add_collapses(3);
        assert!(c.met());
        assert_eq!(c.progress(), 1.0);
        assert!(c.describe().contains("2 / 2"), "{}", c.describe());
    }

    #[test]
    fn play_gate_counts_time() {
        let mut t = GateTracker::new(Gate::PlayFor { secs: 3.0 });
        for _ in 0..29 {
            t.tick(0.1, 0.0);
        }
        assert!(!t.met());
        t.tick(0.2, 0.0);
        assert!(t.met());
    }

    #[test]
    fn every_gate_falls_back_after_its_timer() {
        for ch in CHAPTERS.iter().filter(|c| c.gate != Gate::End) {
            let mut t = GateTracker::new(ch.gate);
            let steps = (GATE_FALLBACK_SECS / 0.2) as usize;
            for _ in 0..steps - 2 {
                t.tick(0.2, 0.0);
            }
            // PlayFor is just time, so it meets its own goal first.
            if !matches!(ch.gate, Gate::PlayFor { .. }) {
                assert!(!t.met(), "{:?} met early", ch.gate);
            }
            assert!(!t.timed_out());
            for _ in 0..3 {
                t.tick(0.2, 0.0);
            }
            assert!(t.timed_out() && t.met(), "{:?} never fell back", ch.gate);
            assert_eq!(t.progress(), 1.0);
        }
        // A huge frame can't skip the fallback wait.
        let mut t = GateTracker::new(Gate::WinRhythm { count: 1 });
        t.tick(10_000.0, 0.0);
        assert!(!t.met());
        // The end never "unlocks".
        let mut end = GateTracker::new(Gate::End);
        for _ in 0..5000 {
            end.tick(0.25, 50.0);
        }
        assert!(!end.met());
    }

    #[test]
    fn progress_walks_the_table_with_hints() {
        let mut p = StoryProgress::default();
        assert_eq!(p.on_story_opened(), "prologue");
        assert_eq!(p.playing_root.as_deref(), Some("prologue"));
        // Not an end scene, or cut short: nothing happens.
        assert!(!p.on_chain_ended("refinery_line", true, None));
        assert!(!p.on_chain_ended("lemmy_wrappers", false, None));
        // Held at the wrong place: not this chapter's end.
        assert!(!p.on_chain_ended("lemmy_wrappers", true, Some("ch3_start")));
        // Gate time doesn't count before the chapter's scene is done.
        p.track(0.25, 50.0, 3, 3);
        assert_eq!(p.tracker.flown, 0.0);
        assert!(p.on_chain_ended("lemmy_wrappers", true, Some("ch2_start")));
        assert!(p.scene_done && !p.unlocked);
        // Page reopened while locked: hint.
        assert_eq!(p.on_story_opened(), "hint_ch1");
        assert!(p.status_line().contains("next: fly"), "{}", p.status_line());
        for _ in 0..(61 * 4) {
            p.track(0.25, 10.0, 0, 0);
        }
        assert!(p.unlocked);
        assert_eq!(p.on_story_opened(), "ch2_start");
        assert_eq!(p.current().number, 2);
        assert_eq!(p.indicator(), "Chapter 2 \u{b7} The Caramel Mill");

        for (i, ch) in CHAPTERS.iter().enumerate().skip(1) {
            assert_eq!(p.chapter, i);
            let held = CHAPTERS.get(i + 1).map(|c| c.start_scene);
            assert!(
                p.on_chain_ended(ch.end_scenes[0], true, held),
                "{}",
                ch.start_scene
            );
            if ch.gate == Gate::End {
                assert!(p.finished);
                assert_eq!(p.on_story_opened(), FINAL_HINT_SCENE);
                assert_eq!(p.status_line(), "World 1 \u{b7} complete");
                break;
            }
            // Fallback only: nothing but time.
            for _ in 0..((GATE_FALLBACK_SECS / 0.25) as usize + 1) {
                p.track(0.25, 0.0, 0, 0);
            }
            assert!(p.unlocked, "chapter {i} fallback");
            let next = CHAPTERS[i + 1].start_scene;
            assert_eq!(p.on_story_opened(), next);
        }
        assert!(p.advance().is_none());
    }

    #[test]
    fn poll_open_resumes_hints_and_advances() {
        let mut p = StoryProgress::default();
        p.on_story_opened();
        // Chapter scene on screen: nothing to do.
        assert_eq!(p.poll_open(5.0, Some("prologue")), None);
        p.note_runner(Some("prologue"), Some("refinery_line"));
        assert_eq!(p.resume_scene.as_deref(), Some("refinery_line"));
        // Something else (a sugar warning) is not ours.
        p.note_runner(Some("sugar_warning"), Some("sugar_warning"));
        assert_eq!(p.resume_scene.as_deref(), Some("refinery_line"));
        // Replaced and gone: after a short idle the chapter picks back up.
        assert_eq!(p.poll_open(1.0, None), None);
        assert_eq!(p.poll_open(1.0, None).as_deref(), Some("refinery_line"));
        // Chapter ends with the page open: hint once after the idle wait.
        assert!(p.on_chain_ended("lemmy_wrappers", true, Some("ch2_start")));
        // The runner already played the hint as its hold scene.
        assert_eq!(p.poll_open(0.1, Some("hint_ch1")), None);
        assert_eq!(p.poll_open(5.0, None), None, "hint only once");
        // Reopening the page plays it again (once).
        assert_eq!(p.on_story_opened(), "hint_ch1");
        assert_eq!(p.poll_open(5.0, None), None);
        // Unlocks while the hint is up: the next chapter replaces it.
        p.track(0.25, 0.0, 0, 0);
        for _ in 0..(61 * 4) {
            p.track(0.25, 9.0, 0, 0);
        }
        assert_eq!(
            p.poll_open(0.0, Some("hint_ch1")).as_deref(),
            Some("ch2_start")
        );
        // ...but never over a story scene.
        assert!(p.on_chain_ended("laser_take", true, Some("ch3_start")));
        p.track(0.0, 0.0, 1, 0);
        assert!(p.unlocked);
        assert_eq!(p.poll_open(0.1, Some("rhythm_won")), None);
        assert_eq!(p.poll_open(0.1, None).as_deref(), Some("ch3_start"));
    }

    // ---- story graph ----

    fn exits_all(book: &StoryBook, id: &str) -> Vec<String> {
        exits(book, id)
            .into_iter()
            .filter(|t| book.scene(t).is_some())
            .collect()
    }

    fn reachable(book: &StoryBook, from: &str) -> HashSet<String> {
        let mut seen = HashSet::new();
        let mut q = VecDeque::from([from.to_string()]);
        while let Some(id) = q.pop_front() {
            if book.scene(&id).is_none() || !seen.insert(id.clone()) {
                continue;
            }
            q.extend(exits_all(book, &id));
        }
        seen
    }

    #[test]
    fn chapter_table_scenes_exist() {
        let book = builtin_story();
        for (i, ch) in CHAPTERS.iter().enumerate() {
            assert!(
                book.scene(ch.start_scene).is_some(),
                "missing start `{}`",
                ch.start_scene
            );
            assert!(
                book.scene(ch.hint_scene).is_some(),
                "missing hint `{}`",
                ch.hint_scene
            );
            let next = CHAPTERS.get(i + 1);
            for e in ch.end_scenes {
                assert!(book.scene(e).is_some(), "missing end `{e}`");
                // Each end scene hands straight on to the next part, where the
                // gate holds it; the last one is the end of World 1.
                let want: Vec<String> = next
                    .map(|n| n.start_scene.to_string())
                    .into_iter()
                    .collect();
                assert_eq!(exits(&book, e), want, "end scene `{e}`");
            }
        }
        for id in [
            "hint_ch1",
            "hint_ch2",
            "hint_ch3",
            "hint_ch4",
            "hint_ch5",
            FINAL_HINT_SCENE,
        ] {
            assert!(book.scene(id).is_some(), "{id}");
        }
    }

    /// Scenes reachable from a chapter's start without crossing into a
    /// later chapter (what the gate allows).
    fn reachable_in_chapter(book: &StoryBook, i: usize) -> HashSet<String> {
        let later: Vec<&str> = CHAPTERS.iter().skip(i + 1).map(|c| c.start_scene).collect();
        let mut seen = HashSet::new();
        let mut q = VecDeque::from([CHAPTERS[i].start_scene.to_string()]);
        while let Some(id) = q.pop_front() {
            if book.scene(&id).is_none() || later.contains(&id.as_str()) || !seen.insert(id.clone())
            {
                continue;
            }
            q.extend(exits_all(book, &id));
        }
        seen
    }

    #[test]
    fn every_chapter_start_reaches_its_end_and_only_its_end() {
        let book = builtin_story();
        for (i, ch) in CHAPTERS.iter().enumerate() {
            let seen = reachable_in_chapter(&book, i);
            assert!(
                ch.end_scenes.iter().any(|e| seen.contains(*e)),
                "chapter {}.{} `{}` can't reach {:?}",
                ch.number,
                ch.part,
                ch.start_scene,
                ch.end_scenes
            );
            let next = CHAPTERS.get(i + 1).map(|c| c.start_scene);
            for id in &seen {
                let ex = exits_all(&book, id);
                // A scene that leaves the chapter, or a dead end, must be one of
                // the chapter's end scenes: anything else would skip the gate
                // or strand the player with no gate to follow.
                let leaves = ex.iter().any(|t| Some(t.as_str()) == next);
                let skips = ex
                    .iter()
                    .any(|t| CHAPTERS.iter().skip(i + 2).any(|c| c.start_scene == t));
                assert!(
                    !skips,
                    "chapter {}.{}: `{id}` jumps past the next chapter",
                    ch.number, ch.part
                );
                if leaves || ex.is_empty() {
                    assert!(
                        ch.end_scenes.contains(&id.as_str()),
                        "chapter {}.{}: `{id}` ends the chapter but isn't in end_scenes",
                        ch.number,
                        ch.part
                    );
                }
            }
        }
    }

    #[test]
    fn prologue_reaches_world1_end_through_every_chapter_start() {
        let book = builtin_story();
        let seen = reachable(&book, "prologue");
        assert!(
            seen.contains("world1_end"),
            "world1_end unreachable; reached {seen:?}"
        );
        for ch in CHAPTERS {
            assert!(
                seen.contains(ch.start_scene),
                "{} unreachable",
                ch.start_scene
            );
            // The hints are only ever started by the chapter system.
            assert!(
                !seen.contains(ch.hint_scene),
                "{} is in the story graph",
                ch.hint_scene
            );
        }
    }

    #[test]
    fn playtime_estimate_report() {
        let book = builtin_story();
        let est = estimate_playtime(&book);
        assert_eq!(est.broken, None);
        assert_eq!(est.path.first().map(String::as_str), Some("prologue"));
        assert_eq!(est.path.last().map(String::as_str), Some("world1_end"));
        // Which file each read scene came from.
        let mut by_file: Vec<(&str, f32)> = Vec::new();
        for (name, src) in STORY_FILES {
            let (part, _) = StoryBook::parse_lenient(src);
            let secs: f32 = est
                .path
                .iter()
                .filter(|id| part.scene(id).is_some())
                .map(|id| scene_read_secs(&book, id))
                .sum();
            by_file.push((name, secs));
        }
        // (An empty f32 sum is -0.0; print it as 0.)
        let by_file: Vec<(&str, f32)> = by_file.into_iter().map(|(n, s)| (n, s.max(0.0))).collect();
        println!(
            "playtime estimate (shortest path, {} scenes):",
            est.path.len()
        );
        for (i, ch) in CHAPTERS.iter().enumerate() {
            println!(
                "  chapter {}.{} {:<18} read {:>6.0} s, then gate {:>4.0} s ({:?})",
                ch.number, ch.part, ch.title, est.reading_secs[i], est.gate_secs[i], ch.gate
            );
        }
        for (name, secs) in &by_file {
            println!("  from {name:<18} {secs:>6.0} s");
        }
        println!(
            "  reading {:.1} min + gates {:.1} min = {:.1} min",
            est.reading_total() / 60.0,
            est.gates_total() / 60.0,
            est.total() / 60.0
        );
        let gates: f32 = CHAPTERS.iter().map(|c| c.gate.min_secs()).sum();
        assert!((est.gates_total() - gates).abs() < 1e-3);
        assert!(est.reading_total() > 0.0);
    }

    // ---- headless ----

    /// Stands in for the game's Story page: the Director set only runs while
    /// it is open, and closing it resets the dialogue and director like
    /// `game/src/narrative.rs` does.
    #[derive(Resource, Default)]
    struct Page {
        open: bool,
        was_open: bool,
        /// Leave the page the moment dialogue stops.
        auto_close: bool,
        seen_talk: bool,
    }

    #[derive(Resource, Default)]
    struct Log {
        started: Vec<String>,
    }

    fn page_open(p: Res<Page>) -> bool {
        p.open
    }

    fn sync_page(
        mut page: ResMut<Page>,
        mut runner: ResMut<DialogueRunner>,
        mut active: ResMut<DialogueActive>,
        mut director: ResMut<Director>,
    ) {
        if page.open && page.auto_close {
            if runner.is_active() {
                page.seen_talk = true;
            } else if page.seen_talk {
                page.open = false;
                page.seen_talk = false;
            }
        }
        if page.was_open && !page.open {
            *runner = default();
            *active = default();
            *director = default();
        }
        page.was_open = page.open;
    }

    fn record(mut log: ResMut<Log>, mut s: MessageReader<StartScene>) {
        log.started.extend(s.read().map(|x| x.0.clone()));
    }

    /// Mash confirm: release, clear, press each frame (just_pressed every frame).
    fn mash(mut keys: ResMut<ButtonInput<KeyCode>>, page: Res<Page>) {
        keys.release(KeyCode::Space);
        keys.clear();
        if page.open {
            keys.press(KeyCode::Space);
        }
    }

    fn app(mode: GameMode) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .insert_resource(mode)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(100),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_plugins(DemoDirectorPlugin)
            .add_plugins((
                DialoguePlugin,
                DialogueUiPlugin,
                NarrativeDirectorPlugin,
                ChapterPlugin,
            ))
            .insert_resource(Page {
                open: true,
                was_open: true,
                ..default()
            })
            .init_resource::<Log>()
            .configure_sets(Update, NarrativeSet::Director.run_if(page_open))
            .add_systems(Update, mash.before(NarrativeSet::Director))
            .add_systems(
                Update,
                sync_page
                    .after(NarrativeSet::Dialogue)
                    .before(NarrativeSet::Ui),
            )
            .add_systems(Update, record.after(NarrativeSet::Ui));
        app
    }

    fn set_page(app: &mut App, open: bool) {
        app.world_mut().resource_mut::<Page>().open = open;
        app.update();
    }

    fn progress(app: &App) -> &StoryProgress {
        app.world().resource::<StoryProgress>()
    }

    /// Run frames (0.1 s each) until `f` is true or `max` frames pass.
    fn run_until(app: &mut App, max: usize, f: impl Fn(&App) -> bool) -> bool {
        for _ in 0..max {
            if f(app) {
                return true;
            }
            app.update();
        }
        f(app)
    }

    fn read_chapter(app: &mut App, i: usize) {
        let ok = run_until(app, 6000, |a| {
            let p = progress(a);
            p.chapter > i || (p.chapter == i && p.scene_done)
        });
        assert!(
            ok,
            "chapter entry {i} never finished; progress {:?}",
            progress(app)
        );
    }

    #[test]
    fn full_game_plays_all_five_chapters_through_the_gates() {
        let mut app = app(GameMode::Full);
        app.update();
        assert_eq!(
            app.world()
                .resource::<Log>()
                .started
                .first()
                .map(String::as_str),
            Some("prologue")
        );
        assert!(progress(&app).active);

        // Chapter 1, read by mashing confirm through the real runner.
        read_chapter(&mut app, 0);
        assert!(!progress(&app).unlocked);
        // The page stays open: after a moment Ralsei gives the hint.
        assert!(run_until(&mut app, 40, |a| a
            .world()
            .resource::<DialogueRunner>()
            .root_id()
            == Some("hint_ch1")));

        // Close the page and fly for a minute.
        set_page(&mut app, false);
        app.world_mut().resource_mut::<FlightVelocity>().0 = 12.0;
        for _ in 0..590 {
            app.update();
        }
        assert!(!progress(&app).unlocked, "59 s is not a minute");
        for _ in 0..20 {
            app.update();
        }
        assert!(progress(&app).unlocked);
        app.world_mut().resource_mut::<FlightVelocity>().0 = 0.0;
        assert_eq!(
            progress(&app).chapter,
            0,
            "nothing starts while the page is closed"
        );
        set_page(&mut app, true);
        assert_eq!(progress(&app).chapter, 1);
        assert_eq!(
            app.world()
                .resource::<Log>()
                .started
                .last()
                .map(String::as_str),
            Some("ch2_start")
        );

        // Chapter 2 -> win a rhythm fight (page closed, so no rhythm_won scene).
        read_chapter(&mut app, 1);
        set_page(&mut app, false);
        app.world_mut()
            .write_message(NarrativeCue::RhythmEncounterWon);
        app.update();
        app.update();
        assert!(progress(&app).unlocked);
        set_page(&mut app, true);
        assert_eq!(progress(&app).chapter, 2);

        // Chapter 3 -> two houses. Each house sends a cue and an event in the
        // same frame; that must count once.
        read_chapter(&mut app, 2);
        set_page(&mut app, false);
        app.world_mut()
            .write_message(NarrativeCue::GingerbreadCollapsed);
        app.world_mut().write_message(GingerbreadDestroyedEvent {
            position: Vec3::ZERO,
        });
        app.update();
        assert_eq!(progress(&app).tracker.collapses, 1);
        assert!(!progress(&app).unlocked);
        app.world_mut().write_message(GingerbreadDestroyedEvent {
            position: Vec3::ONE,
        });
        app.update();
        assert!(progress(&app).unlocked);
        set_page(&mut app, true);
        assert_eq!(progress(&app).chapter, 3);

        // Chapter 4 -> three minutes of anything.
        read_chapter(&mut app, 3);
        set_page(&mut app, false);
        for _ in 0..1810 {
            app.update();
        }
        assert!(progress(&app).unlocked);
        set_page(&mut app, true);
        assert_eq!(progress(&app).chapter, 4);

        // Chapter 5 part 1 -> sugar_moon, then a fight, then the cable.
        read_chapter(&mut app, 4);
        assert!(progress(&app).scene_done && !progress(&app).finished);
        set_page(&mut app, false);
        app.world_mut()
            .write_message(NarrativeCue::RhythmEncounterWon);
        app.update();
        set_page(&mut app, true);
        assert_eq!(progress(&app).chapter, 5);
        assert_eq!(
            app.world()
                .resource::<Log>()
                .started
                .last()
                .map(String::as_str),
            Some("ch5_cable")
        );
        read_chapter(&mut app, 5);
        assert!(progress(&app).finished);

        let log = &app.world().resource::<Log>().started;
        for ch in CHAPTERS {
            assert!(
                log.iter().any(|s| s == ch.start_scene),
                "{} never started: {log:?}",
                ch.start_scene
            );
        }
        // Nothing from the demo leaked in.
        assert!(!log.iter().any(|s| s.starts_with("demo_")), "{log:?}");
        // Reopening after the end shows the closing hint, not the prologue.
        set_page(&mut app, false);
        set_page(&mut app, true);
        assert_eq!(log_last(&app), Some(FINAL_HINT_SCENE.to_string()));
    }

    fn log_last(app: &App) -> Option<String> {
        app.world().resource::<Log>().started.last().cloned()
    }

    #[test]
    fn gates_fall_back_with_no_gameplay_at_all() {
        let mut app = app(GameMode::Full);
        app.update();
        for i in 0..CHAPTERS.len() {
            read_chapter(&mut app, i);
            if i + 1 == CHAPTERS.len() {
                break;
            }
            set_page(&mut app, false);
            let frames = (GATE_FALLBACK_SECS * 10.0) as usize + 5;
            for _ in 0..frames {
                app.update();
            }
            assert!(progress(&app).unlocked, "gate {i} never fell back");
            set_page(&mut app, true);
            assert_eq!(progress(&app).chapter, i + 1);
        }
        assert!(progress(&app).finished);
    }

    #[test]
    fn counting_continues_while_director_set_is_off_and_resumes_mid_chapter() {
        let mut app = app(GameMode::Full);
        app.update();
        // Read some of the prologue, then close the page mid-chapter.
        for _ in 0..60 {
            app.update();
        }
        let resume = progress(&app).resume_scene.clone();
        set_page(&mut app, false);
        assert!(!app.world().resource::<DialogueRunner>().is_active());
        // Reopen: picks up where we were, not from the top.
        set_page(&mut app, true);
        let expect = resume.unwrap_or_else(|| "prologue".into());
        assert_eq!(log_last(&app), Some(expect));

        read_chapter(&mut app, 0);
        set_page(&mut app, false);
        app.world_mut().resource_mut::<FlightVelocity>().0 = 20.0;
        for _ in 0..300 {
            app.update();
        }
        let p = progress(&app);
        assert!(
            p.tracker.flown > 29.0 && p.tracker.flown < 31.0,
            "flown {}",
            p.tracker.flown
        );
        assert!((p.gate_progress - 0.5).abs() < 0.03, "{}", p.gate_progress);
        assert_eq!(p.chapter, 0);
        // Opened before the gate is met: hint, chapter 1 still.
        app.world_mut().resource_mut::<FlightVelocity>().0 = 0.0;
        set_page(&mut app, true);
        assert_eq!(log_last(&app).as_deref(), Some("hint_ch1"));
        assert_eq!(progress(&app).chapter, 0);
    }

    #[test]
    fn hint_plays_at_the_boundary_when_the_page_closes_on_silence() {
        // The real Story page closes the frame the dialogue stops. The hint
        // must come up without a gap, and only then may the page close.
        let mut app = app(GameMode::Full);
        app.world_mut().resource_mut::<Page>().auto_close = true;
        app.update();
        let mut roots: Vec<String> = Vec::new();
        for _ in 0..6000 {
            app.update();
            if let Some(r) = app.world().resource::<DialogueRunner>().root_id() {
                if roots.last().map(String::as_str) != Some(r) {
                    roots.push(r.to_string());
                }
            }
            if !app.world().resource::<Page>().open {
                break;
            }
        }
        assert!(!app.world().resource::<Page>().open, "page never closed");
        assert!(progress(&app).scene_done, "{:?}", progress(&app));
        assert_eq!(
            roots.last().map(String::as_str),
            Some("hint_ch1"),
            "{roots:?}"
        );
        assert_eq!(progress(&app).chapter, 0);
        // Reopen with the gate still locked: the hint again, then closed again.
        app.world_mut().resource_mut::<Page>().open = true;
        app.update();
        assert_eq!(log_last(&app).as_deref(), Some("hint_ch1"));
        assert!(run_until(&mut app, 200, |a| !a
            .world()
            .resource::<Page>()
            .open));
        // Meet the gate while away; reopening starts chapter 2.
        app.world_mut().resource_mut::<FlightVelocity>().0 = 10.0;
        for _ in 0..610 {
            app.update();
        }
        app.world_mut().resource_mut::<Page>().open = true;
        app.update();
        assert_eq!(log_last(&app).as_deref(), Some("ch2_start"));
        assert_eq!(progress(&app).chapter, 1);
    }

    #[test]
    fn with_gates_off_the_story_runs_straight_through() {
        // What PATCH_STORY_TEST=1 does: no holds, one sitting, prologue to the end card.
        let mut app = app(GameMode::Full);
        app.world_mut()
            .resource_mut::<StoryProgress>()
            .gates_enabled = false;
        app.update();
        let ok = run_until(&mut app, 20_000, |a| progress(a).finished);
        assert!(ok, "never finished: {:?}", progress(&app));
        let log = &app.world().resource::<Log>().started;
        assert_eq!(
            log,
            &vec!["prologue".to_string()],
            "one StartScene, no hints, no restarts"
        );
        assert_eq!(
            progress(&app).chapter,
            CHAPTERS.len() - 1,
            "indicator followed the story"
        );
        assert!(app
            .world()
            .resource::<DialogueRunner>()
            .stop_before
            .is_empty());
    }

    #[test]
    fn chain_is_held_at_the_next_chapter_start() {
        let mut app = app(GameMode::Full);
        app.update();
        app.update();
        let first = app
            .world()
            .resource::<DialogueRunner>()
            .stop_before
            .first()
            .cloned();
        assert_eq!(first.as_deref(), Some("ch2_start"));
        read_chapter(&mut app, 0);
        // The runner never entered chapter 2 on its own.
        assert_eq!(progress(&app).chapter, 0);
        assert_ne!(
            app.world().resource::<DialogueRunner>().scene_id(),
            Some("ch2_start")
        );
        assert!(!app
            .world()
            .resource::<Log>()
            .started
            .iter()
            .any(|s| s == "ch2_start"));
    }

    #[test]
    fn demo_mode_leaves_story_progress_alone() {
        let mut app = app(GameMode::Demo);
        app.world_mut().resource_mut::<FlightVelocity>().0 = 30.0;
        let mut steps = 0;
        while app.world().resource::<DemoClock>().loops < 1 && steps < 4000 {
            app.update();
            if steps == 50 {
                app.world_mut()
                    .write_message(NarrativeCue::RhythmEncounterWon);
                app.world_mut().write_message(GingerbreadDestroyedEvent {
                    position: Vec3::ZERO,
                });
            }
            steps += 1;
        }
        assert!(
            app.world().resource::<DemoClock>().loops >= 1,
            "demo didn't loop"
        );
        assert_eq!(
            *progress(&app),
            StoryProgress::default(),
            "demo touched StoryProgress"
        );
        assert!(app
            .world()
            .resource::<DialogueRunner>()
            .stop_before
            .is_empty());
        let log = &app.world().resource::<Log>().started;
        assert_eq!(log.first().map(String::as_str), Some("demo_title"));
        let demo = StoryBook::parse(crate::story::DEMO_STORY).unwrap();
        for s in log {
            assert!(demo.scene(s).is_some(), "demo played non-demo scene `{s}`");
        }
    }
}
