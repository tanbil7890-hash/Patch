//! The look of dialogue: a hand-cut dialogue box, a bark bubble and the
//! full-screen title/end cards. Bevy UI only, drawn on top of whatever camera
//! the game has.
//!
//! Style notes: warm near-black panel, cream ink
//! border with a slightly offset second border behind it like a misregistered
//! print, uneven corner radii, a name plate tab that sits a little crooked,
//! and narration set dimmer than speech. No gradients on the box, no neon.
//!
//! Everything is driven each frame from [`DialogueRunner`] through a pure
//! [`UiModel`], so it works (and is tested) without a window or renderer.

use bevy::prelude::*;
use shared_core::config::PROJECT_NAME;

use crate::chapters::StoryProgress;
use crate::dialogue::{ensure_common, CardLine, DialogueRunner, NarrativeSet, Phase};
use crate::VoiceId;

/// Most card lines shown under the title.
pub const CARD_LINE_SLOTS: usize = 6;
/// Choice rows (matches `story::MAX_CHOICES`).
pub const CHOICE_SLOTS: usize = 4;
/// Card fade-out after the card scene ends (s).
pub const CARD_FADE_OUT_SECS: f32 = 0.8;
/// Frames to wait for the game's own camera before spawning a fallback.
const CAMERA_GRACE_FRAMES: u32 = 10;
/// Optional font files (read directly, so a missing file just means the default font).
const FONT_CANDIDATES: &[&str] = &[
    "assets/fonts/dialogue.ttf",
    "assets/fonts/dialogue.otf",
    "../../assets/fonts/dialogue.ttf",
    "../../assets/fonts/dialogue.otf",
];

/// `0xRRGGBB` + alpha -> Color.
pub fn rgb(hex: u32, a: f32) -> Color {
    let r = ((hex >> 16) & 0xff) as f32 / 255.0;
    let g = ((hex >> 8) & 0xff) as f32 / 255.0;
    let b = (hex & 0xff) as f32 / 255.0;
    Color::srgba(r, g, b, a)
}

pub const INK: u32 = 0x1b1420;
pub const CREAM: u32 = 0xf3e6cf;
pub const NARRATION: u32 = 0xbfb3a3;
pub const CARD_BLACK: u32 = 0x07050a;

/// Name plate color per speaker. Sour Patch Kids each get their own candy.
pub fn speaker_color(name: &str, voice: Option<VoiceId>) -> u32 {
    match voice {
        Some(VoiceId::Companion) => 0x7fd1a3,
        Some(VoiceId::SourKid) => match name {
            "Pip" => 0xff8fa3,
            "Fizz" => 0xffd166,
            "Lemmy" => 0xb4e86b,
            "Taffy" => 0xc9a0ff,
            _ => 0x8ecdf7,
        },
        Some(VoiceId::SourElder) => 0xd9a06b,
        Some(VoiceId::Alien) => 0xc4f53b,
        _ => 0xcfc3b0,
    }
}

/// Every UI piece we own, so one query can update them all.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiPart {
    BoxRoot,
    BoxShadow,
    BoxPanel,
    NamePlate,
    NameText,
    MoodText,
    Body,
    BodyHidden,
    Continue,
    Choice(u8),
    Bark,
    BarkName,
    BarkText,
    BarkHidden,
    Card,
    CardTitle,
    CardRule,
    CardLine(u8),
}

/// The small "Chapter 2 · The Caramel Mill" line above the dialogue box in the
/// full game. Shown only while a dialogue box is up (so only on the Story
/// page) and never in the demo. When the next chapter is locked it also says
/// what the gate needs ("next: fly 34 / 60 s").
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChapterBadge;

/// What the chapter badge shows this frame (`None` = hidden). Pure.
pub fn chapter_badge_text(
    progress: Option<&StoryProgress>,
    runner: &DialogueRunner,
) -> Option<String> {
    let p = progress?;
    (p.active && runner.is_active() && !runner.is_card()).then(|| p.status_line())
}

/// Marks the Camera2d we spawn when the scene has no camera at all.
#[derive(Component)]
pub struct FallbackUiCamera;

/// Font for dialogue text (None = Bevy's default font).
#[derive(Resource, Default, Clone)]
pub struct DialogueFont(pub Option<Handle<Font>>);

/// UI-side animation state.
#[derive(Resource, Default, Debug, Clone)]
pub struct UiAnim {
    /// 0..1 card overlay opacity (fades out after the card scene ends).
    pub card_alpha: f32,
    /// Last card content, kept while fading out.
    pub last_card: Vec<CardLine>,
    /// 0..1 dialogue box "settle" (slides up a few px when it appears).
    pub box_in: f32,
}

