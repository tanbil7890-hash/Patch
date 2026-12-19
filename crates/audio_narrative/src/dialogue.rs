//! Dialogue runner: a pure state machine ([`DialogueRunner`]) plus the Bevy
//! plugin that feeds it input/time and turns its output into messages.
//!
//! Flow: send [`StartScene`] (or [`PlayBark`]) -> the runner types the lines
//! out with a human cadence (commas and full stops breathe), blips the
//! speaker's voice, waits for input (full game) or auto-advances (demo), and
//! sends [`SceneFinished`] with the id that was started once the scene and any
//! `-> goto` chain it follows are over.

use std::collections::{HashMap, VecDeque};

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use shared_core::{CompanionLine, DemoMoment, DialogueActive, GameMode, Presenting};

use crate::story::{builtin_story, Line, Statement, StoryBook};
use crate::{PlayMusic, PlaySfx, PlayVoiceBlip, Sfx, TrackId, VoiceId};

/// Start a scene by id. Replaces any scene already running.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct StartScene(pub String);

/// Show the next line of a bark pool in the small bubble (non-blocking).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct PlayBark(pub String);

/// A scene started with [`StartScene`] is over (finished, replaced, or the id
/// did not exist). Carries the id that was *started*, even if the scene
/// jumped elsewhere with `-> goto` on the way.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SceneFinished(pub String);

/// Sent next to [`SceneFinished`] whenever a scene chain stops. Unlike
/// `SceneFinished` it names the scene the chain was in when it stopped
/// (`last`) and says whether it ran out of statements with no `-> goto`
/// (`completed`) or was cut short (replaced by another scene, or a broken
/// jump). Chapter progression uses it: a chapter is done when the chain stops
/// at the next chapter's start ([`DialogueRunner::stop_before`], `held`) or one
/// of its end scenes *completes*. A story page that closes resets the runner
/// and sends nothing.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SceneChainEnded {
    pub root: String,
    pub last: String,
    pub completed: bool,
    /// The chain stopped instead of jumping here (a `stop_before` scene).
    pub held: Option<String>,
}

/// Ordering inside `Update`: director -> dialogue -> ui.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NarrativeSet {
    Director,
    Dialogue,
    Ui,
}

/// Base typing speed (characters per second).
pub const CHARS_PER_SEC: f32 = 40.0;
/// Barks type a little faster than scenes.
pub const BARK_SPEED: f32 = 1.3;
/// How long a bark bubble stays up (at least).
pub const BARK_SECS: f32 = 2.5;
/// Barks waiting for the bubble (extras are dropped).
pub const BARK_QUEUE_MAX: usize = 2;
/// A queued bark older than this is no longer relevant and is dropped.
pub const BARK_STALE_SECS: f32 = 8.0;
/// Card lines fade in over this long (the auto timer waits for it).
pub const CARD_FADE_SECS: f32 = 0.9;
/// In auto mode a choice menu is resolved after `auto * this + 0.8` s.
const AUTO_CHOICE_FACTOR: f32 = 1.5;
/// Guard against `-> a` / `-> b` cycles.
const MAX_GOTO_HOPS: usize = 32;

/// Delay after revealing `c` before the next character appears. Letters tick
/// at [`CHARS_PER_SEC`]; punctuation adds a breath so lines read like speech.
pub fn char_delay(c: char, next: Option<char>) -> f32 {
    let base = 1.0 / CHARS_PER_SEC;
    let Some(next) = next else {
        return base;
    };
    let extra = match c {
        ',' | ';' | ':' if !next.is_ascii_digit() => 0.11,
        '.' | '?' | '!' if matches!(next, '.' | '?' | '!') => 0.08,
        '.' | '?' | '!' if next.is_whitespace() || matches!(next, '"' | '\'' | ')') => 0.28,
        '-' if next == '-' => 0.05,
        _ => 0.0,
    };
    base + extra
}

/// Deterministic per-letter pitch variant for voice blips.
pub fn blip_variant(c: char) -> u8 {
    let h = (c.to_ascii_lowercase() as u32).wrapping_mul(2_654_435_761);
    (h >> 29) as u8
}

/// Reveals text one character at a time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Typewriter {
    chars: Vec<char>,
    shown: usize,
    timer: f32,
    letters: u32,
}

impl Typewriter {
    pub fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            ..default()
        }
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn shown(&self) -> usize {
        self.shown
    }

    pub fn done(&self) -> bool {
        self.shown >= self.chars.len()
    }

    pub fn finish(&mut self) {
        self.shown = self.chars.len();
    }

    pub fn visible(&self) -> String {
        self.chars[..self.shown].iter().collect()
    }

    /// The part not typed yet (drawn transparent so words don't jump lines).
    pub fn hidden(&self) -> String {
        self.chars[self.shown..].iter().collect()
    }

    pub fn full(&self) -> String {
        self.chars.iter().collect()
    }

    /// Advance by `dt` seconds at `speed` x normal. Calls `on_letter(c, n)` for
    /// each revealed letter/digit, where `n` counts letters since the start.
    pub fn tick(&mut self, dt: f32, speed: f32, mut on_letter: impl FnMut(char, u32)) {
        self.timer -= dt * speed.max(0.01);
        while self.timer <= 0.0 && !self.done() {
            let c = self.chars[self.shown];
            self.shown += 1;
            if c.is_alphanumeric() {
                self.letters += 1;
                on_letter(c, self.letters);
            }
            self.timer += char_delay(c, self.chars.get(self.shown).copied());
        }
        if self.done() {
            self.timer = 0.0;
        }
    }
}

/// What the runner wants the outside world to do (turned into messages).
#[derive(Debug, Clone, PartialEq)]
pub enum DialogueEvent {
    Music(Option<TrackId>),
    /// A spoken line (scene or bark) started showing.
    LineStarted {
        speaker: String,
        text: String,
    },
    Blip {
        voice: VoiceId,
        variant: u8,
    },
    /// Player advanced / confirmed (UI click sound).
    Confirm,
    Finished(String),
    /// Always right after `Finished` (except for a missing start id).
    Ended {
        root: String,
        last: String,
        completed: bool,
        held: Option<String>,
    },
}

