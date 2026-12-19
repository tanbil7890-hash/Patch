//! The brass bell and star chart share the same scale as the title lettering.
use crate::{flight::*, geometry::rgb};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::{FontSize, FontWeight},
    ui::Pressed,
    ui_widgets::{Activate, Button},
};
use shared_core::{config::PROJECT_NAME, DemoClock, DemoMoment, DialogueActive, GameMode};

const INK: u32 = 0x15152a;
const DUSK: u32 = 0x27243f;
const PLUM: u32 = 0x41344f;
const CREAM: u32 = 0xfff2dc;
const GOLD: u32 = 0xe6c487;
const ROSE: u32 = 0xe5adb8;
const SAGE: u32 = 0xaccdbf;

#[derive(Component, PartialEq, Clone, Copy)]
pub enum Panel {
    Brand,
    Veil,
    Menu,
    Stage,
    Score,
    Instructions,
    Feedback,
    Pause,
    Story,
    Finish,
    DemoInfo,
}
#[derive(Component, PartialEq, Clone, Copy)]
pub enum Label {
    FlyingHelp,
    Count,
    Time,
    Phase,
    Feedback,
    Outcome,
    Medal,
    Best,
    Campaign,
    Playback,
}
/// Only installed by the interactive campaign host. The offline recorder
/// and other world-only apps keep their original courier menu.
#[derive(Resource, Default)]
pub struct CampaignMenu {
    pub start: bool,
    pub saved: bool,
}
#[derive(Component)]
pub struct Flavor(bool);

struct Faces {
    copy: Handle<Font>,
}
impl Faces {
    fn typeface(&self, size: f32, weight: u16) -> TextFont {
        TextFont::from_font_size(FontSize::VMin(size))
            .with_font(self.copy.clone())
            .with_font_weight(FontWeight(weight))
    }

    fn label(&self, s: impl Into<String>, size: f32, hex: u32, display: bool) -> impl Bundle {
        let font = self.typeface(size, if display { 680 } else { 740 });
        (
            Text::new(s.into()),
            font,
            TextLayout::no_wrap(),
            TextColor(rgb(hex)),
            Pickable::IGNORE,
        )
    }
}

fn at(x: f32, y: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: vw(x),
        top: vh(y),
        ..default()
    }
}

fn plaque(color: u32, node: Node) -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(vmin(0.95)),
            padding: UiRect::axes(vmin(2.15), vmin(0.8)),
            border: UiRect::all(vmin(0.14)),
            ..node
        },
        BackgroundColor(rgb(color).with_alpha(0.92)),
        BorderColor::all(rgb(GOLD).with_alpha(0.59)),
        BoxShadow::new(
            rgb(INK).with_alpha(0.32),
            px(0.),
            vmin(0.38),
            px(0.),
            vmin(1.15),
        ),
    )
}

// Small ornaments use viewport units, with all coordinates at their centers.
fn shape(x: f32, y: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: vmin(x - 0.5 * width),
        top: vmin(y - 0.5 * height),
        width: vmin(width),
        height: vmin(height),
        border_radius: BorderRadius::MAX,
        ..default()
    }
}

fn thread(p: &mut ChildSpawnerCommands, a: (f32, f32), b: (f32, f32), width: f32, color: Color) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    p.spawn((
        shape((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, dx.hypot(dy), width),
        UiTransform::from_rotation(Rot2::radians(dy.atan2(dx))),
        BackgroundColor(color),
        Pickable::IGNORE,
    ));
}

fn halo(p: &mut ChildSpawnerCommands, x: f32, y: f32, size: f32, color: Color) {
    p.spawn((
        shape(x, y, size, size),
        BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::FarthestCorner,
            vec![
                ColorStop::percent(color, 0.),
                ColorStop::percent(color.with_alpha(0.), 71.),
            ],
        )),
        Pickable::IGNORE,
    ));
}

