//! Story script parser for `.story` files (see `crates/audio_narrative/STORY_FORMAT.md`).
//!
//! The parser is forgiving about whitespace (CRLF, trailing spaces, indentation)
//! but strict about structure, and every error carries the 1-based line number.
//! [`StoryBook::validate`] runs the content checks (targets, required ids, line
//! length, banned "AI-tell" phrases, music names) that the test suite enforces
//! on the real story files.

use std::collections::HashMap;
use std::fmt;

use bevy::prelude::*;
use shared_core::config::{COMPANION_NAME, PROJECT_NAME};

use crate::{TrackId, VoiceId};

/// Scenes the director plays. `builtin_story_is_valid` fails if one is missing.
pub const REQUIRED_SCENES: &[&str] = &[
    "demo_title",
    "demo_end",
    "flight_reveal",
    "gingerbread_collapse",
    "rhythm_intro",
    "rhythm_won",
    "rhythm_lost",
    "sour_patch_break",
    "market_crash",
    "sugar_warning",
    "sugar_critical",
    "diabetes_game_over",
    "prologue",
];

/// Bark pools the director plays.
pub const REQUIRED_BARKS: &[&str] = &[
    "bark_flight",
    "bark_gingerbread",
    "bark_hit_perfect",
    "bark_hit",
    "bark_miss",
    "bark_market",
    "bark_sugar",
    "bark_alien",
];

/// Phrases that read as machine-written. Matched case-insensitively.
pub const BANNED_PHRASES: &[&str] = &[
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

/// Longest line (in characters, after placeholder expansion) that fits the box.
pub const MAX_LINE_CHARS: usize = 140;

/// Default demo-mode wait after a line finishes typing (seconds).
pub const DEFAULT_AUTO_SECS: f32 = 1.6;

/// Most choices one menu may hold (number keys 1-4).
pub const MAX_CHOICES: usize = 4;

/// A spoken line (or narration when `speaker` is `None`).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Speaker as written in the file (`None` = narration).
    pub speaker: Option<String>,
    pub mood: Option<String>,
    /// Raw text as written (placeholders not yet expanded).
    pub text: String,
}

impl Line {
    pub fn spoken(speaker: &str, mood: Option<&str>, text: &str) -> Self {
        Self {
            speaker: Some(speaker.to_string()),
            mood: mood.map(str::to_string),
            text: text.to_string(),
        }
    }

    pub fn narration(text: &str) -> Self {
        Self {
            speaker: None,
            mood: None,
            text: text.to_string(),
        }
    }

    pub fn is_narration(&self) -> bool {
        self.speaker.is_none()
    }

    /// Voice used for blips. Narration is silent, so it maps to `None`.
    pub fn voice(&self) -> Option<VoiceId> {
        self.speaker.as_deref().map(voice_for_speaker)
    }

    /// Name to show on the name plate (the companion uses `COMPANION_NAME`).
    pub fn display_speaker(&self) -> Option<String> {
        self.speaker.as_deref().map(display_speaker)
    }

    /// Text ready for the screen: placeholders expanded, typography made ASCII.
    pub fn display_text(&self) -> String {
        expand_placeholders(&self.text)
    }
}

/// One option in a choice menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub text: String,
    pub target: String,
}

/// One statement of a scene, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Line(Line),
    /// Wait this many seconds with nothing new on screen.
    Pause(f32),
    /// Consecutive `>` lines, 1..=4 options.
    Choices(Vec<Choice>),
    /// Jump to another scene (ends this one).
    Goto(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    pub id: String,
    /// Raw `@music` argument (`battle`, `none`, ...). Checked by `validate`.
    pub music: Option<String>,
    /// Show as a full-screen card instead of a dialogue box.
    pub card: bool,
    /// Demo-mode auto-advance delay after each line finishes typing.
    pub auto: Option<f32>,
    pub statements: Vec<Statement>,
    /// Line number of the `==` header (for messages).
    pub line_no: usize,
}