/// One frame of player intent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DialogueInput {
    pub confirm: bool,
    pub up: bool,
    pub down: bool,
    /// 0-based choice picked with a number key.
    pub pick: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Typing,
    /// Line fully shown; waiting for input or the auto timer.
    LineDone,
    Pausing(f32),
    Choosing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveScene {
    /// The scene being played right now (changes on `-> goto`).
    pub id: String,
    /// The id passed to `StartScene` (reported in `SceneFinished`).
    pub root: String,
    pub card: bool,
    pub auto: f32,
    statements: Vec<Statement>,
}

/// The line on screen, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownLine {
    /// Display name (`None` = narration).
    pub speaker: Option<String>,
    pub voice: Option<VoiceId>,
    pub mood: Option<String>,
    pub narration: bool,
}

impl ShownLine {
    fn from_line(l: &Line) -> Self {
        Self {
            speaker: l.display_speaker(),
            voice: l.voice(),
            mood: l.mood.clone(),
            narration: l.is_narration(),
        }
    }
}

/// A line on a full-screen card. Lines stay and fade in one by one.
#[derive(Debug, Clone, PartialEq)]
pub struct CardLine {
    pub text: String,
    /// The line held `{PROJECT_NAME}`: draw it as the big title.
    pub title: bool,
    pub age: f32,
}

impl CardLine {
    pub fn alpha(&self) -> f32 {
        smooth01(self.age / CARD_FADE_SECS)
    }
}

/// The bark on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct BarkShow {
    pub pool: String,
    pub line: ShownLine,
    pub typewriter: Typewriter,
    pub age: f32,
    pub life: f32,
}

impl BarkShow {
    /// 0..1 opacity: quick fade in, gentle fade out.
    pub fn alpha(&self) -> f32 {
        let fade_in = smooth01(self.age / 0.18);
        let fade_out = smooth01((self.life - self.age) / 0.45);
        fade_in.min(fade_out)
    }
}

fn smooth01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The dialogue state machine. Pure: drive it with [`DialogueRunner::start`],
/// [`DialogueRunner::play_bark`] and [`DialogueRunner::tick`].
#[derive(Resource, Debug, Clone, Default)]
pub struct DialogueRunner {
    pub scene: Option<ActiveScene>,
    /// Statement index inside the current scene.
    pub index: usize,
    pub phase: Phase,
    pub line: Option<ShownLine>,
    pub typewriter: Typewriter,
    /// Seconds spent in `LineDone` / `Choosing`.
    pub wait: f32,
    pub choices: Vec<String>,
    choice_targets: Vec<String>,
    pub selected: usize,
    pub card_lines: Vec<CardLine>,
    pub bark: Option<BarkShow>,
    bark_queue: VecDeque<(String, f32)>,
    bark_cursor: HashMap<String, usize>,
    pub time_in_scene: f32,
    /// Scene ids a `-> goto` or choice may not enter: the chain stops there
    /// instead (a completed end with `held` set). Starting one of them with
    /// [`DialogueRunner::start`] is fine. The full game's chapter gates fill
    /// this in (`chapters`); it is empty in the demo.
    pub stop_before: Vec<String>,
    /// Played right away (as a new root) when a chain is held by
    /// `stop_before`, so the box never goes empty at a chapter boundary (the
    /// game leaves the Story page as soon as dialogue stops). The full game
    /// puts the gate hint here.
    pub hold_scene: Option<String>,
}

impl DialogueRunner {
    fn stops_at(&self, target: &str) -> bool {
        self.stop_before.iter().any(|s| s == target)
    }

    pub fn is_active(&self) -> bool {
        self.scene.is_some()
    }

    pub fn scene_id(&self) -> Option<&str> {
        self.scene.as_ref().map(|s| s.id.as_str())
    }

    pub fn root_id(&self) -> Option<&str> {
        self.scene.as_ref().map(|s| s.root.as_str())
    }

    pub fn is_card(&self) -> bool {
        self.scene.as_ref().is_some_and(|s| s.card)
    }

    pub fn line_complete(&self) -> bool {
        self.phase == Phase::LineDone
    }

    pub fn queued_barks(&self) -> usize {
        self.bark_queue.len()
    }

    /// Start `id`, replacing any running scene.
    pub fn start(&mut self, book: &StoryBook, id: &str, out: &mut Vec<DialogueEvent>) {
        if let Some(old) = self.scene.take() {
            out.push(DialogueEvent::Finished(old.root.clone()));
            out.push(DialogueEvent::Ended {
                root: old.root,
                last: old.id,
                completed: false,
                held: None,
            });
        }
        self.reset_scene_state();
        if book.scene(id).is_none() {
            warn!("dialogue: no scene named `{id}`");
            out.push(DialogueEvent::Finished(id.to_string()));
            return;
        }
        self.bark = None;
        self.enter_scene(book, id, id.to_string(), out);
        self.begin_statement(book, out);
    }

    /// Queue or show the next line of bark pool `pool`.
    pub fn play_bark(&mut self, book: &StoryBook, pool: &str, out: &mut Vec<DialogueEvent>) {
        if book.bark_pool(pool).is_none_or(|p| p.lines.is_empty()) {
            debug!("dialogue: no bark pool named `{pool}`");
            return;
        }
        if self.scene.is_some() || self.bark.is_some() {
            if self.bark_queue.len() < BARK_QUEUE_MAX {
                self.bark_queue.push_back((pool.to_string(), 0.0));
            }
            return;
        }
        self.show_bark(book, pool, out);
    }