fn star(p: &mut ChildSpawnerCommands, x: f32, y: f32, size: f32, color: Color) {
    for (width, height, angle) in [(0.19, 2.1, 0.), (1.56, 0.16, 0.), (0.56, 0.56, 45.)] {
        p.spawn((
            Node {
                border_radius: BorderRadius::all(vmin(0.08)),
                ..shape(x, y, size * width, size * height)
            },
            BackgroundColor(color),
            UiTransform::from_rotation(Rot2::degrees(angle)),
            Pickable::IGNORE,
        ));
    }
}

fn circle(p: &mut ChildSpawnerCommands, x: f32, y: f32, size: f32, color: Color) {
    p.spawn((
        Node {
            border: UiRect::all(vmin(0.17)),
            ..shape(x, y, size, size)
        },
        BorderColor::all(color),
        Pickable::IGNORE,
    ));
}

fn bell(p: &mut ChildSpawnerCommands) {
    let brass = rgb(GOLD);
    let frost = rgb(CREAM);
    halo(p, 31., 8.4, 25., rgb(0xf8bb77).with_alpha(0.27));
    circle(p, 31., 8.35, 12.6, brass.with_alpha(0.43));
    thread(p, (31., 0.), (31., 4.5), 0.15, brass);
    circle(p, 31., 5.4, 1.85, brass);
    p.spawn((
        shape(31., 12., 1.33, 1.52),
        BackgroundColor(rgb(ROSE)),
        Pickable::IGNORE,
    ));
    p.spawn((
        Node {
            border_radius: BorderRadius::new(vmin(3.2), vmin(3.2), vmin(0.65), vmin(0.65)),
            ..shape(31., 8.78, 5.65, 5.5)
        },
        BackgroundGradient::from(LinearGradient::to_right(vec![
            ColorStop::percent(rgb(0xce915e), 0.),
            ColorStop::percent(rgb(0xffe2a6), 22.),
            ColorStop::percent(frost, 36.),
            ColorStop::percent(brass, 60.),
            ColorStop::percent(rgb(0xc08a73), 95.),
        ])),
        Pickable::IGNORE,
    ));
    // Two deep pinholes and a blush on the silent bell.
    for side in [-1., 1.] {
        let x = 31. + side * 1.04;
        p.spawn((
            shape(x, 9.04, 0.36, 0.83),
            BackgroundColor(rgb(INK)),
            Pickable::IGNORE,
        ));
        p.spawn((
            shape(x + side * 0.45, 9.68, 0.77, 0.33),
            BackgroundColor(rgb(0xc17c80)),
            Pickable::IGNORE,
        ));
    }
    p.spawn((
        shape(31., 11.26, 6.9, 0.73),
        BackgroundColor(brass),
        Pickable::IGNORE,
    ));
    thread(p, (27.94, 11.05), (34.06, 11.05), 0.14, frost);
    star(p, 29.58, 7.15, 0.56, frost);
    for side in [-1., 1.] {
        let mut previous = (31. + 6.4 * side, 8.35);
        for (d, y, r) in [
            (8.6, 9.25, 0.81),
            (14.4, 6.24, 0.42),
            (19.5, 10.1, 1.06),
            (24.2, 8.03, 0.42),
        ] {
            let x = 31. + d * side;
            thread(p, previous, (x, y), 0.12, brass.with_alpha(0.47));
            star(p, x, y, r, if r > 0.5 { frost } else { rgb(ROSE) });
            previous = (x, y);
        }
        star(p, 31. + side * 11.4, 12.5, 0.4, rgb(SAGE));
        star(p, 31. + side * 22.6, 4.6, 0.54, brass);
        thread(
            p,
            (31. + side * 2.1, 38.65),
            (31. + side * 22.8, 38.65),
            0.13,
            brass.with_alpha(0.74),
        );
        star(p, 31. + side * 23.8, 38.65, 0.63, brass);
    }
    halo(p, 31., 38.65, 7., rgb(GOLD).with_alpha(0.35));
    star(p, 31., 38.65, 1.53, frost);
}