impl Scene {
    /// `None` = no `@music` in this scene; `Some(None)` = `@music none` (silence);
    /// `Some(Some(t))` = switch to `t`. Unknown names count as "no directive".
    pub fn music_cue(&self) -> Option<Option<TrackId>> {
        let name = self.music.as_deref()?;
        if name == "none" {
            Some(None)
        } else {
            TrackId::from_name(name).map(Some)
        }
    }

    pub fn auto_secs(&self) -> f32 {
        self.auto.unwrap_or(DEFAULT_AUTO_SECS)
    }
}

/// A pool of one-line reactions, played in order and cycling.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarkPool {
    pub id: String,
    pub lines: Vec<Line>,
    pub line_no: usize,
}

/// A parse error with its 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for StoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for StoryError {}

/// Every scene and bark pool the game knows about.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct StoryBook {
    pub scenes: HashMap<String, Scene>,
    pub barks: HashMap<String, BarkPool>,
}

enum Block {
    None,
    Scene(Scene),
    /// A scene after `@end`: only a new header may follow.
    Ended,
    Bark(BarkPool),
}

impl StoryBook {
    /// Parse a whole `.story` source. Fails on the first error.
    pub fn parse(src: &str) -> Result<StoryBook, StoryError> {
        let (book, errors) = Self::parse_lenient(src);
        match errors.into_iter().next() {
            Some(e) => Err(e),
            None => Ok(book),
        }
    }