    /// Advance time by `dt` seconds. `auto` = demo mode auto-advance.
    pub fn tick(
        &mut self,
        book: &StoryBook,
        dt: f32,
        input: DialogueInput,
        auto: bool,
        out: &mut Vec<DialogueEvent>,
    ) {
        let dt = dt.max(0.0);
        self.tick_barks(book, dt, out);
        let Some(scene) = &self.scene else {
            return;
        };
        let auto_delay = scene.auto;
        let card = scene.card;
        self.time_in_scene += dt;
        for l in &mut self.card_lines {
            l.age += dt;
        }

        match self.phase {
            Phase::Idle => self.begin_statement(book, out),
            Phase::Typing => {
                if input.confirm {
                    self.typewriter.finish();
                } else {
                    let voice = self.line.as_ref().and_then(|l| l.voice);
                    let mut blips = 0;
                    self.typewriter.tick(dt, 1.0, |c, n| {
                        if let Some(voice) = voice {
                            if n % 2 == 1 && blips < 2 {
                                blips += 1;
                                out.push(DialogueEvent::Blip {
                                    voice,
                                    variant: blip_variant(c),
                                });
                            }
                        }
                    });
                }
                if self.typewriter.done() {
                    self.phase = Phase::LineDone;
                    self.wait = 0.0;
                }
            }
            Phase::LineDone => {
                self.wait += dt;
                let needed = auto_delay + if card { CARD_FADE_SECS } else { 0.0 };
                if input.confirm {
                    out.push(DialogueEvent::Confirm);
                    self.next_statement(book, out);
                } else if auto && self.wait >= needed {
                    self.next_statement(book, out);
                }
            }
            Phase::Pausing(left) => {
                let left = left - dt;
                if left <= 0.0 {
                    self.next_statement(book, out);
                } else {
                    self.phase = Phase::Pausing(left);
                }
            }
            Phase::Choosing => {
                self.wait += dt;
                let n = self.choices.len().max(1);
                if input.up {
                    self.selected = (self.selected + n - 1) % n;
                }
                if input.down {
                    self.selected = (self.selected + 1) % n;
                }
                let pick = match input.pick {
                    Some(p) if p < self.choices.len() => Some(p),
                    _ if input.confirm => Some(self.selected),
                    _ if auto && self.wait >= auto_delay * AUTO_CHOICE_FACTOR + 0.8 => {
                        Some(self.selected)
                    }
                    _ => None,
                };
                if let Some(p) = pick {
                    self.selected = p;
                    out.push(DialogueEvent::Confirm);
                    let target = self.choice_targets.get(p).cloned().unwrap_or_default();
                    self.jump(book, &target, out);
                }
            }
        }
    }

    fn reset_scene_state(&mut self) {
        self.scene = None;
        self.index = 0;
        self.phase = Phase::Idle;
        self.line = None;
        self.typewriter = Typewriter::default();
        self.wait = 0.0;
        self.choices.clear();
        self.choice_targets.clear();
        self.selected = 0;
        self.card_lines.clear();
        self.time_in_scene = 0.0;
    }

    fn enter_scene(
        &mut self,
        book: &StoryBook,
        id: &str,
        root: String,
        out: &mut Vec<DialogueEvent>,
    ) {
        let Some(s) = book.scene(id) else {
            return;
        };
        if let Some(cue) = s.music_cue() {
            out.push(DialogueEvent::Music(cue));
        }
        let was_card = self.is_card();
        if !(was_card && s.card) {
            self.card_lines.clear();
        }
        self.scene = Some(ActiveScene {
            id: id.to_string(),
            root,
            card: s.card,
            auto: s.auto_secs(),
            statements: s.statements.clone(),
        });
        self.index = 0;
        self.line = None;
    }

    fn next_statement(&mut self, book: &StoryBook, out: &mut Vec<DialogueEvent>) {
        self.index += 1;
        self.begin_statement(book, out);
    }

    /// Follow a goto / choice target, or finish if it doesn't exist.
    fn jump(&mut self, book: &StoryBook, target: &str, out: &mut Vec<DialogueEvent>) {
        if self.stops_at(target) {
            self.hold(book, target.to_string(), out);
            return;
        }
        let root = self.root_id().unwrap_or_default().to_string();
        if book.scene(target).is_some() {
            self.enter_scene(book, target, root, out);
            self.begin_statement(book, out);
        } else {
            warn!("dialogue: jump to unknown scene `{target}`");
            self.finish(out, false);
        }
    }

    /// Set up the statement at `self.index` (following gotos).
    fn begin_statement(&mut self, book: &StoryBook, out: &mut Vec<DialogueEvent>) {
        let mut hops = 0;
        loop {
            let Some(scene) = &self.scene else {
                return;
            };
            let Some(st) = scene.statements.get(self.index).cloned() else {
                self.finish(out, true);
                return;
            };
            let card = scene.card;
            self.wait = 0.0;
            self.choices.clear();
            self.choice_targets.clear();
            match st {
                Statement::Line(l) => {
                    let text = l.display_text();
                    let shown = ShownLine::from_line(&l);
                    if let Some(speaker) = &shown.speaker {
                        out.push(DialogueEvent::LineStarted {
                            speaker: speaker.clone(),
                            text: text.clone(),
                        });
                    }
                    self.typewriter = Typewriter::new(&text);
                    if card {
                        self.typewriter.finish();
                        self.card_lines.push(CardLine {
                            title: l.text.contains("{PROJECT_NAME}"),
                            text,
                            age: 0.0,
                        });
                        self.phase = Phase::LineDone;
                    } else {
                        self.phase = Phase::Typing;
                    }
                    self.line = Some(shown);
                    return;
                }
                Statement::Pause(secs) => {
                    if !card {
                        self.line = None;
                        self.typewriter = Typewriter::default();
                    }
                    self.phase = Phase::Pausing(secs);
                    return;
                }
                Statement::Choices(cs) => {
                    self.choices = cs
                        .iter()
                        .map(|c| crate::story::expand_placeholders(&c.text))
                        .collect();
                    self.choice_targets = cs.iter().map(|c| c.target.clone()).collect();
                    self.selected = 0;
                    self.phase = Phase::Choosing;
                    return;
                }
                Statement::Goto(target) => {
                    if self.stops_at(&target) {
                        self.hold(book, target, out);
                        return;
                    }
                    hops += 1;
                    if hops > MAX_GOTO_HOPS || book.scene(&target).is_none() {
                        warn!("dialogue: can't follow `-> {target}` (missing or looping)");
                        self.finish(out, false);
                        return;
                    }
                    let root = self.root_id().unwrap_or_default().to_string();
                    self.enter_scene(book, &target, root, out);
                }
            }
        }
    }

