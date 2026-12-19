//! Bespoke hand-crafted HUD & UI for `gameplay_economy`.
//!
//! Styled as a warm editorial financial broadsheet + vintage glucometer +
//! crisp 4-lane arcade rhythm highway. Anchored to the top and right edges
//! so the dialogue box at the bottom always stays unobstructed.

use std::collections::VecDeque;

use bevy::prelude::*;
use shared_core::{config::PROJECT_NAME, BloodSugarLevel, DemoMoment, GameMode};

use crate::diabetes::{level_to_mg_dl, DiabetesState, GlycemicBand};
use crate::market::{CandyMarket, CommodityId};
use crate::rhythm::{
    EncounterOutcome, HitGrade, NoteState, RhythmCombatState, HIGHWAY_LOOKAHEAD_SECS, LANE_LABELS,
};
use crate::{CampaignActivity, DemoOnlyEconomy};

// Editorial apothecary / broadsheet palette.
const BG_INK: Color = Color::srgba(0.09, 0.08, 0.16, 0.95);
const BG_CARD: Color = Color::srgba(0.16, 0.13, 0.11, 0.95);
const BG_ROW_SELECTED: Color = Color::srgba(0.26, 0.21, 0.16, 0.96);
const BORDER_BRASS: Color = Color::srgb(0.72, 0.58, 0.43);
const BORDER_ALERT: Color = Color::srgb(0.86, 0.29, 0.21);
const TEXT_CREAM: Color = Color::srgb(0.95, 0.91, 0.83);
const TEXT_MUTED: Color = Color::srgb(0.71, 0.64, 0.53);
const COLOR_GAIN: Color = Color::srgb(0.36, 0.72, 0.35);
const COLOR_LOSS: Color = Color::srgb(0.86, 0.30, 0.22);
const COLOR_AMBER: Color = Color::srgb(0.89, 0.65, 0.24);
const COLOR_SLIME: Color = Color::srgb(0.68, 0.88, 0.26);
const COCOA: Color = Color::srgba(0.095, 0.087, 0.174, 0.95);
const ICING: Color = Color::srgb(1., 0.948, 0.863);
const MINT: Color = Color::srgb(0.675, 0.804, 0.75);
const CHERRY: Color = Color::srgb(0.916, 0.618, 0.686);
const SPARK_BARS: usize = 10;
const COLOR_LANE_ACCENT: [Color; 4] = [
    Color::srgb(0.80, 0.39, 0.46),   // D: Cherry Red
    Color::srgb(0.90, 0.717, 0.432), // F: Lemon Yellow
    Color::srgb(0.48, 0.72, 0.53),   // J: Sour Green
    Color::srgb(0.48, 0.61, 0.81),   // K: Blue Raspberry
];

const MAX_RENDERED_NOTES: usize = 24;
const HIGHWAY_WIDTH_PX: f32 = 280.0;
const HIGHWAY_HEIGHT_PX: f32 = 230.0;
const RECEPTOR_Y_PX: f32 = 188.0;
const LANE_WIDTH_PX: f32 = HIGHWAY_WIDTH_PX / 4.0;

fn hud_font(px: f32) -> TextFont {
    TextFont::from_font_size(FontSize::Px(px))
}

#[derive(Component)]
struct GlucometerReadoutText;
#[derive(Component)]
struct GlucometerFillBar;
#[derive(Component)]
struct GlucometerMetaText;
#[derive(Component)]
struct GlucometerPanel;

#[derive(Component)]
struct MarketPanelRoot;
#[derive(Component)]
struct MarketHeaderText;
#[derive(Component)]
struct MarketRowNode(usize);
#[derive(Component)]
struct MarketRowText(usize, [Entity; SPARK_BARS]);
#[derive(Component)]
struct SparkBar;
#[derive(Component)]
struct MarketHeadlineText;
#[derive(Component)]
struct MarketStatusText;

#[derive(Component)]
struct RhythmPanelRoot;
#[derive(Component)]
struct RhythmEnemyTitleText;
#[derive(Component)]
struct RhythmEnemyHpFill;
#[derive(Component)]
struct RhythmSlimeFill;
#[derive(Component)]
struct RhythmShieldFill;
#[derive(Component)]
struct RhythmStatsText;
#[derive(Component)]
struct RhythmJudgeBannerText;
#[derive(Component)]
struct RhythmNoteNode(usize);
#[derive(Component)]
struct RhythmReceptorNode(usize);
#[derive(Component)]
struct LaneGlow(usize);

#[derive(Component)]
struct GameOverOverlayRoot;
#[derive(Component)]
struct GameOverBodyText;