    /// Parse and keep going after errors: returns everything that parsed plus
    /// every error found. Used by [`builtin_story`] so a typo never takes the
    /// whole story down at runtime.
    pub fn parse_lenient(src: &str) -> (StoryBook, Vec<StoryError>) {
        let mut book = StoryBook::default();
        let mut errors = Vec::new();
        let mut block = Block::None;

        for (i, raw) in src.lines().enumerate() {
            let line_no = i + 1;
            let line = raw.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut err = |msg: String| {
                errors.push(StoryError {
                    line: line_no,
                    message: msg,
                })
            };

            if let Some(rest) = line.strip_prefix("==") {
                finish_block(
                    &mut book,
                    std::mem::replace(&mut block, Block::None),
                    &mut err,
                );
                match parse_id(rest) {
                    Ok(id) => {
                        block = Block::Scene(Scene {
                            id,
                            line_no,
                            ..default()
                        })
                    }
                    Err(e) => err(format!("bad scene id: {e}")),
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix("~~") {
                finish_block(
                    &mut book,
                    std::mem::replace(&mut block, Block::None),
                    &mut err,
                );
                match parse_id(rest) {
                    Ok(id) => {
                        block = Block::Bark(BarkPool {
                            id,
                            lines: Vec::new(),
                            line_no,
                        })
                    }
                    Err(e) => err(format!("bad bark pool id: {e}")),
                }
                continue;
            }

            if line == "@end" {
                // Harmless anywhere: closes whatever is open.
                let done = std::mem::replace(&mut block, Block::Ended);
                finish_block(&mut book, done, &mut err);
                continue;
            }

            match &mut block {
                Block::None => err(format!(
                    "`{}` is outside any scene (start one with `== scene_id`)",
                    short(line)
                )),
                Block::Ended => err(format!(
                    "`{}` comes after @end (start a new scene with `==`)",
                    short(line)
                )),
                Block::Bark(pool) => {
                    if let Some(text) = line.strip_prefix('*') {
                        let text = text.trim();
                        if text.is_empty() {
                            err("empty narration".into());
                        } else {
                            pool.lines.push(Line::narration(text));
                        }
                    } else {
                        match parse_spoken(line) {
                            Ok(l) => pool.lines.push(l),
                            Err(e) => err(format!("in bark pool `{}`: {e}", pool.id)),
                        }
                    }
                }
                Block::Scene(scene) => {
                    if let Err(e) = parse_scene_statement(scene, line) {
                        err(e);
                    }
                }
            }
        }
        let mut err = |msg: String| {
            errors.push(StoryError {
                line: src.lines().count().max(1),
                message: msg,
            })
        };
        finish_block(&mut book, block, &mut err);
        (book, errors)
    }

    /// Add every scene and pool from `other`. Ids in `other` replace ours.
    pub fn merge(&mut self, other: StoryBook) {
        for (id, scene) in other.scenes {
            if self.scenes.contains_key(&id) {
                warn!("story: scene `{id}` defined twice; the later one wins");
            }
            self.scenes.insert(id, scene);
        }
        for (id, pool) in other.barks {
            if self.barks.contains_key(&id) {
                warn!("story: bark pool `{id}` defined twice; the later one wins");
            }
            self.barks.insert(id, pool);
        }
    }

    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.get(id)
    }

    pub fn bark_pool(&self, id: &str) -> Option<&BarkPool> {
        self.barks.get(id)
    }

    /// Content problems, one human-readable string each (empty = all good).
    pub fn validate(&self) -> Vec<String> {
        let mut problems = Vec::new();

        for id in REQUIRED_SCENES {
            if !self.scenes.contains_key(*id) {
                problems.push(format!("missing required scene `{id}`"));
            }
        }
        for id in REQUIRED_BARKS {
            match self.barks.get(*id) {
                None => problems.push(format!("missing required bark pool `{id}`")),
                Some(p) if p.lines.is_empty() => {
                    problems.push(format!("bark pool `{id}` has no lines"))
                }
                Some(_) => {}
            }
        }

        let mut scene_ids: Vec<&String> = self.scenes.keys().collect();
        scene_ids.sort();
        for id in scene_ids {
            let scene = &self.scenes[id];
            let at = format!("scene `{id}` (line {})", scene.line_no);
            if let Some(m) = &scene.music {
                if m != "none" && TrackId::from_name(m).is_none() {
                    problems.push(format!("{at}: unknown @music `{m}`"));
                }
            }
            for st in &scene.statements {
                match st {
                    Statement::Line(l) => check_text(&at, &l.text, &mut problems),
                    Statement::Choices(cs) => {
                        for c in cs {
                            check_text(&at, &c.text, &mut problems);
                            if !self.scenes.contains_key(&c.target) {
                                problems.push(format!(
                                    "{at}: choice target `{}` does not exist",
                                    c.target
                                ));
                            }
                        }
                    }
                    Statement::Goto(t) => {
                        if !self.scenes.contains_key(t) {
                            problems.push(format!("{at}: `-> {t}` does not exist"));
                        }
                    }
                    Statement::Pause(_) => {}
                }
            }
        }

        let mut pool_ids: Vec<&String> = self.barks.keys().collect();
        pool_ids.sort();
        for id in pool_ids {
            let pool = &self.barks[id];
            let at = format!("bark pool `{id}` (line {})", pool.line_no);
            for l in &pool.lines {
                check_text(&at, &l.text, &mut problems);
            }
        }
        problems
    }
}

fn check_text(at: &str, text: &str, problems: &mut Vec<String>) {
    let shown = expand_placeholders(text);
    let n = shown.chars().count();
    if n > MAX_LINE_CHARS {
        problems.push(format!(
            "{at}: line is {n} chars (max {MAX_LINE_CHARS}): `{}`",
            short(&shown)
        ));
    }
    let lower = shown.to_lowercase();
    for phrase in BANNED_PHRASES {
        if lower.contains(phrase) {
            problems.push(format!(
                "{at}: banned phrase `{phrase}` in `{}`",
                short(&shown)
            ));
        }
    }
}

fn finish_block(book: &mut StoryBook, block: Block, err: &mut impl FnMut(String)) {
    match block {
        Block::Scene(scene) => {
            if book.scenes.contains_key(&scene.id) {
                err(format!("scene `{}` is defined twice", scene.id));
            }
            book.scenes.insert(scene.id.clone(), scene);
        }
        Block::Bark(pool) => {
            if book.barks.contains_key(&pool.id) {
                err(format!("bark pool `{}` is defined twice", pool.id));
            }
            book.barks.insert(pool.id.clone(), pool);
        }
        Block::None | Block::Ended => {}
    }
}

fn parse_scene_statement(scene: &mut Scene, line: &str) -> Result<(), String> {
    if let Some(rest) = line.strip_prefix('@') {
        let (cmd, arg) = match rest.split_once(char::is_whitespace) {
            Some((c, a)) => (c, a.trim()),
            None => (rest, ""),
        };
        return match cmd {
            "music" => {
                if arg.is_empty() {
                    return Err("@music needs a track name".into());
                }
                scene.music = Some(arg.to_lowercase());
                Ok(())
            }
            "card" => {
                scene.card = true;
                Ok(())
            }
            "auto" => {
                let secs = parse_secs(arg).map_err(|e| format!("@auto: {e}"))?;
                scene.auto = Some(secs);
                Ok(())
            }
            other => Err(format!("unknown directive `@{other}`")),
        };
    }
    if let Some(rest) = line.strip_prefix("->") {
        let id = parse_id(rest).map_err(|e| format!("bad goto target: {e}"))?;
        scene.statements.push(Statement::Goto(id));
        return Ok(());
    }
    if let Some(rest) = line.strip_prefix('>') {
        let Some((text, target)) = rest.rsplit_once("->") else {
            return Err("choice needs `-> target`".into());
        };
        let text = text.trim();
        if text.is_empty() {
            return Err("choice has no text".into());
        }
        let target = parse_id(target).map_err(|e| format!("bad choice target: {e}"))?;
        let choice = Choice {
            text: text.to_string(),
            target,
        };
        if let Some(Statement::Choices(cs)) = scene.statements.last_mut() {
            if cs.len() >= MAX_CHOICES {
                return Err(format!("a choice menu holds at most {MAX_CHOICES} options"));
            }
            cs.push(choice);
        } else {
            scene.statements.push(Statement::Choices(vec![choice]));
        }
        return Ok(());
    }
    if let Some(rest) = line.strip_prefix('*') {
        let text = rest.trim();
        if text.is_empty() {
            return Err("empty narration".into());
        }
        scene
            .statements
            .push(Statement::Line(Line::narration(text)));
        return Ok(());
    }
    if line.starts_with('(') {
        let inner = line
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .ok_or("pause must look like `(pause 1.2)`")?
            .trim();
        let arg = inner
            .strip_prefix("pause")
            .ok_or("pause must look like `(pause 1.2)`")?;
        let secs = parse_secs(arg).map_err(|e| format!("pause: {e}"))?;
        scene.statements.push(Statement::Pause(secs));
        return Ok(());
    }
    let l = parse_spoken(line)?;
    scene.statements.push(Statement::Line(l));
    Ok(())
}

fn parse_spoken(line: &str) -> Result<Line, String> {
    let Some((head, text)) = line.split_once(':') else {
        return Err(format!(
            "can't read `{}` (expected `Speaker: text`)",
            short(line)
        ));
    };
    let head = head.trim();
    let text = text.trim();
    let (speaker, mood) = match head.find('[') {
        Some(open) => {
            let rest = &head[open + 1..];
            let Some(close) = rest.find(']') else {
                return Err("mood is missing its `]`".into());
            };
            if !rest[close + 1..].trim().is_empty() {
                return Err("unexpected text after `[mood]`".into());
            }
            let mood = rest[..close].trim();
            (head[..open].trim(), (!mood.is_empty()).then_some(mood))
        }
        None => (head, None),
    };
    if speaker.is_empty() {
        return Err("spoken line has no speaker".into());
    }
    if speaker.chars().count() > 32 || !speaker.chars().any(char::is_alphabetic) {
        return Err(format!(
            "`{}` doesn't look like a speaker name",
            short(speaker)
        ));
    }
    if text.is_empty() {
        return Err(format!("`{speaker}` has an empty line"));
    }
    Ok(Line::spoken(speaker, mood, text))
}

fn parse_id(s: &str) -> Result<String, String> {
    let id = s.trim();
    if id.is_empty() {
        return Err("missing id".into());
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(format!(
            "`{id}` (ids use lowercase letters, digits and `_`)"
        ));
    }
    Ok(id.to_string())
}

fn parse_secs(s: &str) -> Result<f32, String> {
    let s = s.trim();
    let v: f32 = s
        .parse()
        .map_err(|_| format!("`{s}` is not a number of seconds"))?;
    if !v.is_finite() || !(0.0..=60.0).contains(&v) {
        return Err(format!("{v} s is out of range (0-60)"));
    }
    Ok(v)
}

fn short(s: &str) -> String {
    let mut out: String = s.chars().take(48).collect();
    if s.chars().count() > 48 {
        out.push_str("...");
    }
    out
}

/// Speaker name -> text voice (STORY_FORMAT.md "Rules").
pub fn voice_for_speaker(name: &str) -> VoiceId {
    let n = name.trim();
    if n == COMPANION_NAME || n.eq_ignore_ascii_case("ralsei") {
        return VoiceId::Companion;
    }
    match n {
        "Pip" | "Fizz" | "Lemmy" | "Kid" | "Taffy" => VoiceId::SourKid,
        "Old Tart" => VoiceId::SourElder,
        "Mr. Brittle" => VoiceId::Generic,
        _ if n.starts_with("Alien") || n.starts_with("Glaze") => VoiceId::Alien,
        _ => VoiceId::Generic,
    }
}

/// Name shown on screen. The script may say `Ralsei`; the screen always shows
/// `COMPANION_NAME` so a rename is one constant.
pub fn display_speaker(name: &str) -> String {
    if voice_for_speaker(name) == VoiceId::Companion {
        COMPANION_NAME.to_string()
    } else {
        name.trim().to_string()
    }
}

/// Expand `{PROJECT_NAME}` / `{COMPANION_NAME}` and swap typographic characters
/// the bundled ASCII font can't draw for plain equivalents.
pub fn expand_placeholders(s: &str) -> String {
    let s = s
        .replace("{PROJECT_NAME}", PROJECT_NAME)
        .replace("{COMPANION_NAME}", COMPANION_NAME);
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\u{2026}' => out.push_str("..."),
            '\u{2014}' => out.push_str("--"),
            '\u{2013}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            '\u{00a0}' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

pub(crate) const DEMO_STORY: &str = include_str!("../../../assets/story/demo.story");

/// Every compiled-in story file, in merge order (name, source).
pub const STORY_FILES: &[(&str, &str)] = &[
    ("demo.story", DEMO_STORY),
    (
        "world1.story",
        include_str!("../../../assets/story/world1.story"),
    ),
    (
        "world1_ch2.story",
        include_str!("../../../assets/story/world1_ch2.story"),
    ),
    (
        "world1_ch3.story",
        include_str!("../../../assets/story/world1_ch3.story"),
    ),
    (
        "world1_ch4.story",
        include_str!("../../../assets/story/world1_ch4.story"),
    ),
    (
        "world1_ch5.story",
        include_str!("../../../assets/story/world1_ch5.story"),
    ),
    // Chapter gate hints (crates/audio_narrative/src/chapters.rs).
    (
        "hints.story",
        include_str!("../../../assets/story/hints.story"),
    ),
];

/// The demo, all five chapters and the gate hints. Parse errors are logged and
/// whatever parsed is returned (tests catch real errors).
pub fn builtin_story() -> StoryBook {
    let mut book = StoryBook::default();
    for &(name, src) in STORY_FILES {
        let (part, errors) = StoryBook::parse_lenient(src);
        for e in &errors {
            error!("assets/story/{name}: {e}");
        }
        book.merge(part);
    }
    book
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene<'a>(b: &'a StoryBook, id: &str) -> &'a Scene {
        b.scene(id).unwrap_or_else(|| panic!("no scene {id}"))
    }