    /// `completed` = the scene ran out of statements (a natural end).
    fn finish(&mut self, out: &mut Vec<DialogueEvent>, completed: bool) {
        self.finish_held(out, completed, None);
    }

    /// End the chain in front of `target`, then play `hold_scene` if any.
    fn hold(&mut self, book: &StoryBook, target: String, out: &mut Vec<DialogueEvent>) {
        self.finish_held(out, true, Some(target));
        let Some(next) = self.hold_scene.clone() else {
            return;
        };
        // A hold scene that is itself held would loop; skip it.
        if self.stops_at(&next) || book.scene(&next).is_none() {
            return;
        }
        self.enter_scene(book, &next, next.clone(), out);
        self.begin_statement(book, out);
    }

    fn finish_held(&mut self, out: &mut Vec<DialogueEvent>, completed: bool, held: Option<String>) {
        if let Some(s) = self.scene.take() {
            out.push(DialogueEvent::Finished(s.root.clone()));
            out.push(DialogueEvent::Ended {
                root: s.root,
                last: s.id,
                completed,
                held,
            });
        }
        self.reset_scene_state();
    }

    fn show_bark(&mut self, book: &StoryBook, pool: &str, out: &mut Vec<DialogueEvent>) {
        let Some(p) = book.bark_pool(pool).filter(|p| !p.lines.is_empty()) else {
            return;
        };
        let cursor = self.bark_cursor.entry(pool.to_string()).or_insert(0);
        let line = &p.lines[*cursor % p.lines.len()];
        *cursor = (*cursor + 1) % p.lines.len();
        let text = line.display_text();
        let shown = ShownLine::from_line(line);
        if let Some(speaker) = &shown.speaker {
            out.push(DialogueEvent::LineStarted {
                speaker: speaker.clone(),
                text: text.clone(),
            });
        }
        let typing = text.chars().count() as f32 / (CHARS_PER_SEC * BARK_SPEED);
        self.bark = Some(BarkShow {
            pool: pool.to_string(),
            line: shown,
            typewriter: Typewriter::new(&text),
            age: 0.0,
            life: BARK_SECS.max(typing + 1.4).min(5.0),
        });
    }

    fn tick_barks(&mut self, book: &StoryBook, dt: f32, out: &mut Vec<DialogueEvent>) {
        for q in &mut self.bark_queue {
            q.1 += dt;
        }
        self.bark_queue.retain(|q| q.1 < BARK_STALE_SECS);
        if let Some(b) = &mut self.bark {
            b.age += dt;
            let voice = b.line.voice;
            let mut blips = 0;
            b.typewriter.tick(dt, BARK_SPEED, |c, n| {
                if let Some(voice) = voice {
                    if n % 3 == 1 && blips < 1 {
                        blips += 1;
                        out.push(DialogueEvent::Blip {
                            voice,
                            variant: blip_variant(c),
                        });
                    }
                }
            });
            if b.age >= b.life {
                self.bark = None;
            }
        }
        if self.bark.is_none() && self.scene.is_none() {
            if let Some((pool, _)) = self.bark_queue.pop_front() {
                self.show_bark(book, &pool, out);
            }
        }
    }
}

/// Read the keyboard/mouse. Missing input resources (headless) = no input.
pub fn read_input(
    keys: Option<&ButtonInput<KeyCode>>,
    mouse: Option<&ButtonInput<MouseButton>>,
) -> DialogueInput {
    let mut input = DialogueInput::default();
    if let Some(k) = keys {
        input.confirm = k.any_just_pressed([
            KeyCode::Space,
            KeyCode::Enter,
            KeyCode::NumpadEnter,
            KeyCode::KeyZ,
        ]);
        input.up = k.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]);
        input.down = k.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]);
        let nums = [
            [KeyCode::Digit1, KeyCode::Numpad1],
            [KeyCode::Digit2, KeyCode::Numpad2],
            [KeyCode::Digit3, KeyCode::Numpad3],
            [KeyCode::Digit4, KeyCode::Numpad4],
        ];
        input.pick = nums.iter().position(|pair| k.any_just_pressed(*pair));
    }
    if let Some(m) = mouse {
        input.confirm |= m.just_pressed(MouseButton::Left);
    }
    input
}

#[derive(SystemParam)]
struct DialogueOut<'w> {
    finished: MessageWriter<'w, SceneFinished>,
    ended: MessageWriter<'w, SceneChainEnded>,
    sfx: MessageWriter<'w, PlaySfx>,
    blips: MessageWriter<'w, PlayVoiceBlip>,
    music: MessageWriter<'w, PlayMusic>,
    lines: MessageWriter<'w, CompanionLine>,
}

// The live pitch uses TitleCard for the slides and for the R restart.
pub(crate) fn presenter_title(
    mode: GameMode,
    moment: Option<&DemoMoment>,
    pitch: Option<&Presenting>,
) -> bool {
    mode == GameMode::Demo
        && moment == Some(&DemoMoment::TitleCard)
        && pitch.is_some_and(|p| p.active)
}

