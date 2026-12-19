//! The slide text, parsed from `assets/presentation/slides.txt`.
//!
//! Parsing never fails: unknown keys and stray lines are skipped, an unknown
//! layout reads as a statement, and an empty section gets a stand-in slide so
//! the show can always go on.

use shared_core::config::PROJECT_NAME;

/// The deck as written in the repo, baked in at compile time.
pub const SLIDES_TXT: &str = include_str!("../../../assets/presentation/slides.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Title,
    Statement,
    Number,
    Pair,
    Window,
    Closing,
}

impl Layout {
    fn parse(name: &str) -> Layout {
        match name.trim().to_ascii_lowercase().as_str() {
            "title" => Layout::Title,
            "number" => Layout::Number,
            "pair" => Layout::Pair,
            "window" => Layout::Window,
            "closing" => Layout::Closing,
            _ => Layout::Statement,
        }
    }

    /// Raspberry slides make a claim; licorice slides show something.
    pub fn is_raspberry(self) -> bool {
        matches!(self, Layout::Title | Layout::Statement | Layout::Closing)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slide {
    pub layout: Layout,
    pub title: String,
    pub sub: String,
    pub lines: Vec<String>,
    pub speaker: String,
}

impl Slide {
    fn new(layout: Layout) -> Self {
        Self {
            layout,
            title: String::new(),
            sub: String::new(),
            lines: Vec::new(),
            speaker: String::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.title.is_empty() && self.sub.is_empty() && self.lines.is_empty()
    }
}

/// Slides before the demo (`intro`) and after it (`outro`). Both are never empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Deck {
    pub slides: Vec<Slide>,
    pub intro_len: usize,
}

impl Deck {
    pub fn len(&self) -> usize {
        self.slides.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slides.is_empty()
    }

    pub fn outro_start(&self) -> usize {
        self.intro_len
    }

    pub fn builtin() -> Deck {
        parse(SLIDES_TXT)
    }
}

pub fn substitute(text: &str) -> String {
    text.replace("{PROJECT_NAME}", PROJECT_NAME)
}

/// Parse the slide format. Never panics; always returns at least one intro
/// slide and one outro slide.
pub fn parse(src: &str) -> Deck {
    let mut intro: Vec<Slide> = Vec::new();
    let mut outro: Vec<Slide> = Vec::new();
    let mut after_demo = false;
    let mut current: Option<Slide> = None;

    fn finish(
        slide: Option<Slide>,
        after_demo: bool,
        intro: &mut Vec<Slide>,
        outro: &mut Vec<Slide>,
    ) {
        if let Some(slide) = slide {
            // A window slide is worth keeping even without words.
            if !slide.is_empty() || slide.layout == Layout::Window {
                if after_demo {
                    outro.push(slide);
                } else {
                    intro.push(slide);
                }
            }
        }
    }

    for raw in src.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("===") {
            finish(current.take(), after_demo, &mut intro, &mut outro);
            if name.trim().eq_ignore_ascii_case("demo") {
                after_demo = true;
            } else {
                current = Some(Slide::new(Layout::parse(name)));
            }
            continue;
        }
        let Some(slide) = current.as_mut() else {
            continue;
        };
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = substitute(value.trim());
        match key.trim().to_ascii_lowercase().as_str() {
            "title" => slide.title = value,
            "sub" => slide.sub = value,
            "line" => slide.lines.push(value),
            "speaker" => slide.speaker = value,
            _ => {}
        }
    }
    finish(current.take(), after_demo, &mut intro, &mut outro);

    if intro.is_empty() {
        intro.push(Slide {
            title: substitute("{PROJECT_NAME}"),
            ..Slide::new(Layout::Window)
        });
    }
    if outro.is_empty() {
        outro.push(Slide {
            title: "Thanks for watching.".into(),
            ..Slide::new(Layout::Closing)
        });
    }
    let intro_len = intro.len();
    intro.extend(outro);
    Deck {
        slides: intro,
        intro_len,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_deck_parses() {
        let deck = Deck::builtin();
        assert_eq!(deck.intro_len, 6);
        assert_eq!(deck.len(), 14);
        assert_eq!(deck.slides[0].layout, Layout::Title);
        assert_eq!(deck.slides[0].title, PROJECT_NAME);
        assert_eq!(deck.slides[deck.intro_len - 1].layout, Layout::Window);
        // The line count changes with the build. Check the role of this slide
        // here and verify exact punctuation with a fixed example below.
        let count = &deck.slides[3];
        assert_eq!(count.layout, Layout::Number);
        assert!(count
            .title
            .replace(',', "")
            .parse::<u64>()
            .is_ok_and(|n| n > 0));
        assert!(count.title.chars().all(|c| c.is_ascii_digit() || c == ','));
        assert_eq!(deck.slides[4].lines.len(), 2);
        let last = deck.slides.last().unwrap();
        assert_eq!(last.layout, Layout::Closing);
        assert_eq!(last.lines[0], format!("{PROJECT_NAME}, 100% Rust."));
        assert!(deck
            .slides
            .iter()
            .all(|s| !s.title.contains("{PROJECT_NAME}")));
        assert_eq!(deck.slides[0].speaker, "Shloak");
    }

    #[test]
    fn number_title_preserves_thousands_separator() {
        let deck = parse("=== number\ntitle: 30,574\n=== demo\n");
        assert_eq!(deck.slides[0].layout, Layout::Number);
        assert_eq!(deck.slides[0].title, "30,574");
    }

    #[test]
    fn section_split_at_demo_marker() {
        let d = parse(
            "=== statement\ntitle: A\n=== demo\n=== statement\ntitle: B\n=== closing\ntitle: C\n",
        );
        assert_eq!(d.intro_len, 1);
        assert_eq!(d.slides[1].title, "B");
        assert_eq!(d.slides[2].layout, Layout::Closing);
    }

    #[test]
    fn substitution() {
        assert_eq!(
            substitute("{PROJECT_NAME} rocks"),
            format!("{PROJECT_NAME} rocks")
        );
        let d = parse(
            "=== title\ntitle: {PROJECT_NAME}\nsub: it's {PROJECT_NAME}: a sub with a colon\n",
        );
        assert_eq!(d.slides[0].title, PROJECT_NAME);
        assert_eq!(
            d.slides[0].sub,
            format!("it's {PROJECT_NAME}: a sub with a colon")
        );
    }

    #[test]
    fn bad_input_never_panics_and_falls_back() {
        for src in [
            "",
            "garbage\n\n:::\n",
            "=== demo",
            "=== demo\n=== demo\n",
            "title: orphan",
            "===\n:\n",
        ] {
            let d = parse(src);
            assert!(d.intro_len >= 1, "{src:?}");
            assert!(d.len() > d.intro_len, "{src:?}");
        }
        let d = parse("garbage");
        assert_eq!(d.slides[0].layout, Layout::Window);
        assert_eq!(d.slides[1].layout, Layout::Closing);
    }

    #[test]
    fn unknown_layout_and_keys() {
        let d =
            parse("=== wobble\ntitle: X\ncolour: red\nno colon here\n=== statement\n=== demo\n");
        // Empty statement is dropped; unknown layout becomes a statement.
        assert_eq!(d.intro_len, 1);
        assert_eq!(d.slides[0].layout, Layout::Statement);
        assert_eq!(d.slides[0].title, "X");
    }

    #[test]
    fn no_demo_marker_means_all_intro() {
        let d = parse("=== statement\ntitle: A\n=== statement\ntitle: B\n");
        assert_eq!(d.intro_len, 2);
        assert_eq!(d.len(), 3);
    }
}
