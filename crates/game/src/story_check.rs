//! Open Story with Enter and revisit it with B. Use 1 for the
//! uninterrupted dialogue or gated for the normal playtime objectives.
use crate::proof::ProofTarget;
use audio_narrative::dialogue::{DialogueRunner, Phase};
use bevy::render::view::screenshot::{save_to_disk, ScreenshotCaptured};
use bevy::{input::InputSystems, prelude::*, time::TimeUpdateStrategy};
use shared_core::{DialogueActive, GameMode};
use std::{env, fs, path::PathBuf, time::Duration};

use world_3d_art::{Flight, Page};

#[derive(Resource)]
struct StoryPhotos {
    dir: PathBuf,
    received: usize,
    invalid: bool,
}

fn check_frame(shot: On<ScreenshotCaptured>, mut photos: ResMut<StoryPhotos>) {
    // Inspect the rendered world above the dialogue box, excluding the HUD.
    let lit = shot.image.data.as_deref().is_some_and(|data| {
        data.chunks_exact(1440 * 4)
            .skip(90)
            .take(420)
            .step_by(12)
            .flat_map(|row| row.chunks_exact(4).skip(180).take(1080).step_by(12))
            .filter(|px| px[..3].iter().any(|c| *c > 28))
            .count()
            >= 500
    });
    photos.invalid |= !lit || shot.image.width() != 1440 || shot.image.height() != 810;
    photos.received += 1;
}

#[derive(Resource)]
struct Reply(usize);

pub fn install(app: &mut App) {
    if !matches!(env::var("PATCH_STORY_TEST").as_deref(), Ok("1" | "gated")) {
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
    if let Some(dir) = env::var_os("PATCH_STORY_SHOTS").map(PathBuf::from) {
        if !dir.is_absolute() || !fs::read_dir(&dir).is_ok_and(|mut it| it.next().is_none()) {
            error!("PATCH_STORY_SHOTS needs a new empty absolute directory");
            app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::error());
            });
            return;
        }
        crate::proof::install(app, true);
        app.insert_resource(StoryPhotos {
            dir,
            received: 0,
            invalid: false,
        });
    }
    let choice = env::var("PATCH_STORY_CHOICE")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 3);
    app.insert_resource(Reply(choice));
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
    "ch3_raid_sky",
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
    age: usize,
    photographed: bool,
    waiting: usize,
    hints: usize,
    cable: usize,
    raid: usize,
    photos: Vec<PathBuf>,
}