    #[test]
    fn builtin_story_is_valid() {
        for &(name, src) in STORY_FILES {
            let (_, errors) = StoryBook::parse_lenient(src);
            assert!(errors.is_empty(), "{name} parse errors: {errors:#?}");
        }
        let book = builtin_story();
        let problems = book.validate();
        assert!(
            problems.is_empty(),
            "story problems:\n{}",
            problems.join("\n")
        );
    }

    #[test]
    fn no_scene_or_pool_defined_in_two_files() {
        // `merge` lets the later file win silently, so a writer reusing an id
        // from another file would quietly delete a scene.
        let mut seen: HashMap<String, &str> = HashMap::new();
        for (name, src) in STORY_FILES {
            let (book, _) = StoryBook::parse_lenient(src);
            let ids = book
                .scenes
                .keys()
                .map(|k| format!("scene {k}"))
                .chain(book.barks.keys().map(|k| format!("bark pool {k}")));
            for id in ids {
                if let Some(other) = seen.insert(id.clone(), name) {
                    panic!("{id} is defined in both {other} and {name}");
                }
            }
        }
    }

    #[test]
    fn demo_story_stands_alone() {
        // The demo must never wander into the full game's scenes.
        let demo = StoryBook::parse(DEMO_STORY).unwrap();
        for scene in demo.scenes.values() {
            for st in &scene.statements {
                let targets: Vec<&str> = match st {
                    Statement::Goto(t) => vec![t.as_str()],
                    Statement::Choices(cs) => cs.iter().map(|c| c.target.as_str()).collect(),
                    _ => vec![],
                };
                for t in targets {
                    assert!(
                        demo.scene(t).is_some(),
                        "demo scene `{}` jumps to `{t}` outside demo.story",
                        scene.id
                    );
                }
            }
        }
        for id in [
            "demo_title",
            "flight_reveal",
            "gingerbread_collapse",
            "rhythm_intro",
            "rhythm_won",
            "rhythm_lost",
            "sour_patch_break",
            "market_crash",
            "sugar_warning",
            "sugar_critical",
            "diabetes_game_over",
            "demo_end",
        ] {
            assert!(demo.scene(id).is_some(), "demo.story lacks `{id}`");
        }
    }