/// Render a compact Unicode sparkline from a rolling price history.
pub fn format_sparkline(history: &VecDeque<f32>, bars: usize) -> String {
    const GLYPHS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    spark_levels(history, bars).map(|i| GLYPHS[i]).collect()
}

fn spark_levels(
    history: &VecDeque<f32>,
    bars: usize,
) -> impl DoubleEndedIterator<Item = usize> + '_ {
    let slice_start = history.len().saturating_sub(bars);
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &v in history.iter().skip(slice_start) {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let span = (max_v - min_v).max(1e-3);
    history.iter().skip(slice_start).map(move |&v| {
        let norm = ((v - min_v) / span).clamp(0.0, 1.0);
        (norm * 7.0).round() as usize
    })
}

#[derive(Component)]
pub(crate) struct EconomyPanel;

pub struct GameplayUiPlugin;

impl Plugin for GameplayUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_gameplay_hud).add_systems(
            Update,
            (
                update_glucometer_ui,
                update_market_ui,
                update_rhythm_ui,
                update_game_over_ui,
                glow_lanes,
            )
                .after(crate::EconomyUpdate)
                .run_if(|host: Option<Res<DemoOnlyEconomy>>, mode: Res<GameMode>| {
                    matches!(
                        crate::activity(host.as_deref(), *mode),
                        None | Some(CampaignActivity::Market | CampaignActivity::Battle)
                    )
                }),
        );
        app.add_systems(
            PostUpdate,
            sync_hosted_panels
                .run_if(resource_exists::<crate::DemoOnlyEconomy>)
                .before(bevy::ui::UiSystems::Layout),
        );
    }
}

// Observe the final mode after Update, even when Escape and the HUD systems
// ran in the opposite order. Hide the entire subtree before UI layout.
#[allow(clippy::type_complexity)]
fn sync_hosted_panels(
    mode: Res<GameMode>,
    moment: Res<DemoMoment>,
    host: Res<DemoOnlyEconomy>,
    market: Res<CandyMarket>,
    mut panels: Query<
        (
            &mut Node,
            Has<GlucometerPanel>,
            Has<RhythmPanelRoot>,
            Has<MarketPanelRoot>,
        ),
        With<EconomyPanel>,
    >,
) {
    let show = *mode == GameMode::Demo
        && !host.hidden
        && !matches!(*moment, DemoMoment::TitleCard | DemoMoment::EndCard);
    let show_meter = matches!(
        *moment,
        DemoMoment::RhythmEncounter | DemoMoment::MarketCrash
    );
    for (mut panel, meter, rhythm, ledger) in &mut panels {
        let campaign_panel = *mode == GameMode::Full
            && !host.hidden
            && match host.campaign {
                CampaignActivity::Market => meter || ledger,
                CampaignActivity::Battle => meter || rhythm,
                _ => false,
            };
        let display = if campaign_panel || (show && (!meter || show_meter)) {
            Display::Flex
        } else {
            Display::None
        };
        if panel.display != display {
            panel.display = display;
        }
        // M can bring up the board mid-encounter. Give it the right column.
        if rhythm {
            let (left, right, margin) = if *mode == GameMode::Demo && market.terminal_open {
                (Val::Percent(50.), Val::Auto, UiRect::left(Val::Px(-180.)))
            } else {
                (Val::Auto, Val::Vw(2.5), UiRect::ZERO)
            };
            if panel.right != right {
                panel.left = left;
                panel.right = right;
                panel.margin = margin;
            }
        }
    }
}