#[allow(clippy::too_many_arguments)]
fn run_dialogue(
    time: Res<Time>,
    mode: Option<Res<GameMode>>,
    moment: Option<Res<DemoMoment>>,
    pitch: Option<Res<Presenting>>,
    anim: Option<ResMut<crate::ui::UiAnim>>,
    book: Option<Res<StoryBook>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut runner: ResMut<DialogueRunner>,
    mut active: ResMut<DialogueActive>,
    mut starts: MessageReader<StartScene>,
    mut barks: MessageReader<PlayBark>,
    mut out: DialogueOut,
) {
    let empty = StoryBook::default();
    let book = book.as_deref().unwrap_or(&empty);
    let mode = mode.as_deref().copied().unwrap_or_default();
    let auto = mode == GameMode::Demo;
    let input = read_input(keys.as_deref(), mouse.as_deref());
    let dt = time.delta_secs().clamp(0.0, 0.25);

    let mut events = Vec::new();
    if presenter_title(mode, moment.as_deref(), pitch.as_deref()) {
        // End can cut through a line or an entire queue of barks. Close
        // the interrupted chain before typing or consuming slide keys.
        starts.clear();
        barks.clear();
        if runner.is_active() {
            runner.finish(&mut events, false);
        }
        runner.bark = None;
        runner.bark_queue.clear();
        if let Some(mut anim) = anim {
            *anim = default();
        }
    }
    // A scene that starts this frame shouldn't also eat this frame's click.
    let mut input_now = input;
    for StartScene(id) in starts.read() {
        runner.start(book, id, &mut events);
        input_now = DialogueInput::default();
    }
    for PlayBark(pool) in barks.read() {
        runner.play_bark(book, pool, &mut events);
    }
    runner.tick(book, dt, input_now, auto, &mut events);

    for e in events {
        match e {
            DialogueEvent::Music(t) => {
                out.music.write(PlayMusic(t));
            }
            DialogueEvent::LineStarted { speaker, text } => {
                out.lines.write(CompanionLine { speaker, text });
            }
            DialogueEvent::Blip { voice, variant } => {
                out.blips.write(PlayVoiceBlip { voice, variant });
            }
            DialogueEvent::Confirm => {
                out.sfx.write(PlaySfx(Sfx::UiConfirm));
            }
            DialogueEvent::Finished(id) => {
                out.finished.write(SceneFinished(id));
            }
            DialogueEvent::Ended {
                root,
                last,
                completed,
                held,
            } => {
                out.ended.write(SceneChainEnded {
                    root,
                    last,
                    completed,
                    held,
                });
            }
        }
    }
    active.set_if_neq(DialogueActive(runner.is_active()));
}

/// Registers everything any narrative plugin here touches. Idempotent, so
/// each plugin can be added alone (tests) or together (game).
pub(crate) fn ensure_common(app: &mut App) {
    app.add_plugins(shared_core::SharedCorePlugin)
        .add_message::<PlaySfx>()
        .add_message::<PlayVoiceBlip>()
        .add_message::<PlayMusic>()
        .add_message::<StartScene>()
        .add_message::<PlayBark>()
        .add_message::<SceneFinished>()
        .add_message::<SceneChainEnded>()
        .init_resource::<DialogueRunner>()
        .configure_sets(
            Update,
            (
                NarrativeSet::Director,
                NarrativeSet::Dialogue,
                NarrativeSet::Ui,
            )
                .chain(),
        );
    if !app.world().contains_resource::<StoryBook>() {
        app.insert_resource(builtin_story());
    }
}

pub struct DialoguePlugin;

