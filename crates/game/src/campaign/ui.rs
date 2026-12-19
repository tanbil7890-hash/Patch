//! The courier's route card. Playable sections keep the middle of the view open.
use super::{Campaign, Phase};
use bevy::{
    prelude::*,
    text::{FontSize, FontWeight},
    ui::UiSystems,
};
use world_3d_art::{Flight, Page};

pub(super) fn install(app: &mut App) {
    app.add_systems(PostUpdate, present.before(UiSystems::Prepare));
}

const INK: u32 = 0x15152a;
const DUSK: u32 = 0x27243f;
const CREAM: u32 = 0xfff2dc;
const FROST: u32 = 0xe8dfef;
const ROSE: u32 = 0xe5adb8;
const SAGE: u32 = 0xaccdbf;
const GOLD: u32 = 0xe6c487;
const HAZE: u32 = 0x786982;

struct Stop {
    village: &'static str,
    ink: u32,
    tint: u32,
    parcel: &'static str,
    dispatch: &'static str,
    market: &'static str,
    duel: &'static str,
    rescue: &'static str,
}

const ROUTE: [Stop; 3] = [
    Stop {
        village: "Berry Bend",
        ink: ROSE,
        tint: 0x462e47,
        parcel: "Hot berry jam",
        dispatch: "The bells went quiet at dusk. Pella saw the Glaze take the crew across the frozen bridge. Fly her hot jam there to thaw a path.",
        market: "A bell rope floats in the thaw. Pella lifts it out. The cut end smells of peppermint.",
        duel: "A Glaze patrol waits in the fog. Pella taps a spoon against her pot. Follow the sound to cross the bridge.",
        rescue: "Across the dark river a tiny bell answers Pella. Someone at the frozen mill is still awake.",
    },
    Stop {
        village: "Mint Mill",
        ink: SAGE,
        tint: 0x243c48,
        parcel: "Peppermint oil",
        dispatch: "The lift to Honeybell hangs still. The Glaze froze the waterwheel that turns it. Take a flask of mint oil to Wick, the miller.",
        market: "Wick oils the axle. A note slips from the lift. “All three of us are in the tower. Please hurry.”",
        duel: "The Glaze has sealed the gears. Wick knocks softly on the pipes. Keep time with him to free the wheel.",
        rescue: "The wheel turns again. Wick sends a copper kettle up in the lift. Inside is a note. “We heard you.”",
    },
    Stop {
        village: "Honeybell",
        ink: GOLD,
        tint: 0x463646,
        parcel: "Sun honey",
        dispatch: "Three shadows wave from the tower. Sugar ice seals the door. Fly sun honey up to Wick’s kettle before the last lamp goes out.",
        market: "The kettle begins to sing. From the other side of the door come three faint knocks.",
        duel: "Pella pours the hot honey. Match the crew’s knocks to crack the last sheet of ice.",
        rescue: "The door swings open. Three bell keepers step into the lamplight. Together you climb the narrow stairs.",
    },
];

fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

struct Faces {
    copy: Handle<Font>,
}

impl Faces {
    fn label(&self, text: impl Into<String>, size: f32, color: u32, display: bool) -> impl Bundle {
        (
            Text::new(text.into()),
            TextFont::from_font_size(FontSize::VMin(size))
                .with_font(self.copy.clone())
                .with_font_weight(FontWeight(if display { 750 } else { 635 })),
            TextColor(rgb(color)),
            Pickable::IGNORE,
        )
    }

    fn body(&self, parent: &mut ChildSpawnerCommands, copy: &str) {
        parent.spawn((
            Node {
                width: percent(100.),
                ..default()
            },
            self.label(copy, 2.5, FROST, false),
        ));
    }
}

// Keep the tree stable during play. In particular a beat or clock update
// should never rebuild a card or cause a new font request.
#[derive(PartialEq)]
struct Stamp {
    phase: Phase,
    chapter: usize,
    points: usize,
    resumed: bool,
    medals: [u8; 3],
    message: String,
}