/// Everything the screen should show this frame. Pure data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiModel {
    pub box_visible: bool,
    pub name: Option<String>,
    pub name_color: u32,
    pub mood: Option<String>,
    pub body: String,
    pub body_hidden: String,
    pub narration: bool,
    pub show_continue: bool,
    /// (text with cursor prefix, selected)
    pub choices: Vec<(String, bool)>,
    pub bark: Option<BarkModel>,
    pub card_visible: bool,
    pub card_alpha: f32,
    pub title: Option<(String, f32)>,
    pub card_lines: Vec<(String, f32)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BarkModel {
    pub name: Option<String>,
    pub color: u32,
    pub text: String,
    pub hidden: String,
    pub alpha: f32,
}

/// Turn runner state into what to draw. `card_lines`/`card_alpha` come from
/// [`UiAnim`] so the card can fade out after its scene ends.
pub fn build_model(r: &DialogueRunner, card_lines: &[CardLine], card_alpha: f32) -> UiModel {
    let mut m = UiModel::default();
    let in_card = r.is_card();
    if r.is_active() && !in_card {
        m.box_visible = true;
        if let Some(line) = &r.line {
            m.name = line.speaker.clone();
            m.name_color = speaker_color(line.speaker.as_deref().unwrap_or(""), line.voice);
            m.mood = line.mood.clone();
            m.narration = line.narration;
            m.body = r.typewriter.visible();
            m.body_hidden = r.typewriter.hidden();
        }
        m.show_continue = r.phase == Phase::LineDone;
        m.choices = r
            .choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let sel = i == r.selected;
                (format!("{} {}", if sel { ">" } else { " " }, c), sel)
            })
            .collect();
    }
    if let Some(b) = &r.bark {
        let name = b.line.speaker.clone();
        m.bark = Some(BarkModel {
            color: speaker_color(name.as_deref().unwrap_or(""), b.line.voice),
            name,
            text: b.typewriter.visible(),
            hidden: b.typewriter.hidden(),
            alpha: b.alpha(),
        });
    }
    if card_alpha > 0.001 {
        m.card_visible = true;
        m.card_alpha = card_alpha;
        for l in card_lines {
            let a = l.alpha() * card_alpha;
            if l.title && m.title.is_none() {
                m.title = Some((l.text.clone(), a));
            } else if m.card_lines.len() < CARD_LINE_SLOTS {
                m.card_lines.push((l.text.clone(), a));
            }
        }
    }
    m
}

/// Soft warm glow in the middle, darker corners. `a` fades the whole thing.
fn vignette(a: f32) -> BackgroundGradient {
    BackgroundGradient::from(RadialGradient::new(
        UiPosition::CENTER,
        RadialGradientShape::FarthestCorner,
        vec![
            ColorStop::percent(rgb(0x2a1d2e, 0.35 * a), 0.0),
            ColorStop::percent(rgb(CARD_BLACK, 0.0), 45.0),
            ColorStop::percent(rgb(0x000000, 0.85 * a), 100.0),
        ],
    ))
}

fn try_load_font(fonts: &mut Assets<Font>) -> Option<Handle<Font>> {
    for path in FONT_CANDIDATES {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let magic = bytes.get(..4).unwrap_or(&[]);
        let looks_like_font = matches!(magic, [0, 1, 0, 0] | b"OTTO" | b"true");
        if looks_like_font {
            info!("dialogue font: {path}");
            return Some(fonts.add(Font::from_bytes(bytes)));
        }
        warn!("{path} is not a TTF/OTF font; using the default font");
    }
    None
}

fn text_font(font: &DialogueFont, px: f32) -> TextFont {
    let f = TextFont::from_font_size(FontSize::Px(px));
    match &font.0 {
        Some(h) => f.with_font(h.clone()),
        None => f,
    }
}

