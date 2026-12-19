//! Opt-in flight walkthrough. Drive the real controls and read back the live simulation.
use crate::proof::ProofTarget;
use bevy::{
    input::InputSystems,
    prelude::*,
    render::view::screenshot::{save_to_disk, ScreenshotCaptured},
    time::TimeUpdateStrategy,
};
use std::{env, fs, io::Read, path::PathBuf, time::Duration};
use world_3d_art::{AirBattle, AirState, Bomber, Flight, Page, Pursuit};

// Eight per drop, then a flyby, climb and high-altitude cruise on the second Atlas run.
const EXPECTED_SHOTS: usize = 2 * 8 + 3;

pub fn install(app: &mut App) {
    let Some(dir) = env::var_os("PATCH_BOMBER_TEST").map(PathBuf::from) else {
        return;
    };
    if app.world().get_resource::<shared_core::GameMode>() != Some(&shared_core::GameMode::Full)
        || env::args_os().any(|arg| arg == "--battle")
        || [
            "PATCH_AIR_TEST",
            "PATCH_CAMPAIGN_TEST",
            "PATCH_STORY_TEST",
            "PATCH_PRESENT_TEST",
            "PATCH_SOAK_LOOPS",
            "PATCH_VIDEO_PIPE",
        ]
        .iter()
        .any(|k| env::var_os(k).is_some())
        || env::var_os("PATCH_CAPTURE_DIR").is_some_and(|s| !s.is_empty())
        || !dir.is_absolute()
        || !fs::read_dir(&dir).is_ok_and(|mut files| files.next().is_none())
    {
        error!("PATCH_BOMBER_TEST needs an empty absolute directory, normal game startup and no other test or capture");
        app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
            exit.write(AppExit::error());
        });
        return;
    }
    info!("Bomber keyboard walkthrough at 30 Hz in {}", dir.display());
    crate::proof::install(app, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(
        33_333_333,
    )))
    .insert_resource(Run { dir, ..default() })
    .add_systems(PreUpdate, drive.after(InputSystems));
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Route {
    #[default]
    Atlas,
    Courier,
    Ordinary,
    Patrol,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Step {
    #[default]
    Title,
    Launch,
    Switched,
    Falling,
    PauseDrop,
    Landing,
    Flash,
    Expanding,
    Spreading,
    PauseCoating,
    Cloud,
    Coating,
    Coast,
    AfterCoast,
    Restart,
    Climb,
    LevelOff,
    NormalFire,
    Leave,
    Home,
    Finish,
}

#[derive(Default, Resource)]
struct Run {
    dir: PathBuf,
    shots: Vec<PathBuf>,
    saved: usize,
    dark: bool,
    engine_seen: bool,
    radio_seen: bool,
    guns_heard: bool,
    turn_heard: bool,
    route: Route,
    step: Step,
    age: u32,
    total: u32,
    frozen: (Option<Vec3>, f32, f32, f32, (u32, u32, u32, bool)),
    impact_time: f32,
    partial_radius: f32,
}

impl Run {
    fn advance(&mut self, step: Step) {
        info!(
            "Bomber frame {} {:?} entering {step:?}",
            self.total, self.route
        );
        self.step = step;
        self.age = 0;
    }

    fn capture(&mut self, commands: &mut Commands, proof: &ProofTarget, label: &'static str) {
        let path = self
            .dir
            .join(format!("{:02}-{label}.png", self.shots.len() + 1));
        info!("Bomber capture {}", path.display());
        commands
            .spawn(proof.shot())
            .observe(save_to_disk(path.clone()))
            .observe(move |shot: On<ScreenshotCaptured>, mut run: ResMut<Run>| {
                // Sample the play area, avoiding the HUD. Both native BGRA and
                // RGBA window buffers store the three color bytes before alpha.
                let lit = shot.image.data.as_deref().is_some_and(|data| {
                    let mut count = 0;
                    for y in (160..650).step_by(16) {
                        for x in (280..1160).step_by(16) {
                            let i = (y * 1440 + x) * 4;
                            if data
                                .get(i..i + 3)
                                .is_some_and(|rgb| rgb.iter().any(|&c| c > 28))
                            {
                                count += 1;
                            }
                        }
                    }
                    count >= 250
                });
                if !lit {
                    error!("Bomber screenshot {label} appears black");
                    run.dark = true;
                }
                run.saved += 1;
            });
        self.shots.push(path);
    }

    fn valid_pngs(&self) -> bool {
        self.shots.len() == EXPECTED_SHOTS
            && self.shots.iter().all(|path| {
                let mut header = [0; 24];
                let valid = fs::metadata(path).is_ok_and(|file| file.len() >= 32_000)
                    && fs::File::open(path)
                        .and_then(|mut file| file.read_exact(&mut header))
                        .is_ok()
                    && header[..8] == *b"\x89PNG\r\n\x1a\n"
                    && header[16..20] == 1440u32.to_be_bytes()
                    && header[20..24] == 810u32.to_be_bytes();
                if !valid {
                    error!(
                        "Missing, undersized or invalid screenshot {}",
                        path.display()
                    );
                }
                valid
            })
    }
}

#[allow(clippy::too_many_arguments)]
fn drive(
    proof: Res<ProofTarget>,
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    battle: Res<AirBattle>,
    flight: Res<Flight>,
    bomb: Res<Bomber>,
    pursuit: Res<Pursuit>,
    engines: Query<Option<&bevy::audio::AudioSink>, With<crate::turboprop::Motor>>,
    flex: Query<(), With<crate::turboprop::Strain>>,
    radio: Query<Option<&bevy::audio::AudioSink>, With<crate::turboprop::comms::Voice>>,
    reports: Query<&bevy::audio::AudioSink, With<crate::turboprop::comms::Report>>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::{
        Digit5, Escape, KeyA, KeyF, KeyO, KeyP, KeyR, KeyW, ShiftLeft, ShiftRight, Space,
    };
    use Step::*;
    if engines.iter().flatten().count() == 2 && !run.engine_seen {
        info!("Tu-95 propeller and turbine sinks active");
        run.engine_seen = true;
    }
    if !flex.is_empty() && !run.turn_heard {
        info!("Tu-95 airframe flex triggered during bank");
        run.turn_heard = true;
    }
    run.total += 1;
    run.age += 1;
    let t = run.age;
    let route = run.route;
    let wide = route == Route::Atlas;
    let patrol = route == Route::Patrol;
    let flying = flight.page == Page::Flying
        && battle.atlas.is_some() == wide
        && battle.state
            == if wide || patrol {
                AirState::Flying
            } else {
                AirState::Off
            };
    let blank = bomb.drop_position.is_none()
        && bomb.impact.is_none()
        && !bomb.coated()
        && bomb.radius == 0.;
    let passes = (
        pursuit.bursts,
        pursuit.swoops,
        pursuit.repelled,
        pursuit.gunning,
    );
    let idle = !bomb.selected
        && blank
        && !bomb.contrails
        && passes == (0, 0, 0, false)
        && !bomb.flattened_at(Vec3::ZERO);
    let home = flight.page == Page::Title
        && battle.state == AirState::Off
        && battle.atlas.is_none()
        && !bomb.visible
        && idle;
    let armed = flying && bomb.visible && bomb.wide == wide && bomb.selected;

    // Hold Space briefly across multiple updates so a held-key volley cannot slip through.
    keys.clear();
    let hold = matches!(run.step, Falling | NormalFire) && t <= 5;
    let release: Vec<_> = keys
        .get_pressed()
        .copied()
        .filter(|&k| !(hold && k == Space))
        .collect();
    for key in release {
        keys.release(key);
    }
    macro_rules! require {
        ($ok:expr, $why:literal) => {
            if !($ok) {
                error!("Bomber FAILED {} at {:?}/{:?}, frame {} (+{}), {:?}/{:?}, selected {}, drop {:?}, impact {:?}, age {:.3}, radius {:.2}, saved {}/{}",
                    $why, route, run.step, run.total, t, flight.page, battle.state, bomb.selected,
                    bomb.drop_position, bomb.impact, bomb.age, bomb.radius, run.saved, run.shots.len());
                exit.write(AppExit::error());
                return;
            }
        };
    }
    if !armed {
        require!(radio.is_empty(), "radio outside active bomber");
    }
    if !run.radio_seen && radio.iter().flatten().next().is_some() {
        run.radio_seen = true;
        info!("Tu-95 Russian flight radio active");
    }
    if !run.guns_heard && bomb.impact.is_none() && !reports.is_empty() {
        run.guns_heard = true;
        info!("Tu-95 defensive reports active");
    }
    if run.step == Finish && run.engine_seen {
        require!(
            run.radio_seen && run.guns_heard,
            "missing radio or gun audio"
        );
    }
    let shot = |run: &mut Run, commands: &mut Commands, atlas, courier| {
        run.capture(commands, &proof, if wide { atlas } else { courier });
    };
    require!(run.total < 2_100, "walkthrough timeout");
    require!(!run.dark, "black screenshot");
    require!(
        flight.air.pos.is_finite() && bomb.age.is_finite() && bomb.radius.is_finite(),
        "non-finite simulation data"
    );
    if matches!(route, Route::Atlas | Route::Courier) && flight.page != Page::Title {
        require!(
            flight.shots() == 0 && battle.fight.volleys == 0,
            "unexpected normal fire"
        );
    }
    if matches!(
        run.step,
        Flash | Expanding | Spreading | Cloud | Coating | Coast | AfterCoast
    ) {
        require!(
            armed && bomb.impact.is_some_and(|p| p.is_finite()),
            "impact disappeared"
        );
        let elapsed = flight.course_time - run.impact_time;
        require!((elapsed - bomb.age).abs() < 0.09, "effect timer drift");
        require!(
            elapsed < 3.65 || bomb.coated(),
            "map not flattened after 3.6 seconds"
        );
    }

    match run.step {
        Title => {
            require!(home, "unexpected activation at title");
            if t == 48 {
                keys.press(ShiftLeft);
                keys.press(Digit5);
            }
            if t == 60 {
                keys.press(KeyO);
                run.advance(Launch);
            }
        }
        Launch => {
            require!(
                flying && idle,
                "incorrect launch or plain 5 selected the bomber"
            );
            require!(
                bomb.visible != patrol && (!bomb.visible || bomb.wide == wide),
                "wrong map or active mode"
            );
            if t == 5 {
                keys.press(Digit5);
            }
            if t == 18 && matches!(route, Route::Atlas | Route::Courier) {
                shot(&mut run, &mut commands, "open-before", "free-before");
            }
            if t == 24 {
                if route == Route::Ordinary {
                    require!(flight.shots() == 0, "F launched with a volley");
                    keys.press(Space);
                    run.advance(NormalFire);
                } else {
                    keys.press(if wide { ShiftLeft } else { ShiftRight });
                    keys.press(Digit5);
                    run.advance(Switched);
                }
            }
        }
        Switched if patrol => {
            require!(
                flying && !bomb.visible && idle,
                "Air Battle accepted Shift+5"
            );
            if t == 4 {
                require!(battle.fight.volleys == 0, "unexpected Air Battle volley");
                keys.press(Space);
                run.advance(NormalFire);
            }
        }
        Switched => {
            require!(armed && blank, "switch failed or dropped early");
            if t == 14 {
                require!(
                    pursuit.gunning && pursuit.bursts == 1 && pursuit.repelled == 0,
                    "the tail gunner did not engage the first Sabre"
                );
                shot(&mut run, &mut commands, "open-switched", "free-switched");
            }
            if t == 19 {
                keys.press(Space);
                run.advance(Falling);
            }
        }
        Falling => {
            require!(
                armed && bomb.drop_position.is_some_and(|p| p.is_finite()) && bomb.impact.is_none(),
                "drop missing or premature impact"
            );
            if t == 19 {
                require!(
                    pursuit.repelled == 1 && pursuit.swoops == 1,
                    "missing first smoking breakaway"
                );
                shot(&mut run, &mut commands, "open-falling", "free-falling");
            }
            if t == 21 {
                keys.press(KeyP);
                run.advance(PauseDrop);
            }
        }
        PauseDrop | PauseCoating => {
            require!(
                flight.page == Page::Paused && (!wide || battle.state == AirState::Paused),
                "P did not pause"
            );
            let snapshot = (
                bomb.drop_position,
                bomb.age,
                bomb.radius,
                flight.course_time,
                passes,
            );
            if t == 1 {
                run.frozen = snapshot;
            }
            require!(
                run.frozen == snapshot && bomb.selected,
                "drop, spread or flight advanced during pause"
            );
            if t == 13 {
                keys.press(KeyP);
                let next = if run.step == PauseDrop {
                    Landing
                } else {
                    Cloud
                };
                run.advance(next);
            }
        }
        Landing => {
            require!(armed && t <= 70, "drop failed to land after resume");
            if let Some(p) = bomb.impact {
                require!(
                    p.is_finite() && bomb.age < 0.1 && bomb.drop_position.is_none(),
                    "invalid impact"
                );
                require!(
                    bomb.flattened_at(p) && !bomb.flattened_at(p + Vec3::X * 80.),
                    "impact did not begin at the touchdown point"
                );
                run.impact_time = flight.course_time - bomb.age;
                run.advance(Flash);
            }
        }
        Flash => {
            // Sample the falling edge, after the near-white peak.
            if bomb.age >= 0.32 {
                shot(&mut run, &mut commands, "open-flash", "free-flash");
                run.advance(Expanding);
            }
        }
        Expanding => {
            if bomb.age >= 0.6 {
                require!(
                    !bomb.coated() && bomb.radius > 0.,
                    "expected partial spread"
                );
                let center = bomb.impact.unwrap();
                require!(
                    bomb.flattened_at(center + Vec3::X * (bomb.radius - 1.))
                        && !bomb.flattened_at(center + Vec3::X * (bomb.radius + 1.)),
                    "flattening did not follow the shockwave"
                );
                shot(&mut run, &mut commands, "open-spread", "free-spread");
                run.partial_radius = bomb.radius;
                run.advance(Spreading);
            }
        }
        // Input runs before Update. Delay pause and restart until the image has rendered.
        Spreading => {
            if t == 4 {
                keys.press(KeyP);
                run.advance(PauseCoating);
            }
        }
        Cloud => {
            if bomb.age >= 1.48 {
                shot(&mut run, &mut commands, "open-mushroom", "free-mushroom");
                run.advance(Coating);
            }
        }
        Coating => {
            if bomb.age >= 4.2 {
                let edge = if wide { 1_200. } else { 55. };
                require!(
                    bomb.flattened_at(Vec3::new(edge, 0., -edge))
                        && bomb.flattened_at(Vec3::new(-edge, 0., edge)),
                    "map corners survived the wave"
                );
                require!(
                    bomb.coated() && bomb.radius > run.partial_radius,
                    "spread did not expand"
                );
                shot(&mut run, &mut commands, "open-coated", "free-coated");
                run.advance(Coast);
            }
        }
        Coast => {
            if wide && (4..=40).contains(&t) {
                keys.press(KeyA);
                keys.press(ShiftLeft);
            }
            if wide && t == 54 && run.engine_seen {
                require!(run.turn_heard, "bank did not trigger a creak");
            }
            if bomb.age >= 7.4 {
                require!(
                    pursuit.bursts >= 3 && pursuit.swoops >= 2 && pursuit.repelled >= 2,
                    "pursuit did not replenish after the initial pass"
                );
                shot(&mut run, &mut commands, "open-coast", "free-coast");
                run.advance(AfterCoast);
            }
        }
        AfterCoast => {
            if t == 4 {
                keys.press(if wide { KeyR } else { Escape });
                run.advance(if wide { Restart } else { Leave });
            }
        }
        Restart => {
            require!(
                flying && idle && bomb.visible && bomb.wide && flight.course_time < 0.5,
                "R did not reset Open Skies"
            );
            if t == 6 {
                keys.press(ShiftLeft);
                keys.press(Digit5);
                run.advance(Climb);
            }
        }
        Climb => {
            require!(
                wide && armed && blank && t <= 420,
                "climb stalled or hit the old ceiling"
            );
            if t == 38 {
                require!(
                    pursuit.swoops == 1 && pursuit.repelled == 1,
                    "missing Sabre flyby on restart"
                );
                run.capture(&mut commands, &proof, "open-flyby");
            }
            if flight.air.pos.y >= 140. {
                info!("Climbed to {:.1} m", flight.air.pos.y);
                run.capture(&mut commands, &proof, "open-high");
                run.advance(LevelOff);
            } else if t >= 42 {
                keys.press(ShiftLeft);
                keys.press(KeyW);
            }
        }
        LevelOff => {
            require!(
                armed && blank && flight.air.pos.y > 120.,
                "flight lost above cloud level"
            );
            if t == 72 {
                require!(
                    bomb.contrails && pursuit.bursts >= 2,
                    "missing contrails or high-altitude pursuit"
                );
                run.capture(&mut commands, &proof, "open-contrails");
            }
            if t == 78 {
                keys.press(Escape);
                run.advance(Leave);
            }
        }
        NormalFire => {
            require!(flying && idle, "Space triggered a drop without selection");
            if t == 7 {
                require!(
                    if patrol {
                        battle.fight.volleys > 0
                    } else {
                        flight.shots() > 0
                    },
                    "normal Space fire was lost"
                );
                keys.press(Escape);
                run.advance(Leave);
            }
        }
        Leave => {
            require!(flight.page == Page::Paused, "first Escape did not pause");
            if t == 6 {
                keys.press(Escape);
                run.advance(Home);
            }
        }
        Home => {
            require!(home, "Escape did not restore a clean title");
            if t == 8 {
                run.route = match route {
                    Route::Atlas => Route::Courier,
                    Route::Courier => Route::Ordinary,
                    Route::Ordinary => Route::Patrol,
                    Route::Patrol => {
                        run.advance(Finish);
                        return;
                    }
                };
                keys.press(if run.route == Route::Patrol {
                    KeyA
                } else {
                    KeyF
                });
                run.advance(Launch);
            }
        }
        Finish => {
            require!(home, "title did not persist");
            if run.saved == run.shots.len() {
                require!(run.valid_pngs(), "invalid PNG set");
                info!("Bomber PASS: pursuit, contrails, shockwave, pauses, resets and ordinary Space firing. {} screenshots in {}", run.saved,run.dir.display());
                exit.write(AppExit::Success);
            }
        }
    }
}