fn present(
    mut commands: Commands,
    campaign: Res<Campaign>,
    flight: Res<Flight>,
    server: Res<AssetServer>,
    mut faces: Local<Option<Faces>>,
    mut active: Local<Option<(Stamp, Entity)>>,
) {
    let c = &*campaign;
    let playing = matches!(c.phase, Phase::Flight | Phase::Battle);
    let visible = c.phase != Phase::Off
        && !(playing && flight.hidden)
        && !(c.phase == Phase::Flight && flight.page == Page::Paused);
    if !visible {
        if let Some((_, entity)) = active.take() {
            commands.entity(entity).despawn();
        }
        return;
    }
    let stamp = Stamp {
        phase: c.phase,
        chapter: c.chapter,
        points: if c.phase == Phase::Flight {
            c.points.min(c.goal)
        } else {
            0
        },
        resumed: c.resumed,
        medals: c.medals,
        message: if playing {
            String::new()
        } else {
            c.message.clone()
        },
    };
    if active.as_ref().is_some_and(|(old, _)| old == &stamp) {
        return;
    }
    if let Some((_, entity)) = active.take() {
        commands.entity(entity).despawn();
    }
    let fonts = faces.get_or_insert_with(|| Faces {
        copy: server.load("fonts/Nunito.ttf"),
    });
    let stop = &ROUTE[c.chapter.min(ROUTE.len() - 1)];
    let top = match c.phase {
        Phase::Flight => 12.,
        Phase::Market | Phase::Battle => 26.,
        _ => 10.,
    };
    let entity = commands
        .spawn((
            Name::new("Courier route"),
            Node {
                position_type: PositionType::Absolute,
                top: vh(top),
                left: vw(2.6),
                width: vmin(if playing { 39. } else { 63. }),
                flex_direction: FlexDirection::Column,
                border_radius: BorderRadius::all(vmin(if playing { 0.95 } else { 1.75 })),
                border: UiRect::all(vmin(0.16)),
                ..default()
            },
            GlobalZIndex(15),
            BorderColor::all(rgb(GOLD).with_alpha(0.74)),
            BackgroundGradient::from(LinearGradient::to_bottom_right(vec![
                ColorStop::percent(rgb(0x312942).with_alpha(0.98), 0.),
                ColorStop::percent(rgb(INK).with_alpha(0.97), 100.),
            ])),
            BoxShadow::new(
                rgb(INK).with_alpha(0.38),
                px(0.),
                vmin(0.8),
                px(0.),
                vmin(2.4),
            ),
            Pickable::IGNORE,
        ))
        .with_children(|parent| {
            if playing {
                objective(parent, fonts, c);
            } else {
                card(parent, fonts, c, stop);
            }
        })
        .id();
    *active = Some((stamp, entity));
}

fn row() -> Node {
    Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    }
}

fn column(gap: f32, x: f32, y: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: vmin(gap),
        padding: UiRect::axes(vmin(x), vmin(y)),
        ..default()
    }
}

fn objective(p: &mut ChildSpawnerCommands, f: &Faces, c: &Campaign) {
    p.spawn(column(0.55, 1.8, 1.0)).with_children(|p| {
        p.spawn(row()).with_children(|p| {
            p.spawn(f.label(&c.route, 2.65, CREAM, true));
            let right = if c.phase == Phase::Flight {
                format!("{} / {}", c.points.min(c.goal), c.goal)
            } else {
                "D  F  J  K".to_string()
            };
            p.spawn(f.label(right, 2.25, GOLD, false));
        });
        if c.phase == Phase::Battle {
            p.spawn(f.label("H  Assist      [  ]  Timing", 2.03, CREAM, false));
            return;
        }
        p.spawn(Node {
            column_gap: vmin(0.6),
            ..default()
        })
        .with_children(|p| {
            for index in 0..c.goal {
                p.spawn((
                    Node {
                        height: vmin(0.75),
                        flex_grow: 1.,
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rgb(if index < c.points { GOLD } else { HAZE })),
                ));
            }
        });
        let hint = if c.points >= c.goal {
            "Goal met  /  Finish the route"
        } else {
            "+1 per ring or saucer pop"
        };
        p.spawn(f.label(hint, 1.95, CREAM, false));
    });
}

