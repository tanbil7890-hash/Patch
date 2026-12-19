//! Keep the story available from the menu and in the demo. Returning to the
//! courier run must release both the dialogue input lock and its full-screen UI.
use audio_narrative::{
    dialogue::{DialogueRunner, NarrativeSet},
    director::Director,
    ui::{UiAnim, UiPart},
};
use bevy::prelude::*;
use shared_core::{DemoClock, DialogueActive};
use world_3d_art::{narrative_enabled, WorldUpdate};

pub struct StoryMode;
impl Plugin for StoryMode {
    fn build(&self, app: &mut App) {
        app.configure_sets(Update, NarrativeSet::Director.run_if(narrative_enabled))
            .add_systems(PostStartup, (dress_dialogue, spawn_get_ready))
            .add_systems(Update, show_get_ready)
            .add_systems(
                Update,
                read_story.after(NarrativeSet::Dialogue).before(WorldUpdate),
            )
            .add_systems(Update, dress_cards.after(NarrativeSet::Ui))
            .add_systems(
                Update,
                synchronize.after(WorldUpdate).before(NarrativeSet::Ui),
            );
    }
}

// Use the current scene, including choices and hints. The chapter gate
// stays at chapter one in uninterrupted dialogue tests.
fn read_story(
    time: Res<Time>,
    runner: Res<DialogueRunner>,
    mut book: ResMut<world_3d_art::StoryShot>,
) {
    let id = runner.scene_id().unwrap_or_default();
    if book.scene != id {
        book.scene.clear();
        book.scene.push_str(id);
        // A dialogue chain can contain many camera cuts. Its clock keeps
        // running across jumps, but each new shot needs its own start.
        book.seconds = 0.;
    } else if !id.is_empty() {
        book.seconds += time.delta_secs();
    }
    book.line = runner.index;
}

fn synchronize(
    mode: Res<shared_core::GameMode>,
    flight: Res<world_3d_art::Flight>,
    campaign: Res<world_3d_art::CampaignView>,
    mut visible: Local<Option<bool>>,
    mut runner: ResMut<DialogueRunner>,
    mut active: ResMut<DialogueActive>,
    mut director: ResMut<Director>,
    mut anim: ResMut<UiAnim>,
    mut clock: ResMut<DemoClock>,
) {
    let show = narrative_enabled(mode, flight, campaign);
    if *visible == Some(show) {
        return;
    }
    *visible = Some(show);
    if !show {
        *runner = default();
        *active = default();
        *director = default();
        *anim = default();
        clock.hold = false;
    }
}

// Retain the writer's typewriter timing and authored text. Use the same
// lettering and chocolate/cream palette as the menu and flight HUD.
fn dress_dialogue(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut parts: Query<(Entity, &UiPart, Option<&mut Node>, Option<&mut TextFont>)>,
) {
    use bevy::text::{FontSize, FontWeight};
    let copy = assets.load("fonts/Nunito.ttf");
    let display = assets.load("fonts/LilitaOne.ttf");
    for (entity, tag, node, font) in &mut parts {
        if let Some(mut font) = font {
            let (size, headline) = match tag {
                UiPart::CardTitle => (4.75, true),
                UiPart::CardLine(_) => (2.68, false),
                UiPart::NameText => (3.03, true),
                UiPart::Body | UiPart::BodyHidden => (3.25, false),
                UiPart::MoodText => (1.99, false),
                _ => (2.48, false),
            };
            *font = TextFont::from_font_size(FontSize::VMin(size))
                .with_font(if headline {
                    display.clone()
                } else {
                    copy.clone()
                })
                .with_font_weight(FontWeight(if headline { 400 } else { 785 }));
        }
        let Some(mut node) = node else {
            continue;
        };
        match tag {
            UiPart::Card => {
                commands
                    .entity(entity)
                    .remove::<BackgroundGradient>()
                    .insert((
                        BorderColor::all(ICING),
                        BoxShadow::new(GINGER_SHADOW, px(0.), vmin(0.76), px(0.), px(0.)),
                    ));
                node.width = vw(39.);
                node.height = Val::Auto;
                node.left = vw(3.5);
                node.top = vh(55.);
                node.padding = UiRect::axes(vmin(3.6), vmin(2.45));
                node.row_gap = vmin(0.82);
                node.border = UiRect::all(vmin(0.62));
                node.border_radius = BorderRadius::all(vmin(3.5));
                commands.entity(entity).with_children(|p| icing_drips(p));
            }
            UiPart::BoxPanel | UiPart::BoxShadow | UiPart::Bark => {
                node.border_radius = BorderRadius::all(vmin(2.36));
                if *tag == UiPart::BoxPanel {
                    // A gingerbread slab with a thick ring of royal icing,
                    // and a few drips hanging off the top edge.
                    commands.entity(entity).insert((
                        BackgroundColor(GINGERBREAD),
                        BorderColor::all(ICING),
                        BoxShadow::new(GINGER_SHADOW, px(0.), vmin(0.7), px(0.), vmin(0.5)),
                    ));
                    node.border = UiRect::all(vmin(0.62));
                    node.padding = UiRect::axes(vmin(3.4), vmin(3.1));
                    commands.entity(entity).with_children(|p| icing_drips(p));
                }
            }
            UiPart::NamePlate => {
                // Peppermint edge around each speaker's own colour.
                node.border_radius = BorderRadius::all(vmin(1.74));
                node.padding = UiRect::axes(vmin(2.35), vmin(0.34));
                node.border = UiRect::all(vmin(0.34));
                commands.entity(entity).insert(BorderColor::all(ICING));
            }
            _ => {}
        }
    }
}
fn dress_cards(
    mode: Res<shared_core::GameMode>,
    moment: Res<shared_core::DemoMoment>,
    anim: Res<UiAnim>,
    mut parts: Query<(&UiPart, &mut Node, Option<&mut BackgroundColor>)>,
) {
    use shared_core::{DemoMoment, GameMode};
    if *mode != GameMode::Demo {
        return;
    }
    let title = *moment == DemoMoment::TitleCard;
    for (tag, mut node, bg) in &mut parts {
        match tag {
            UiPart::Card => {
                // No residual fade or empty caption plate over the next shot.
                if !(title || *moment == DemoMoment::EndCard)
                    || (title && anim.last_card.len() < 2)
                    || anim.card_alpha < 0.08
                {
                    node.display = Display::None;
                }
                if let Some(mut bg) = bg {
                    bg.0 = Color::srgba_u8(27, 24, 47, 238);
                }
            }
            UiPart::CardRule | UiPart::CardTitle if title => node.display = Display::None,
            _ => {}
        }
    }
}

