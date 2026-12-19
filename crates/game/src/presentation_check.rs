//! Opt-in end-to-end check: PATCH_PRESENT_TEST=/new/empty/directory game --present.
//! Register PresentationCheck after PresentationPlugin. Only input and test time
//! are simulated. The show, demo, and game resources are read-only here.
use crate::proof::ProofTarget;
use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        ButtonState, InputSystems,
    },
    prelude::*,
    render::view::screenshot::{save_to_disk, ScreenshotCaptured},
    time::TimeUpdateStrategy,
    window::PrimaryWindow,
};
use presentation::{
    deck::Layout,
    flow::{self, Phase},
    Show,
};
use shared_core::{DemoClock, DemoMoment, GameMode, Presenting};
use std::{collections::VecDeque, env, fs, path::PathBuf, time::Duration};
use world_3d_art::AirBattle;

pub struct PresentationCheck;

impl Plugin for PresentationCheck {
    fn build(&self, app: &mut App) {
        let Some(dir) = env::var_os("PATCH_PRESENT_TEST").map(PathBuf::from) else {
            return;
        };
        let installed = app.world().get_resource::<Show>();
        let alone = ![
            "PATCH_CAMPAIGN_TEST",
            "PATCH_AIR_TEST",
            "PATCH_CAPTURE_DIR",
            "PATCH_SOAK_LOOPS",
            "PATCH_STORY_TEST",
            "PATCH_VIDEO_PIPE",
        ]
        .iter()
        .any(|name| env::var_os(name).is_some_and(|v| !v.is_empty()));
        if installed.is_none()
            || !Presenting::from_args().active
            || !alone
            || !dir.is_absolute()
            || !fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none())
        {
            error!("PATCH_PRESENT_TEST needs --present, an empty absolute directory and no other capture drivers");
            app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::error());
            });
            return;
        }
        let show = installed.unwrap();
        let quick = env::var("PATCH_PRESENT_EARLY_END").as_deref() == Ok("1");
        let steps = plan(show.deck.intro_len, show.deck.len(), quick);
        info!(
            "Presentation QA: {} slides, early End = {quick}, output {}",
            show.deck.len(),
            dir.display()
        );
        crate::proof::install(app, true);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )))
        .insert_resource(Run {
            dir,
            steps,
            ..default()
        })
        .add_systems(PreUpdate, drive.before(InputSystems));
    }
}

#[derive(Clone, Copy, Debug)]
enum View {
    Slide(usize),
    FlyIn,
    Live(DemoMoment),
    Paused,
    HoldStory,
    // Wait for the actual demo director to cue this shot without injecting a key.
    Natural(DemoMoment, f32),
    FlyOut,
}

#[derive(Clone, Debug)]
struct Step {
    key: Option<KeyCode>,
    frames: u32,
    view: View,
    shot: Option<String>,
}

fn plan(intro: usize, len: usize, quick: bool) -> VecDeque<Step> {
    use DemoMoment::*;
    use KeyCode::*;
    use View::*;
    let mut steps = VecDeque::new();
    let mut push = |key, frames, view, label: &str| {
        steps.push_back(Step {
            key,
            frames,
            view,
            shot: (!label.is_empty()).then(|| label.to_owned()),
        });
    };
    // Wait for fonts and pipelines first. Exercise both keyboard and clicker
    // input, including backtracking across a completed slide fade.
    push(None, 64, Slide(0), "slide-01");
    push(Some(ArrowLeft), 5, Slide(0), "");
    for i in 1..intro {
        let key = [ArrowRight, PageDown, ArrowDown, Enter, KeyN][(i - 1) % 5];
        push(Some(key), 7, Slide(i), &format!("slide-{:02}", i + 1));
        if i == 1 {
            push(Some(ArrowLeft), 6, Slide(0), "back");
            push(Some(Space), 6, Slide(1), "");
        }
    }
    push(Some(ArrowRight), 3, FlyIn, "");
    push(Some(ArrowRight), 5, FlyIn, "fly-in");
    push(None, 24, Live(FlightReveal), "air");
    push(Some(Escape), 4, Live(FlightReveal), "");
    push(Some(KeyA), 4, Live(FlightReveal), "");
    push(Some(KeyH), 10, Paused, "paused");
    push(Some(KeyH), 6, Live(FlightReveal), "resumed");
    push(
        Some(PageDown),
        40,
        Live(GingerbreadCollapse),
        "clicker-collapse",
    );
    push(Some(ArrowRight), 16, Live(RhythmEncounter), "jump-rhythm");
    // R restarts the tour at the title camera, not at the first pitch slide.
    push(Some(KeyR), 19, Live(TitleCard), "replay");
    push(Some(KeyN), 28, Live(FlightReveal), "replay-flight");
    if quick {
        push(Some(PageDown), 8, Live(GingerbreadCollapse), "");
        push(Some(PageDown), 8, Live(RhythmEncounter), "");
        push(Some(PageDown), 34, Live(SourPatchBeat), "early-dialogue");
        push(Some(KeyH), 5, HoldStory, "held-dialogue");
        push(Some(End), 6, FlyOut, "early-end");
    } else {
        for (moment, sec, label) in [
            (GingerbreadCollapse, 4.0, "collapse"),
            (RhythmEncounter, 7.0, "rhythm"),
            (SourPatchBeat, 5.0, "quiet"),
            (MarketCrash, 5.9, "crash"),
            (EndCard, 5.3, "end-card"),
        ] {
            push(None, 1, Natural(moment, sec), label);
        }
        push(None, 1, FlyOut, "fly-out");
    }
    for i in intro..len {
        let key = if i == intro { None } else { Some(PageDown) };
        push(
            key,
            if i == intro { 21 } else { 7 },
            Slide(i),
            &format!("slide-{:02}", i + 1),
        );
        if i == intro {
            push(Some(PageUp), 6, Slide(i), "");
        }
    }
    // The closing slide stays up for questions.
    push(Some(ArrowRight), 6, Slide(len - 1), "");
    if len > intro + 1 {
        push(Some(PageUp), 6, Slide(len - 2), "");
        push(Some(Enter), 6, Slide(len - 1), "");
    }
    push(Some(Escape), 9, Slide(len - 1), "closing-hold");
    push(Some(Home), 8, Slide(0), "restart");
    steps
}

