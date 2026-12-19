//! Optional visual regression run. Set PATCH_CAPTURE_DIR to an output directory.
//! With --demo, capture seven fixed camera cues. Otherwise, capture the menu and
//! press F for one frame to test the normal launch path and chase camera.
//! PATCH_CAPTURE_PASSES=N repeats the seven cues for a quick transition check.
//! With PATCH_CAPTURE_DIR and no --demo, PATCH_PLAYTEST=1 exercises the flight
//! controls and story, using the live input path on a 60 Hz virtual clock.
//! With --demo and no capture directory, PATCH_SOAK_LOOPS=N watches the real
//! director. Its clock advances 200 ms per update without skipping any cues.
//! Each lap must finish exactly one rhythm victory before the story cut.

use bevy::{
    input::InputSystems,
    prelude::*,
    render::view::screenshot::{save_to_disk, ScreenshotCaptured},
    time::{TimeSystems, TimeUpdateStrategy},
};
use gameplay_economy::rhythm::RhythmCombatState;
use shared_core::{DemoClock, DemoMoment, DialogueActive, GameMode};
use std::{
    env, fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use world_3d_art::{Flight, Page};

pub struct CapturePlugin;

const TOUR: [(DemoMoment, f32, &str); 7] = [
    (DemoMoment::TitleCard, 2.0, "01-title"),
    (DemoMoment::FlightReveal, 6.5, "02-flight"),
    (DemoMoment::GingerbreadCollapse, 4.1, "03-collapse"),
    (DemoMoment::RhythmEncounter, 7.1, "04-rhythm"),
    (DemoMoment::SourPatchBeat, 5.0, "05-story"),
    (DemoMoment::MarketCrash, 6.0, "06-crash"),
    (DemoMoment::EndCard, 5.4, "07-final"),
];

#[derive(Resource)]
struct Capture {
    dir: PathBuf,
    demo: bool,
    play: bool,
    bank_speed: f32,
    pause_time: f32,
    remaining: u32,
    step: usize,
    frame: u32,
    pending: bool,
    completed: bool,
}

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        let demo = app.world().get_resource::<GameMode>() == Some(&GameMode::Demo);
        let Some(dir) = env::var_os("PATCH_CAPTURE_DIR").filter(|s| !s.is_empty()) else {
            if let Some(raw) = env::var_os("PATCH_SOAK_LOOPS").filter(|s| !s.is_empty()) {
                let count = raw
                    .to_str()
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                if !demo || count == 0 {
                    error!("PATCH_SOAK_LOOPS requires --demo and a positive integer loop count");
                    app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
                        exit.write(AppExit::error());
                    });
                    return;
                }
                info!("Watching {count} natural demo loops at 200 ms virtual time per frame");
                app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    200,
                )))
                .insert_resource(Soak::new(count))
                .add_systems(Last, observe_tour);
            }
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
        let play = !demo && env::var("PATCH_PLAYTEST").as_deref() == Ok("1");
        if play {
            info!("Playtest enabled at 60 virtual frames per second");
            app.insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
                .add_systems(First, playtest_time.before(TimeSystems));
        }
        let passes = std::env::var("PATCH_CAPTURE_PASSES")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(1)
            .clamp(1, 100);
        info!("Visual checks enabled in {} (demo={demo})", dir.display());
        app.insert_resource(Capture {
            dir,
            demo,
            play,
            bank_speed: 0.0,
            pause_time: 0.0,
            remaining: if demo { passes } else { 1 },
            step: 0,
            frame: 0,
            pending: false,
            completed: false,
        })
        .add_systems(PreUpdate, capture.after(InputSystems));
    }
}

fn completed(
    shot: On<ScreenshotCaptured>,
    mut run: ResMut<Capture>,
    mut exit: MessageWriter<AppExit>,
) {
    // Both native BGRA and RGBA store the alpha byte last. A valid scene
    // has visible pixels even during the night shift.
    if !shot.image.data.as_deref().is_some_and(|data| {
        data.chunks_exact(4)
            .step_by(101)
            .any(|p| p[..3].iter().any(|&v| v > 16))
    }) {
        error!("Blank visual check at step {}", run.step);
        exit.write(AppExit::error());
        return;
    }
    run.completed = true;
}

