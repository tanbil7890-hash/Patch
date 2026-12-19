//! Keep the story available from the menu and in the demo. Returning to the
//! courier run must release both the dialogue input lock and its full-screen UI.
use audio_narrative::{
    dialogue::{DialogueRunner, NarrativeSet},
    director::Director,
    ui::{UiAnim, UiPart},
};
use bevy::prelude::*;
use shared_core::{DemoClock, DialogueActive};
use world_3d_art::narrative_enabled;

pub struct StoryMode;
impl Plugin for StoryMode {
    fn build(&self, app: &mut App) {
        app.configure_sets(Update, NarrativeSet::Director.run_if(narrative_enabled))
            .add_systems(
                Update,
                synchronize
                    .after(NarrativeSet::Dialogue)
                    .before(NarrativeSet::Ui),
            );
    }
}

fn synchronize(
    mode: Res<shared_core::GameMode>,
    flight: Res<world_3d_art::Flight>,
    mut visible: Local<Option<bool>>,
    mut roots: Query<(&UiPart, &mut Node)>,
    mut runner: ResMut<DialogueRunner>,
    mut active: ResMut<DialogueActive>,
    mut director: ResMut<Director>,
    mut anim: ResMut<UiAnim>,
    mut clock: ResMut<DemoClock>,
) {
    let show = narrative_enabled(mode, flight);
    if *visible == Some(show) {
        return;
    }
    *visible = Some(show);
    for (part, mut node) in &mut roots {
        if *part == UiPart::Root {
            node.display = if show { Display::Flex } else { Display::None };
        }
    }
    if !show {
        *runner = default();
        *active = default();
        *director = default();
        *anim = default();
        clock.hold = false;
    }
}