    #[test]
    fn parses_every_statement_kind() {
        let src = "\
# a comment

== intro
@music battle
@card
@auto 2.5
Ralsei [soft]: Hello there: friend.
Old Tart: Mm.
* The wind picks up.
(pause 1.2)
> Stay -> stay_here
> Go -> go_away
@end

== stay_here
-> go_away

== go_away
@music none
Pip [laughing]: Bye!

~~ bark_x
Ralsei [worried]: Oh! Are you all right?
Ralsei: That one was close...
";
        let b = StoryBook::parse(src).unwrap();
        let s = scene(&b, "intro");
        assert_eq!(s.music.as_deref(), Some("battle"));
        assert_eq!(s.music_cue(), Some(Some(TrackId::Battle)));
        assert!(s.card);
        assert!((s.auto_secs() - 2.5).abs() < 1e-6);
        assert_eq!(s.line_no, 3);
        assert_eq!(s.statements.len(), 5);
        assert_eq!(
            s.statements[0],
            Statement::Line(Line::spoken("Ralsei", Some("soft"), "Hello there: friend."))
        );
        assert_eq!(
            s.statements[1],
            Statement::Line(Line::spoken("Old Tart", None, "Mm."))
        );
        assert_eq!(
            s.statements[2],
            Statement::Line(Line::narration("The wind picks up."))
        );
        match s.statements[3] {
            Statement::Pause(p) => assert!((p - 1.2).abs() < 1e-6),
            ref o => panic!("{o:?}"),
        }
        assert_eq!(
            s.statements[4],
            Statement::Choices(vec![
                Choice {
                    text: "Stay".into(),
                    target: "stay_here".into()
                },
                Choice {
                    text: "Go".into(),
                    target: "go_away".into()
                },
            ])
        );
        assert_eq!(
            scene(&b, "stay_here").statements,
            vec![Statement::Goto("go_away".into())]
        );
        let g = scene(&b, "go_away");
        assert_eq!(g.music_cue(), Some(None));
        assert!(!g.card);
        assert!((g.auto_secs() - DEFAULT_AUTO_SECS).abs() < 1e-6);
        let pool = b.bark_pool("bark_x").unwrap();
        assert_eq!(pool.lines.len(), 2);
        assert_eq!(pool.lines[0].mood.as_deref(), Some("worried"));
        assert!(b
            .validate()
            .iter()
            .all(|p| p.starts_with("missing required")));
    }