/// Spawn the (hidden) overlay. Safe without the UI/render plugins.
pub fn spawn_dialogue_ui(mut commands: Commands, fonts: Option<ResMut<Assets<Font>>>) {
    let font = DialogueFont(fonts.and_then(|mut f| try_load_font(&mut f)));
    let f = |px: f32| text_font(&font, px);
    let hidden_node = |n: Node| Node {
        display: Display::None,
        ..n
    };

    // Three separate top-level nodes (no full-screen root), so nothing of
    // ours sits over the game catching pointer picks while it is hidden.
    {
        let root = &mut commands;
        // ---- full-screen card ----
        root.spawn((
            UiPart::Card,
            hidden_node(Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                padding: UiRect::axes(Val::Percent(10.0), Val::Px(40.0)),
                ..default()
            }),
            BackgroundColor(rgb(CARD_BLACK, 1.0)),
            vignette(0.0),
            GlobalZIndex(520),
        ))
        .with_children(|card| {
            card.spawn((
                UiPart::CardTitle,
                Text::new(PROJECT_NAME),
                f(64.0),
                TextColor(rgb(CREAM, 0.0)),
                TextLayout::justify(Justify::Center),
            ));
            // A short hand-drawn rule under the title, a hair off level.
            card.spawn((
                UiPart::CardRule,
                Node {
                    width: Val::Px(140.0),
                    height: Val::Px(2.0),
                    margin: UiRect::px(0.0, 0.0, 2.0, 14.0),
                    ..default()
                },
                BackgroundColor(rgb(CREAM, 0.0)),
                UiTransform::from_rotation(Rot2::degrees(-0.8)),
            ));
            for i in 0..CARD_LINE_SLOTS {
                card.spawn((
                    UiPart::CardLine(i as u8),
                    Text::new(""),
                    f(24.0),
                    TextColor(rgb(CREAM, 0.0)),
                    TextLayout::justify(Justify::Center),
                ));
            }
        });

        // ---- dialogue box ----
        root.spawn((
            UiPart::BoxRoot,
            hidden_node(Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(15.0),
                width: Val::Percent(70.0),
                bottom: Val::Percent(5.0),
                min_height: Val::Px(150.0),
                ..default()
            }),
            GlobalZIndex(500),
        ))
        .with_children(|wrap| {
            // Offset second border: a cream ghost of the box, 7 px down-right.
            wrap.spawn((
                UiPart::BoxShadow,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(7.0),
                    top: Val::Px(7.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::px(4.0, 8.0, 5.0, 9.0),
                    ..default()
                },
                BackgroundColor(rgb(0x000000, 0.45)),
                BorderColor::all(rgb(CREAM, 0.35)),
            ));
            wrap.spawn((
                UiPart::BoxPanel,
                Node {
                    width: Val::Percent(100.0),
                    min_height: Val::Px(150.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::px(30.0, 30.0, 24.0, 30.0),
                    border: UiRect::all(Val::Px(3.0)),
                    border_radius: BorderRadius::px(6.0, 3.0, 7.0, 4.0),
                    ..default()
                },
                BackgroundColor(rgb(INK, 0.92)),
                BorderColor::all(rgb(CREAM, 1.0)),
            ))
            .with_children(|panel| {
                panel
                    .spawn((
                        UiPart::Body,
                        Text::new(""),
                        f(26.0),
                        TextColor(rgb(CREAM, 1.0)),
                    ))
                    .with_child((
                        UiPart::BodyHidden,
                        TextSpan::new(""),
                        f(26.0),
                        TextColor(rgb(CREAM, 0.0)),
                    ));
                for i in 0..CHOICE_SLOTS {
                    panel.spawn((
                        UiPart::Choice(i as u8),
                        hidden_node(Node {
                            margin: UiRect::left(Val::Px(12.0)),
                            ..default()
                        }),
                        Text::new(""),
                        f(22.0),
                        TextColor(rgb(CREAM, 0.6)),
                    ));
                }
                // "line done" chevron: a rotated corner, blinks and bobs.
                panel.spawn((
                    UiPart::Continue,
                    hidden_node(Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(24.0),
                        bottom: Val::Px(16.0),
                        width: Val::Px(11.0),
                        height: Val::Px(11.0),
                        border: UiRect::new(Val::ZERO, Val::Px(3.0), Val::ZERO, Val::Px(3.0)),
                        ..default()
                    }),
                    BorderColor::all(rgb(CREAM, 1.0)),
                    UiTransform::from_rotation(Rot2::degrees(45.0)),
                ));
            });
            // Name plate tab, sitting a little crooked on the top edge.
            wrap.spawn((
                UiPart::NamePlate,
                hidden_node(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(24.0),
                    top: Val::Px(-30.0),
                    padding: UiRect::px(14.0, 14.0, 4.0, 5.0),
                    column_gap: Val::Px(10.0),
                    align_items: AlignItems::Baseline,
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::px(5.0, 7.0, 0.0, 0.0),
                    ..default()
                }),
                BackgroundColor(rgb(0x7fd1a3, 1.0)),
                BorderColor::all(rgb(CREAM, 1.0)),
                UiTransform::from_rotation(Rot2::degrees(-1.2)),
            ))
            .with_children(|plate| {
                plate.spawn((
                    UiPart::NameText,
                    Text::new(""),
                    f(20.0),
                    TextColor(rgb(INK, 1.0)),
                ));
                plate.spawn((
                    UiPart::MoodText,
                    Text::new(""),
                    f(14.0),
                    TextColor(rgb(INK, 0.65)),
                ));
            });
        });

        // ---- bark bubble ----
        root.spawn((
            UiPart::Bark,
            hidden_node(Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(4.0),
                left: Val::Percent(36.0),
                width: Val::Percent(28.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::px(16.0, 18.0, 9.0, 12.0),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::px(8.0, 4.0, 9.0, 3.0),
                ..default()
            }),
            BackgroundColor(rgb(INK, 0.88)),
            BorderColor::all(rgb(CREAM, 0.9)),
            GlobalZIndex(510),
            // The bubble shows during play: never steal clicks from the game.
            bevy::picking::Pickable::IGNORE,
        ))
        .with_children(|bark| {
            bark.spawn((
                UiPart::BarkName,
                Text::new(""),
                f(14.0),
                TextColor(rgb(0x7fd1a3, 1.0)),
            ));
            bark.spawn((
                UiPart::BarkText,
                Text::new(""),
                f(20.0),
                TextColor(rgb(CREAM, 1.0)),
            ))
            .with_child((
                UiPart::BarkHidden,
                TextSpan::new(""),
                f(20.0),
                TextColor(rgb(CREAM, 0.0)),
            ));
        });
    }
    commands.insert_resource(font);
}

