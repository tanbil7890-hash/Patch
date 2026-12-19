//! Live-pitch slides drawn over the running game (`--present`).
//!
//! The deck (`assets/presentation/slides.txt`) plays its intro slides on top
//! of the demo's title shot, the last slide has a framed live window cut
//! through the paper, and the next key opens that window to full screen as
//! the demo's flight reveal starts. When the tour ends the paper closes back
//! over the game and the outro slides play.
//!
//! Without `--present` the plugin adds nothing at all.
//!
//! Keys on slides: next = Right, Down, Space, Enter, PageDown, N;
//! back = Left, Up, PageUp, Backspace, P. During the demo: H pauses the tour,
//! PageDown (clicker) skips a moment, End flies out early; the demo
//! Right/N skip a scene, R replays the tour. Home restarts from a slide.

pub mod deck;
pub mod flow;

use bevy::audio::{AudioSink, AudioSinkPlayback};
use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight, LineHeight};
use bevy::ui::UiSystems;
use bevy::window::PrimaryWindow;
use shared_core::{DemoClock, DemoMoment, GameMode, Presenting};

use deck::{Deck, Layout, Slide};
use flow::{Hole, Input, Phase, State};

// Use the menu inks here so the paper opens into the same evening sky.
const RASPBERRY: Color = Color::srgb_u8(0x35, 0x27, 0x47);
const LICORICE: Color = Color::srgb_u8(0x15, 0x15, 0x2a);
const CREAM: Color = Color::srgb_u8(0xff, 0xf2, 0xdc);
const BUTTER: Color = Color::srgb_u8(0xe6, 0xc4, 0x87);

/// Above every other UI layer in the game (the highest elsewhere is 520).
const Z_PAPER: i32 = 10_000;
const Z_TEXT: i32 = 10_010;
const Z_TAG: i32 = 10_020;

const FRAME_PX: f32 = 3.0;
const SHADOW_PX: f32 = 7.0;
const DEFAULT_WINDOW: Vec2 = Vec2::new(1440.0, 810.0);
const LEFT_MARGIN_VW: f32 = 8.0;

pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        let presenting = match app.world().get_resource::<Presenting>().copied() {
            Some(p) if p.active => p,
            _ => Presenting::from_args(),
        };
        if !presenting.active {
            return;
        }
        app.insert_resource(Presenting {
            active: true,
            slides_on_screen: true,
        })
        .insert_resource(GameMode::Demo)
        .insert_resource(Show::new(Deck::builtin()))
        .add_systems(Startup, setup)
        .add_systems(
            PostUpdate,
            (
                drive_show,
                pause_playback,
                fallback_fonts,
                sync_paper,
                sync_layers,
                sync_tag,
            )
                .chain()
                .before(UiSystems::Prepare),
        );
    }
}

/// The running show. Public so tests (and curious crates) can read it.
#[derive(Resource, Debug, Clone)]
pub struct Show {
    pub deck: Deck,
    pub state: State,
    /// The phase whose entry effects were last applied.
    applied: Option<Phase>,
    loops_at_start: u32,
    /// Seconds of title-shot hover while slides are up (see `flow::hover_time`).
    hover: f32,
}

impl Show {
    pub fn new(deck: Deck) -> Self {
        Self {
            deck,
            state: State::new(),
            applied: None,
            loops_at_start: 0,
            hover: 0.0,
        }
    }

    fn ground(&self, slide: usize) -> Color {
        match self.deck.slides.get(slide) {
            Some(s) if s.layout.is_raspberry() => RASPBERRY,
            _ => LICORICE,
        }
    }

    fn layout(&self, slide: usize) -> Option<Layout> {
        self.deck.slides.get(slide).map(|s| s.layout)
    }

    fn hole_of(&self, slide: Option<usize>, window: Vec2) -> Option<Hole> {
        slide
            .and_then(|i| self.layout(i))
            .and_then(|l| flow::slide_hole(l, window))
    }

    /// Where the live view is and what colour the paper is, this frame.
    fn paper(&self, window: Vec2) -> (Hole, Color) {
        let s = &self.state;
        let last_intro = self.deck.intro_len.saturating_sub(1);
        match s.phase {
            Phase::Intro | Phase::Outro => {
                let k = s.fade_k();
                let to = self.hole_of(Some(s.slide), window);
                let hole = match s.from_slide {
                    Some(from) => {
                        flow::blend_holes(self.hole_of(Some(from), window), to, k, window)
                    }
                    None => flow::blend_holes(None, to, 1.0, window),
                };
                let ground = match s.from_slide {
                    Some(from) => self.ground(from).mix(&self.ground(s.slide), k),
                    None => self.ground(s.slide),
                };
                (hole, ground)
            }
            Phase::FlyIn | Phase::Demo => {
                let start = self
                    .hole_of(Some(last_intro), window)
                    .unwrap_or(Hole::none_at(window * 0.5));
                (
                    flow::flight_hole(s.phase, s.t, window, start),
                    self.ground(last_intro),
                )
            }
            Phase::FlyOut => (
                flow::flight_hole(Phase::FlyOut, s.t, window, Hole::none_at(window * 0.5)),
                self.ground(self.deck.outro_start()),
            ),
        }
    }
}