fn capture(
    proof: Res<crate::proof::ProofTarget>,
    mut commands: Commands,
    mut run: ResMut<Capture>,
    mut moment: ResMut<DemoMoment>,
    mut clock: ResMut<DemoClock>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    flight: Res<Flight>,
    dialogue: Res<DialogueActive>,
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
    } else if run.play {
        let shot = PLAY[run.step];
        if !run.pending {
            if shot.0 == "paused" && run.frame == 0 {
                run.pause_time = flight.course_time;
            }
            controls(&mut keys, shot, run.frame);
        }
        shot.0
    } else if run.step == 0 {
        "full"
    } else {
        if !run.pending {
            match run.frame {
                0 => keys.press(KeyCode::KeyF),
                1 => keys.release(KeyCode::KeyF),
                _ => {}
            }
        }
        "flying"
    };
    run.frame += 1;
    let wait = if run.play {
        PLAY[run.step].1
    } else if run.step == 0 {
        126
    } else if run.demo {
        32
    } else {
        10
    };
    if !run.pending && run.frame < wait {
        return;
    }
    if run.play && !run.pending {
        if label == "results" && flight.page == Page::Flying && run.frame < 60 * 60 {
            return;
        }
        if let Err(reason) = validate_shot(&mut run, &flight, dialogue.0) {
            error!("Playtest failed at {label} (frame {}): {reason}", run.frame);
            exit.write(AppExit::error());
            return;
        }
        info!(
            "Playtest {label}: {:?}, {:.2} m/s, bank {:.3}, position {:?}, course {:.3}s",
            flight.page, flight.air.speed, flight.air.bank, flight.air.pos, flight.course_time
        );
    }
    let pass = if run.demo {
        run.step / TOUR.len() + 1
    } else {
        1
    };
    let name = if pass == 1 {
        label.to_owned()
    } else {
        format!("pass-{pass:03}-{label}")
    };
    let temp = run.dir.join(format!(".{name}-{}.png", std::process::id()));
    if !run.pending {
        info!("Capturing {name}");
        commands
            .spawn(proof.shot())
            .observe(save_to_disk(temp))
            .observe(completed);
        run.frame = 0;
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
        let shots = if run.play { PLAY.len() } else { 2 };
        if (run.demo && run.step % TOUR.len() == 0) || (!run.demo && run.step == shots) {
            run.remaining -= 1;
            if run.remaining == 0 {
                info!("Finished {} visual checks", run.step);
                exit.write(AppExit::Success);
            }
        }
    } else if run.frame > 600 {
        error!("No camera screenshot received for {name} after 600 frames");
        exit.write(AppExit::error());
    }
}

const STEP: Duration = Duration::from_nanos(16_666_667);

// Hold simulation while the last screenshot is being read back. GPU latency
// must not change how long a key is held or move the plane between checks.
fn playtest_time(run: Res<Capture>, mut step: ResMut<TimeUpdateStrategy>) {
    *step = TimeUpdateStrategy::ManualDuration(if run.pending { Duration::ZERO } else { STEP });
}