    #[test]
    fn tolerant_whitespace_and_crlf() {
        let src =
            "== a  \r\n   @auto 2\r\n\tRalsei:   hi  \r\n  >  Yes, ok ->  b \r\n== b\r\n* end\r\n";
        let b = StoryBook::parse(src).unwrap();
        let a = scene(&b, "a");
        assert!((a.auto.unwrap() - 2.0).abs() < 1e-6);
        assert_eq!(
            a.statements[0],
            Statement::Line(Line::spoken("Ralsei", None, "hi"))
        );
        assert_eq!(
            a.statements[1],
            Statement::Choices(vec![Choice {
                text: "Yes, ok".into(),
                target: "b".into()
            }])
        );
    }

    #[test]
    fn choice_text_may_contain_arrow() {
        let b = StoryBook::parse("== a\n> left -> right -> b\n== b\n* x\n").unwrap();
        assert_eq!(
            scene(&b, "a").statements[0],
            Statement::Choices(vec![Choice {
                text: "left -> right".into(),
                target: "b".into()
            }])
        );
    }

    #[test]
    fn separate_choice_menus_split_by_a_line() {
        let b = StoryBook::parse("== a\n> x -> a\n* mid\n> y -> a\n").unwrap();
        let s = scene(&b, "a");
        assert_eq!(s.statements.len(), 3);
    }