fn spawn_gameplay_hud(
    mut commands: Commands,
    host: Option<Res<DemoOnlyEconomy>>,
    assets: Option<Res<AssetServer>>,
) {
    let hosted = host.is_some();
    let display: Option<Handle<Font>> =
        host.and_then(|_| assets.map(|server| server.load("fonts/LilitaOne.ttf")));
    let heading = |px| match &display {
        Some(font) => hud_font(px + 4.).with_font(font.clone()),
        None => hud_font(px),
    };
    let bg = if hosted { COCOA } else { BG_INK };
    let trim = if hosted { ICING } else { BORDER_BRASS };
    let edge = if hosted { Val::Vw(2.5) } else { Val::Px(16.) };
    let top = if hosted { Val::Vh(10.) } else { Val::Px(14.) };
    let radius = if hosted {
        BorderRadius::px(16., 16., 16., 16.)
    } else {
        default()
    };
    // 1. Top-Left Vintage Glucometer & Quick Bar.
    commands
        .spawn((
            GlucometerPanel,
            EconomyPanel,
            Node {
                position_type: PositionType::Absolute,
                top,
                left: edge,
                border_radius: radius,
                width: Val::Px(348.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(2.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(trim),
            GlobalZIndex(20),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(if hosted {
                    "Sugar meter".to_string()
                } else {
                    format!("GLYCO-METER // {PROJECT_NAME}")
                }),
                heading(11.0),
                TextColor(if hosted { ICING } else { TEXT_MUTED }),
            ));
            parent.spawn((
                GlucometerReadoutText,
                Text::new("110 mg/dL  [STEADY]"),
                hud_font(17.0),
                TextColor(TEXT_CREAM),
            ));
            // Bar track.
            parent
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(10.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(BG_CARD),
                    BorderColor::all(BORDER_BRASS),
                ))
                .with_children(|track| {
                    track.spawn((
                        GlucometerFillBar,
                        Node {
                            width: Val::Percent(8.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(COLOR_GAIN),
                    ));
                });
            parent.spawn((
                GlucometerMetaText,
                Text::new("Tea [I]: 2  |  Cash: $1000  |  [M] Board [E] Battle [Q] Gun"),
                hud_font(11.5),
                TextColor(TEXT_MUTED),
            ));
        });

    // 2. Right-Side Confectionery Board (Candy Stock Market Ledger).
    commands
        .spawn((
            MarketPanelRoot,
            EconomyPanel,
            Node {
                position_type: PositionType::Absolute,
                top,
                right: edge,
                border_radius: radius,
                width: Val::Px(424.0),
                padding: UiRect::all(Val::Px(12.0)),
                border: UiRect::all(Val::Px(2.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(trim),
            Visibility::Hidden,
            GlobalZIndex(25),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(if hosted {
                    "Confectionery exchange"
                } else {
                    "THE CONFECTIONERY BOARD // LIVE EXCHANGE"
                }),
                heading(13.0),
                TextColor(COLOR_AMBER),
            ));
            parent.spawn((
                MarketHeaderText,
                Text::new("Cash $1000.00 | Net $1000.00 | P&L +$0.00"),
                hud_font(12.0),
                TextColor(TEXT_CREAM),
            ));

            for idx in 0..CommodityId::ALL.len() {
                parent
                    .spawn((
                        MarketRowNode(idx),
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                            border: UiRect::bottom(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(BG_CARD),
                        BorderColor::all(Color::srgba(0.45, 0.37, 0.28, 0.35)),
                    ))
                    .with_children(|row| {
                        // The default font lacks block glyphs. Draw the history once
                        // as a row of bars and update only their heights.
                        let bars = std::array::from_fn(|i| {
                            row.spawn((
                                SparkBar,
                                Node {
                                    position_type: PositionType::Absolute,
                                    right: Val::Px(8. + 8. * i as f32),
                                    bottom: Val::Px(4.),
                                    width: Val::Px(5.),
                                    height: Val::Px(0.),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(if hosted { MINT } else { COLOR_AMBER }),
                            ))
                            .id()
                        });
                        row.spawn((
                            MarketRowText(idx, bars),
                            Text::new(""),
                            hud_font(12.0),
                            TextColor(TEXT_CREAM),
                        ));
                    });
            }

            parent
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(6.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(3.0),
                        ..default()
                    },
                    BackgroundColor(BG_CARD),
                    BorderColor::all(BORDER_BRASS),
                ))
                .with_children(|wire| {
                    wire.spawn((
                        MarketHeadlineText,
                        Text::new("WIRE: Opening bell."),
                        hud_font(11.5),
                        TextColor(COLOR_AMBER),
                    ));
                    wire.spawn((
                        MarketStatusText,
                        Text::new("1-6 Select | B Buy 1 | X Buy 5 | V Sell 1 | U Upgrade | I Tea"),
                        hud_font(11.0),
                        TextColor(TEXT_MUTED),
                    ));
                });
        });

    // 3. Center-Upper 4-Lane Rhythm Combat Highway (leaves bottom dialogue band clear).
    commands
        .spawn((
            RhythmPanelRoot,
            EconomyPanel,
            Node {
                position_type: PositionType::Absolute,
                top: if hosted { top } else { Val::Px(16.) },
                border_radius: radius,
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-180.0)),
                width: Val::Px(360.0),
                padding: UiRect::all(Val::Px(12.0)),
                border: UiRect::all(Val::Px(2.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(trim),
            Visibility::Hidden,
            GlobalZIndex(30),
        ))
        .with_children(|parent| {
            parent.spawn((
                RhythmEnemyTitleText,
                Text::new("Glaze Herald Scout"),
                heading(14.0),
                TextColor(TEXT_CREAM),
            ));

            // Alien HP bar.
            parent
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(10.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(BG_CARD),
                    BorderColor::all(BORDER_BRASS),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        RhythmEnemyHpFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(COLOR_LOSS),
                    ));
                });

            // Caramel Railgun Charge + Player Shield dual strip.
            parent
                .spawn(Node {
                    width: Val::Percent(100.0),
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: Val::Percent(50.0),
                            height: Val::Px(7.0),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(BG_CARD),
                        BorderColor::all(BORDER_BRASS),
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            RhythmSlimeFill,
                            Node {
                                width: Val::Percent(0.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(COLOR_SLIME),
                        ));
                    });

                    row.spawn((
                        Node {
                            width: Val::Percent(50.0),
                            height: Val::Px(7.0),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(BG_CARD),
                        BorderColor::all(BORDER_BRASS),
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            RhythmShieldFill,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(COLOR_GAIN),
                        ));
                    });
                });

            parent.spawn((
                RhythmStatsText,
                Text::new("[Q] Licorice-Laser Beam Mk.1 | COMBO 0x | ACC 100%"),
                hud_font(11.5),
                TextColor(TEXT_MUTED),
            ));

            // 4-Lane Highway Box.
            parent
                .spawn((
                    Node {
                        width: Val::Px(HIGHWAY_WIDTH_PX),
                        height: Val::Px(HIGHWAY_HEIGHT_PX),
                        border: UiRect::all(Val::Px(1.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(BG_CARD),
                    BorderColor::all(BORDER_BRASS),
                ))
                .with_children(|highway| {
                    // Hit receptor pads at bottom of highway.
                    for lane in 0..4 {
                        if hosted {
                            highway.spawn((
                                LaneGlow(lane),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(lane as f32 * LANE_WIDTH_PX + 6.),
                                    width: Val::Px(LANE_WIDTH_PX - 12.),
                                    height: Val::Percent(100.),
                                    ..default()
                                },
                                BackgroundColor(COLOR_LANE_ACCENT[lane].with_alpha(0.12)),
                            ));
                        }
                        highway
                            .spawn((
                                RhythmReceptorNode(lane),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(lane as f32 * LANE_WIDTH_PX + 6.0),
                                    top: Val::Px(RECEPTOR_Y_PX),
                                    width: Val::Px(LANE_WIDTH_PX - 12.0),
                                    height: Val::Px(30.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    border_radius: if hosted {
                                        BorderRadius::MAX
                                    } else {
                                        default()
                                    },
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(BG_INK),
                                BorderColor::all(COLOR_LANE_ACCENT[lane]),
                            ))
                            .with_children(|pad| {
                                pad.spawn((
                                    Text::new(LANE_LABELS[lane]),
                                    hud_font(14.0),
                                    TextColor(TEXT_CREAM),
                                ));
                            });
                    }

                    // Pre-allocated note pool (zero per-frame spawn churn).
                    for idx in 0..MAX_RENDERED_NOTES {
                        highway.spawn((
                            RhythmNoteNode(idx),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(-40.0),
                                width: Val::Px(LANE_WIDTH_PX - 16.0),
                                height: Val::Px(16.0),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: if hosted { BorderRadius::MAX } else { default() },
                                ..default()
                            },
                            BackgroundColor(COLOR_SLIME),
                            BorderColor::all(TEXT_CREAM),
                            Visibility::Hidden,
                        ));
                    }
                });

            parent.spawn((
                RhythmJudgeBannerText,
                Text::new("[Q] Switch Gun | [U] Upgrade | D / F / J / K ON THE BEAT"),
                hud_font(12.5),
                TextColor(COLOR_AMBER),
            ));
        });

    // 4. Diabetes Game Over Modal (Full mode only).
    commands
        .spawn((
            GameOverOverlayRoot,
            EconomyPanel,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(22.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-210.0)),
                width: Val::Px(420.0),
                padding: UiRect::all(Val::Px(20.0)),
                border: UiRect::all(Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            },
            BackgroundColor(BG_INK),
            BorderColor::all(BORDER_ALERT),
            Visibility::Hidden,
            GlobalZIndex(60),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("DIABETIC CRISIS // 400+ mg/dL"),
                hud_font(20.0),
                TextColor(COLOR_LOSS),
            ));
            parent.spawn((
                GameOverBodyText,
                Text::new(""),
                hud_font(13.5),
                TextColor(TEXT_CREAM),
            ));
        });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_glucometer_ui(
    host: Option<Res<DemoOnlyEconomy>>,
    sugar: Res<BloodSugarLevel>,
    diabetes: Res<DiabetesState>,
    market: Res<CandyMarket>,
    mode: Res<GameMode>,
    mut readout_q: Query<
        (&mut Text, &mut TextColor),
        (With<GlucometerReadoutText>, Without<GlucometerMetaText>),
    >,
    mut meta_q: Query<&mut Text, (With<GlucometerMetaText>, Without<GlucometerReadoutText>)>,
    mut bar_q: Query<(&mut Node, &mut BackgroundColor), With<GlucometerFillBar>>,
    mut panel_q: Query<&mut BorderColor, With<GlucometerPanel>>,
) {
    let activity = crate::activity(host.as_deref(), *mode);
    let mg = level_to_mg_dl(sugar.0);
    let band_color = match diabetes.band {
        GlycemicBand::Stable => {
            if host.is_some() {
                MINT
            } else {
                COLOR_GAIN
            }
        }
        GlycemicBand::Elevated => COLOR_AMBER,
        GlycemicBand::Warning => Color::srgb(0.92, 0.50, 0.20),
        GlycemicBand::Critical | GlycemicBand::GameOver => {
            if host.is_some() {
                CHERRY
            } else {
                COLOR_LOSS
            }
        }
    };

    if let Ok((mut text, mut color)) = readout_q.single_mut() {
        let next = if activity.is_some() {
            format!(
                "{:.0}%    {}",
                (sugar.0 * 100.).floor(),
                diabetes.band.label()
            )
        } else {
            format!("{mg} mg/dL  [{}]", diabetes.band.label())
        };
        if text.0 != next {
            text.0 = next;
        }
        color.0 = band_color;
    }

    if let Ok((mut node, mut bg)) = bar_q.single_mut() {
        node.width = Val::Percent((sugar.0.clamp(0.0, 1.0) * 100.0).max(2.0));
        bg.0 = band_color;
    }

    if let Ok(mut border) = panel_q.single_mut() {
        let pulsing_alert = matches!(
            diabetes.band,
            GlycemicBand::Critical | GlycemicBand::GameOver
        ) && ((diabetes.pulse_timer * 5.0) as i32) % 2 == 0;
        border.set_all(if pulsing_alert {
            BORDER_ALERT
        } else if host.is_some() {
            ICING
        } else {
            BORDER_BRASS
        });
    }

    if let Ok(mut meta) = meta_q.single_mut() {
        let next = if activity == Some(CampaignActivity::Market) {
            format!(
                "I  Tea ({})    C  {}    Cash ${:.0}",
                diabetes.bitter_tea_doses,
                if market.packed_snack {
                    "Snack ready"
                } else {
                    "Snack $12"
                },
                market.cash
            )
        } else if activity == Some(CampaignActivity::Battle) {
            "Misses raise sugar. At 100% the run ends.".into()
        } else if host.is_some() {
            format!(
                "Tea [I] {}   Cash ${:.0}   Board [M]",
                diabetes.bitter_tea_doses, market.cash
            )
        } else {
            let mode_tag = if *mode == GameMode::Demo {
                "DEMO"
            } else {
                "FULL"
            };
            format!(
                "{mode_tag} | Tea [I]: {} | Cash: ${:.0} | [M] Board [E] Battle [Q] Gun",
                diabetes.bitter_tea_doses, market.cash
            )
        };
        if meta.0 != next {
            meta.0 = next;
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_market_ui(
    mode: Res<GameMode>,
    combat: Res<RhythmCombatState>,
    host: Option<Res<DemoOnlyEconomy>>,
    mut bars: Query<&mut Node, With<SparkBar>>,
    market: Res<CandyMarket>,
    mut root_q: Query<&mut Visibility, With<MarketPanelRoot>>,
    mut header_q: Query<
        &mut Text,
        (
            With<MarketHeaderText>,
            Without<MarketRowText>,
            Without<MarketHeadlineText>,
            Without<MarketStatusText>,
        ),
    >,
    mut row_bg_q: Query<(&MarketRowNode, &mut BackgroundColor)>,
    mut row_text_q: Query<
        (&MarketRowText, &mut Text, &mut TextColor),
        (
            Without<MarketHeaderText>,
            Without<MarketHeadlineText>,
            Without<MarketStatusText>,
        ),
    >,
    mut headline_q: Query<
        &mut Text,
        (
            With<MarketHeadlineText>,
            Without<MarketHeaderText>,
            Without<MarketRowText>,
            Without<MarketStatusText>,
        ),
    >,
    mut status_q: Query<
        &mut Text,
        (
            With<MarketStatusText>,
            Without<MarketHeaderText>,
            Without<MarketRowText>,
            Without<MarketHeadlineText>,
        ),
    >,
) {
    if let Ok(mut vis) = root_q.single_mut() {
        *vis = if market.terminal_open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if !market.terminal_open {
        return;
    }

    if let Ok(mut header) = header_q.single_mut() {
        let pnl = market.realized_pnl + market.unrealized_pnl();
        let sign = if pnl >= 0.0 { "+" } else { "-" };
        let next = format!(
            "Cash ${:.2}  |  Net ${:.2}  |  P&L {}${:.2}",
            market.cash,
            market.net_worth(),
            sign,
            pnl.abs()
        );
        if header.0 != next {
            header.0 = next;
        }
    }

    for (row_idx, mut bg) in &mut row_bg_q {
        bg.0 = if row_idx.0 == market.selected {
            BG_ROW_SELECTED
        } else {
            BG_CARD
        };
    }

    for (row_idx, mut text, mut color) in &mut row_text_q {
        let idx = row_idx.0;
        let c = &market.commodities[idx];
        let pct = c.pct_from_open();
        let sign = if pct >= 0.0 { "+" } else { "" };
        let mut levels = spark_levels(&c.history, SPARK_BARS).rev();
        for &bar in &row_idx.1 {
            let height = Val::Px(levels.next().map_or(0., |i| 2. + i as f32 * 1.8));
            if let Ok(mut node) = bars.get_mut(bar) {
                if node.height != height {
                    node.height = height;
                }
            }
        }
        let qty = market.holdings[idx];
        let cursor = if idx == market.selected { ">" } else { " " };
        let next = format!(
            "{cursor}[{}] {:4}  ${:6.2}  {}{:5.1}%  x{}",
            idx + 1,
            c.id.ticker(),
            c.price,
            sign,
            pct,
            qty
        );
        if text.0 != next {
            text.0 = next;
        }
        color.0 = if pct > 1.0 {
            if host.is_some() {
                MINT
            } else {
                COLOR_GAIN
            }
        } else if pct < -1.0 {
            if host.is_some() {
                CHERRY
            } else {
                COLOR_LOSS
            }
        } else {
            TEXT_CREAM
        };
    }

    if let Ok(mut h) = headline_q.single_mut() {
        let next = format!("WIRE: {}", market.latest_headline());
        if h.0 != next {
            h.0 = next;
        }
    }
    if let Ok(mut s) = status_q.single_mut() {
        if crate::activity(host.as_deref(), *mode).is_some() {
            let upgrade = if combat.weapon_tier >= crate::rhythm::MAX_WEAPON_TIER {
                "Fully upgraded".into()
            } else {
                format!(
                    "U  Upgrade ${:.0}",
                    crate::rhythm::weapon_upgrade_cost(combat.weapon_tier)
                )
            };
            let next = format!(
                "1-6 Select    B Buy 1    X Buy 5    V Sell 1\nQ  {} Mk.{}     {}\n{}",
                combat.equipped_weapon.name(),
                combat.weapon_tier,
                upgrade,
                market.status_note
            );
            if s.0 != next {
                s.0 = next;
            }
        } else if s.0 != market.status_note {
            s.0 = market.status_note.clone();
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_rhythm_ui(
    host: Option<Res<DemoOnlyEconomy>>,
    combat: Res<RhythmCombatState>,
    mut root_q: Query<&mut Visibility, (With<RhythmPanelRoot>, Without<RhythmNoteNode>)>,
    mut title_q: Query<
        &mut Text,
        (
            With<RhythmEnemyTitleText>,
            Without<RhythmStatsText>,
            Without<RhythmJudgeBannerText>,
        ),
    >,
    mut stats_q: Query<
        &mut Text,
        (
            With<RhythmStatsText>,
            Without<RhythmEnemyTitleText>,
            Without<RhythmJudgeBannerText>,
        ),
    >,
    mut banner_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<RhythmJudgeBannerText>,
            Without<RhythmEnemyTitleText>,
            Without<RhythmStatsText>,
        ),
    >,
    mut hp_q: Query<
        &mut Node,
        (
            With<RhythmEnemyHpFill>,
            Without<RhythmSlimeFill>,
            Without<RhythmShieldFill>,
            Without<RhythmNoteNode>,
        ),
    >,
    mut slime_q: Query<
        &mut Node,
        (
            With<RhythmSlimeFill>,
            Without<RhythmEnemyHpFill>,
            Without<RhythmShieldFill>,
            Without<RhythmNoteNode>,
        ),
    >,
    mut shield_q: Query<
        &mut Node,
        (
            With<RhythmShieldFill>,
            Without<RhythmEnemyHpFill>,
            Without<RhythmSlimeFill>,
            Without<RhythmNoteNode>,
        ),
    >,
    mut receptor_q: Query<(&RhythmReceptorNode, &mut BackgroundColor)>,
    mut note_q: Query<
        (
            &RhythmNoteNode,
            &mut Node,
            &mut BackgroundColor,
            &mut Visibility,
        ),
        (
            Without<RhythmPanelRoot>,
            Without<RhythmReceptorNode>,
            Without<RhythmEnemyHpFill>,
            Without<RhythmSlimeFill>,
            Without<RhythmShieldFill>,
        ),
    >,
) {
    let Some(enc) = combat.active.as_ref() else {
        if let Ok(mut vis) = root_q.single_mut() {
            *vis = Visibility::Hidden;
        }
        return;
    };

    if let Ok(mut vis) = root_q.single_mut() {
        *vis = Visibility::Visible;
    }

    if let Ok(mut title) = title_q.single_mut() {
        let next = if host.is_some() {
            format!(
                "{}  {} [{}]",
                enc.alien_name,
                match enc.targeted_color {
                    crate::rhythm::CandyColor::LemonYellow => "Lemon",
                    color => color.label(),
                },
                enc.targeted_color.key_label()
            )
        } else {
            format!(
                "{} [TARGETING: {} ({})] -- {}",
                enc.alien_name,
                enc.targeted_color.label().to_uppercase(),
                enc.targeted_color.key_label(),
                enc.alien_subtitle
            )
        };
        if title.0 != next {
            title.0 = next;
        }
    }

    if let Ok(mut stats) = stats_q.single_mut() {
        let mode_hint = if enc.auto_play {
            "AUTO (D/F/J/K takes over)"
        } else {
            "LIVE"
        };
        let next = if enc.campaign {
            let assist = if enc.auto_play {
                "Assist on"
            } else {
                "Assist off"
            };
            format!(
                "Shield {:.0}    Combo {}x    {:.0}%    {:06} pts\nD F J K   H  {}   [ ]  {:+.0} ms",
                enc.player_shield, enc.combo, enc.accuracy_pct(), enc.score, assist,
                combat.judge_offset_secs * 1000.
            )
        } else {
            format!(
                "[Q] {} Mk.{} | COMBO {}x | ACC {:.0}% | {}",
                combat.equipped_weapon.name(),
                combat.weapon_tier,
                enc.combo,
                enc.accuracy_pct(),
                mode_hint
            )
        };
        if stats.0 != next {
            stats.0 = next;
        }
    }

    if let Ok(mut hp) = hp_q.single_mut() {
        let pct = (enc.alien_hp / enc.alien_max_hp.max(1.0)).clamp(0.0, 1.0) * 100.0;
        hp.width = Val::Percent(pct);
    }
    if let Ok(mut slime) = slime_q.single_mut() {
        slime.width = Val::Percent((enc.slime_charge.clamp(0.0, 1.0)) * 100.0);
    }
    if let Ok(mut shield) = shield_q.single_mut() {
        let pct = (enc.player_shield / enc.player_max_shield.max(1.0)).clamp(0.0, 1.0) * 100.0;
        shield.width = Val::Percent(pct);
    }

    for (rec, mut bg) in &mut receptor_q {
        let flash = enc.lane_flash[rec.0];
        bg.0 = if flash > 0.0 {
            COLOR_LANE_ACCENT[rec.0]
        } else {
            BG_INK
        };
    }

    if let Ok((mut text, mut color)) = banner_q.single_mut() {
        let (next, col) = if enc.outcome == EncounterOutcome::Won {
            (
                format!("{} +${:.0}", enc.last_action_callout, enc.bounty),
                COLOR_SLIME,
            )
        } else if enc.outcome == EncounterOutcome::Lost {
            (enc.last_action_callout.clone(), COLOR_LOSS)
        } else if enc.campaign && enc.using_fallback_chart {
            ("Waiting for the band".into(), ICING)
        } else if enc.campaign && enc.last_judgment.is_none() && enc.score == 0 && enc.misses == 0 {
            let first = enc
                .beatmap
                .notes
                .first()
                .map(|n| enc.beatmap.note_time(n))
                .unwrap_or(0.);
            let count = ((first - enc.song_time_secs) / enc.beatmap.secs_per_beat())
                .ceil()
                .max(0.);
            if count > 0. {
                (format!("Count in   {count:.0}"), MINT)
            } else {
                ("Tap!".into(), ICING)
            }
        } else if enc.slime_banner_timer > 0.0 {
            (enc.last_action_callout.clone(), COLOR_SLIME)
        } else if let Some((grade, _)) = enc.last_judgment {
            (
                format!("{} // {}", grade.label(), enc.last_action_callout),
                match grade {
                    HitGrade::Perfect => COLOR_SLIME,
                    HitGrade::Good => COLOR_AMBER,
                    HitGrade::Bad => Color::srgb(0.90, 0.50, 0.22),
                    HitGrade::Miss => COLOR_LOSS,
                },
            )
        } else if enc.campaign {
            (
                format!(
                    "Best streak {}x     Bonus [{}]",
                    enc.max_combo,
                    enc.targeted_color.key_label()
                ),
                ICING,
            )
        } else if host.is_some() {
            ("Q  Switch   U  Upgrade   D F J K  Play".to_string(), ICING)
        } else {
            (
                "[Q] Switch Gun | [U] Upgrade | D / F / J / K ON THE BEAT".to_string(),
                TEXT_MUTED,
            )
        };
        if text.0 != next {
            text.0 = next;
        }
        color.0 = col;
    }

    // Collect currently visible pending notes on the highway.
    let mut visible_notes = [(0u8, 0f32); MAX_RENDERED_NOTES];
    let mut count = 0;
    for (idx, note) in enc.beatmap.notes.iter().enumerate() {
        if enc.note_states[idx] != NoteState::Pending {
            continue;
        }
        let time_until = enc.beatmap.note_time(note) - enc.song_time_secs;
        if time_until > HIGHWAY_LOOKAHEAD_SECS {
            break;
        }
        if time_until >= -0.2 {
            let progress = 1.0 - (time_until / HIGHWAY_LOOKAHEAD_SECS) as f32;
            // Center the 16 px candy in its 30 px receptor on the beat.
            let y_px = progress * (RECEPTOR_Y_PX + if enc.campaign { 7. } else { 0. });
            visible_notes[count] = (note.lane.min(3), y_px);
            count += 1;
            if count >= MAX_RENDERED_NOTES {
                break;
            }
        }
    }

    for (slot, mut node, mut bg, mut vis) in &mut note_q {
        if let Some(&(lane, y_px)) = visible_notes[..count].get(slot.0) {
            node.left = Val::Px(lane as f32 * LANE_WIDTH_PX + 8.0);
            node.top = Val::Px(y_px);
            bg.0 = COLOR_LANE_ACCENT[lane as usize];
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn update_game_over_ui(
    mode: Res<GameMode>,
    diabetes: Res<DiabetesState>,
    market: Res<CandyMarket>,
    mut root_q: Query<&mut Visibility, With<GameOverOverlayRoot>>,
    mut body_q: Query<&mut Text, With<GameOverBodyText>>,
) {
    let show = *mode == GameMode::Full && diabetes.is_game_over();
    if let Ok(mut vis) = root_q.single_mut() {
        *vis = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if !show {
        return;
    }
    if let Ok(mut body) = body_q.single_mut() {
        let next = format!(
            "Cause of spike: {}\nPeak blood sugar: {} mg/dL\nFinal Net Worth: ${:.2}\n\nPress [R] to steady your pulse and start a fresh run.",
            diabetes.last_cause,
            level_to_mg_dl(diabetes.peak_level),
            market.net_worth()
        );
        if body.0 != next {
            body.0 = next;
        }
    }
}

// The four existing lane backgrounds pulse on the beat. No per-hit entities.
fn glow_lanes(combat: Res<RhythmCombatState>, mut lanes: Query<(&LaneGlow, &mut BackgroundColor)>) {
    let Some(enc) = combat.active.as_ref() else {
        return;
    };
    let phase = (enc.song_time_secs / enc.beatmap.secs_per_beat()).rem_euclid(1.) as f32;
    for (lane, mut color) in &mut lanes {
        let accent = COLOR_LANE_ACCENT[lane.0];
        let alpha = if enc.campaign {
            let beat = (1. - 4. * phase).max(0.);
            let burst = (enc.lane_flash[lane.0] / 0.16).clamp(0., 1.);
            0.10 + 0.07 * beat + 0.42 * burst * burst
        } else {
            0.12
        };
        let next = accent.with_alpha(alpha);
        if color.0 != next {
            color.0 = next;
        }
    }
}