/// Gingerbread brown for dialogue panels and cards.
const GINGERBREAD: Color = Color::srgba(0.47, 0.27, 0.15, 0.96);
/// Darker baked edge used for the drop shadow.
const GINGER_SHADOW: Color = Color::srgba(0.22, 0.11, 0.05, 0.9);
/// Royal icing white.
const ICING: Color = Color::srgb(1.0, 0.98, 0.95);

/// Little icing drips hanging from the top edge of a panel. Uneven on
/// purpose, like someone piped them by hand.
fn icing_drips(p: &mut ChildSpawnerCommands) {
    for (left, width, height) in [
        (6.0, 1.7, 1.9),
        (15.0, 1.2, 1.2),
        (27.0, 2.1, 2.6),
        (41.0, 1.4, 1.5),
        (58.0, 1.9, 2.2),
        (70.0, 1.2, 1.1),
        (84.0, 1.8, 2.4),
    ] {
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(left),
                top: px(0.),
                width: vmin(width),
                height: vmin(height),
                border_radius: BorderRadius::bottom(vmin(width * 0.5)),
                ..default()
            },
            BackgroundColor(ICING),
            Pickable::IGNORE,
        ));
    }
}

/// The "Get ready" card between story dialogue and flying.
#[derive(Component)]
struct GetReady;
#[derive(Component)]
struct GetReadyCount;
#[derive(Component)]
struct GetReadyNext;

fn spawn_get_ready(mut commands: Commands, assets: Res<AssetServer>) {
    use bevy::text::FontSize;
    let display = assets.load("fonts/LilitaOne.ttf");
    let copy = assets.load("fonts/Nunito.ttf");
    commands
        .spawn((
            GetReady,
            Node {
                position_type: PositionType::Absolute,
                left: vw(30.),
                width: vw(40.),
                top: vh(34.),
                padding: UiRect::axes(vmin(3.4), vmin(2.6)),
                border: UiRect::all(vmin(0.62)),
                border_radius: BorderRadius::all(vmin(3.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: vmin(0.9),
                display: Display::None,
                ..default()
            },
            BackgroundColor(GINGERBREAD),
            BorderColor::all(ICING),
            BoxShadow::new(GINGER_SHADOW, px(0.), vmin(0.7), px(0.), vmin(0.5)),
            GlobalZIndex(600),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            icing_drips(p);
            p.spawn((
                Text::new("Get ready"),
                TextFont::from_font_size(FontSize::VMin(6.2)).with_font(display.clone()),
                TextColor(ICING),
            ));
            p.spawn((
                GetReadyNext,
                Text::new(""),
                TextFont::from_font_size(FontSize::VMin(2.5)).with_font(copy.clone()),
                TextColor(Color::srgb_u8(255, 224, 170)),
            ));
            p.spawn((
                GetReadyCount,
                Text::new("3"),
                TextFont::from_font_size(FontSize::VMin(4.2)).with_font(display),
                TextColor(Color::srgb_u8(255, 209, 102)),
            ));
        });
}

#[allow(clippy::type_complexity)]
fn show_get_ready(
    flight: Res<world_3d_art::Flight>,
    progress: Option<Res<audio_narrative::chapters::StoryProgress>>,
    mut card: Query<(&mut Node, &mut UiTransform), With<GetReady>>,
    mut count: Query<&mut Text, (With<GetReadyCount>, Without<GetReadyNext>)>,
    mut next: Query<&mut Text, (With<GetReadyNext>, Without<GetReadyCount>)>,
) {
    let left = flight.ready;
    for (mut node, mut xf) in &mut card {
        let want = if left.is_some() { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
        if let Some(left) = left {
            // Ease in from slightly small so it settles rather than pops.
            let t = ((world_3d_art::READY_SECS - left) / 0.35).clamp(0., 1.);
            let s = 0.92 + 0.08 * (1. - (1. - t) * (1. - t));
            xf.scale = Vec2::splat(s);
        }
    }
    if let Some(left) = left {
        for mut text in &mut count {
            let n = left.ceil().max(1.) as u32;
            let s = format!("{n}");
            if text.0 != s {
                text.0 = s;
            }
        }
        let line = progress
            .as_deref()
            .map(|p| p.status_line())
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| "Taking off".to_owned());
        for mut text in &mut next {
            if text.0 != line {
                text.0 = line.clone();
            }
        }
    }
}