fn spawn_chapter_badge(mut commands: Commands) {
    commands.spawn((
        ChapterBadge,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: Val::Percent(15.0),
            bottom: Val::Percent(5.0),
            margin: UiRect::bottom(Val::Px(196.0)),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
            border_radius: BorderRadius::px(6.0, 3.0, 6.0, 3.0),
            ..default()
        },
        BackgroundColor(rgb(INK, 0.78)),
        Text::new(""),
        TextFont::from_font_size(FontSize::Px(15.0)),
        TextColor(rgb(CREAM, 0.9)),
        GlobalZIndex(505),
        bevy::picking::Pickable::IGNORE,
    ));
}

fn update_chapter_badge(
    runner: Option<Res<DialogueRunner>>,
    progress: Option<Res<StoryProgress>>,
    font: Option<Res<DialogueFont>>,
    mut badge: Query<(&mut Node, &mut Text, &mut TextFont), With<ChapterBadge>>,
) {
    let custom = font.as_deref().and_then(|f| f.0.clone());
    let shown = runner
        .as_deref()
        .and_then(|r| chapter_badge_text(progress.as_deref(), r))
        // Bevy's built-in font is ASCII only: no middle dot there.
        .map(|s| {
            if custom.is_some() {
                s
            } else {
                s.replace('\u{b7}', "-")
            }
        });
    for (mut node, mut text, mut text_font) in &mut badge {
        set_display(&mut node, shown.is_some());
        if let Some(s) = &shown {
            set_text(&mut text, s);
        }
        if let Some(h) = &custom {
            if !matches!(&text_font.font, bevy::text::FontSource::Handle(cur) if cur == h) {
                text_font.font = bevy::text::FontSource::Handle(h.clone());
            }
        }
    }
}

fn set_display(node: &mut Mut<Node>, show: bool) {
    let d = if show { Display::Flex } else { Display::None };
    if node.display != d {
        node.display = d;
    }
}

fn set_text(text: &mut Mut<Text>, s: &str) {
    if text.0 != s {
        text.0 = s.to_string();
    }
}

fn set_span(span: &mut Mut<TextSpan>, s: &str) {
    if span.0 != s {
        span.0 = s.to_string();
    }
}

fn set_color(c: &mut Mut<TextColor>, col: Color) {
    if c.0 != col {
        c.0 = col;
    }
}

fn set_bg(c: &mut Mut<BackgroundColor>, col: Color) {
    if c.0 != col {
        c.0 = col;
    }
}

type PartQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static UiPart,
        Option<&'static mut Node>,
        Option<&'static mut Text>,
        Option<&'static mut TextSpan>,
        Option<&'static mut TextColor>,
        Option<&'static mut BackgroundColor>,
        Option<&'static mut BorderColor>,
        Option<&'static mut TextFont>,
        Option<&'static mut UiTransform>,
        Option<&'static mut BackgroundGradient>,
    ),
>;