    #[test]
    fn errors_carry_line_numbers() {
        let cases: &[(&str, usize, &str)] = &[
            ("Ralsei: hi\n", 1, "outside"),
            ("== Bad-Id\n", 1, "scene id"),
            ("== a\n@music\n", 2, "@music"),
            ("== a\n@auto soon\n", 2, "@auto"),
            ("== a\n@auto -1\n", 2, "range"),
            ("== a\n@bogus\n", 2, "unknown directive"),
            ("== a\n\n(pause x)\n", 3, "pause"),
            ("== a\n(wait 2)\n", 2, "pause"),
            ("== a\n> nowhere\n", 2, "-> target"),
            ("== a\n> -> b\n", 2, "no text"),
            ("== a\n-> \n", 2, "goto"),
            ("== a\njust some words\n", 2, "Speaker: text"),
            ("== a\nRalsei [sad: hi\n", 2, "]"),
            ("== a\nRalsei:\n", 2, "empty"),
            ("== a\n*\n", 2, "narration"),
            ("== a\n@end\nRalsei: late\n", 3, "@end"),
            ("== a\n* x\n== a\n* y\n", 4, "twice"),
            ("~~ p\n> a -> b\n", 2, "bark pool"),
            (
                "== a\n> 1 -> a\n> 2 -> a\n> 3 -> a\n> 4 -> a\n> 5 -> a\n",
                6,
                "at most",
            ),
        ];
        for (src, line, needle) in cases {
            let e = StoryBook::parse(src).expect_err(src);
            assert_eq!(e.line, *line, "{src:?} -> {e}");
            assert!(e.message.contains(needle), "{src:?} -> {e}");
            assert!(e.to_string().starts_with(&format!("line {line}:")));
        }
    }

    #[test]
    fn end_is_harmless_anywhere() {
        let b = StoryBook::parse("@end\n== a\n* x\n@end\n@end\n~~ p\nKid: hi\n@end\n== b\n* y\n")
            .unwrap();
        assert!(b.scene("a").is_some() && b.scene("b").is_some());
        assert_eq!(b.bark_pool("p").unwrap().lines.len(), 1);
    }