/// Opacity and offset (px) of a slide's text this frame; None = not shown.
pub fn layer_look(s: &State, slide: usize, window: Vec2) -> Option<(f32, Vec2)> {
    match s.phase {
        Phase::Intro | Phase::Outro => {
            let k = s.fade_k();
            if slide == s.slide {
                Some((k, Vec2::new(0.0, 12.0 * (1.0 - k))))
            } else if s.from_slide == Some(slide) && k < 1.0 {
                Some((1.0 - k, Vec2::ZERO))
            } else {
                None
            }
        }
        Phase::FlyIn if slide == s.slide => {
            let a = 1.0 - flow::smoothstep(s.t / (flow::FLY_IN * 0.45));
            let dx = -window.x * 0.1 * flow::smootherstep(s.t / flow::FLY_IN);
            (a > 0.0).then_some((a, Vec2::new(dx, 0.0)))
        }
        _ => None,
    }
}

#[derive(Resource, Clone, Default)]
struct Fonts {
    display: Handle<Font>,
    copy: Handle<Font>,
    settled: bool,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum FontRole {
    Display,
    Copy,
}

#[derive(Component)]
struct PaperRoot;

#[derive(Component, Clone, Copy)]
enum PaperPart {
    Top,
    Bottom,
    Left,
    Right,
    Shadow,
    Frame,
}

#[derive(Component)]
struct SlideLayer(usize);

/// A coloured piece of a slide layer that fades with it.
#[derive(Component, Clone, Copy)]
enum Tint {
    Text { slide: usize, base: Color },
    Rule { slide: usize, base: Color },
    Fill { slide: usize, base: Color },
}

/// The window slide's caption sits under the live window.
#[derive(Component)]
struct UnderHole;

#[derive(Component)]
struct PausedTag;

fn window_size(windows: &Query<&Window, With<PrimaryWindow>>) -> Vec2 {
    windows
        .iter()
        .next()
        .map(|w| Vec2::new(w.width(), w.height()))
        .filter(|v| v.x >= 1.0 && v.y >= 1.0)
        .unwrap_or(DEFAULT_WINDOW)
}

fn setup(mut commands: Commands, assets: Option<Res<AssetServer>>) {
    let fonts = match assets {
        Some(server) => Fonts {
            display: server.load("fonts/Nunito.ttf"),
            copy: server.load("fonts/Nunito.ttf"),
            settled: false,
        },
        None => Fonts {
            settled: true,
            ..default()
        },
    };
    commands
        .spawn((
            PaperRoot,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            UiTransform::IDENTITY,
            GlobalZIndex(Z_PAPER),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            for part in [
                PaperPart::Top,
                PaperPart::Bottom,
                PaperPart::Left,
                PaperPart::Right,
            ] {
                p.spawn((
                    part,
                    Node {
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    BackgroundColor(RASPBERRY),
                    Pickable::IGNORE,
                ));
            }
            p.spawn((
                PaperPart::Shadow,
                Node {
                    position_type: PositionType::Absolute,
                    border: UiRect {
                        left: px(0.0),
                        top: px(0.0),
                        right: px(SHADOW_PX),
                        bottom: px(SHADOW_PX),
                    },
                    ..default()
                },
                BorderColor::all(Color::NONE),
                Pickable::IGNORE,
            ));
            p.spawn((
                PaperPart::Frame,
                Node {
                    position_type: PositionType::Absolute,
                    border: UiRect::all(px(FRAME_PX)),
                    ..default()
                },
                BorderColor::all(CREAM),
                Pickable::IGNORE,
            ));
        });
    commands
        .spawn((
            PausedTag,
            Node {
                position_type: PositionType::Absolute,
                top: vh(3.0),
                right: vw(3.0),
                padding: UiRect::axes(vh(1.2), vh(0.5)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(LICORICE.with_alpha(0.85)),
            GlobalZIndex(Z_TAG),
            Pickable::IGNORE,
        ))
        .with_child((
            Text::new("Paused    ·    H to resume"),
            TextFont::from_font_size(FontSize::Vh(2.35))
                .with_font(fonts.copy.clone())
                .with_font_weight(FontWeight(700)),
            TextColor(CREAM),
            FontRole::Copy,
            Pickable::IGNORE,
        ));
    commands.insert_resource(fonts);
}

/// Keys, the show's state machine, and the demo resources it steers.
fn drive_show(
    time: Res<Time>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut show: ResMut<Show>,
    mut presenting: ResMut<Presenting>,
    moment: Option<ResMut<DemoMoment>>,
    clock: Option<ResMut<DemoClock>>,
) {
    let dt = time.delta_secs();
    let action = keys.as_deref().and_then(|k| {
        flow::KEYS
            .iter()
            .copied()
            .find(|c| k.just_pressed(*c))
            .and_then(flow::action_for)
    });
    let (mut moment, mut clock) = match (moment, clock) {
        (Some(m), Some(c)) => (Some(m), Some(c)),
        _ => (None, None),
    };
    let tour_done = show.state.phase == Phase::Demo
        && match (moment.as_deref(), clock.as_deref()) {
            (Some(m), Some(c)) => flow::tour_finished(*m, c, show.loops_at_start),
            _ => false,
        };
    let before = show.state;
    let out = flow::step(
        before,
        show.deck.intro_len,
        show.deck.len(),
        Input { action, tour_done },
        dt,
    );
    show.state = out.state;
    let phase = out.state.phase;

    // One-off effects on entering a phase.
    if show.applied != Some(phase) {
        show.applied = Some(phase);
        info!("presentation: {phase:?}");
        match phase {
            Phase::FlyIn => {
                if let (Some(m), Some(c)) = (moment.as_deref_mut(), clock.as_deref_mut()) {
                    *m = DemoMoment::FlightReveal;
                    c.in_moment = 0.0;
                    c.hold = false;
                    show.loops_at_start = c.loops;
                }
            }
            // Start the title shot settled (not mid-arrival) so the cut from the end card is soft.
            Phase::FlyOut => show.hover = 3.0,
            _ => {}
        }
    }

    if presenting.slides_on_screen != phase.slides_on_screen() {
        presenting.slides_on_screen = phase.slides_on_screen();
    }

    let (Some(mut m), Some(mut c)) = (moment, clock) else {
        return;
    };
    match phase {
        Phase::Intro | Phase::FlyOut | Phase::Outro => {
            // Keep the calm title shot behind the paper, never its exit.
            show.hover += dt;
            if *m != DemoMoment::TitleCard {
                *m = DemoMoment::TitleCard;
            }
            c.hold = true;
            c.in_moment = flow::hover_time(show.hover);
        }
        Phase::Demo => {
            let pressed = |key| keys.as_deref().is_some_and(|k| k.just_pressed(key));
            if before.phase == Phase::Demo && pressed(KeyCode::KeyR) {
                *m = DemoMoment::TitleCard;
                c.in_moment = 0.0;
                c.hold = false;
                show.state.paused = false;
            } else if before.phase == Phase::Demo
                && (out.skip_moment || pressed(KeyCode::ArrowRight) || pressed(KeyCode::KeyN))
            {
                if *m == DemoMoment::EndCard {
                    c.in_moment = c.in_moment.max(DemoMoment::EndCard.duration_secs());
                } else {
                    let next = m.next();
                    *m = next;
                    c.in_moment = 0.0;
                    c.hold = false;
                }
            }
        }
        Phase::FlyIn => {}
    }
}

/// If a font failed to load, switch to Bevy's built-in one instead of
/// showing nothing.
fn fallback_fonts(
    assets: Option<Res<AssetServer>>,
    mut fonts: ResMut<Fonts>,
    mut texts: Query<(&FontRole, &mut TextFont)>,
) {
    if fonts.settled {
        return;
    }
    let Some(server) = assets else {
        fonts.settled = true;
        return;
    };
    let mut done = true;
    for role in [FontRole::Display, FontRole::Copy] {
        let handle = match role {
            FontRole::Display => fonts.display.clone(),
            FontRole::Copy => fonts.copy.clone(),
        };
        let state = server.load_state(&handle);
        if state.is_failed() {
            warn!("presentation: a slide font failed to load; using the default font");
            match role {
                FontRole::Display => fonts.display = Handle::default(),
                FontRole::Copy => fonts.copy = Handle::default(),
            }
            for (r, mut font) in &mut texts {
                if *r == role {
                    font.font = Handle::<Font>::default().into();
                }
            }
        } else if !state.is_loaded() {
            done = false;
        }
    }
    fonts.settled = done;
}

#[allow(clippy::type_complexity)]
fn sync_paper(
    show: Res<Show>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut root: Query<(&mut Node, &mut UiTransform), (With<PaperRoot>, Without<PaperPart>)>,
    mut parts: Query<
        (
            &PaperPart,
            &mut Node,
            Option<&mut BackgroundColor>,
            &mut BorderColor,
            &mut Visibility,
        ),
        Without<PaperRoot>,
    >,
) {
    let win = window_size(&windows);
    let Ok((mut node, mut transform)) = root.single_mut() else {
        return;
    };
    if show.state.phase == Phase::Demo {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    }
    let (hole, ground) = show.paper(win);
    // One huge sheet centred on the hole, so tilting it tilts the hole and
    // the paper together with no gaps at the corners.
    let size = 4.0 * win.x.max(win.y);
    let c = size * 0.5;
    let center = hole.rect.center();
    let (hw, hh) = (hole.rect.width() * 0.5, hole.rect.height() * 0.5);
    node.display = Display::Flex;
    node.left = px(center.x - c);
    node.top = px(center.y - c);
    node.width = px(size);
    node.height = px(size);
    transform.rotation = Rot2::degrees(hole.tilt_deg);

    let open = !hole.is_closed();
    let shadow = ground
        .mix(&Color::BLACK, 0.45)
        .with_alpha(hole.frame_alpha * 0.8);
    let frame = CREAM.with_alpha(hole.frame_alpha);
    // Side strips overlap the top and bottom ones by a pixel so no seam shows.
    let o = 1.0;
    for (part, mut n, bg, mut border, mut vis) in &mut parts {
        let (l, t, w, h) = match part {
            PaperPart::Top => (0.0, 0.0, size, c - hh),
            PaperPart::Bottom => (0.0, c + hh, size, c - hh),
            PaperPart::Left => (0.0, c - hh - o, c - hw, 2.0 * (hh + o)),
            PaperPart::Right => (c + hw, c - hh - o, c - hw, 2.0 * (hh + o)),
            PaperPart::Frame => (
                c - hw - FRAME_PX,
                c - hh - FRAME_PX,
                2.0 * (hw + FRAME_PX),
                2.0 * (hh + FRAME_PX),
            ),
            PaperPart::Shadow => (
                c - hw - FRAME_PX + SHADOW_PX,
                c - hh - FRAME_PX + SHADOW_PX,
                2.0 * (hw + FRAME_PX),
                2.0 * (hh + FRAME_PX),
            ),
        };
        n.left = px(l);
        n.top = px(t);
        n.width = px(w.max(0.0));
        n.height = px(h.max(0.0));
        if let Some(mut bg) = bg {
            let fill = match part {
                PaperPart::Shadow | PaperPart::Frame => Color::NONE,
                _ => ground,
            };
            if bg.0 != fill {
                bg.0 = fill;
            }
        }
        let show_frame = open && hole.frame_alpha > 0.01;
        match part {
            PaperPart::Frame => {
                *border = BorderColor::all(frame);
                *vis = if show_frame {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            PaperPart::Shadow => {
                *border = BorderColor::all(shadow);
                *vis = if show_frame {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            _ => {}
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_layers(
    mut commands: Commands,
    show: Res<Show>,
    fonts: Res<Fonts>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut layers: Query<(Entity, &SlideLayer, &mut UiTransform)>,
    mut tints: Query<(
        &Tint,
        Option<&mut TextColor>,
        Option<&mut BorderColor>,
        Option<&mut BackgroundColor>,
    )>,
    mut captions: Query<&mut Node, With<UnderHole>>,
) {
    let win = window_size(&windows);
    let s = &show.state;
    let mut present = Vec::new();
    for (entity, layer, mut transform) in &mut layers {
        match layer_look(s, layer.0, win) {
            Some((_, offset)) => {
                transform.translation = Val2::px(offset.x, offset.y);
                present.push(layer.0);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for slide in [Some(s.slide), s.from_slide].into_iter().flatten() {
        if !present.contains(&slide) && layer_look(s, slide, win).is_some() {
            if let Some(content) = show.deck.slides.get(slide) {
                spawn_layer(&mut commands, &fonts, content, slide);
            }
        }
    }
    for (tint, text, border, fill) in &mut tints {
        let (slide, base) = match *tint {
            Tint::Text { slide, base }
            | Tint::Rule { slide, base }
            | Tint::Fill { slide, base } => (slide, base),
        };
        let a = layer_look(s, slide, win).map_or(0.0, |(a, _)| a);
        let color = base.with_alpha(base.alpha() * a);
        match (*tint, text, border, fill) {
            (Tint::Fill { .. }, _, _, Some(mut f)) => f.0 = color,
            (Tint::Text { .. }, Some(mut t), _, _) => t.0 = color,
            (Tint::Rule { .. }, _, Some(mut b), _) => *b = BorderColor::all(color),
            _ => {}
        }
    }
    let r = flow::window_slide_rect(win);
    for mut node in &mut captions {
        node.left = px(r.min.x);
        node.top = px(r.max.y + win.y * 0.03);
        node.width = px(r.width());
    }
}

// H owns the virtual clock. The story owns DemoClock.hold independently,
// so resuming a pitch never releases an unfinished line of dialogue.
fn pause_playback(
    show: Res<Show>,
    mut time: ResMut<Time<Virtual>>,
    sinks: Query<(Entity, &AudioSink)>,
    mut paused_here: Local<bool>,
    mut voices: Local<Vec<Entity>>,
) {
    if show.state.paused {
        if !time.is_paused() {
            time.pause();
            *paused_here = true;
        }
        for (entity, sink) in &sinks {
            if !sink.is_paused() {
                sink.pause();
                voices.push(entity);
            }
        }
    } else {
        if *paused_here {
            time.unpause();
            *paused_here = false;
        }
        for id in voices.drain(..) {
            if let Ok((_, sink)) = sinks.get(id) {
                sink.play();
            }
        }
    }
}

fn sync_tag(show: Res<Show>, mut tag: Query<&mut Node, With<PausedTag>>) {
    let want = if show.state.phase == Phase::Demo && show.state.paused {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut tag {
        if node.display != want {
            node.display = want;
        }
    }
}

// ---------------------------------------------------------------- slide text

struct Builder<'a> {
    fonts: &'a Fonts,
    slide: usize,
}

impl Builder<'_> {
    fn text(&self, s: &str, display: bool, size_vh: f32, color: Color) -> impl Bundle {
        let (font, role, line) = if display {
            (self.fonts.display.clone(), FontRole::Display, 1.12)
        } else {
            (self.fonts.copy.clone(), FontRole::Copy, 1.30)
        };
        (
            Text::new(s.to_string()),
            TextFont::from_font_size(FontSize::Vh(size_vh))
                .with_font(font)
                .with_font_weight(FontWeight(if display { 800 } else { 600 })),
            LineHeight::RelativeToFont(line),
            TextColor(color.with_alpha(0.0)),
            Tint::Text {
                slide: self.slide,
                base: color,
            },
            role,
            Pickable::IGNORE,
        )
    }
}

fn column(left_vw: f32, top_vh: Option<f32>, bottom_vh: Option<f32>, width_vw: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: vw(left_vw),
        top: top_vh.map_or(Val::Auto, vh),
        bottom: bottom_vh.map_or(Val::Auto, vh),
        width: vw(width_vw),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::FlexStart,
        ..default()
    }
}

// A cut-paper moon and a trail of stars, kept out of the live cutouts.
fn night_sky(p: &mut ChildSpawnerCommands, slide: usize, cover: bool) {
    let anchor = if cover { (76., 31.) } else { (86., 71.) };
    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: vw(anchor.0),
        top: vh(anchor.1),
        ..default()
    })
    .with_children(|sky| {
        let mut piece = |x: f32, y: f32, w: f32, h: f32, base: Color| {
            sky.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: vmin(x - w * 0.5),
                    top: vmin(y - h * 0.5),
                    width: vmin(w),
                    height: vmin(h),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::NONE),
                Tint::Fill { slide, base },
                Pickable::IGNORE,
            ));
        };
        if cover {
            for i in 0..7 {
                let size = 25. + 3. * i as f32;
                piece(0., 0., size, size, BUTTER.with_alpha(0.014));
            }
            piece(0., 0., 22., 22., CREAM);
            piece(4.1, -3.4, 21.7, 21.7, RASPBERRY);
        }
        let scale = if cover { 1. } else { 0.48 };
        for (x, y, r) in [
            (-47., 11., 0.57),
            (-42., 6., 1.13),
            (-35., 8., 0.42),
            (-28., 2., 0.84),
            (-22., 3., 0.36),
            (-19., -3., 1.22),
            (-13., -12., 0.61),
            (5., -1., 0.72),
            (13., -11., 1.22),
            (17., -6., 0.44),
            (21., -4., 0.88),
            (12., 7., 0.62),
        ] {
            let (x, y, r) = (x * scale, y * scale, r * scale);
            piece(x, y, r * 0.23, r * 2.2, BUTTER);
            piece(x, y, r * 1.65, r * 0.23, BUTTER);
            piece(x, y, r * 0.42, r * 0.42, CREAM);
        }
    });
}

fn spawn_layer(commands: &mut Commands, fonts: &Fonts, slide: &Slide, index: usize) {
    let b = Builder {
        fonts,
        slide: index,
    };
    let soft = CREAM.with_alpha(0.88);
    let quiet = CREAM.with_alpha(0.86);
    commands
        .spawn((
            SlideLayer(index),
            Node {
                position_type: PositionType::Absolute,
                left: px(0.0),
                top: px(0.0),
                width: percent(100.0),
                height: percent(100.0),
                ..default()
            },
            UiTransform::from_translation(Val2::px(0.0, 12.0)),
            GlobalZIndex(Z_TEXT),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            if matches!(slide.layout, Layout::Title | Layout::Statement) {
                night_sky(p, index, slide.layout == Layout::Title);
            }
            let gap = |vh_: f32| Node {
                margin: UiRect::top(vh(vh_)),
                ..default()
            };
            match slide.layout {
                Layout::Title => {
                    p.spawn(column(LEFT_MARGIN_VW, None, Some(21.0), 80.0))
                        .with_children(|c| {
                            c.spawn(b.text(&slide.title, true, 11.0, CREAM));
                            if !slide.sub.is_empty() {
                                c.spawn((
                                    b.text(&slide.sub, false, 3.1, soft),
                                    Node {
                                        max_width: vw(58.0),
                                        ..gap(2.6)
                                    },
                                ));
                            }
                            for line in &slide.lines {
                                c.spawn((b.text(line, false, 2.2, soft), gap(0.8)));
                            }
                        });
                }
                Layout::Statement => {
                    p.spawn(column(LEFT_MARGIN_VW, Some(21.0), None, 77.5))
                        .with_children(|c| {
                            c.spawn(b.text(&slide.title, true, 6.5, CREAM));
                            if !slide.sub.is_empty() {
                                c.spawn((
                                    b.text(&slide.sub, false, 3.3, soft),
                                    Node {
                                        max_width: vw(57.0),
                                        ..gap(4.6)
                                    },
                                ));
                            }
                            for line in &slide.lines {
                                c.spawn((
                                    b.text(line, false, 3.3, soft),
                                    Node {
                                        max_width: vw(57.0),
                                        ..gap(1.2)
                                    },
                                ));
                            }
                        });
                }
                Layout::Number => {
                    p.spawn(column(LEFT_MARGIN_VW, Some(13.0), None, 84.0))
                        .with_children(|c| {
                            c.spawn(b.text(&slide.title, true, 24.0, BUTTER));
                            for line in std::iter::once(&slide.sub)
                                .chain(slide.lines.iter())
                                .filter(|l| !l.is_empty())
                            {
                                c.spawn((
                                    b.text(line, false, 3.2, CREAM),
                                    Node {
                                        max_width: vw(46.0),
                                        margin: UiRect::new(vw(0.5), px(0.0), vh(1.6), px(0.0)),
                                        ..default()
                                    },
                                ));
                            }
                        });
                }
                Layout::Pair => {
                    p.spawn(column(LEFT_MARGIN_VW, Some(15.0), None, 70.0))
                        .with_child(b.text(&slide.title, true, 6.5, CREAM));
                    let cols: Vec<&String> = slide
                        .lines
                        .iter()
                        .chain(std::iter::once(&slide.sub))
                        .filter(|l| !l.is_empty())
                        .collect();
                    let n = cols.len().max(1) as f32;
                    let gap_vw = 6.0;
                    let col_w = (78.0 - gap_vw * (n - 1.0)) / n;
                    p.spawn(Node {
                        position_type: PositionType::Absolute,
                        left: vw(LEFT_MARGIN_VW),
                        top: vh(44.0),
                        width: vw(78.0),
                        column_gap: vw(gap_vw),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::FlexStart,
                        ..default()
                    })
                    .with_children(|row| {
                        for line in cols {
                            row.spawn((
                                Node {
                                    width: vw(col_w),
                                    border: UiRect::top(px(2.0)),
                                    padding: UiRect::top(vh(2.4)),
                                    flex_direction: FlexDirection::Column,
                                    ..default()
                                },
                                BorderColor::all(BUTTER.with_alpha(0.0)),
                                Tint::Rule {
                                    slide: index,
                                    base: BUTTER,
                                },
                            ))
                            .with_child(b.text(line, false, 3.2, CREAM));
                        }
                    });
                }
                Layout::Window => {
                    p.spawn(column(LEFT_MARGIN_VW, Some(19.0), None, 32.0))
                        .with_children(|c| {
                            c.spawn(b.text(&slide.title, true, 6.5, CREAM));
                            for line in &slide.lines {
                                c.spawn((b.text(line, false, 3.1, soft), gap(1.6)));
                            }
                        });
                    if !slide.sub.is_empty() {
                        p.spawn((
                            UnderHole,
                            Node {
                                position_type: PositionType::Absolute,
                                ..default()
                            },
                        ))
                        .with_child(b.text(
                            &slide.sub,
                            false,
                            2.65,
                            CREAM.with_alpha(0.90),
                        ));
                    }
                }
                Layout::Closing => {
                    p.spawn(column(LEFT_MARGIN_VW, Some(20.0), None, 32.0))
                        .with_children(|c| {
                            c.spawn(b.text(&slide.title, true, 7.6, CREAM));
                            let mut first = true;
                            for line in std::iter::once(&slide.sub)
                                .chain(slide.lines.iter())
                                .filter(|l| !l.is_empty())
                            {
                                c.spawn((
                                    b.text(line, false, 3.0, soft),
                                    gap(if first { 4.4 } else { 1.2 }),
                                ));
                                first = false;
                            }
                        });
                }
            }
            // Gold rule with a lozenge at each end, echoing the menu.
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: vw(LEFT_MARGIN_VW),
                    bottom: vh(10.),
                    width: vw(84.),
                    border: UiRect::top(px(1.)),
                    ..default()
                },
                BorderColor::all(Color::NONE),
                Tint::Rule {
                    slide: index,
                    base: BUTTER.with_alpha(0.53),
                },
            ));
            for x in [LEFT_MARGIN_VW, 92.] {
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: vw(x),
                        bottom: vh(9.59),
                        width: vh(0.88),
                        height: vh(0.88),
                        border: UiRect::all(vh(0.44)),
                        ..default()
                    },
                    UiTransform::from_rotation(Rot2::degrees(45.)),
                    BorderColor::all(Color::NONE),
                    Tint::Rule {
                        slide: index,
                        base: BUTTER,
                    },
                ));
            }
            if !slide.speaker.is_empty() {
                p.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: vw(LEFT_MARGIN_VW),
                    bottom: vh(4.5),
                    ..default()
                })
                .with_child(b.text(&slide.speaker, false, 2.35, quiet));
            }
            p.spawn(Node {
                position_type: PositionType::Absolute,
                right: vw(8.0),
                bottom: vh(4.5),
                ..default()
            })
            .with_child(b.text(&format!("{:02}", index + 1), false, 2.35, BUTTER));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use flow::Action;
    use std::time::Duration;

    const DT: f32 = 1.0 / 60.0;

    fn app(presenting: bool) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .insert_resource(GameMode::Demo)
            .add_plugins(shared_core::DemoDirectorPlugin)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                DT,
            )));
        if presenting {
            app.insert_resource(Presenting {
                active: true,
                slides_on_screen: true,
            });
        }
        app.add_plugins(PresentationPlugin);
        app
    }

    fn frames(app: &mut App, n: usize) {
        for _ in 0..n {
            app.update();
        }
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    fn phase(app: &App) -> Phase {
        app.world().resource::<Show>().state.phase
    }

    fn moment(app: &App) -> DemoMoment {
        *app.world().resource::<DemoMoment>()
    }

    fn clock(app: &App) -> DemoClock {
        *app.world().resource::<DemoClock>()
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    #[test]
    fn layer_look_fades_and_slides_up() {
        let mut s = State::new();
        assert_eq!(layer_look(&s, 0, DEFAULT_WINDOW), Some((1.0, Vec2::ZERO)));
        assert_eq!(layer_look(&s, 1, DEFAULT_WINDOW), None);
        s = flow::step(
            s,
            6,
            14,
            Input {
                action: Some(Action::Next),
                tour_done: false,
            },
            0.0,
        )
        .state;
        let (a, off) = layer_look(&s, 1, DEFAULT_WINDOW).unwrap();
        assert!(a < 0.01 && (off.y - 12.0).abs() < 0.01);
        let (a, _) = layer_look(&s, 0, DEFAULT_WINDOW).unwrap();
        assert!(a > 0.99);
        s.phase = Phase::Demo;
        assert_eq!(layer_look(&s, 1, DEFAULT_WINDOW), None);
    }

    #[test]
    fn not_presenting_adds_nothing() {
        let mut app = app(false);
        frames(&mut app, 120);
        assert!(!app.world().contains_resource::<Show>());
        assert!(!app.world().resource::<Presenting>().active);
        assert_eq!(count::<PaperRoot>(&mut app), 0);
        assert_eq!(count::<SlideLayer>(&mut app), 0);
        // The demo runs on its own clock, untouched.
        let c = clock(&app);
        assert!(!c.hold);
        assert!(c.in_moment > 1.5, "{c:?}");
        frames(&mut app, 8 * 60);
        assert_eq!(moment(&app), DemoMoment::FlightReveal);
    }

    #[test]
    fn headless_full_show() {
        let mut app = app(true);
        frames(&mut app, 3);
        assert_eq!(phase(&app), Phase::Intro);
        assert!(app.world().resource::<Presenting>().slides_on_screen);
        assert_eq!(count::<PaperRoot>(&mut app), 1);
        assert_eq!(count::<SlideLayer>(&mut app), 1);
        // The title shot hovers behind the intro for as long as we talk.
        frames(&mut app, 30 * 60);
        assert_eq!(moment(&app), DemoMoment::TitleCard);
        let c = clock(&app);
        assert!(c.hold && c.in_moment < 6.65, "{c:?}");

        let intro_len = app.world().resource::<Show>().deck.intro_len;
        for i in 1..intro_len {
            tap(
                &mut app,
                if i % 2 == 0 {
                    KeyCode::PageDown
                } else {
                    KeyCode::ArrowRight
                },
            );
            assert_eq!(app.world().resource::<Show>().state.slide, i);
            assert_eq!(
                moment(&app),
                DemoMoment::TitleCard,
                "slide keys must not skip demo moments"
            );
        }
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::Space);
        assert_eq!(app.world().resource::<Show>().state.slide, intro_len - 1);
        frames(&mut app, 30);
        assert!(count::<SlideLayer>(&mut app) <= 2);

        // Fly in: the same Right press must not also skip the flight reveal.
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(phase(&app), Phase::FlyIn);
        assert_eq!(moment(&app), DemoMoment::FlightReveal);
        assert!(!app.world().resource::<Presenting>().slides_on_screen);
        assert!(!clock(&app).hold);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(moment(&app), DemoMoment::FlightReveal);
        frames(&mut app, (flow::FLY_IN * 60.0) as usize + 2);
        assert_eq!(phase(&app), Phase::Demo);
        assert_eq!(count::<SlideLayer>(&mut app), 0);

        // Pause holds the tour.
        tap(&mut app, KeyCode::KeyH);
        let held_at = moment(&app);
        let held_time = clock(&app).in_moment;
        frames(&mut app, 60 * 60);
        assert_eq!(moment(&app), held_at);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert!((clock(&app).in_moment - held_time).abs() < 0.001);
        tap(&mut app, KeyCode::KeyH);
        assert!(!clock(&app).hold);

        // Let the whole tour play out.
        let mut seen_end = false;
        let budget = ((DemoMoment::total_tour_secs() + 20.0) * 60.0) as usize;
        for _ in 0..budget {
            app.update();
            seen_end |= moment(&app) == DemoMoment::EndCard;
            if phase(&app) != Phase::Demo {
                break;
            }
        }
        assert!(seen_end);
        assert_eq!(phase(&app), Phase::FlyOut);
        assert_eq!(moment(&app), DemoMoment::TitleCard);
        assert!(clock(&app).hold);
        assert_eq!(clock(&app).loops, 0, "flew out before the tour looped");
        assert!(app.world().resource::<Presenting>().slides_on_screen);

        frames(&mut app, (flow::FLY_OUT * 60.0) as usize + 2);
        assert_eq!(phase(&app), Phase::Outro);
        assert_eq!(app.world().resource::<Show>().state.slide, intro_len);
        let len = app.world().resource::<Show>().deck.len();
        for _ in 0..len + 3 {
            tap(&mut app, KeyCode::PageDown);
        }
        frames(&mut app, 60);
        assert_eq!(app.world().resource::<Show>().state.slide, len - 1);
        assert_eq!(phase(&app), Phase::Outro);
        assert!(clock(&app).hold);
        assert_eq!(moment(&app), DemoMoment::TitleCard);
        assert!(clock(&app).in_moment < 6.65);
        assert_eq!(count::<SlideLayer>(&mut app), 1);
        // Escape on slides does nothing.
        tap(&mut app, KeyCode::Escape);
        assert_eq!(*app.world().resource::<GameMode>(), GameMode::Demo);
    }

    #[test]
    fn presenter_pause_preserves_a_story_hold_and_home_resets_the_deck() {
        let mut app = app(true);
        frames(&mut app, 3);
        for _ in 0..app.world().resource::<Show>().deck.intro_len {
            tap(&mut app, KeyCode::Space);
        }
        frames(&mut app, 120);
        app.world_mut().resource_mut::<DemoClock>().hold = true;
        tap(&mut app, KeyCode::KeyH);
        frames(&mut app, 5);
        tap(&mut app, KeyCode::KeyH);
        assert!(clock(&app).hold);
        tap(&mut app, KeyCode::KeyH);
        tap(&mut app, KeyCode::End);
        frames(&mut app, 100);
        assert_eq!(phase(&app), Phase::Outro);
        tap(&mut app, KeyCode::Home);
        assert_eq!(phase(&app), Phase::Intro);
        assert_eq!(app.world().resource::<Show>().state.slide, 0);
    }

    #[test]
    fn paper_covers_everything_on_plain_slides() {
        let show = Show::new(Deck::builtin());
        let (hole, ground) = show.paper(DEFAULT_WINDOW);
        assert!(hole.is_closed());
        assert_eq!(ground, RASPBERRY);
        let mut show = show;
        show.state.slide = show.deck.intro_len - 1;
        let (hole, ground) = show.paper(DEFAULT_WINDOW);
        assert!(!hole.is_closed());
        assert_eq!(ground, LICORICE);
    }
}