// File stem, simulation frames, one-frame press, sustained inputs, expected page.
// The first two stems match the quick smoke run. Results is condition-driven.
type Shot = (&'static str, u32, Option<KeyCode>, &'static [KeyCode], Page);
const PLAY: [Shot; 15] = {
    use KeyCode::*;
    use Page::*;
    [
        ("full", 60, None, &[], Title),
        ("flying", 10, Some(KeyF), &[], Flying),
        ("bank", 35, None, &[ShiftLeft, KeyW, KeyD], Flying),
        ("brake", 45, None, &[ControlLeft, KeyQ], Flying),
        ("fire", 4, None, &[KeyF], Flying),
        ("paused", 20, Some(KeyP), &[], Paused),
        ("resumed", 16, Some(KeyP), &[], Flying),
        ("reset", 4, Some(KeyR), &[KeyF], Flying),
        ("course", 190, None, &[KeyF], Flying),
        ("results", 1, None, &[KeyF], Results),
        ("retry", 16, Some(Enter), &[], Flying),
        ("escape-pause", 12, Some(Escape), &[], Paused),
        ("menu", 12, Some(Escape), &[], Title),
        ("story", 110, Some(Enter), &[], Story),
        ("story-exit", 16, Some(Escape), &[], Title),
    ]
};

fn controls(keys: &mut ButtonInput<KeyCode>, shot: Shot, frame: u32) {
    keys.clear();
    for key in keys.get_pressed().copied().collect::<Vec<_>>() {
        if !shot.3.contains(&key) {
            keys.release(key);
        }
    }
    for &key in shot.3 {
        keys.press(key);
    }
    if let (0, Some(key)) = (frame, shot.2) {
        keys.press(key);
    }
}

fn validate_shot(run: &mut Capture, flight: &Flight, talking: bool) -> Result<(), String> {
    let (label, _, _, _, expected) = PLAY[run.step];
    if flight.page != expected {
        return Err(format!("expected {expected:?}, got {:?}", flight.page));
    }
    if talking != (expected == Page::Story) {
        return Err(format!(
            "unexpected DialogueActive({talking}) on {expected:?}"
        ));
    }
    if !flight.air.pos.is_finite()
        || !flight.air.velocity.is_finite()
        || !flight.air.bank.is_finite()
        || !flight.air.speed.is_finite()
        || !flight.course_time.is_finite()
    {
        return Err("non-finite flight state".into());
    }
    match label {
        "bank" => {
            if flight.air.bank >= 0.0 || flight.air.speed <= 7.0 || flight.air.velocity.y <= 0.0 {
                return Err("Shift + W + D did not accelerate, climb and bank right".into());
            }
            run.bank_speed = flight.air.speed;
        }
        "brake" if flight.air.speed >= run.bank_speed || flight.air.throttle >= 0.33 => {
            return Err("Control + Q did not reduce power and speed".into())
        }
        "paused" if flight.course_time != run.pause_time => {
            return Err("course timer advanced while paused".into())
        }
        "resumed" if flight.course_time <= run.pause_time => {
            return Err("course timer did not restart".into())
        }
        "reset" | "retry" if flight.course_time > 0.5 || flight.passed != 0 => {
            return Err("course timer or gate counter did not reset".into())
        }
        "course" | "results"
            if flight.air.heading.abs() > 0.0001 || flight.air.bank.abs() > 0.0001 =>
        {
            return Err("steering persisted after reset".into());
        }
        "results" if flight.passed == 0 => return Err("no gates passed on the course".into()),
        _ => {}
    }
    Ok(())
}

#[derive(Resource)]
struct Soak {
    goal: u32,
    passed: u32,
    confirmed_wins: u32,
    index: usize,
    last_time: f32,
    first_frame: Instant,
    lap_start: Instant,
    start_sim: f64,
    frames: u64,
    total_frames: u64,
}

impl Soak {
    fn new(goal: u32) -> Self {
        let start = Instant::now();
        Self {
            goal,
            passed: 0,
            confirmed_wins: 0,
            index: 0,
            last_time: 0.,
            first_frame: start,
            lap_start: start,
            start_sim: 0.,
            frames: 0,
            total_frames: 0,
        }
    }