fn wordmark(p: &mut ChildSpawnerCommands, faces: &Faces) {
    let (first, second) = PROJECT_NAME.split_once(' ').unwrap_or((PROJECT_NAME, ""));
    let spaced = first
        .to_uppercase()
        .chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    bell(p);
    for (word, y, size, weight, color) in [
        (spaced.as_str(), 15.6, 5.32, 660, GOLD),
        (second, 18.62, 15.5, 510, CREAM),
    ] {
        if word.is_empty() {
            continue;
        }
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: vmin(y),
                left: px(0.),
                width: percent(100.),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child((
            Text::new(word),
            faces.typeface(size, weight),
            TextColor(rgb(color)),
            TextLayout::no_wrap(),
            TextShadow {
                offset: Vec2::new(0., 2.),
                color: rgb(INK).with_alpha(0.77),
            },
            Pickable::IGNORE,
        ));
    }
}

// Tiny brass cuts in the margin echo the flight instruments and the atlas.
fn emblem(p: &mut ChildSpawnerCommands, key: &str, color: Color) {
    match key {
        "A" => {
            for side in [-1., 1.] {
                thread(p, (2., 2.93), (2. + side * 1.9, 1.54), 0.28, color);
                thread(p, (2., 2.11), (2. + side * 1.14, 1.26), 0.21, color);
            }
        }
        "O" => {
            circle(p, 2., 2., 3.28, color);
            star(p, 2., 2., 1., color);
        }
        "F" => {
            circle(p, 2.56, 1.67, 2.44, color);
            thread(p, (0.12, 2.2), (1.67, 1.27), 0.23, color);
            thread(p, (0.64, 3.4), (2.28, 2.48), 0.23, color);
        }
        "B" => {
            for side in [-1., 1.] {
                let x = 2. + side * 1.62;
                thread(p, (x, 0.76), (x, 3.05), 0.22, color);
                thread(p, (2., 1.24), (x, 0.76), 0.2, color);
                thread(p, (2., 3.53), (x, 3.05), 0.2, color);
            }
            thread(p, (2., 1.24), (2., 3.53), 0.24, color);
        }
        "D" => {
            let points = [(1., 0.54), (3.53, 2.), (1., 3.46), (1., 0.54)];
            for pair in points.windows(2) {
                thread(p, pair[0], pair[1], 0.26, color);
            }
        }
        _ => star(p, 2., 2., 1.74, color),
    }
}

