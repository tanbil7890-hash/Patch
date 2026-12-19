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
            .add_systems(PostStartup, dress_dialogue)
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
    let cream = Color::srgb_u8(241, 215, 170);
    let chocolate = Color::srgba_u8(27, 24, 47, 239);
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
                        BorderColor::all(cream),
                        BoxShadow::new(chocolate, px(0.), vmin(0.76), px(0.), px(0.)),
                    ));
                node.width = vw(39.);
                node.height = Val::Auto;
                node.left = vw(3.5);
                node.top = vh(55.);
                node.padding = UiRect::axes(vmin(3.6), vmin(2.45));
                node.row_gap = vmin(0.82);
                node.border = UiRect::all(vmin(0.47));
                node.border_radius = BorderRadius::all(vmin(3.5));
            }
            UiPart::BoxPanel | UiPart::BoxShadow | UiPart::Bark => {
                node.border_radius = BorderRadius::all(vmin(2.36));
                if *tag == UiPart::BoxPanel {
                    commands.entity(entity).insert(BackgroundColor(chocolate));
                    node.padding = UiRect::axes(vmin(3.4), vmin(3.1));
                }
            }
            UiPart::NamePlate => {
                node.border_radius = BorderRadius::all(vmin(1.74));
                node.padding = UiRect::axes(vmin(2.35), vmin(0.34));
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