    fn check(
        &mut self,
        moment: DemoMoment,
        clock: &DemoClock,
        elapsed: f64,
        wins: u32,
    ) -> Result<bool, String> {
        if !clock.in_moment.is_finite() || clock.in_moment < 0. {
            return Err("invalid scene time".into());
        }
        if elapsed - self.start_sim >= 400. {
            return Err(format!(
                "400 simulated second timeout at {moment:?}, hold={}",
                clock.hold
            ));
        }
        let current = DemoMoment::ALL[self.index];
        let changed = moment != current;
        let wrapped = changed && self.index + 1 == DemoMoment::ALL.len();
        if changed {
            let next = (self.index + 1) % DemoMoment::ALL.len();
            if moment != DemoMoment::ALL[next] {
                return Err(format!(
                    "unexpected {current:?} -> {moment:?}, expected {:?}",
                    DemoMoment::ALL[next]
                ));
            }
            if self.last_time + 0.201 < current.duration_secs() {
                return Err(format!(
                    "{current:?} ended too early at {:.2}s",
                    self.last_time
                ));
            }
            self.index = next;
        } else if clock.in_moment + 0.001 < self.last_time {
            return Err(format!(
                "{moment:?} rewound from {:.2}s to {:.2}s",
                self.last_time, clock.in_moment
            ));
        }
        // clear() drops the encounter at the story cut, but preserves the
        // cumulative win counter. A win counts only once its banner expires.
        // Use the previous moment so a win recorded on the cut frame counts.
        if wins != self.confirmed_wins {
            if current != DemoMoment::RhythmEncounter
                || self.confirmed_wins != self.passed
                || wins != self.passed + 1
            {
                return Err(format!(
                    "unexpected rhythm wins {} -> {wins} during {current:?}",
                    self.confirmed_wins
                ));
            }
            self.confirmed_wins = wins;
        }
        if changed && current == DemoMoment::RhythmEncounter && wins == self.passed {
            return Err(format!(
                "no completed rhythm victory before {moment:?} (total wins {wins})"
            ));
        }
        let count = self.passed + u32::from(wrapped);
        if clock.loops != count {
            return Err(format!(
                "clock counted {} loops, observed {count}",
                clock.loops
            ));
        }
        self.last_time = clock.in_moment;
        Ok(wrapped)
    }
}

