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

const INK: u32 = 0x502439;
const CREAM: u32 = 0xfff3d2;
const MILK: u32 = 0xfffcf0;
const JAM: u32 = 0xb42447;
const MINT: u32 = 0x11635e;
const GOLD: u32 = 0xffc451;
const BISCUIT: u32 = 0xeac99b;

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
        ink: JAM,
        tint: 0xffd9d4,
        parcel: "Hot berry jam",
        dispatch: "The Glaze stole our bell crew! Baker Pella saw a trail of sugar ice. Fly her hot jam to the bridge to melt a path.",
        market: "Pella found a bell rope in the thaw. Its cut end smells of peppermint.",
        duel: "A Glaze patrol blocks the bridge. Pella taps a spoon on her jam pot. Follow her beat to break through!",
        rescue: "The bridge is clear! Across the river, a tiny bell rings from the frozen mill. Someone heard Pella.",
    },
    Stop {
        village: "Mint Mill",
        ink: MINT,
        tint: 0xc7eee0,
        parcel: "Peppermint oil",
        dispatch: "Wick the miller has a lift to Honeybell, but the Glaze froze his waterwheel. Take him a flask of mint oil.",
        market: "Wick oils the axle. A note drops from the lift. “All three of us are in the tower!”",
        duel: "The Glaze has jammed the gears. Wick sets the tempo with his wrench. Play along to free the wheel.",
        rescue: "The wheel turns! Wick sends the lift up with a copper kettle and a message for the crew. “Help is coming.”",
    },
    Stop {
        village: "Honeybell",
        ink: 0x8c4316,
        tint: 0xffe2a0,
        parcel: "Sun honey",
        dispatch: "Three shadows wave from the tower. The Glaze sealed the door with sugar ice. Fly sun honey up to Wick’s kettle.",
        market: "The kettle sings. A little hand knocks three times from inside the tower.",
        duel: "One last sheet of ice. Match the crew’s knocks to crack it while Pella pours the hot honey!",
        rescue: "The tower door swings wide. All three bell keepers tumble into the sunlight and race each other up the stairs.",
    },
];

fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

struct Faces {
    display: Handle<Font>,
    copy: Handle<Font>,
}

impl Faces {
    fn label(&self, text: impl Into<String>, size: f32, color: u32, display: bool) -> impl Bundle {
        let face = if display { &self.display } else { &self.copy };
        (
            Text::new(text.into()),
            TextFont::from_font_size(FontSize::VMin(size))
                .with_font(face.clone())
                .with_font_weight(FontWeight(if display { 400 } else { 820 })),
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
            self.label(copy, 2.5, INK, false),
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
        display: server.load("fonts/LilitaOne.ttf"),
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
                border_radius: BorderRadius::all(vmin(if playing { 2. } else { 3.25 })),
                border: UiRect::all(vmin(0.48)),
                ..default()
            },
            GlobalZIndex(15),
            BorderColor::all(rgb(if playing { CREAM } else { INK })),
            BackgroundColor(rgb(if playing { INK } else { CREAM })),
            BoxShadow::new(
                rgb(INK).with_alpha(0.65),
                px(0.),
                vmin(0.65),
                px(0.),
                px(0.),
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
                    BackgroundColor(rgb(if index < c.points { GOLD } else { 0x996376 })),
                ));
            }
        });
        let hint = if c.points >= c.goal {
            "Goal met! Finish the route"
        } else {
            "+1 per ring or saucer pop"
        };
        p.spawn(f.label(hint, 1.95, CREAM, false));
    });
}