fn map(p: &mut ChildSpawnerCommands, f: &Faces, c: &Campaign) {
    p.spawn(row()).with_children(|p| {
        // The thread passes through the centers of the three lanterns.
        for leg in 0..2 {
            let lit = leg < c.chapter || c.medals[leg] > 0;
            let wire = rgb(if lit { GOLD } else { HAZE });
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent((leg as f32 + 0.5) * 100. / 3.),
                    width: percent(100. / 3.),
                    top: vmin(1.92),
                    height: vmin(0.16),
                    ..default()
                },
                BackgroundColor(wire),
            ));
            for step in 1..=3 {
                let size = if step == 2 { 0.91 } else { 0.43 };
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent((leg as f32 + 0.5 + step as f32 / 4.) * 100. / 3.),
                        top: vmin(2. - size / 2.),
                        margin: UiRect::left(vmin(-size / 2.)),
                        width: vmin(size),
                        height: vmin(size),
                        ..default()
                    },
                    UiTransform::from_rotation(Rot2::degrees(45.)),
                    BackgroundColor(wire),
                ));
            }
        }
        for (i, stop) in ROUTE.iter().enumerate() {
            let current = i == c.chapter;
            let done = c.medals[i] > 0 || i < c.chapter || c.phase == Phase::Victory;
            let color = if done {
                GOLD
            } else if current {
                stop.ink
            } else {
                FROST
            };
            let lit = current || done;
            p.spawn(Node {
                width: percent(100. / 3.),
                align_items: AlignItems::Center,
                ..column(0.93, 0., 0.)
            })
            .with_children(|p| {
                p.spawn((
                    Node {
                        width: vmin(4.),
                        height: vmin(4.),
                        border_radius: BorderRadius::all(vmin(0.52)),
                        border: UiRect::all(vmin(0.16)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    UiTransform::from_rotation(Rot2::degrees(45.)),
                    BorderColor::all(rgb(if lit { CREAM } else { HAZE })),
                    BackgroundColor(rgb(if lit { color } else { DUSK })),
                    BoxShadow::new(
                        rgb(color).with_alpha(if lit { 0.27 } else { 0. }),
                        px(0.),
                        px(0.),
                        px(0.),
                        vmin(1.6),
                    ),
                ))
                .with_children(|p| {
                    p.spawn((
                        f.label(
                            (i + 1).to_string(),
                            2.48,
                            if lit { INK } else { FROST },
                            true,
                        ),
                        UiTransform::from_rotation(Rot2::degrees(-45.)),
                    ));
                });
                p.spawn(f.label(stop.village, 2.12, color, current));
            });
        }
    });
}