fn drive(
    mut commands: Commands,
    photos: Option<Res<StoryPhotos>>,
    proof: Option<Res<ProofTarget>>,
    book: Res<world_3d_art::StoryShot>,
    choice: Res<Reply>,
    wave: Res<world_3d_art::Bomber>,
    progress: Res<audio_narrative::chapters::StoryProgress>,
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
    if run.frame > if progress.gates_enabled { 11500 } else { 5000 } {
        error!(
            "Story timed out in {:?} at {current:?} waiting for {expected}",
            flight.page
        );
        exit.write(AppExit::error());
        return;
    }
    let between = run.next > 0 && current.is_none() && !active.0 && flight.page != Page::Story;
    if between && progress.gates_enabled && run.last != "hint_end" {
        // Flight and play time advance normally. The same four-minute
        // fallback a player gets clears the duel and demolition objectives.
        if book.chapter != 0 {
            error!("The chapter set survived a return to {:?}", flight.page);
            exit.write(AppExit::error());
            return;
        }
        if progress.unlocked || progress.finished {
            let key = match flight.page {
                Page::Flying | Page::Paused => KeyCode::Escape,
                Page::Results | Page::Title => KeyB,
                Page::Story => return,
            };
            if released.is_none() {
                keys.press(key);
                run.held = Some(key);
                run.taps += 1;
            }
        }
        return;
    }
    let finished = run.next > 0
        && current.is_none()
        && !active.0
        && matches!(flight.page, Page::Title | Page::Flying);
    if finished
        && run.next == LANDMARKS.len()
        && run.picks >= 9
        && (!progress.gates_enabled || run.hints == 6)
    {
        // The GPU can still be reading back the final card when Enter
        // returns us to flight. Wait for all observers before checking files.
        if let Some(photos) = photos.as_deref() {
            if photos.received < run.photos.len() && run.waiting < 360 {
                run.waiting += 1;
                return;
            }
            if photos.invalid
                || photos.received != run.photos.len()
                || run.photos.len() < 50
                || run
                    .photos
                    .iter()
                    .any(|p| fs::metadata(p).map_or(true, |m| m.len() < 24_000))
            {
                error!(
                    "Story image check failed ({}/{} received, invalid frame: {})",
                    photos.received,
                    run.photos.len(),
                    photos.invalid
                );
                exit.write(AppExit::error());
                return;
            }
        }
        info!(
            "Story PASS: five chapters, {} decisions, {} taps, {} frames, {} hints, returned to {:?}",
            run.picks, run.taps, run.frame, run.hints, flight.page
        );
        exit.write(AppExit::Success);
        return;
    }
    let changed = current.is_some_and(|scene| scene != run.last);
    let skipped =
        changed && current.is_some_and(|scene| LANDMARKS.contains(&scene) && scene != expected);
    if finished || skipped || (run.frame > 60 && run.next == 0) {
        error!("Story FAILED at frame {}: page {:?}, previous '{}', current {:?}, expected '{}', {} choices",
            run.frame, flight.page, run.last, current, expected, run.picks);
        exit.write(AppExit::error());
        return;
    }
    if let Some(scene) = current.filter(|_| changed) {
        if scene.starts_with("hint_") {
            run.hints += 1;
            info!("Story hint {}: {scene}", run.hints);
        }
        run.last = scene.to_owned();
        run.age = 0;
        run.photographed = false;
        if scene == expected {
            run.next += 1;
            info!("Story {}/{}: {scene}", run.next, LANDMARKS.len());
        }
    }
    if let (Some(id), Some(dir), Some(proof)) = (current, photos.as_deref(), proof.as_deref()) {
        run.age += 1;
        let pull = id == "ch5_cable" && runner.index >= 8;
        if pull {
            run.cable += 1;
        }
        if id == "ch3_raid_sky" {
            run.raid += 1;
        }
        let label = if id == "ch3_raid_sky" && run.raid == 12 {
            Some("syrup_front")
        } else if id == "ch3_raid_sky" && run.raid == 36 {
            if !wave.coated() {
                error!("Raid missed the valley");
                exit.write(AppExit::error());
                return;
            }
            Some("raid_after")
        } else if pull && run.cable == 6 {
            Some("bell_rising")
        } else if pull && run.cable == 16 {
            Some("departing_bell")
        } else if !run.photographed
            && (id != "ch5_keys" || runner.index >= 3)
            && run.age >= 7
            && matches!(runner.phase, Phase::LineDone | Phase::Choosing)
        {
            run.photographed = true;
            Some(id)
        } else {
            None
        };
        if let Some(label) = label {
            if book.chapter == 0 || book.scene != id || book.chapter != world_3d_art::chapter_of(id)
            {
                error!("Camera out of sync at {id} with {book:?}");
                exit.write(AppExit::error());
                return;
            }
            let file = dir.dir.join(format!("{}-{label}.png", book.chapter));
            commands
                .spawn(proof.shot())
                .observe(save_to_disk(file.clone()))
                .observe(check_frame);
            run.photos.push(file);
            return;
        }
        if (!run.photographed && (id != "ch5_keys" || runner.index >= 3))
            || (id == "ch3_raid_sky" && run.raid < 37)
            || (pull && run.cable <= 17)
        {
            return;
        }
    }
    let key = if run.frame == 2 && flight.page == Page::Title {
        Enter
    } else if flight.page == Page::Story && active.0 {
        match runner.phase {
            Phase::Typing => KeyZ,
            Phase::LineDone => Enter,
            Phase::Choosing => [Digit1, KeyCode::Digit2, KeyCode::Digit3]
                [choice.0.min(runner.choices.len().max(1)) - 1],
            _ => return,
        }
    } else {
        return;
    };
    if released != Some(key) {
        keys.press(key);
        run.held = Some(key);
        run.taps += 1;
        run.picks += usize::from(runner.phase == Phase::Choosing);
    }
}
