//! PATCH_STORY_TEST=1 drives the real B menu route. Only keyboard state is scripted.
use audio_narrative::dialogue::{DialogueRunner, Phase};
use bevy::{input::InputSystems, prelude::*, time::TimeUpdateStrategy};
use shared_core::{DialogueActive, GameMode};
use std::{env, time::Duration};
use world_3d_art::{Flight, Page};

pub fn install(app: &mut App) {
    if env::var("PATCH_STORY_TEST").as_deref() != Ok("1") {
        return;
    }
    if app.world().get_resource::<GameMode>() != Some(&GameMode::Full)
        || env::args_os().any(|arg| arg == "--battle")
        || [
            "PATCH_CAMPAIGN_TEST",
            "PATCH_AIR_TEST",
            "PATCH_CAPTURE_DIR",
            "PATCH_SOAK_LOOPS",
        ]
        .iter()
        .any(|name| env::var_os(name).is_some_and(|s| !s.is_empty()))
    {
        error!("PATCH_STORY_TEST requires normal startup without another automated run");
        app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
            exit.write(AppExit::error());
        });
        return;
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        200,
    )))
    .add_systems(PreUpdate, drive.after(InputSystems));
}

// Check both sides of the reentries into the original script. Reaching a chapter
// title alone would miss broken links into the infirmary and the cable sequence.
const LANDMARKS: &[&str] = &[
    "prologue",
    "lemmy_wrappers",
    "ch2_start",
    "ch2_payday",
    "first_trade",
    "ch3_start",
    "glaze_night_raid",
    "ch3_infirmary",
    "ch3_go",
    "old_tart_story",
    "ch4_start",
    "ch4_gate",
    "strike_vote",
    "ch5_start",
    "ch5_keys",
    "sugar_moon",
    "ch5_cable",
    "ch5_last",
    "world1_end",
];

#[derive(Default)]
struct Run {
    frame: usize,
    next: usize,
    taps: usize,
    picks: usize,
    held: Option<KeyCode>,
    last: String,
}

fn drive(
    mut run: Local<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    flight: Res<Flight>,
    runner: Res<DialogueRunner>,
    active: Res<DialogueActive>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::{Digit1, Enter, KeyB, KeyZ};
    let released = run.held.take();
    if let Some(key) = released {
        keys.release(key);
    }
    run.frame += 1;
    let current = runner.scene_id();
    let expected = LANDMARKS
        .get(run.next)
        .copied()
        .unwrap_or("end of dialogue");
    let finished = run.next > 0
        && current.is_none()
        && !active.0
        && matches!(flight.page, Page::Title | Page::Flying);
    if finished && run.next == LANDMARKS.len() && run.picks >= 9 {
        info!(
            "Story PASS: five chapters, {} decisions, {} taps, {} frames, returned to {:?}",
            run.picks, run.taps, run.frame, flight.page
        );
        exit.write(AppExit::Success);
        return;
    }
    let changed = current.is_some_and(|scene| scene != run.last);
    let skipped =
        changed && current.is_some_and(|scene| LANDMARKS.contains(&scene) && scene != expected);
    if finished || skipped || run.frame > 5000 || (run.frame > 60 && run.next == 0) {
        error!("Story FAILED at frame {}: page {:?}, previous '{}', current {:?}, expected '{}', {} choices",
            run.frame, flight.page, run.last, current, expected, run.picks);
        exit.write(AppExit::error());
        return;
    }
    if let Some(scene) = current.filter(|_| changed) {
        run.last = scene.to_owned();
        if scene == expected {
            run.next += 1;
            info!("Story {}/{}: {scene}", run.next, LANDMARKS.len());
        }
    }
    let key = if run.frame == 2 && flight.page == Page::Title {
        KeyB
    } else if flight.page == Page::Story && active.0 {
        match runner.phase {
            Phase::Typing => KeyZ,
            Phase::LineDone => Enter,
            Phase::Choosing => Digit1,
            _ => return,
        }
    } else {
        return;
    };
    if released != Some(key) {
        keys.press(key);
        run.held = Some(key);
        run.taps += 1;
        run.picks += usize::from(key == Digit1);
    }
}