impl Plugin for DialoguePlugin {
    fn build(&self, app: &mut App) {
        ensure_common(app);
        app.add_systems(Update, run_dialogue.in_set(NarrativeSet::Dialogue));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn book(src: &str) -> StoryBook {
        StoryBook::parse(src).expect("fixture parses")
    }

    fn run(
        r: &mut DialogueRunner,
        b: &StoryBook,
        secs: f32,
        auto: bool,
        out: &mut Vec<DialogueEvent>,
    ) {
        let steps = (secs / DT).round() as usize;
        for _ in 0..steps {
            r.tick(b, DT, DialogueInput::default(), auto, out);
        }
    }

    fn press(
        r: &mut DialogueRunner,
        b: &StoryBook,
        input: DialogueInput,
        out: &mut Vec<DialogueEvent>,
    ) {
        r.tick(b, DT, input, false, out);
    }

    const CONFIRM: DialogueInput = DialogueInput {
        confirm: true,
        up: false,
        down: false,
        pick: None,
    };

    fn finished(out: &[DialogueEvent]) -> Vec<String> {
        out.iter()
            .filter_map(|e| match e {
                DialogueEvent::Finished(id) => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn punctuation_breathes() {
        let letter = char_delay('a', Some('b'));
        assert!((letter - 1.0 / CHARS_PER_SEC).abs() < 1e-6);
        assert!(char_delay(',', Some(' ')) > letter + 0.05);
        assert!(char_delay('.', Some(' ')) > char_delay(',', Some(' ')));
        assert!(char_delay('?', Some(' ')) > letter + 0.2);
        assert!(char_delay('!', Some('"')) > letter + 0.2);
        // "..." trails with short beats, the last one gets the long breath
        assert!(char_delay('.', Some('.')) < char_delay('.', Some(' ')));
        assert!(char_delay('.', Some('.')) > letter);
        // numbers and end of line don't pause
        assert!((char_delay(',', Some('0')) - letter).abs() < 1e-6);
        assert!((char_delay('.', None) - letter).abs() < 1e-6);
    }

    #[test]
    fn typewriter_speed_about_forty_per_second() {
        let mut tw = Typewriter::new(&"a".repeat(100));
        let mut letters = 0;
        for _ in 0..30 {
            tw.tick(DT, 1.0, |_, _| letters += 1);
        }
        // 0.5 s at 40 chars/s
        assert!((19..=21).contains(&tw.shown()), "{}", tw.shown());
        assert_eq!(letters, tw.shown());
        assert_eq!(tw.visible().len() + tw.hidden().len(), 100);
    }

    #[test]
    fn typewriter_handles_huge_dt_and_unicode() {
        let mut tw = Typewriter::new("héllo, wörld");
        tw.tick(10.0, 1.0, |_, _| {});
        assert!(tw.done());
        assert_eq!(tw.visible(), "héllo, wörld");
        assert_eq!(tw.hidden(), "");
    }

    #[test]
    fn blip_variant_deterministic_and_varied() {
        assert_eq!(blip_variant('a'), blip_variant('A'));
        let set: std::collections::HashSet<u8> = ('a'..='z').map(blip_variant).collect();
        assert!(set.len() >= 4, "{set:?}");
        assert!(('a'..='z').all(|c| blip_variant(c) < 8));
    }

    #[test]
    fn auto_mode_plays_scene_to_the_end() {
        let b =
            book("== s\n@music battle\nRalsei [soft]: Hello, friend.\n* The wind.\nPip: Bye!\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "s", &mut out);
        assert!(r.is_active());
        assert_eq!(out[0], DialogueEvent::Music(Some(TrackId::Battle)));
        assert!(out.contains(&DialogueEvent::LineStarted {
            speaker: shared_core::config::COMPANION_NAME.into(),
            text: "Hello, friend.".into()
        }));
        run(&mut r, &b, 30.0, true, &mut out);
        assert!(!r.is_active());
        assert_eq!(finished(&out), vec!["s".to_string()]);
        let lines = out
            .iter()
            .filter(|e| matches!(e, DialogueEvent::LineStarted { .. }))
            .count();
        assert_eq!(lines, 2, "narration is not a CompanionLine");
        let blips: Vec<_> = out
            .iter()
            .filter_map(|e| match e {
                DialogueEvent::Blip { voice, .. } => Some(*voice),
                _ => None,
            })
            .collect();
        // "Hello, friend." has 12 letters -> 6 blips, "Bye!" 3 -> 2
        assert_eq!(
            blips.iter().filter(|v| **v == VoiceId::Companion).count(),
            6
        );
        assert_eq!(blips.iter().filter(|v| **v == VoiceId::SourKid).count(), 2);
        assert!(
            !out.contains(&DialogueEvent::Confirm),
            "auto advance is silent"
        );
    }

    #[test]
    fn auto_timing_uses_scene_auto() {
        let b = book("== s\n@auto 3\nKid: Hi.\nKid: Two.\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "s", &mut out);
        run(&mut r, &b, 2.0, true, &mut out);
        assert_eq!(r.index, 0, "still on first line after 2 s");
        assert!(r.line_complete());
        run(&mut r, &b, 1.5, true, &mut out);
        assert_eq!(r.index, 1);
    }

    #[test]
    fn full_mode_waits_for_input() {
        let b = book("== s\nKid: Wait for me.\nKid: Next.\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "s", &mut out);
        // first press while typing: finish the line instantly, no click sound
        press(&mut r, &b, CONFIRM, &mut out);
        assert!(r.line_complete());
        assert_eq!(r.typewriter.visible(), "Wait for me.");
        assert!(!out.contains(&DialogueEvent::Confirm));
        run(&mut r, &b, 60.0, false, &mut out);
        assert_eq!(r.index, 0, "no auto advance in full mode");
        press(&mut r, &b, CONFIRM, &mut out);
        assert_eq!(r.index, 1);
        assert!(out.contains(&DialogueEvent::Confirm));
        assert_eq!(r.phase, Phase::Typing);
        press(&mut r, &b, CONFIRM, &mut out);
        press(&mut r, &b, CONFIRM, &mut out);
        assert!(!r.is_active());
        assert_eq!(finished(&out), vec!["s".to_string()]);
    }

    #[test]
    fn partial_text_while_typing() {
        let b = book("== s\nKid: abcdefghijklmnopqrstuvwxyz\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "s", &mut out);
        run(&mut r, &b, 0.25, false, &mut out);
        let v = r.typewriter.visible();
        assert!(v.len() >= 8 && v.len() <= 12, "{v}");
        assert!("abcdefghijklmnopqrstuvwxyz".starts_with(&v));
    }

    #[test]
    fn choices_by_number_arrows_and_auto() {
        let src = "== s\nRalsei: Which?\n> Left -> l\n> Right -> r\n> Up -> u\n== l\nKid: left\n== r\nKid: right\n== u\nKid: up\n";
        let b = book(src);
        let to_choices = |r: &mut DialogueRunner, out: &mut Vec<DialogueEvent>| {
            r.start(&b, "s", out);
            press(r, &b, CONFIRM, out);
            press(r, &b, CONFIRM, out);
            assert_eq!(r.phase, Phase::Choosing);
            assert_eq!(r.choices, vec!["Left", "Right", "Up"]);
        };

        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        to_choices(&mut r, &mut out);
        press(
            &mut r,
            &b,
            DialogueInput {
                pick: Some(1),
                ..default()
            },
            &mut out,
        );
        assert_eq!(r.scene_id(), Some("r"));
        assert_eq!(r.root_id(), Some("s"));

        let mut r = DialogueRunner::default();
        to_choices(&mut r, &mut out);
        press(
            &mut r,
            &b,
            DialogueInput {
                up: true,
                ..default()
            },
            &mut out,
        );
        assert_eq!(r.selected, 2, "wraps around");
        press(
            &mut r,
            &b,
            DialogueInput {
                down: true,
                ..default()
            },
            &mut out,
        );
        press(
            &mut r,
            &b,
            DialogueInput {
                down: true,
                ..default()
            },
            &mut out,
        );
        assert_eq!(r.selected, 1);
        // a pick out of range is ignored
        press(
            &mut r,
            &b,
            DialogueInput {
                pick: Some(3),
                ..default()
            },
            &mut out,
        );
        assert_eq!(r.phase, Phase::Choosing);
        press(&mut r, &b, CONFIRM, &mut out);
        assert_eq!(r.scene_id(), Some("r"));

        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        to_choices(&mut r, &mut out);
        run(&mut r, &b, 20.0, true, &mut out);
        assert!(!r.is_active());
        assert!(out.contains(&DialogueEvent::LineStarted {
            speaker: "Kid".into(),
            text: "left".into()
        }));
        assert_eq!(
            finished(&out),
            vec!["s".to_string()],
            "finish reports the started id once"
        );
    }

    #[test]
    fn goto_chain_and_cycle_guard() {
        let b = book("== a\n-> b\n== b\n@music lullaby\nKid: in b\n-> c\n== c\n-> c\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "a", &mut out);
        assert_eq!(r.scene_id(), Some("b"));
        assert!(out.contains(&DialogueEvent::Music(Some(TrackId::Lullaby))));
        run(&mut r, &b, 10.0, true, &mut out);
        assert!(!r.is_active(), "c -> c loop is cut off");
        assert_eq!(finished(&out), vec!["a".to_string()]);
    }

    #[test]
    fn unknown_scene_finishes_immediately() {
        let b = book("== a\n* x\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "nope", &mut out);
        assert!(!r.is_active());
        assert_eq!(finished(&out), vec!["nope".to_string()]);
    }

    #[test]
    fn pause_waits_then_continues() {
        let b = book("== a\n(pause 1.0)\nKid: after\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "a", &mut out);
        assert!(matches!(r.phase, Phase::Pausing(_)));
        assert!(r.line.is_none());
        run(&mut r, &b, 0.9, false, &mut out);
        assert!(matches!(r.phase, Phase::Pausing(_)));
        run(&mut r, &b, 0.2, false, &mut out);
        assert_eq!(r.index, 1);
        assert_eq!(r.phase, Phase::Typing);
    }

    #[test]
    fn replacing_a_scene_finishes_the_old_one() {
        let b = book("== a\nKid: one\n== b\nKid: two\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "a", &mut out);
        r.start(&b, "b", &mut out);
        assert_eq!(finished(&out), vec!["a".to_string()]);
        assert_eq!(r.scene_id(), Some("b"));
        assert_eq!(r.index, 0);
    }

    fn ended(out: &[DialogueEvent]) -> Vec<(String, String, bool)> {
        out.iter()
            .filter_map(|e| match e {
                DialogueEvent::Ended {
                    root,
                    last,
                    completed,
                    ..
                } => Some((root.clone(), last.clone(), *completed)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn chain_end_names_the_last_scene_and_how_it_ended() {
        let b = book(
            "== a
-> b
== b
Kid: in b
> go -> c
== c
Kid: in c
== d
Kid: d
== e
-> nowhere_at_all
",
        );
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "a", &mut out);
        run(&mut r, &b, 30.0, true, &mut out);
        assert_eq!(ended(&out), vec![("a".into(), "c".into(), true)]);

        // Replaced mid-scene: not completed.
        let mut out = Vec::new();
        r.start(&b, "a", &mut out);
        r.start(&b, "d", &mut out);
        assert_eq!(ended(&out), vec![("a".into(), "b".into(), false)]);

        // A broken goto is not a natural end either.
        let mut out = Vec::new();
        let (broken, _) = StoryBook::parse_lenient(
            "== e
Kid: x
-> nowhere_at_all
",
        );
        r.start(&broken, "e", &mut out);
        run(&mut r, &broken, 10.0, true, &mut out);
        assert_eq!(ended(&out).last(), Some(&("e".into(), "e".into(), false)));
        // Finished always comes with Ended.
        assert_eq!(finished(&out).len(), ended(&out).len());
    }

    #[test]
    fn stop_before_holds_gotos_and_choices_but_not_starts() {
        let b = book("== a\nKid: one\n-> gate\n== gate\nKid: two\n== c\n> go -> gate\n");
        let mut r = DialogueRunner {
            stop_before: vec!["gate".into()],
            ..default()
        };
        let mut out = Vec::new();
        r.start(&b, "a", &mut out);
        run(&mut r, &b, 10.0, true, &mut out);
        assert!(!r.is_active());
        assert!(out.contains(&DialogueEvent::Ended {
            root: "a".into(),
            last: "a".into(),
            completed: true,
            held: Some("gate".into()),
        }));
        assert!(!out
            .iter()
            .any(|e| matches!(e, DialogueEvent::LineStarted { text, .. } if text == "two")));

        let mut out = Vec::new();
        r.start(&b, "c", &mut out);
        run(&mut r, &b, 10.0, true, &mut out);
        assert!(out
            .iter()
            .any(|e| matches!(e, DialogueEvent::Ended { held: Some(h), .. } if h == "gate")));

        // Starting the held scene directly plays it.
        let mut out = Vec::new();
        r.start(&b, "gate", &mut out);
        assert_eq!(r.scene_id(), Some("gate"));
        // A hold scene takes over in the same tick, so the box never empties.
        let hb = book("== a\n-> gate\n== gate\nKid: two\n== hint\nKid: not yet\n");
        r.stop_before = vec!["gate".into()];
        r.hold_scene = Some("hint".into());
        let mut out = Vec::new();
        r.start(&hb, "a", &mut out);
        assert_eq!(r.root_id(), Some("hint"));
        assert!(r.is_active());
        assert!(out
            .iter()
            .any(|e| matches!(e, DialogueEvent::Ended { held: Some(h), .. } if h == "gate")));
        r.hold_scene = None;
        // Without the barrier the goto runs straight through.
        r.stop_before.clear();
        let mut out2 = Vec::new();
        r.start(&b, "a", &mut out2);
        run(&mut r, &b, 10.0, true, &mut out2);
        assert!(out2
            .iter()
            .any(|e| matches!(e, DialogueEvent::LineStarted { text, .. } if text == "two")));
    }

    #[test]
    fn card_lines_accumulate_and_fade() {
        let b = book("== t\n@card\n@auto 1\n* {PROJECT_NAME}\n* only a tiny slice\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "t", &mut out);
        assert!(r.is_card());
        assert_eq!(r.card_lines.len(), 1);
        assert!(r.card_lines[0].title);
        assert_eq!(r.card_lines[0].text, shared_core::config::PROJECT_NAME);
        assert!(r.card_lines[0].alpha() < 0.01);
        run(&mut r, &b, 1.5, true, &mut out);
        assert_eq!(r.card_lines.len(), 1, "waits for fade + auto");
        run(&mut r, &b, 0.6, true, &mut out);
        assert_eq!(r.card_lines.len(), 2);
        assert!(r.card_lines[0].alpha() > 0.99);
        assert!(!r.card_lines[1].title);
        assert!(!out.iter().any(|e| matches!(e, DialogueEvent::Blip { .. })));
        run(&mut r, &b, 3.0, true, &mut out);
        assert!(!r.is_active());
    }

    #[test]
    fn barks_cycle_and_never_interrupt() {
        let b = book("== s\nKid: busy\n~~ p\nRalsei: one\nRalsei: two\n~~ q\nKid: q1\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        let bark_texts = |out: &[DialogueEvent]| -> Vec<String> {
            out.iter()
                .filter_map(|e| match e {
                    DialogueEvent::LineStarted { text, .. } if text != "busy" => Some(text.clone()),
                    _ => None,
                })
                .collect()
        };

        r.play_bark(&b, "p", &mut out);
        assert!(r.bark.is_some());
        assert!(!r.is_active(), "barks don't make dialogue active");
        r.play_bark(&b, "missing", &mut out);
        assert_eq!(r.queued_barks(), 0);
        run(&mut r, &b, 3.0, false, &mut out);
        assert!(r.bark.is_none(), "bark gone after ~2.5 s");
        for _ in 0..3 {
            r.play_bark(&b, "p", &mut out);
            run(&mut r, &b, 3.0, false, &mut out);
        }
        assert_eq!(bark_texts(&out), vec!["one", "two", "one", "two"]);

        // during a scene: queue at most 2, show after the scene ends
        out.clear();
        r.start(&b, "s", &mut out);
        r.play_bark(&b, "q", &mut out);
        r.play_bark(&b, "p", &mut out);
        r.play_bark(&b, "p", &mut out);
        assert_eq!(r.queued_barks(), BARK_QUEUE_MAX);
        run(&mut r, &b, 1.0, false, &mut out);
        assert!(r.bark.is_none(), "no bark while a scene is up");
        press(&mut r, &b, CONFIRM, &mut out);
        press(&mut r, &b, CONFIRM, &mut out);
        assert!(!r.is_active());
        run(&mut r, &b, 6.0, false, &mut out);
        assert_eq!(bark_texts(&out), vec!["q1", "one"]);
    }

    #[test]
    fn stale_barks_are_dropped() {
        let b = book("== s\nKid: busy\n~~ p\nRalsei: one\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.start(&b, "s", &mut out);
        r.play_bark(&b, "p", &mut out);
        run(&mut r, &b, BARK_STALE_SECS + 1.0, false, &mut out);
        assert_eq!(r.queued_barks(), 0);
    }

    #[test]
    fn bark_alpha_fades() {
        let b = book("~~ p\nRalsei: hi\n");
        let mut r = DialogueRunner::default();
        let mut out = Vec::new();
        r.play_bark(&b, "p", &mut out);
        assert!(r.bark.as_ref().unwrap().alpha() < 0.05);
        run(&mut r, &b, 1.0, false, &mut out);
        assert!(r.bark.as_ref().unwrap().alpha() > 0.95);
    }

    // ---- Bevy headless ----

    #[derive(Resource, Default)]
    struct Seen {
        finished: Vec<String>,
        lines: Vec<String>,
        sfx: usize,
        blips: usize,
        active_frames: usize,
    }

    fn record(
        mut seen: ResMut<Seen>,
        mut f: MessageReader<SceneFinished>,
        mut l: MessageReader<CompanionLine>,
        mut s: MessageReader<PlaySfx>,
        mut b: MessageReader<PlayVoiceBlip>,
        active: Res<DialogueActive>,
    ) {
        seen.finished.extend(f.read().map(|m| m.0.clone()));
        seen.lines.extend(l.read().map(|m| m.text.clone()));
        seen.sfx += s.read().count();
        seen.blips += b.read().count();
        if active.0 {
            seen.active_frames += 1;
        }
    }

    pub(crate) fn headless_app(src: &str, mode: GameMode) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .insert_resource(mode)
            .insert_resource(StoryBook::parse(src).unwrap())
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 30.0),
            ))
            .add_plugins(DialoguePlugin)
            .init_resource::<Seen>()
            .add_systems(Update, record.after(NarrativeSet::Ui));
        app
    }

    #[test]
    fn plugin_smoke_builtin_story() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .add_plugins(DialoguePlugin);
        for _ in 0..60 {
            app.update();
        }
        assert!(app.world().contains_resource::<StoryBook>());
        assert!(!app.world().resource::<DialogueActive>().0);
    }

    #[test]
    fn headless_demo_scene_runs_to_finish() {
        let mut app = headless_app(
            "== s\nRalsei [soft]: Hello there.\nKid: Hi!\n",
            GameMode::Demo,
        );
        app.update();
        app.world_mut().write_message(StartScene("s".into()));
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<DialogueActive>().0);
        for _ in 0..300 {
            app.update();
        }
        let seen = app.world().resource::<Seen>();
        assert_eq!(seen.finished, vec!["s".to_string()]);
        assert_eq!(seen.lines, vec!["Hello there.", "Hi!"]);
        assert!(seen.blips >= 6, "{}", seen.blips);
        assert!(seen.active_frames > 30);
        assert!(!app.world().resource::<DialogueActive>().0);
    }

    #[test]
    fn headless_full_mode_keys_and_choices() {
        let mut app = headless_app(
            "== s\nKid: Pick.\n> A -> a\n> B -> b\n== a\nKid: went a\n== b\nKid: went b\n",
            GameMode::Full,
        );
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.update();
        app.world_mut().write_message(StartScene("s".into()));
        for _ in 0..60 {
            app.update();
        }
        let tap = |app: &mut App, key: KeyCode| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            let mut k = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            k.release(key);
            k.clear();
            app.update();
        };
        assert!(app.world().resource::<DialogueRunner>().line_complete());
        tap(&mut app, KeyCode::Space);
        assert_eq!(
            app.world().resource::<DialogueRunner>().phase,
            Phase::Choosing
        );
        tap(&mut app, KeyCode::Digit2);
        assert_eq!(
            app.world().resource::<DialogueRunner>().scene_id(),
            Some("b")
        );
        tap(&mut app, KeyCode::Enter);
        tap(&mut app, KeyCode::KeyZ);
        assert!(!app.world().resource::<DialogueActive>().0);
        let seen = app.world().resource::<Seen>();
        assert_eq!(seen.finished, vec!["s".to_string()]);
        assert!(seen.lines.contains(&"went b".to_string()));
        assert!(seen.sfx >= 2, "UiConfirm on choice + advance");
    }

    #[test]
    fn headless_barks_dont_activate_dialogue() {
        let mut app = headless_app("~~ p\nRalsei: Oh!\n", GameMode::Demo);
        app.update();
        app.world_mut().write_message(PlayBark("p".into()));
        for _ in 0..10 {
            app.update();
            assert!(!app.world().resource::<DialogueActive>().0);
        }
        assert!(app.world().resource::<DialogueRunner>().bark.is_some());
        for _ in 0..100 {
            app.update();
        }
        assert!(app.world().resource::<DialogueRunner>().bark.is_none());
        assert_eq!(app.world().resource::<Seen>().lines, vec!["Oh!"]);
    }
}