/// Copy runner state onto the UI entities. Only touches what changed.
pub fn update_dialogue_ui(
    time: Res<Time>,
    runner: Option<Res<DialogueRunner>>,
    mut anim: ResMut<UiAnim>,
    mut parts: PartQuery,
) {
    let Some(runner) = runner else {
        return;
    };
    let dt = time.delta_secs().clamp(0.0, 0.25);
    let t = time.elapsed_secs();

    if runner.is_card() {
        anim.card_alpha = (anim.card_alpha + dt / 0.35).min(1.0);
        anim.last_card = runner.card_lines.clone();
    } else {
        anim.card_alpha = (anim.card_alpha - dt / CARD_FADE_OUT_SECS).max(0.0);
        if anim.card_alpha <= 0.0 {
            anim.last_card.clear();
        }
    }
    let target_in = if runner.is_active() && !runner.is_card() {
        1.0
    } else {
        0.0
    };
    anim.box_in = if target_in > anim.box_in {
        (anim.box_in + dt / 0.18).min(1.0)
    } else {
        target_in
    };
    let m = build_model(&runner, &anim.last_card, anim.card_alpha);
    let settle = 1.0 - anim.box_in;
    // blink: on for 0.55 s, off for 0.25 s; bob a couple of pixels.
    let blink_on = (t % 0.8) < 0.55;
    let bob = (t * 4.0).sin() * 2.0;

    for (part, node, text, span, color, bg, border, font, xf, grad) in &mut parts {
        match *part {
            UiPart::BoxRoot => {
                if let Some(mut n) = node {
                    set_display(&mut n, m.box_visible);
                    let b = Val::Percent(5.0 - settle * 1.2);
                    if n.bottom != b {
                        n.bottom = b;
                    }
                }
            }
            UiPart::NamePlate => {
                if let Some(mut n) = node {
                    set_display(&mut n, m.box_visible && m.name.is_some());
                }
                if let Some(mut bg) = bg {
                    set_bg(&mut bg, rgb(m.name_color, 1.0));
                }
            }
            UiPart::NameText => {
                if let Some(mut tx) = text {
                    set_text(&mut tx, m.name.as_deref().unwrap_or(""));
                }
            }
            UiPart::MoodText => {
                if let Some(mut tx) = text {
                    let mood = m
                        .mood
                        .as_deref()
                        .map(|s| format!("~ {s}"))
                        .unwrap_or_default();
                    set_text(&mut tx, &mood);
                }
            }
            UiPart::Body => {
                if let Some(mut tx) = text {
                    set_text(&mut tx, &m.body);
                }
                if let Some(mut c) = color {
                    set_color(
                        &mut c,
                        if m.narration {
                            rgb(NARRATION, 1.0)
                        } else {
                            rgb(CREAM, 1.0)
                        },
                    );
                }
                if let Some(mut f) = font {
                    let style = if m.narration {
                        FontStyle::Italic
                    } else {
                        FontStyle::Normal
                    };
                    if f.style != style {
                        f.style = style;
                    }
                }
            }
            UiPart::BodyHidden => {
                if let Some(mut s) = span {
                    set_span(&mut s, &m.body_hidden);
                }
                if let Some(mut f) = font {
                    let style = if m.narration {
                        FontStyle::Italic
                    } else {
                        FontStyle::Normal
                    };
                    if f.style != style {
                        f.style = style;
                    }
                }
            }
            UiPart::Continue => {
                if let Some(mut n) = node {
                    set_display(
                        &mut n,
                        m.box_visible && m.show_continue && m.choices.is_empty(),
                    );
                }
                if let Some(mut b) = border {
                    let col = rgb(CREAM, if blink_on { 1.0 } else { 0.15 });
                    if b.top != col {
                        b.set_all(col);
                    }
                }
                if let Some(mut x) = xf {
                    let tr = Val2::px(0.0, bob);
                    if x.translation != tr {
                        x.translation = tr;
                    }
                }
            }
            UiPart::Choice(i) => {
                let row = m.choices.get(i as usize);
                if let Some(mut n) = node {
                    set_display(&mut n, m.box_visible && row.is_some());
                }
                if let (Some(mut tx), Some((s, _))) = (text, row) {
                    set_text(&mut tx, s);
                }
                if let (Some(mut c), Some((_, sel))) = (color, row) {
                    set_color(
                        &mut c,
                        if *sel {
                            rgb(0xfff4dc, 1.0)
                        } else {
                            rgb(CREAM, 0.55)
                        },
                    );
                }
            }
            UiPart::Bark => {
                if let Some(mut n) = node {
                    set_display(&mut n, m.bark.is_some());
                }
                let a = m.bark.as_ref().map_or(0.0, |b| b.alpha);
                if let Some(mut bg) = bg {
                    // Gingerbread bubble with an icing edge.
                    set_bg(&mut bg, rgb(0x784526, 0.94 * a));
                }
                if let Some(mut b) = border {
                    let col = rgb(0xfffaf2, 0.95 * a);
                    if b.top != col {
                        b.set_all(col);
                    }
                }
            }
            UiPart::BarkName => {
                if let Some(b) = &m.bark {
                    if let Some(mut tx) = text {
                        set_text(&mut tx, b.name.as_deref().unwrap_or(""));
                    }
                    if let Some(mut c) = color {
                        set_color(&mut c, rgb(b.color, b.alpha));
                    }
                }
            }
            UiPart::BarkText => {
                if let Some(b) = &m.bark {
                    if let Some(mut tx) = text {
                        set_text(&mut tx, &b.text);
                    }
                    if let Some(mut c) = color {
                        set_color(&mut c, rgb(CREAM, b.alpha));
                    }
                }
            }
            UiPart::BarkHidden => {
                if let (Some(b), Some(mut s)) = (&m.bark, span) {
                    set_span(&mut s, &b.hidden);
                }
            }
            UiPart::Card => {
                if let Some(mut n) = node {
                    set_display(&mut n, m.card_visible);
                }
                if let Some(mut bg) = bg {
                    set_bg(&mut bg, rgb(CARD_BLACK, m.card_alpha));
                }
                if let Some(mut g) = grad {
                    let v = vignette(m.card_alpha);
                    if *g != v {
                        *g = v;
                    }
                }
            }
            UiPart::CardTitle => {
                let (s, a) = m.title.clone().unwrap_or_default();
                if let Some(mut n) = node {
                    set_display(&mut n, m.title.is_some());
                }
                if let Some(mut tx) = text {
                    set_text(&mut tx, &s);
                }
                if let Some(mut c) = color {
                    set_color(&mut c, rgb(CREAM, a));
                }
            }
            UiPart::CardRule => {
                let a = m.title.as_ref().map_or(0.0, |(_, a)| *a);
                if let Some(mut n) = node {
                    set_display(&mut n, m.title.is_some());
                }
                if let Some(mut bg) = bg {
                    set_bg(&mut bg, rgb(CREAM, 0.6 * a));
                }
            }
            UiPart::CardLine(i) => {
                let row = m.card_lines.get(i as usize);
                if let Some(mut n) = node {
                    set_display(&mut n, row.is_some());
                }
                if let (Some(mut tx), Some((s, _))) = (text, row) {
                    set_text(&mut tx, s);
                }
                if let (Some(mut c), Some((_, a))) = (color, row) {
                    set_color(&mut c, rgb(0xe8dcc6, *a));
                }
            }
            UiPart::BoxShadow | UiPart::BoxPanel => {}
        }
    }
}