fn menu_row(
    p: &mut ChildSpawnerCommands,
    faces: &Faces,
    label: &str,
    key: &str,
    primary: bool,
) -> Entity {
    let foreground = if primary { INK } else { CREAM };
    let accent = if primary { PLUM } else { GOLD };
    let mut button = p.spawn((
        Button,
        Flavor(primary),
        Hovered::default(),
        BackgroundColor(rgb(if primary { GOLD } else { DUSK })),
        BorderColor::all(rgb(if primary { CREAM } else { 0x70607b })),
        Node {
            width: percent(100.),
            height: vmin(if primary { 7.95 } else { 7.12 }),
            border_radius: BorderRadius::all(vmin(1.05)),
            border: UiRect::all(vmin(0.15)),
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(vmin(2.36)),
            column_gap: vmin(2.18),
            ..default()
        },
    ));
    button.with_children(|row| {
        row.spawn((
            Node {
                width: vmin(4.),
                height: vmin(4.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| emblem(p, key, rgb(accent)));
        let mut caption = row.spawn((
            Text::new(label),
            TextLayout::no_wrap(),
            faces.typeface(
                if primary { 3.65 } else { 3.27 },
                if primary { 820 } else { 670 },
            ),
            TextColor(rgb(foreground)),
            Pickable::IGNORE,
        ));
        if label == "Campaign" {
            caption.insert(Label::Campaign);
        }
        row.spawn((
            Node {
                margin: UiRect::left(Val::Auto),
                min_width: vmin(3.58),
                height: vmin(3.45),
                padding: UiRect::horizontal(vmin(0.74)),
                border: UiRect::all(vmin(0.13)),
                border_radius: BorderRadius::all(vmin(0.68)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(rgb(accent).with_alpha(0.57)),
            Pickable::IGNORE,
        ))
        .with_child(faces.label(key, 1.89, accent, false));
    });
    button.id()
}

pub fn setup(mut commands: Commands, server: Res<AssetServer>, host: Option<Res<CampaignMenu>>) {
    let faces = Faces {
        copy: server.load("fonts/Nunito.ttf"),
    };
    // Fade only the title side of the valley. Keep the biplane and windows clear.
    commands.spawn((
        Panel::Veil,
        Node {
            position_type: PositionType::Absolute,
            left: px(0.),
            top: px(0.),
            width: vw(60.),
            height: vh(100.),
            ..default()
        },
        GlobalZIndex(-3),
        BackgroundGradient::from(LinearGradient::to_right(vec![
            ColorStop::percent(rgb(0x121124).with_alpha(0.96), 0.),
            ColorStop::percent(rgb(0x211b39).with_alpha(0.91), 39.),
            ColorStop::percent(rgb(0x231d39).with_alpha(0.69), 66.),
            ColorStop::percent(rgb(INK).with_alpha(0.), 100.),
        ])),
        Pickable::IGNORE,
    ));
    commands
        .spawn((
            Panel::Brand,
            Node {
                width: vmin(62.),
                height: vmin(41.),
                margin: UiRect::left(vmin(-31.)),
                ..at(22.6, 0.)
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| wordmark(p, &faces));
    let mut explore = None;
    let mut air = None;
    let mut play = None;
    let mut campaign = None;
    let mut demo = None;
    let mut story = None;
    commands
        .spawn((
            Panel::Menu,
            Node {
                left: vw(22.6),
                width: vmin(47.),
                top: vh(if host.is_some() { 43.0 } else { 51.0 }),
                margin: UiRect::left(vmin(-23.5)),
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                row_gap: vmin(0.74),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|p| {
            // Story mode is the main mode.
            story = Some(menu_row(p, &faces, "Story mode", "ENTER", true));
            if host.is_some() {
                campaign = Some(menu_row(p, &faces, "Campaign", "C", false));
                air = Some(menu_row(p, &faces, "Air battle", "A", false));
                explore = Some(menu_row(p, &faces, "Open skies", "O", false));
                play = Some(menu_row(p, &faces, "Free flight", "F", false));
            } else {
                play = Some(menu_row(p, &faces, "Take flight", "F", false));
            }
            demo = Some(menu_row(p, &faces, "Watch demo", "D", false));
        });
    if let Some(button) = explore {
        commands
            .entity(button)
            .observe(|_: On<Activate>, mut patrol: ResMut<crate::AirBattle>| {
                patrol.open_skies = true;
            });
    }
    if let Some(button) = air {
        commands
            .entity(button)
            .observe(|_: On<Activate>, mut patrol: ResMut<crate::AirBattle>| {
                patrol.requested = true
            });
    }
    if let Some(button) = campaign {
        commands
            .entity(button)
            .observe(|_: On<Activate>, mut menu: ResMut<CampaignMenu>| menu.start = true);
    }
    commands
        .entity(play.unwrap())
        .observe(|_: On<Activate>, mut f: ResMut<Flight>| f.launch());
    commands
        .entity(story.unwrap())
        .observe(|_: On<Activate>, mut f: ResMut<Flight>| {
            f.story_seen = false;
            f.page = Page::Story;
        });
    commands.entity(demo.unwrap()).observe(
        |_: On<Activate>,
         mut mode: ResMut<GameMode>,
         mut moment: ResMut<DemoMoment>,
         mut clock: ResMut<DemoClock>| {
            *mode = GameMode::Demo;
            *moment = DemoMoment::TitleCard;
            *clock = DemoClock::default();
        },
    );
    commands
        .spawn((Panel::Story, plaque(INK, at(2.5, 4.))))
        .with_child(faces.label("ESC   Main menu", 2.22, CREAM, false));
    commands
        .spawn((Panel::Stage, plaque(INK, at(2.5, 4.))))
        .with_child((Label::Phase, faces.label("", 2.22, CREAM, false)));
    commands
        .spawn((
            Panel::Score,
            Node {
                position_type: PositionType::Absolute,
                left: vw(2.6),
                right: vw(2.6),
                top: vh(4.),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
        ))
        .with_children(|p| {
            p.spawn(plaque(INK, Node::default()))
                .with_child((Label::Count, faces.label("", 2.45, CREAM, true)));
            p.spawn(plaque(DUSK, Node::default()))
                .with_child((Label::Time, faces.label("", 2.45, CREAM, true)));
        });
    commands.spawn((Panel::Instructions,Node{position_type:PositionType::Absolute,bottom:vh(3.4),width:percent(100.),justify_content:JustifyContent::Center,..default()}))
        .with_child((plaque(INK,Node::default()),children![(Label::FlyingHelp,faces.label("",2.04,CREAM,false))]));
    commands
        .spawn((
            Panel::Feedback,
            Node {
                position_type: PositionType::Absolute,
                top: vh(14.4),
                width: percent(100.),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_child((
            Label::Feedback,
            faces.label("", 4.45, CREAM, true),
            TextShadow {
                offset: Vec2::new(1., 3.),
                color: rgb(INK),
            },
        ));
    commands
        .spawn((
            Panel::DemoInfo,
            plaque(
                INK,
                Node {
                    position_type: PositionType::Absolute,
                    right: vw(2.5),
                    top: vh(4.),
                    ..default()
                },
            ),
        ))
        .with_child((Label::Playback, faces.label("", 1.94, CREAM, false)));
    commands
        .spawn((
            Panel::Pause,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.),
                height: percent(100.),
                flex_direction: FlexDirection::Column,
                row_gap: vmin(2.2),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(rgb(INK).with_alpha(0.67)),
        ))
        .with_children(|p| {
            p.spawn(faces.label("Flight paused", 7.4, CREAM, true));
            p.spawn(faces.label(
                "P   Resume        R   Restart        ESC   Main menu",
                2.75,
                CREAM,
                false,
            ));
        });
    commands
        .spawn((
            Panel::Finish,
            Node {
                position_type: PositionType::Absolute,
                top: vh(29.),
                left: vw(5.),
                padding: UiRect::all(vmin(3.6)),
                border_radius: BorderRadius::all(vmin(1.4)),
                border: UiRect::all(vmin(0.15)),
                flex_direction: FlexDirection::Column,
                row_gap: vmin(1.4),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(rgb(INK)),
            BorderColor::all(rgb(GOLD)),
        ))
        .with_children(|p| {
            p.spawn((Label::Outcome, faces.label("", 5.2, GOLD, true)));
            p.spawn((Label::Medal, faces.label("", 3.9, CREAM, true)));
            p.spawn((Label::Best, faces.label("", 2.55, CREAM, false)));
            p.spawn(faces.label(
                "ENTER   Fly again      /      ESC   Menu",
                2.18,
                SAGE,
                false,
            ));
        });
}

pub fn buttons(
    mut q: Query<(
        &Flavor,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
        &mut UiTransform,
    )>,
) {
    for (kind, hot, down, mut color, mut transform) in &mut q {
        let tint = match (kind.0, hot.0) {
            (true, true) => 0xf9dca3,
            (true, false) => GOLD,
            (false, true) => PLUM,
            (false, false) => DUSK,
        };
        color.0 = rgb(tint).with_alpha(if kind.0 || hot.0 { 0.98 } else { 0.80 });
        transform.scale = Vec2::splat(if down {
            0.984
        } else if hot.0 {
            1.018
        } else {
            1.
        });
    }
}
pub fn refresh(
    bomber: Res<crate::Bomber>,
    f: Res<Flight>,
    mode: Res<GameMode>,
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    dialogue: Res<DialogueActive>,
    campaign: Res<crate::CampaignView>,
    patrol: Res<crate::AirBattle>,
    menu: Option<Res<CampaignMenu>>,
    presenting: Option<Res<shared_core::Presenting>>,
    mut panels: Query<(&Panel, &mut Node)>,
    mut fields: Query<(&Label, &mut Text)>,
) {
    let demo = *mode == GameMode::Demo;
    let slides = presenting.as_ref().is_some_and(|s| s.slides_on_screen);
    let pitch = presenting.as_ref().is_some_and(|s| s.active);
    for (panel, mut node) in &mut panels {
        let on = if demo {
            match panel {
                Panel::Brand | Panel::Veil => {
                    matches!(*moment, DemoMoment::TitleCard | DemoMoment::EndCard)
                }
                Panel::DemoInfo if pitch => false,
                Panel::DemoInfo | Panel::Stage => {
                    !matches!(*moment, DemoMoment::TitleCard | DemoMoment::EndCard)
                }
                _ => false,
            }
        } else {
            match panel {
                Panel::Brand | Panel::Veil | Panel::Menu => f.page == Page::Title,
                Panel::Score | Panel::Instructions => f.page == Page::Flying && !dialogue.0,
                Panel::Feedback => {
                    f.page == Page::Flying
                        && (f.feedback > 0. || f.volley.burst_left > 0. || f.warning())
                }
                Panel::Story => f.page == Page::Story && !campaign.active,
                Panel::Pause => f.page == Page::Paused,
                Panel::Finish => f.page == Page::Results && !campaign.active,
                _ => false,
            }
        };
        let hidden = f.hidden && (demo || f.page == Page::Flying);
        let display = if on && !slides && !hidden && !patrol.active() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (field, mut text) in &mut fields {
        let s = match field {
            Label::FlyingHelp if bomber.selected => bomber.hint().into(),
            Label::FlyingHelp => "W/S   Pitch      A/D   Roll      Q/E   Rudder      Shift/Ctrl   Power      F   Fire      M   Aim      C   Look      Z   Zoom      P   Pause".into(),
            Label::Campaign => {
                if menu.as_ref().is_some_and(|m| m.saved) {
                    "Continue".to_owned()
                } else {
                    "Campaign".to_owned()
                }
            }
            Label::Count if !demo => format!(
                "Rings   {} / {COUNT}     ·     Glaze   {} / {}",
                f.hit,
                f.volley.score(),
                crate::sprinkles::SAUCERS
            ),
            Label::Time if !demo => format!(
                "{}%     ·     {:.1} m/s     ·     {:.0} m",
                (f.air.throttle * 100.).round() as i32,
                f.air.speed,
                f.air.pos.y
            ),
            Label::Feedback if f.warning() => "Turn back toward the valley".into(),
            Label::Feedback if f.volley.burst_left > 0. => "Glaze cleared".into(),
            Label::Feedback if f.feedback > 0. => {
                if f.clean {
                    "Ring  +1".into()
                } else {
                    "Missed".into()
                }
            }
            Label::Outcome if f.page == Page::Results => match f.finish {
                Finish::Delivered => "Delivery complete",
                Finish::Ground => "Rough landing",
                Finish::Boundary => "Outside the valley",
            }
            .into(),
            Label::Medal if f.page == Page::Results => format!(
                "{} / {COUNT} rings     {} / {} Glaze",
                f.hit,
                f.volley.score(),
                crate::sprinkles::SAUCERS
            ),
            Label::Best if f.page == Page::Results => format!(
                "Time   {:.1} s     ·     Best rings   {} / {COUNT}",
                f.course_time, f.best
            ),
            Label::Phase if demo => {
                let (idx, name) = match *moment {
                    DemoMoment::TitleCard => (1, "Caramel Valley"),
                    DemoMoment::FlightReveal => (2, "Peppermint patrol"),
                    DemoMoment::GingerbreadCollapse => (3, "Crumbs in the air"),
                    DemoMoment::RhythmEncounter => (4, "Glaze attack"),
                    DemoMoment::SourPatchBeat => (5, "Night shift"),
                    DemoMoment::MarketCrash => (6, "Sugar crash"),
                    DemoMoment::EndCard => (7, "Beyond the valley"),
                };
                format!("0{idx}   /   07      {name}")
            }
            Label::Playback if demo => format!(
                "{:02}s      A   Air battle     N   Next     R   Replay     Esc   Fly",
                (moment.duration_secs() - clock.in_moment).max(0.).ceil() as u32
            ),
            _ => continue,
        };
        if text.0 != s {
            text.0 = s;
        }
    }
}

#[derive(Component, Clone, Copy)]
pub enum Sight {
    Aim,
    Lead,
    Heading,
}

pub fn sights(mut commands: Commands) {
    for (kind, size, color) in [
        (Sight::Aim, 3.15, 0xabe5ce),
        (Sight::Lead, 2.1, 0xffce7e),
        (Sight::Heading, 3.85, 0xfffce6),
    ] {
        let aim = !matches!(kind, Sight::Lead);
        let mut mark = commands.spawn((
            kind,
            Pickable::IGNORE,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: vmin(size),
                height: vmin(size),
                margin: UiRect::left(vmin(-size * 0.5)).with_top(vmin(-size * 0.5)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(vmin(0.32)),
                border_radius: if aim {
                    BorderRadius::MAX
                } else {
                    BorderRadius::all(vmin(0.34))
                },
                ..default()
            },
            BorderColor::all(rgb(color)),
            Outline::new(vmin(0.17), px(0.), rgb(INK)),
            UiTransform::from_rotation(Rot2::degrees(if aim { 0. } else { 45. })),
        ));
        if matches!(kind, Sight::Aim) {
            mark.with_child((
                Node {
                    width: vmin(0.52),
                    height: vmin(0.52),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(rgb(CREAM)),
                Outline::new(vmin(0.15), px(0.), rgb(INK)),
                Pickable::IGNORE,
            ));
        }
    }
}

pub fn update_sights(
    patrol: Res<crate::AirBattle>,
    f: Res<Flight>,
    view: Res<Presentation>,
    camera: Query<&Camera, With<crate::ValleyCamera>>,
    mut marks: Query<(&Sight, &mut Node)>,
) {
    let playing = !patrol.active() && f.page == Page::Flying && !view.demo && !f.hidden;
    let lead = playing
        .then(|| f.volley.lead(&view.plane, f.course_time, f.air.speed))
        .flatten();
    // Project both marks at the target's depth, accounting for the chase
    // camera being above the wing guns. The mint sight never tracks sideways.
    let plane = view.plane;
    let origin = plane.transform_point(Vec3::new(0., -0.29, -0.6));
    let vector = plane.transform_point(Vec3::NEG_Z * crate::sprinkles::CONVERGENCE) - origin;
    let range = lead.map_or(vector.length(), |p| origin.distance(p));
    let aim = origin + vector.normalize() * range;
    for (kind, mut node) in &mut marks {
        let point = match kind {
            Sight::Aim if playing => Some(aim),
            Sight::Heading if playing => f.chase.aim_point(&f.air),
            Sight::Lead if !f.hide_lead => lead,
            _ => None,
        };
        let position = point.and_then(|p| {
            let camera = camera.single().ok()?;
            camera
                .world_to_viewport(&GlobalTransform::from(view.camera), p)
                .ok()
        });
        if let Some(screen) = position {
            node.display = Display::Flex;
            node.left = px(screen.x);
            node.top = px(screen.y);
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
}