    #[test]
    fn lenient_parse_keeps_good_parts() {
        let (b, errs) = StoryBook::parse_lenient("== a\n* fine\n?? junk\n== b\n* also fine\n");
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].line, 3);
        assert!(b.scene("a").is_some() && b.scene("b").is_some());
    }

    #[test]
    fn merge_combines_and_overrides() {
        let mut a = StoryBook::parse("== x\n* one\n~~ p\nKid: a\n").unwrap();
        let b = StoryBook::parse("== y\n* two\n== x\n* replaced\n").unwrap();
        a.merge(b);
        assert_eq!(a.scenes.len(), 2);
        assert_eq!(a.barks.len(), 1);
        assert_eq!(
            scene(&a, "x").statements[0],
            Statement::Line(Line::narration("replaced"))
        );
    }

    #[test]
    fn validate_reports_problems() {
        let long = "a".repeat(MAX_LINE_CHARS + 1);
        let src = format!(
            "== a\n@music disco\n-> nowhere\n> pick -> gone\nRalsei: Let us delve into it.\nKid: {long}\n~~ empty_ok\n~~ p\nKid: A Tapestry!\n"
        );
        let b = StoryBook::parse(&src).unwrap();
        let p = b.validate();
        let has = |s: &str| p.iter().any(|x| x.contains(s));
        assert!(has("unknown @music `disco`"), "{p:#?}");
        assert!(has("`-> nowhere` does not exist"));
        assert!(has("choice target `gone`"));
        assert!(has("banned phrase `delve`"));
        assert!(has("banned phrase `tapestry`"));
        assert!(has(&format!("{} chars", MAX_LINE_CHARS + 1)));
        assert!(has("missing required scene `prologue`"));
        assert!(has("missing required bark pool `bark_sugar`"));
        // exactly 140 chars is fine
        let ok = format!("== a\nKid: {}\n", "b".repeat(MAX_LINE_CHARS));
        let p2 = StoryBook::parse(&ok).unwrap().validate();
        assert!(!p2.iter().any(|x| x.contains("chars")), "{p2:#?}");
    }

    #[test]
    fn required_ids_complete_book_validates() {
        let mut src = String::new();
        for id in REQUIRED_SCENES {
            src.push_str(&format!("== {id}\n* ok.\n"));
        }
        for id in REQUIRED_BARKS {
            src.push_str(&format!("~~ {id}\nRalsei: ok.\n"));
        }
        let b = StoryBook::parse(&src).unwrap();
        assert_eq!(b.validate(), Vec::<String>::new());
    }

    #[test]
    fn speaker_voices() {
        assert_eq!(voice_for_speaker("Ralsei"), VoiceId::Companion);
        assert_eq!(voice_for_speaker(COMPANION_NAME), VoiceId::Companion);
        for k in ["Pip", "Fizz", "Lemmy", "Kid"] {
            assert_eq!(voice_for_speaker(k), VoiceId::SourKid);
        }
        assert_eq!(voice_for_speaker("Taffy"), VoiceId::SourKid);
        assert_eq!(voice_for_speaker("Mr. Brittle"), VoiceId::Generic);
        assert_eq!(voice_for_speaker("Glaze Sorter"), VoiceId::Alien);
        assert_eq!(voice_for_speaker("Old Tart"), VoiceId::SourElder);
        assert_eq!(voice_for_speaker("Alien Captain"), VoiceId::Alien);
        assert_eq!(voice_for_speaker("Glazeling"), VoiceId::Alien);
        assert_eq!(voice_for_speaker("Shopkeeper"), VoiceId::Generic);
        assert_eq!(display_speaker("Ralsei"), COMPANION_NAME);
        assert_eq!(Line::narration("x").voice(), None);
        assert_eq!(
            Line::spoken("Pip", None, "x").voice(),
            Some(VoiceId::SourKid)
        );
    }

    #[test]
    fn placeholders_and_typography() {
        let s = expand_placeholders(
            "{PROJECT_NAME}\u{2014}{COMPANION_NAME}\u{2019}s \u{201c}slice\u{201d}\u{2026}",
        );
        assert_eq!(
            s,
            format!("{PROJECT_NAME}--{COMPANION_NAME}'s \"slice\"...")
        );
    }
}