/// If the world has a window but no camera at all, add a Camera2d so cards and
/// dialogue are still visible; remove it as soon as the game adds its own.
fn ensure_ui_camera(
    mut commands: Commands,
    mut frames: Local<u32>,
    windows: Query<(), With<bevy::window::Window>>,
    cameras: Query<Entity, (With<Camera>, Without<FallbackUiCamera>)>,
    ours: Query<Entity, With<FallbackUiCamera>>,
) {
    *frames = frames.saturating_add(1);
    let others = !cameras.is_empty();
    if others {
        for e in &ours {
            commands.entity(e).despawn();
        }
        return;
    }
    if *frames >= CAMERA_GRACE_FRAMES && ours.is_empty() && !windows.is_empty() {
        info!("dialogue ui: no camera found, adding a 2D camera for the UI");
        commands.spawn((Camera2d, FallbackUiCamera));
    }
}

pub struct DialogueUiPlugin;

impl Plugin for DialogueUiPlugin {
    fn build(&self, app: &mut App) {
        ensure_common(app);
        app.init_resource::<UiAnim>()
            .init_resource::<DialogueFont>()
            .add_systems(Startup, (spawn_dialogue_ui, spawn_chapter_badge))
            .add_systems(
                Update,
                (update_dialogue_ui, update_chapter_badge, ensure_ui_camera)
                    .in_set(NarrativeSet::Ui),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogue::{DialoguePlugin, PlayBark, StartScene};
    use crate::story::StoryBook;
    use shared_core::GameMode;
    use std::time::Duration;

    fn app(src: &str, mode: GameMode) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .insert_resource(mode)
            .insert_resource(StoryBook::parse(src).unwrap())
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(20),
            ))
            .add_plugins((DialoguePlugin, DialogueUiPlugin));
        app
    }

    fn text_of(app: &mut App, part: UiPart) -> String {
        let mut q = app.world_mut().query::<(&UiPart, &Text)>();
        q.iter(app.world())
            .find(|(p, _)| **p == part)
            .map(|(_, t)| t.0.clone())
            .unwrap_or_else(|| panic!("no {part:?}"))
    }

    fn span_of(app: &mut App, part: UiPart) -> String {
        let mut q = app.world_mut().query::<(&UiPart, &TextSpan)>();
        q.iter(app.world())
            .find(|(p, _)| **p == part)
            .map(|(_, t)| t.0.clone())
            .unwrap()
    }

    fn shown(app: &mut App, part: UiPart) -> bool {
        let mut q = app.world_mut().query::<(&UiPart, &Node)>();
        q.iter(app.world())
            .find(|(p, _)| **p == part)
            .map(|(_, n)| n.display != Display::None)
            .unwrap()
    }

    #[test]
    fn headless_ui_types_partial_text() {
        let line = "Pip [tired]: We can sit for a minute. Nobody's counting.";
        let mut app = app(&format!("== s\n{line}\n"), GameMode::Full);
        app.update();
        assert!(!shown(&mut app, UiPart::BoxRoot));
        app.world_mut().write_message(StartScene("s".into()));
        for _ in 0..10 {
            app.update();
        }
        let body = text_of(&mut app, UiPart::Body);
        let hidden = span_of(&mut app, UiPart::BodyHidden);
        let full = "We can sit for a minute. Nobody's counting.";
        assert!(
            !body.is_empty() && body.len() < full.len(),
            "partial: {body:?}"
        );
        assert!(full.starts_with(&body));
        assert_eq!(
            format!("{body}{hidden}"),
            full,
            "hidden remainder keeps wrapping stable"
        );
        assert!(shown(&mut app, UiPart::BoxRoot));
        assert!(shown(&mut app, UiPart::NamePlate));
        assert_eq!(text_of(&mut app, UiPart::NameText), "Pip");
        assert_eq!(text_of(&mut app, UiPart::MoodText), "~ tired");
        assert!(!shown(&mut app, UiPart::Continue));
        for _ in 0..200 {
            app.update();
        }
        assert_eq!(text_of(&mut app, UiPart::Body), full);
        assert!(shown(&mut app, UiPart::Continue), "line done chevron");
        assert!(!shown(&mut app, UiPart::Card));
    }

    #[test]
    fn headless_ui_choices_and_narration() {
        let mut app = app(
            "== s\n* The lights hum.\n> Stay -> s\n> Leave -> s\n",
            GameMode::Full,
        );
        app.update();
        app.world_mut().write_message(StartScene("s".into()));
        app.update();
        assert!(
            !shown(&mut app, UiPart::NamePlate),
            "narration has no name plate"
        );
        {
            let mut q = app.world_mut().query::<(&UiPart, &TextFont, &TextColor)>();
            let (_, f, c) = q
                .iter(app.world())
                .find(|(p, _, _)| **p == UiPart::Body)
                .unwrap();
            assert_eq!(f.style, FontStyle::Italic);
            assert_eq!(c.0, rgb(NARRATION, 1.0));
        }
        // skip to choices
        let mut r = app.world_mut().resource_mut::<DialogueRunner>();
        r.typewriter.finish();
        let b = StoryBook::parse("== s\n* The lights hum.\n> Stay -> s\n> Leave -> s\n").unwrap();
        let mut out = Vec::new();
        r.tick(
            &b,
            0.01,
            crate::dialogue::DialogueInput {
                confirm: true,
                ..default()
            },
            false,
            &mut out,
        );
        r.tick(
            &b,
            0.01,
            crate::dialogue::DialogueInput {
                confirm: true,
                ..default()
            },
            false,
            &mut out,
        );
        app.update();
        assert_eq!(text_of(&mut app, UiPart::Choice(0)), "> Stay");
        assert_eq!(text_of(&mut app, UiPart::Choice(1)), "  Leave");
        assert!(shown(&mut app, UiPart::Choice(1)));
        assert!(!shown(&mut app, UiPart::Choice(2)));
    }

    #[test]
    fn headless_card_and_bark() {
        let mut app = app(
            "== t\n@card\n@auto 0.5\n* {PROJECT_NAME}\n* This is only a tiny slice.\n~~ p\nRalsei [happy]: Wheee!\n",
            GameMode::Demo,
        );
        app.update();
        app.world_mut().write_message(StartScene("t".into()));
        for _ in 0..30 {
            app.update();
        }
        assert!(shown(&mut app, UiPart::Card));
        assert!(!shown(&mut app, UiPart::BoxRoot), "cards replace the box");
        assert_eq!(text_of(&mut app, UiPart::CardTitle), PROJECT_NAME);
        for _ in 0..80 {
            app.update();
        }
        assert_eq!(
            text_of(&mut app, UiPart::CardLine(0)),
            "This is only a tiny slice."
        );
        // let it end and fade out
        for _ in 0..200 {
            app.update();
        }
        assert!(!app.world().resource::<DialogueRunner>().is_active());
        assert!(!shown(&mut app, UiPart::Card), "faded out");

        app.world_mut().write_message(PlayBark("p".into()));
        for _ in 0..40 {
            app.update();
        }
        assert!(shown(&mut app, UiPart::Bark));
        assert_eq!(text_of(&mut app, UiPart::BarkText), "Wheee!");
        assert_eq!(
            text_of(&mut app, UiPart::BarkName),
            shared_core::config::COMPANION_NAME
        );
        for _ in 0..200 {
            app.update();
        }
        assert!(!shown(&mut app, UiPart::Bark));
    }

    fn badge(app: &mut App) -> Option<String> {
        let mut q = app
            .world_mut()
            .query_filtered::<(&Node, &Text), With<ChapterBadge>>();
        let (n, t) = q.single(app.world()).expect("one badge");
        (n.display != Display::None).then(|| t.0.clone())
    }

    #[test]
    fn chapter_badge_only_with_the_box_in_full_mode() {
        let mut app = app(
            "== s
Kid: hello there.
",
            GameMode::Full,
        );
        app.init_resource::<StoryProgress>();
        app.update();
        assert_eq!(badge(&mut app), None);
        app.world_mut().write_message(StartScene("s".into()));
        app.update();
        assert_eq!(
            badge(&mut app),
            None,
            "inactive progress (demo or not started): hidden"
        );
        app.world_mut().resource_mut::<StoryProgress>().active = true;
        app.update();
        // Without a dialogue font file the dot becomes a dash.
        let sep = if app.world().resource::<DialogueFont>().0.is_some() {
            "\u{b7}"
        } else {
            "-"
        };
        assert_eq!(
            badge(&mut app),
            Some(format!("Chapter 1 {sep} Gumdrop Flats"))
        );
        app.world_mut().resource_mut::<StoryProgress>().scene_done = true;
        app.update();
        let b = badge(&mut app).unwrap();
        assert!(b.contains("next: fly 0 / 60 s"), "{b}");
        // Box gone (page closed / scene over): hidden again.
        *app.world_mut().resource_mut::<DialogueRunner>() = DialogueRunner::default();
        app.update();
        assert_eq!(badge(&mut app), None);
    }

    #[test]
    fn model_is_empty_when_idle() {
        let r = DialogueRunner::default();
        let m = build_model(&r, &[], 0.0);
        assert!(!m.box_visible && !m.card_visible && m.bark.is_none());
    }

    #[test]
    fn speaker_colors_distinct() {
        let kid = |n: &str| speaker_color(n, Some(VoiceId::SourKid));
        assert_eq!(speaker_color("Ralsei", Some(VoiceId::Companion)), 0x7fd1a3);
        let set: std::collections::HashSet<u32> = ["Pip", "Fizz", "Lemmy", "Kid"]
            .iter()
            .map(|n| kid(n))
            .collect();
        assert_eq!(set.len(), 4);
    }

    #[test]
    fn rgb_parses_hex() {
        let c = rgb(0x1b1420, 0.92).to_srgba();
        assert!((c.red - 27.0 / 255.0).abs() < 1e-4);
        assert!((c.green - 20.0 / 255.0).abs() < 1e-4);
        assert!((c.blue - 32.0 / 255.0).abs() < 1e-4);
        assert!((c.alpha - 0.92).abs() < 1e-4);
    }

    #[test]
    fn no_camera_spawned_headless() {
        let mut app = app("== s\n* x\n", GameMode::Full);
        for _ in 0..60 {
            app.update();
        }
        let mut q = app.world_mut().query::<&FallbackUiCamera>();
        assert_eq!(q.iter(app.world()).count(), 0, "no window -> no camera");
    }
}