fn map(p: &mut ChildSpawnerCommands, f: &Faces, c: &Campaign) {
    p.spawn(row()).with_children(|p| {
        // The dotted path runs behind the three sugar buttons.
        for i in 1..16 {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(100. * (4 + i) as f32 / 24.),
                    top: vmin(1.85),
                    width: vmin(0.72),
                    height: vmin(0.72),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(rgb(if i <= 8 * c.chapter { MINT } else { BISCUIT })),
            ));
        }
        for (i, stop) in ROUTE.iter().enumerate() {
            let current = i == c.chapter;
            let done = c.medals[i] > 0 || i < c.chapter || c.phase == Phase::Victory;
            let color = if current {
                stop.ink
            } else if done {
                MINT
            } else {
                INK
            };
            let fill = if done {
                GOLD
            } else if current {
                color
            } else {
                MILK
            };
            p.spawn(Node {
                width: percent(100. / 3.),
                align_items: AlignItems::Center,
                ..column(0.32, 0., 0.)
            })
            .with_children(|p| {
                p.spawn((
                    Node {
                        width: vmin(4.35),
                        height: vmin(4.35),
                        border_radius: BorderRadius::MAX,
                        border: UiRect::all(vmin(0.36)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BorderColor::all(rgb(if current || done { INK } else { BISCUIT })),
                    BackgroundColor(rgb(fill)),
                ))
                .with_children(|p| {
                    p.spawn(f.label(
                        (i + 1).to_string(),
                        2.7,
                        if current && !done { MILK } else { INK },
                        true,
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
        Phase::Victory => ("ROUTE COMPLETE", "All three bells!",
            "The crew rings three bright notes. Berry Bend and Mint Mill answer. At sunset, Pella saves the first slice of honey cake for you.",
            "Go home"),
        _ => return,
    };
    let ink = match c.phase {
        Phase::Lost => JAM,
        Phase::Cleared | Phase::Victory => MINT,
        _ => stop.ink,
    };
    // A row of piped icing across the lower edge of the chapter ribbon.
    p.spawn((
        Node {
            height: vmin(6.9),
            padding: UiRect::axes(vmin(2.85), px(0.)),
            border_radius: BorderRadius::new(vmin(2.74), vmin(2.74), px(0.), px(0.)),
            ..row()
        },
        BackgroundColor(rgb(ink)),
    ))
    .with_children(|p| {
        p.spawn(f.label(
            format!("CHAPTER  {} / 3", c.chapter + 1),
            2.15,
            CREAM,
            false,
        ));
        p.spawn(f.label(tag, 2.15, MILK, false));
        for i in 0..20 {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(i as f32 * 5.),
                    bottom: vmin(-0.62),
                    width: percent(5.),
                    height: vmin(1.75),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(rgb(ink)),
            ));
        }
    });
    p.spawn(column(1.65, 2.8, 2.45)).with_children(|p| {
        map(p, f, c);
        p.spawn(column(0.42, 0., 0.)).with_children(|p| {
            let size = if headline.chars().count() > 16 {
                4.2
            } else {
                5.65
            };
            p.spawn(f.label(headline, size, ink, true));
            f.body(p, story);
        });
        p.spawn((
            Node {
                border_radius: BorderRadius::all(vmin(1.65)),
                ..column(0.5, 1.8, 1.2)
            },
            BackgroundColor(rgb(stop.tint)),
        ))
        .with_children(|p| details(p, f, c, stop));
        if !c.message.is_empty() {
            p.spawn(f.label(&c.message, 2.12, INK, false));
        }
        if c.phase == Phase::Brief && c.resumed {
            p.spawn(f.label(
                "At checkpoint    /    Backspace twice to restart",
                2.12,
                INK,
                false,
            ));
        }
        p.spawn(row()).with_children(|p| {
            p.spawn((
                Node {
                    border_radius: BorderRadius::MAX,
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
                        border_radius: BorderRadius::MAX,
                        padding: UiRect::axes(vmin(1.1), vmin(0.3)),
                        ..default()
                    },
                    BackgroundColor(rgb(GOLD)),
                ))
                .with_children(|p| {
                    p.spawn(f.label("ENTER", 1.95, INK, false));
                });
                p.spawn(f.label(format!("{action}  "), 2.7, MILK, true));
            });
            if c.phase != Phase::Victory {
                p.spawn(f.label("ESC  Back to title", 2.04, INK, false));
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
    p.spawn(f.label(hint, 2.12, INK, false));
}
