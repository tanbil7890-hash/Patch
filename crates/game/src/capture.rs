//! Optional visual regression run. Set PATCH_CAPTURE_DIR to an output directory.
//! With --demo, capture seven fixed camera cues. Otherwise, capture the menu and
//! press Enter for one frame to test the normal launch path and chase camera.
//! PATCH_CAPTURE_PASSES=N repeats the seven cues for a quick transition check.

use bevy::{
    input::InputSystems,
    prelude::*,
    render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
};
use shared_core::{DemoClock, DemoMoment, GameMode};
use std::{fs, path::PathBuf};

pub struct CapturePlugin;

const TOUR: [(DemoMoment, f32, &str); 7] = [
    (DemoMoment::TitleCard, 2.0, "01-title"),
    (DemoMoment::FlightReveal, 6.5, "02-flight"),
    (DemoMoment::GingerbreadCollapse, 4.1, "03-collapse"),
    (DemoMoment::RhythmEncounter, 7.1, "04-rhythm"),
    (DemoMoment::SourPatchBeat, 5.0, "05-story"),
    (DemoMoment::MarketCrash, 6.0, "06-crash"),
    (DemoMoment::EndCard, 2.0, "07-final"),
];

#[derive(Resource)]
struct Capture {
    dir: PathBuf,
    demo: bool,
    remaining: u32,
    step: usize,
    frame: u32,
    pending: bool,
    completed: bool,
}

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        let Some(dir) = std::env::var_os("PATCH_CAPTURE_DIR").filter(|s| !s.is_empty()) else {
            return;
        };
        let dir = PathBuf::from(dir);
        if let Err(e) = fs::create_dir_all(&dir) {
            error!("Cannot create capture directory {}: {e}", dir.display());
            app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::error());
            });
            return;
        }
        let demo = app.world().get_resource::<GameMode>() == Some(&GameMode::Demo);
        let passes = std::env::var("PATCH_CAPTURE_PASSES")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(1)
            .clamp(1, 100);
        info!("Visual checks enabled in {} (demo={demo})", dir.display());
        app.insert_resource(Capture {
            dir,
            demo,
            remaining: if demo { passes } else { 1 },
            step: 0,
            frame: 0,
            pending: false,
            completed: false,
        })
        .add_systems(PreUpdate, capture.after(InputSystems));
    }
}

fn completed(_: On<ScreenshotCaptured>, mut run: ResMut<Capture>) {
    run.completed = true;
}

fn capture(
    mut commands: Commands,
    mut run: ResMut<Capture>,
    mut moment: ResMut<DemoMoment>,
    mut clock: ResMut<DemoClock>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
) {
    let stage = run.step % TOUR.len();
    let label = if run.demo {
        let (cue, seconds, label) = TOUR[stage];
        if *moment != cue {
            *moment = cue;
        }
        // Run before Update and hold the director while the renderer catches up.
        clock.in_moment = seconds;
        clock.hold = true;
        label
    } else if run.step == 0 {
        "full"
    } else {
        match run.frame {
            0 => keys.press(KeyCode::Enter),
            1 => keys.release(KeyCode::Enter),
            _ => {}
        }
        "flying"
    };
    run.frame += 1;
    let wait = if run.step == 0 { 60 } else { 10 };
    if run.frame < wait {
        return;
    }
    let pass = run.step / TOUR.len() + 1;
    let name = if pass == 1 {
        label.to_owned()
    } else {
        format!("pass-{pass:03}-{label}")
    };
    let temp = run.dir.join(format!(".{name}-{}.png", std::process::id()));
    if !run.pending {
        info!("Capturing {name}");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(temp))
            .observe(completed);
        run.pending = true;
        return;
    }
    // save_to_disk logs errors but has no return value. Only advance after both
    // observers have run and the current frame has really reached the filesystem.
    if run.completed {
        let out = run.dir.join(format!("{name}.png"));
        if let Err(e) = fs::rename(&temp, &out) {
            error!("Capture failed for {}: {e}", out.display());
            exit.write(AppExit::error());
            return;
        }
        info!("Captured {}", out.display());
        run.step += 1;
        run.frame = 0;
        run.pending = false;
        run.completed = false;
        if (run.demo && run.step % TOUR.len() == 0) || (!run.demo && run.step == 2) {
            run.remaining -= 1;
            if run.remaining == 0 {
                info!("Finished {} visual checks", run.step);
                exit.write(AppExit::Success);
            }
        }
    } else if run.frame > wait + 600 {
        error!("No primary-window screenshot received for {name} after 600 frames");
        exit.write(AppExit::error());
    }
}