fn card(p: &mut ChildSpawnerCommands, f: &Faces, c: &Campaign, stop: &Stop) {
    let (tag, headline, story, action) = match c.phase {
        Phase::Brief => ("FLIGHT PLAN", c.route.as_str(), stop.dispatch, "Take off"),
        Phase::Market => ("DELIVERED", "Market stop", stop.market, "Meet rival"),
        Phase::Duel => ("RHYTHM DUEL", c.vs.as_str(), stop.duel, "Start duel"),
        Phase::Lost => ("SECOND CHANCE", "One more try", c.reason.as_str(),
            if c.retry_battle { "Retry duel" } else { "Retry flight" }),
        Phase::Cleared => ("VILLAGE SAVED", c.route.as_str(), stop.rescue,
            if c.chapter == 2 { "Ring the bells" } else { "Next village" }),
        Phase::Victory => ("ROUTE COMPLETE", "All three bells",
            "The bells ring out over the sleeping valley. One by one the windows glow. Pella sets a slice of honey cake by your lantern.",
            "Go home"),
        _ => return,
    };
    let ink = match c.phase {
        Phase::Lost => ROSE,
        Phase::Cleared | Phase::Victory => SAGE,
        _ => stop.ink,
    };
    p.spawn((
        Node {
            height: vmin(6.45),
            padding: UiRect::horizontal(vmin(2.8)),
            border_radius: BorderRadius::new(vmin(1.58), vmin(1.58), px(0.), px(0.)),
            border: UiRect::bottom(vmin(0.15)),
            ..row()
        },
        BackgroundColor(rgb(stop.tint).with_alpha(0.75)),
        BorderColor::all(rgb(GOLD).with_alpha(0.52)),
    ))
    .with_children(|p| {
        p.spawn(f.label(
            format!("CHAPTER  0{}  /  03", c.chapter + 1),
            2.08,
            CREAM,
            true,
        ));
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(50.),
                margin: UiRect::left(vmin(-0.56)),
                width: vmin(1.12),
                height: vmin(1.12),
                border: UiRect::all(vmin(0.18)),
                ..default()
            },
            UiTransform::from_rotation(Rot2::degrees(45.)),
            BorderColor::all(rgb(GOLD)),
        ));
        p.spawn(f.label(tag, 2.08, ink, true));
    });
    p.spawn(column(1.65, 2.8, 2.45)).with_children(|p| {
        map(p, f, c);
        p.spawn(column(0.42, 0., 0.)).with_children(|p| {
            let size = if headline.chars().count() > 16 {
                3.95
            } else {
                5.05
            };
            p.spawn(f.label(headline, size, ink, true));
            f.body(p, story);
        });
        p.spawn((
            Node {
                border_radius: BorderRadius::all(vmin(0.71)),
                border: UiRect::left(vmin(0.36)),
                ..column(0.5, 1.8, 1.2)
            },
            BackgroundColor(rgb(stop.tint)),
            BorderColor::all(rgb(stop.ink)),
        ))
        .with_children(|p| details(p, f, c, stop));
        if !c.message.is_empty() {
            p.spawn(f.label(&c.message, 2.12, CREAM, false));
        }
        if c.phase == Phase::Brief && c.resumed {
            p.spawn(f.label(
                "At checkpoint    /    Backspace twice to restart",
                2.12,
                CREAM,
                false,
            ));
        }
        p.spawn(row()).with_children(|p| {
            p.spawn((
                Node {
                    border_radius: BorderRadius::all(vmin(1.)),
                    padding: UiRect::axes(vmin(1.12), vmin(0.8)),
                    column_gap: vmin(1.25),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(rgb(ink)),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        border_radius: BorderRadius::all(vmin(0.55)),
                        padding: UiRect::axes(vmin(1.1), vmin(0.3)),
                        ..default()
                    },
                    BackgroundColor(rgb(INK)),
                ))
                .with_children(|p| {
                    p.spawn(f.label("ENTER", 1.95, GOLD, true));
                });
                p.spawn(f.label(format!("{action}  "), 2.7, INK, true));
            });
            if c.phase != Phase::Victory {
                p.spawn(f.label("ESC  Back to title", 2.04, CREAM, false));
            }
        });
    });
}

fn details(p: &mut ChildSpawnerCommands, f: &Faces, c: &Campaign, stop: &Stop) {
    let goal = format!("Earn {} points   /   +1 per ring or saucer pop", c.goal);
    let rings = if c.rings == 1 { "ring" } else { "rings" };
    let pops = if c.pops == 1 { "pop" } else { "pops" };
    let stats = format!("{} {rings}    /    {} {pops}", c.rings, c.pops);
    let (title, hint) = match c.phase {
        Phase::Brief => (format!("Deliver  ·  {}", stop.parcel), goal),
        Phase::Market => (format!("+${}    /    {stats}", c.earned),
            "Arrows  Select      B  Buy 1      X  Buy 5      V  Sell 1\nI  Tea      C  Snack      Q  Weapon      U  Upgrade".into()),
        Phase::Duel => ("D   F   J   K     /     Four lanes".into(),
            "Tap the matching key on the beat.\nH  Toggle assist      [  ]  Adjust timing".into()),
        Phase::Lost if c.retry_battle => ("Try the rhythm again".into(),
            "D   F   J   K  on the beat     /     H  Toggle assist".into()),
        Phase::Lost => (format!("{stats}    /    {} pts", c.points), goal),
        Phase::Cleared => (format!("{} campaign points", c.score), stats),
        Phase::Victory => (format!("{} campaign points", c.score), "Three villages safe    /    All bell keepers home".into()),
        _ => return,
    };
    p.spawn(f.label(title, 2.95, stop.ink, true));
    p.spawn(f.label(hint, 2.12, CREAM, false));
}
