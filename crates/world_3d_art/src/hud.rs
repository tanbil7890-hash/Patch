//! Piped lettering and ticket-shaped controls. All dimensions scale with the viewport.
use crate::{flight::*, geometry::rgb};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::{FontSize, FontWeight},
    ui::Pressed,
    ui_widgets::{Activate, Button},
};
use shared_core::{config::PROJECT_NAME, DemoClock, DemoMoment, DialogueActive, GameMode};
use std::f32::consts::TAU;

const CHOC: u32 = 0x502439;
const JAM: u32 = 0xbf2546;
const CREAM: u32 = 0xfff3d2;
const MINT: u32 = 0x11635e;

#[derive(Component, PartialEq, Clone, Copy)]
pub enum Panel {
    Brand,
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
    display: Handle<Font>,
    copy: Handle<Font>,
}
impl Faces {
    fn label(&self, s: impl Into<String>, size: f32, hex: u32, display: bool) -> impl Bundle {
        let font = if display {
            self.display.clone()
        } else {
            self.copy.clone()
        };
        (
            Text::new(s.into()),
            TextFont::from_font_size(FontSize::VMin(size))
                .with_font(font)
                .with_font_weight(FontWeight(if display { 400 } else { 840 })),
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
fn lozenge(color: u32, node: Node) -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::MAX,
            padding: UiRect::axes(vmin(2.6), vmin(0.93)),
            ..node
        },
        BackgroundColor(rgb(color)),
        BoxShadow::new(
            rgb(0x4a2330).with_alpha(0.29),
            px(0.),
            vmin(0.42),
            px(0.),
            vmin(0.18),
        ),
    )
}
fn logo_line(
    p: &mut ChildSpawnerCommands,
    faces: &Faces,
    value: &str,
    y: f32,
    size: f32,
    color: u32,
) {
    // Each ring is an outline layer, like icing piped on the edge of a biscuit.
    for (radius, drop, hex, count) in [
        (1.51, 0.65, 0x4a2132, 16),
        (1.16, 0.16, 0xfff0cd, 16),
        (0.68, 0.14, 0x7e273b, 12),
        (0., 0.52, 0xa33143, 1),
        (0., -0.32, 0xffdf99, 1),
        (0., 0., color, 1),
    ] {
        for j in 0..count {
            let a = j as f32 * TAU / count as f32;
            p.spawn((
                faces.label(value, size, hex, true),
                Node {
                    position_type: PositionType::Absolute,
                    top: vmin(y + drop + radius * a.sin()),
                    left: vmin(radius * a.cos()),
                    width: percent(100.),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ))
            .insert(TextLayout::no_wrap().with_justify(Justify::Center));
        }
    }
}
fn sweet_button(
    p: &mut ChildSpawnerCommands,
    faces: &Faces,
    label: &str,
    key: &str,
    primary: bool,
) -> Entity {
    let dark = if primary { JAM } else { MINT };
    let mut button = p.spawn((
        Button,
        Flavor(primary),
        Hovered::default(),
        BackgroundColor(rgb(dark)),
        BorderColor::all(rgb(CREAM)),
        Node {
            width: vmin(if primary { 40. } else { 36.8 }),
            height: vmin(if primary { 7.65 } else { 6.48 }),
            border_radius: BorderRadius::MAX,
            border: UiRect::all(vmin(0.43)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::left(vmin(3.2)).with_right(vmin(1.23)),
            ..default()
        },
        BoxShadow::new(rgb(CHOC), px(0.), vmin(0.65), vmin(0.18), px(0.)),
    ));
    button.with_children(|b| {
        b.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: vmin(2.1),
                top: vmin(0.36),
                width: vmin(6.8),
                height: vmin(0.31),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(rgb(CREAM).with_alpha(0.55)),
            Pickable::IGNORE,
        ));
        let mut caption =
            b.spawn(faces.label(label, if primary { 4.18 } else { 3.58 }, CREAM, true));
        if label == "Campaign" {
            caption.insert(Label::Campaign);
        }
        b.spawn((
            Node {
                min_width: vmin(4.4),
                height: vmin(4.35),
                padding: UiRect::horizontal(vmin(1.18)),
                border_radius: BorderRadius::all(vmin(1.42)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(rgb(CREAM)),
            Pickable::IGNORE,
        ))
        .with_child(faces.label(key, 1.83, dark, false));
    });
    button.id()
}

pub fn setup(mut commands: Commands, server: Res<AssetServer>, host: Option<Res<CampaignMenu>>) {
    let faces = Faces {
        display: server.load("fonts/LilitaOne.ttf"),
        copy: server.load("fonts/Nunito.ttf"),
    };
    // Set the long first word above the larger punch line. Read both from
    // the shared title so packaging, story cards and the menu stay in sync.
    let (line1, line2) = PROJECT_NAME.split_once(' ').unwrap_or((PROJECT_NAME, ""));
    commands
        .spawn((
            Panel::Brand,
            Node {
                left: vw(23.),
                top: vh(30.),
                width: vmin(62.),
                height: vmin(37.),
                margin: UiRect::left(vmin(-31.)).with_top(vmin(-17.5)),
                position_type: PositionType::Absolute,
                ..default()
            },
            UiTransform::from_rotation(Rot2::degrees(-5.)),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            logo_line(p, &faces, line1, 0.5, 14.05, 0xfb5162);
            if !line2.is_empty() {
                logo_line(p, &faces, line2, 12.35, 18.9, 0xffc451);
            }
            // The scattered sugar strands are actual UI shapes, not baked into the title.
            for (x, y, angle, color) in [
                (-0.9, 0.7, -32., 0xf75672),
                (2.6, -1.0, 6., 0xffc64d),
                (58., 0.1, 30., 0x17c4ac),
                (61.2, 3., 59., 0xf76269),
                (0., 30., 32., 0x16a8ac),
                (59., 32., -42., 0xf96076),
            ] {
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: vmin(x),
                        top: vmin(y),
                        width: vmin(1.55),
                        height: vmin(3.6),
                        border_radius: BorderRadius::MAX,
                        border: UiRect::all(vmin(0.29)),
                        ..default()
                    },
                    BorderColor::all(rgb(CREAM)),
                    UiTransform::from_rotation(Rot2::degrees(angle)),
                    BackgroundColor(rgb(color)),
                    Pickable::IGNORE,
                ));
            }
        });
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
                left: vw(23.),
                top: vh(if host.is_some() { 51.3 } else { 54.7 }),
                margin: UiRect::left(vmin(-20.)),
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                row_gap: vmin(if host.is_some() { 1.15 } else { 2.2 }),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|p| {
            if host.is_some() {
                campaign = Some(sweet_button(p, &faces, "Campaign", "ENTER", true));
                air = Some(sweet_button(p, &faces, "Air battle", "A", false));
                explore = Some(sweet_button(p, &faces, "Open skies", "O", false));
                play = Some(sweet_button(p, &faces, "Free flight", "F", false));
            } else {
                play = Some(sweet_button(p, &faces, "Take flight", "ENTER", true));
            }
            story = Some(sweet_button(p, &faces, "Story mode", "B", false));
            demo = Some(sweet_button(p, &faces, "Watch demo", "D", false));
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
        .spawn((Panel::Story, lozenge(CHOC, at(2.5, 4.))))
        .with_child(faces.label("ESC   Main menu", 2.22, CREAM, false));
    commands
        .spawn((Panel::Stage, lozenge(CHOC, at(2.5, 4.))))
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
            p.spawn(lozenge(CHOC, Node::default()))
                .with_child((Label::Count, faces.label("", 2.6, CREAM, true)));
            p.spawn(lozenge(MINT, Node::default()))
                .with_child((Label::Time, faces.label("", 2.6, CREAM, true)));
        });
    commands.spawn((Panel::Instructions,Node{position_type:PositionType::Absolute,bottom:vh(3.4),width:percent(100.),justify_content:JustifyContent::Center,..default()}))
        .with_child((lozenge(CHOC,Node::default()),children![faces.label("W/S   Pitch      A/D   Roll      Q/E   Rudder      Shift/Ctrl   Power      F   Fire      M   Aim      C   Look      Z   Zoom      P   Pause",2.04,CREAM,false)]));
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
            faces.label("", 4.45, 0xfff5d8, true),
            TextShadow {
                offset: Vec2::new(1., 3.),
                color: rgb(CHOC),
            },
        ));
    commands
        .spawn((
            Panel::DemoInfo,
            lozenge(
                CHOC,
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
            BackgroundColor(rgb(0x36192d).with_alpha(0.67)),
        ))
        .with_children(|p| {
            p.spawn(faces.label("Flight paused", 9., CREAM, true));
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
                border_radius: BorderRadius::all(vmin(3.2)),
                border: UiRect::all(vmin(0.55)),
                flex_direction: FlexDirection::Column,
                row_gap: vmin(1.4),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(rgb(CHOC)),
            BorderColor::all(rgb(CREAM)),
        ))
        .with_children(|p| {
            p.spawn((Label::Outcome, faces.label("", 5.8, 0xffc451, true)));
            p.spawn((Label::Medal, faces.label("", 4.6, CREAM, true)));
            p.spawn((Label::Best, faces.label("", 2.55, CREAM, false)));
            p.spawn(faces.label(
                "ENTER   Fly again      /      ESC   Menu",
                2.18,
                0xa2e4d3,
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
            (true, true) => 0xe54459,
            (true, false) => JAM,
            (false, true) => 0x00867e,
            (false, false) => MINT,
        };
        color.0 = rgb(tint);
        transform.scale = Vec2::splat(if down {
            0.96
        } else if hot.0 {
            1.045
        } else {
            1.
        });
    }
}
pub fn refresh(
    f: Res<Flight>,
    mode: Res<GameMode>,
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    dialogue: Res<DialogueActive>,
    campaign: Res<crate::CampaignView>,
    patrol: Res<crate::AirBattle>,
    menu: Option<Res<CampaignMenu>>,
    mut panels: Query<(&Panel, &mut Node)>,
    mut fields: Query<(&Label, &mut Text)>,
) {
    let demo = *mode == GameMode::Demo;
    for (panel, mut node) in &mut panels {
        let on = if demo {
            match panel {
                Panel::Brand => {
                    matches!(*moment, DemoMoment::TitleCard | DemoMoment::EndCard)
                }
                Panel::DemoInfo | Panel::Stage => {
                    !matches!(*moment, DemoMoment::TitleCard | DemoMoment::EndCard)
                }
                _ => false,
            }
        } else {
            match panel {
                Panel::Brand | Panel::Menu => f.page == Page::Title,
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
        let display = if on && !hidden && !patrol.active() {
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
            Label::Feedback if f.volley.burst_left > 0. => "Glaze popped!".into(),
            Label::Feedback if f.feedback > 0. => {
                if f.clean {
                    "Sweet!  +1".into()
                } else {
                    "Missed!".into()
                }
            }
            Label::Outcome if f.page == Page::Results => match f.finish {
                Finish::Delivered => "Delivery complete!",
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
        (Sight::Aim, 3.15, 0x73fff0),
        (Sight::Lead, 2.1, 0xffc546),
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
            Outline::new(vmin(0.17), px(0.), rgb(CHOC)),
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
                Outline::new(vmin(0.15), px(0.), rgb(CHOC)),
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