#[derive(Resource, Default)]
struct Run {
    dir: PathBuf,
    steps: VecDeque<Step>,
    age: u32,
    frames: u32,
    shots: Vec<PathBuf>,
    saved: usize,
    paused_at: Option<f32>,
    bad: bool,
}

fn send(keys: &mut MessageWriter<KeyboardInput>, code: KeyCode, pressed: bool, window: Entity) {
    use KeyCode::*;
    let logical_key = match code {
        ArrowRight => Key::ArrowRight,
        ArrowLeft => Key::ArrowLeft,
        ArrowDown => Key::ArrowDown,
        PageDown => Key::PageDown,
        PageUp => Key::PageUp,
        Enter => Key::Enter,
        Space => Key::Space,
        End => Key::End,
        Escape => Key::Escape,
        Home => Key::Home,
        KeyN => Key::Character("n".into()),
        KeyR => Key::Character("r".into()),
        KeyH => Key::Character("h".into()),
        KeyA => Key::Character("a".into()),
        _ => unreachable!(),
    };
    keys.write(KeyboardInput {
        key_code: code,
        logical_key,
        window,
        repeat: false,
        text: None,
        state: if pressed {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        },
    });
}

#[allow(clippy::too_many_arguments)]
fn drive(
    mut run: ResMut<Run>,
    mut commands: Commands,
    mut keys: MessageWriter<KeyboardInput>,
    windows: Query<Entity, With<PrimaryWindow>>,
    proof: Res<ProofTarget>,
    show: Res<Show>,
    presenting: Res<Presenting>,
    mode: Res<GameMode>,
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    air: Res<AirBattle>,
    headings: Query<(&Text, &TextColor, &ComputedNode)>,
    mut exit: MessageWriter<AppExit>,
) {
    use View::*;
    run.frames += 1;
    run.age += 1;
    let s = show.state;
    macro_rules! check {
        ($ok:expr, $why:literal) => {
            if !($ok) {
                error!("Presentation FAILED at frame {}: {}. Wanted {:?}, found {:?}, slide {}, moment {:?} at {:.2}s, held {}, captured {}/{}.",
                    run.frames, $why, run.steps.front(), s.phase, s.slide + 1, *moment,
                    clock.in_moment, clock.hold, run.saved, run.shots.len());
                exit.write(AppExit::error());
                return;
            }
        };
    }
    check!(
        !run.bad && run.frames < 3400 && run.age < 1100,
        "invalid screenshot or timeout"
    );
    check!(
        *mode == GameMode::Demo && presenting.active && !air.active(),
        "show lost control"
    );
    check!(
        presenting.slides_on_screen == s.phase.slides_on_screen(),
        "slide input gate disagrees with phase"
    );
    let Some(step) = run.steps.front().cloned() else {
        if run.saved == run.shots.len() && run.age >= 4 {
            check!(
                run.shots
                    .iter()
                    .all(|p| fs::metadata(p).is_ok_and(|m| m.len() >= 2048)),
                "missing PNG"
            );
            info!("Presentation PASS. {} slides, {} validated screenshots, {} frames, closing hold and Home restart verified.",
                show.deck.len(), run.saved, run.frames);
            exit.write(AppExit::Success);
        }
        return;
    };
    if let Some(key) = step.key {
        if run.age <= 2 {
            let Ok(window) = windows.single() else {
                error!("Presentation QA needs a primary window");
                exit.write(AppExit::error());
                return;
            };
            send(&mut keys, key, run.age == 1, window);
        }
    }
    if matches!(step.view, Paused) && run.age >= 3 {
        check!(s.paused, "pause did not engage");
        let frozen = *run.paused_at.get_or_insert(clock.in_moment);
        check!(
            (clock.in_moment - frozen).abs() < 0.0001,
            "camera time advanced while paused"
        );
    }
    if run.age < step.frames {
        return;
    }
    let mut inset = None;
    match step.view {
        Slide(i) => {
            let expected = if i < show.deck.intro_len {
                Phase::Intro
            } else {
                Phase::Outro
            };
            check!(
                s.phase == expected && s.slide == i && s.from_slide.is_none(),
                "wrong slide or unfinished blend"
            );
            check!(
                *moment == DemoMoment::TitleCard && clock.hold && clock.in_moment < 6.65,
                "slide leaked into tour"
            );
            let slide = &show.deck.slides[i];
            check!(
                headings
                    .iter()
                    .any(|(text, color, node)| text.0 == slide.title
                        && color.0.alpha() > 0.9
                        && node.size().x > 3.),
                "slide heading missing or invisible"
            );
            let size = Vec2::new(1440., 810.);
            inset = match slide.layout {
                Layout::Window => Some(flow::window_slide_rect(size)),
                Layout::Closing => Some(flow::closing_rect(size)),
                _ => None,
            };
        }
        FlyIn => check!(
            s.phase == Phase::FlyIn && *moment == DemoMoment::FlightReveal,
            "fly-in skipped flight"
        ),
        HoldStory => check!(
            s.phase == Phase::Demo && s.paused && *moment == DemoMoment::SourPatchBeat,
            "night scene did not pause"
        ),
        Paused => check!(
            s.phase == Phase::Demo && s.paused && *moment == DemoMoment::FlightReveal,
            "pause did not hold the scene"
        ),
        Live(expected) | Natural(expected, _) => {
            check!(
                s.phase == Phase::Demo && !s.paused,
                "demo inactive or still paused"
            );
            if let Some(frozen) = run.paused_at.take() {
                check!(
                    clock.in_moment > frozen + 0.1,
                    "camera time failed to resume"
                );
            }
            if let Natural(_, seconds) = step.view {
                if moment.next() == expected {
                    return;
                }
                check!(*moment == expected, "automatic tour skipped a scene");
                if clock.in_moment < seconds {
                    return;
                }
            }
            check!(*moment == expected, "incorrect live camera");
            if matches!(
                expected,
                DemoMoment::FlightReveal | DemoMoment::RhythmEncounter
            ) {
                check!(
                    air.visible && air.fight.elapsed > 0.2,
                    "live patrol did not run"
                );
            }
        }
        FlyOut => {
            if step.key.is_none() && s.phase == Phase::Demo && *moment == DemoMoment::EndCard {
                return;
            }
            check!(
                s.phase == Phase::FlyOut
                    && *moment == DemoMoment::TitleCard
                    && clock.hold
                    && clock.loops == 0,
                "unexpected fly-out or tour loop"
            );
            if s.t < 0.48 {
                return;
            }
        }
    }
    if let Some(label) = step.shot {
        let path = run
            .dir
            .join(format!("{:02}-{label}.png", run.shots.len() + 1));
        info!(
            "Presentation {:?} at {:.2}s -> {}",
            *moment,
            clock.in_moment,
            path.display()
        );
        commands
            .spawn(proof.shot())
            .observe(save_to_disk(path.clone()))
            .observe(move |shot: On<ScreenshotCaptured>, mut run: ResMut<Run>| {
                let img = &shot.image;
                // Check the inside of each live window as well as the plain
                // slides. A flat field or a black image cannot count as a hit.
                let r = inset.unwrap_or(Rect::new(0., 0., 1440., 810.));
                let valid = (img.width(), img.height()) == (1440, 810)
                    && img.data.as_deref().is_some_and(|data| {
                        let mut min = u16::MAX;
                        let mut max = 0;
                        for y in (r.min.y as usize + 20..r.max.y as usize - 20).step_by(5) {
                            for x in (r.min.x as usize + 20..r.max.x as usize - 20).step_by(5) {
                                let i = (y * 1440 + x) * 4;
                                let Some(p) = data.get(i..i + 3) else {
                                    return false;
                                };
                                let v = p[0] as u16 + p[1] as u16 + p[2] as u16;
                                min = min.min(v);
                                max = max.max(v);
                            }
                        }
                        max.saturating_sub(min) > 55
                    });
                if !valid {
                    error!("Presentation capture {label} is blank or incorrectly sized");
                    run.bad = true;
                }
                run.saved += 1;
            });
        run.shots.push(path);
    }
    run.steps.pop_front();
    run.age = 0;
}