// Observation only. No DemoClock, GameMode, input or scene mutations.
fn observe_tour(
    mut run: ResMut<Soak>,
    mode: Res<GameMode>,
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    combat: Res<RhythmCombatState>,
    time: Res<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
) {
    if *mode != GameMode::Demo {
        error!("Soak left demo mode unexpectedly");
        exit.write(AppExit::error());
        return;
    }
    if run.total_frames == 0 {
        let now = Instant::now();
        run.first_frame = now;
        run.lap_start = now;
    }
    run.total_frames += 1;
    run.frames += 1;
    let now = time.elapsed_secs_f64();
    match run.check(*moment, &clock, now, combat.encounters_won) {
        Err(reason) => {
            error!("Soak loop {} failed: {reason}", run.passed + 1);
            exit.write(AppExit::error());
        }
        Ok(false) => {}
        Ok(true) => {
            run.passed += 1;
            let wall = run.lap_start.elapsed().as_secs_f64().max(1e-6);
            info!("SOAK PASS {}/{} | all {} scenes | {} rhythm wins total | {:.1}s virtual | {:.2}s wall | {} frames | {:.1} wall FPS",
                  run.passed,run.goal,DemoMoment::ALL.len(),run.confirmed_wins,now-run.start_sim,wall,run.frames,run.frames as f64/wall);
            run.lap_start = Instant::now();
            run.start_sim = now;
            run.frames = 0;
            if run.passed == run.goal {
                let total = run.first_frame.elapsed().as_secs_f64().max(1e-6);
                info!("SOAK COMPLETE {} loops | {:.1}s virtual | {:.2}s wall | {} frames | {:.1} wall FPS",
                      run.passed,now,total,run.total_frames,run.total_frames as f64/total);
                exit.write(AppExit::Success);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gestures_release_taps_and_keep_fire_down() {
        let mut keys = ButtonInput::default();
        let shot = |name: &str| PLAY.iter().copied().find(|s| s.0 == name).unwrap();
        controls(&mut keys, shot("bank"), 0);
        assert!(keys.all_pressed([KeyCode::ShiftLeft, KeyCode::KeyW, KeyCode::KeyD]));
        controls(&mut keys, shot("brake"), 0);
        assert!(keys.just_released(KeyCode::ShiftLeft));
        assert!(!keys.any_pressed([KeyCode::KeyW, KeyCode::KeyD]));
        controls(&mut keys, shot("reset"), 0);
        assert!(keys.just_pressed(KeyCode::KeyR));
        assert!(keys.just_pressed(KeyCode::KeyF));
        controls(&mut keys, shot("reset"), 1);
        assert!(keys.just_released(KeyCode::KeyR));
        for name in ["course", "results"] {
            controls(&mut keys, shot(name), 0);
            assert!(!keys.just_pressed(KeyCode::KeyF));
            assert!(keys.pressed(KeyCode::KeyF));
            assert_eq!(keys.get_pressed().count(), 1);
        }
        controls(&mut keys, shot("retry"), 0);
        assert!(keys.just_released(KeyCode::KeyF));
        assert!(keys.just_pressed(KeyCode::Enter));
    }

    #[test]
    fn monitor_accepts_twenty_director_loops_with_one_simulated_win_each() {
        let mut run = Soak::new(20);
        let mut clock = DemoClock::default();
        let mut moment = DemoMoment::default();
        let mut wins = 0;
        for frame in 1..=2000 * run.goal {
            shared_core::demo::step_demo(&mut moment, &mut clock, 0.2);
            let now = frame as f64 * 0.2;
            if moment == DemoMoment::RhythmEncounter && clock.in_moment >= 22.0 {
                wins = run.passed + 1;
            }
            if run.check(moment, &clock, now, wins).unwrap() {
                run.passed += 1;
                run.start_sim = now;
                if run.passed == run.goal {
                    break;
                }
            }
        }
        assert_eq!(run.passed, 20);
        assert_eq!(run.confirmed_wins, 20);
        assert_eq!(clock.loops, run.passed);
    }

    #[test]
    fn monitor_requires_a_fresh_single_victory_each_lap() {
        // Start at the end of lap two's battle with one prior victory.
        let battle = DemoMoment::RhythmEncounter;
        let make_run = || Soak {
            passed: 1,
            confirmed_wins: 1,
            index: DemoMoment::ALL.iter().position(|&m| m == battle).unwrap(),
            last_time: battle.duration_secs() - 0.2,
            ..Soak::new(2)
        };
        let cut = DemoClock {
            loops: 1,
            ..default()
        };
        let story = DemoMoment::SourPatchBeat;
        let end = f64::from(battle.duration_secs());
        for wins in [0, 1, 3] {
            assert!(make_run().check(story, &cut, end, wins).is_err());
        }
        let mut run = make_run();
        assert!(run.check(story, &cut, end, 2).is_ok());
        assert!(run.check(story, &cut, end + 0.2, 3).is_err());
        let mut run = make_run();
        let clock = DemoClock {
            in_moment: (end - 0.1) as f32,
            ..cut
        };
        assert!(run.check(battle, &clock, end - 0.1, 2).is_ok());
        assert!(run.check(story, &cut, end, 3).is_err());
    }

    #[test]
    fn monitor_rejects_skips_early_advances_bad_counts_and_hangs() {
        let clock = DemoClock::default();
        for cue in [DemoMoment::MarketCrash, DemoMoment::FlightReveal] {
            assert!(Soak::new(1).check(cue, &clock, 0.2, 0).is_err());
        }
        let mismatched = DemoClock { loops: 1, ..clock };
        assert!(Soak::new(1)
            .check(DemoMoment::TitleCard, &mismatched, 0.2, 0)
            .is_err());
        let hung = DemoClock {
            hold: true,
            in_moment: 400.,
            ..clock
        };
        assert!(Soak::new(1)
            .check(DemoMoment::TitleCard, &hung, 400., 0)
            .is_err());
    }
}
