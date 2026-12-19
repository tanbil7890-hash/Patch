//! Opt-in keyboard walkthrough of Air Battle and Open Skies. Never writes game or combat state.
use crate::proof::ProofTarget;
use bevy::{
    input::InputSystems,
    prelude::*,
    render::view::screenshot::{save_to_disk, ScreenshotCaptured},
    time::TimeUpdateStrategy,
};
use std::{env, fs, io::Read, path::PathBuf, time::Duration};
use world_3d_art::{AirBattle, AirState, Flight, Page};

pub fn install(app: &mut App) {
    let Some(dir) = env::var_os("PATCH_AIR_TEST").map(PathBuf::from) else {
        return;
    };
    let conflict = app.world().get_resource::<shared_core::GameMode>()
        == Some(&shared_core::GameMode::Demo)
        || [
            "PATCH_CAMPAIGN_TEST",
            "PATCH_CAPTURE_DIR",
            "PATCH_SOAK_LOOPS",
        ]
        .iter()
        .any(|key| env::var_os(key).is_some_and(|s| !s.is_empty()));
    if conflict
        || !dir.is_absolute()
        || !fs::read_dir(&dir).is_ok_and(|mut files| files.next().is_none())
    {
        error!(
            "PATCH_AIR_TEST needs an empty absolute directory and no other active capture or test"
        );
        app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
            exit.write(AppExit::error());
        });
        return;
    }
    info!(
        "Air Battle and Open Skies keyboard test at 60 Hz in {}",
        dir.display()
    );
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(
        16_666_667,
    )))
    .insert_resource(Run { dir, ..default() })
    .add_systems(PreUpdate, drive.after(InputSystems));
}

#[derive(Debug, Default, Clone, Copy)]
enum Step {
    #[default]
    Title,
    Fire,
    Turn,
    Pause,
    Zoom,
    Coast,
    Defeat,
    Retry,
    Leave,
    Home,
    Explore,
    Collected,
    Park,
    Finish,
}

#[derive(Default, Resource)]
struct Run {
    dir: PathBuf,
    shots: Vec<PathBuf>,
    saved: usize,
    dark: bool,
    step: Step,
    age: u32,
    total: u32,
    start: Vec3,
    paused: Vec3,
    frozen: f32,
    target: usize,
}

impl Run {
    fn advance(&mut self, step: Step) {
        info!("Air Battle frame {} entering {step:?}", self.total);
        self.step = step;
        self.age = 0;
    }

    fn capture(&mut self, commands: &mut Commands, proof: &ProofTarget, label: &'static str) {
        let path = self
            .dir
            .join(format!("{:02}-{label}.png", self.shots.len() + 1));
        info!("Air Battle capture {}", path.display());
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
                    error!("Air Battle screenshot {label} appears black");
                    run.dark = true;
                }
                run.saved += 1;
            });
        self.shots.push(path);
    }

    fn valid_pngs(&self) -> bool {
        self.shots.len() == 9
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

fn drive(
    proof: Res<ProofTarget>,
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    battle: Res<AirBattle>,
    flight: Res<Flight>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::{Enter, Escape, KeyA, KeyD, KeyF, KeyO, KeyP, KeyR, KeyW, KeyZ, Tab};
    use Step::*;
    run.total += 1;
    run.age += 1;
    let t = run.age;
    // Preserve held-key edges. Repeated taps would mask a broken auto-fire loop.
    let held: &[KeyCode] = match run.step {
        Fire => &[KeyF],
        Turn if t <= 24 => &[KeyD, KeyW],
        Zoom if t <= 32 => &[KeyZ],
        _ => &[],
    };
    keys.clear();
    let released: Vec<_> = keys
        .get_pressed()
        .copied()
        .filter(|key| !held.contains(key))
        .collect();
    for key in released {
        keys.release(key);
    }
    for &key in held {
        keys.press(key);
    }
    let fight = &battle.fight;
    let pos = flight.air.pos;
    let flying = battle.state == AirState::Flying;
    let fresh = fight.health >= 99.9
        && fight.remaining() == 6
        && fight.kills == 0
        && fight.volleys == 0
        && fight.elapsed < 0.1
        && pos.distance(run.start) < 2.;
    macro_rules! require {
        ($ok:expr, $why:literal) => {
            if !($ok) {
                error!("Air Battle FAILED {} at {:?} frame {} (+{}). State {:?}, page {:?}, position {:?}, elapsed {:.2}, shield {:.1}, {} left, {} kills, {} volleys, {} of {} screenshots",
                    $why, run.step, run.total, t, battle.state, flight.page, pos, fight.elapsed,
                    fight.health, fight.remaining(), fight.kills, fight.volleys, run.saved, run.shots.len());
                exit.write(AppExit::error());
                return;
            }
        };
    }
    require!(run.total < 4_200, "walkthrough timed out");
    require!(!run.dark, "black frame");
    require!(
        !flying || (battle.visible && flight.page == Page::Flying && !flight.hidden),
        "battle view or HUD hidden during active flight"
    );
    require!(
        pos.is_finite() && fight.elapsed.is_finite() && fight.health.is_finite(),
        "non-finite flight data"
    );
    match run.step {
        Title => {
            require!(
                battle.state == AirState::Off && flight.page == Page::Title,
                "expected title"
            );
            if t == 110 {
                keys.press(KeyA);
                run.advance(Fire);
            }
        }
        Fire => {
            require!(flying, "A did not launch Air Battle");
            if t == 1 {
                require!(
                    fight.remaining() == 6 && fight.kills == 0 && fight.volleys == 0,
                    "invalid initial formation"
                );
                run.start = pos;
            }
            if t == 22 {
                require!(
                    fight.volleys >= 2 && fight.kills == 0 && !fight.shots.is_empty(),
                    "expected shots in flight"
                );
                run.capture(&mut commands, &proof, "tracers");
            }
            require!(
                t <= 240,
                "straight fire did not down scout within four seconds"
            );
            if fight.kills > 0 {
                require!(
                    t > 22
                        && fight.remaining() < 6
                        && fight.volleys >= 2
                        && fight.confirmed > 0.
                        && fight
                            .pilots
                            .first()
                            .is_some_and(|pilot| !pilot.ally && pilot.hp <= 0.),
                    "no confirmed player hit"
                );
                info!(
                    "Scout down after {:.2}s and {} volleys",
                    fight.elapsed, fight.volleys
                );
                run.capture(&mut commands, &proof, "scout-down");
                run.advance(Turn);
            }
        }
        Turn => {
            require!(flying, "left battle before steering");
            if t == 25 {
                require!(
                    flight.air.bank.abs() > 0.1 && flight.air.pitch.abs() > 0.03,
                    "bank or pitch did not respond"
                );
                run.capture(&mut commands, &proof, "bank");
            }
            if t == 34 {
                keys.press(KeyP);
                run.advance(Pause);
            }
        }
        Pause => {
            require!(battle.state == AirState::Paused, "P did not pause");
            if t == 1 {
                run.paused = pos;
                run.frozen = fight.elapsed;
            }
            require!(
                pos == run.paused && fight.elapsed == run.frozen,
                "battle advanced while paused"
            );
            if t == 16 {
                run.capture(&mut commands, &proof, "pause");
            }
            if t == 30 {
                keys.press(KeyP);
                run.advance(Zoom);
            }
        }
        Zoom => {
            require!(flying, "P did not resume");
            if t == 28 {
                require!(
                    fight.elapsed > run.frozen + 0.2 && pos.distance(run.paused) > 1.,
                    "resumed battle stayed frozen"
                );
                require!(flight.chase.zoom > 0.5, "Z did not zoom");
                run.capture(&mut commands, &proof, "zoom");
            }
            if t == 46 {
                keys.press(KeyR);
                run.advance(Coast);
            }
        }
        Coast => {
            if t == 1 {
                require!(flying && fresh, "R did not reset the battle");
            }
            require!(
                fight.volleys == 0 && fight.kills == 0,
                "unexpected player fire after restart"
            );
            require!(t < 2_700, "idle aircraft never reached defeat");
            if battle.state == AirState::Lost {
                require!(
                    fight.health <= 0. || pos.x.abs().max(pos.z.abs()) >= 300.,
                    "unexpected defeat before the boundary"
                );
                run.advance(Defeat);
            } else {
                require!(flying, "unexpected state on idle flight");
            }
        }
        Defeat => {
            require!(battle.state == AirState::Lost, "defeat did not persist");
            if t == 24 {
                run.capture(&mut commands, &proof, "defeat");
            }
            if t == 42 {
                keys.press(Enter);
                run.advance(Retry);
            }
        }
        Retry => {
            require!(flying, "Enter did not retry");
            if t == 1 {
                require!(fresh, "retry retained old battle state");
            }
            if t == 30 {
                require!(
                    fight.elapsed > 0.3 && pos.distance(run.start) > 1.,
                    "retry failed to move"
                );
                run.capture(&mut commands, &proof, "retry");
            }
            if t == 46 {
                keys.press(KeyP);
                run.advance(Leave);
            }
        }
        Leave => {
            require!(battle.state == AirState::Paused, "retry did not pause");
            if t == 12 {
                keys.press(Escape);
                run.advance(Home);
            }
        }
        Home => {
            require!(
                battle.state == AirState::Off && flight.page == Page::Title,
                "Escape did not return home"
            );
            if t == 20 {
                keys.press(KeyO);
                run.advance(Explore);
            }
        }
        Explore => {
            require!(flying, "O did not launch Open Skies");
            let Some(atlas) = battle.atlas.as_ref() else {
                error!("Open Skies launched without an atlas");
                exit.write(AppExit::error());
                return;
            };
            if t == 1 {
                require!(
                    pos.distance(Vec3::new(0., 38., 140.)) < 1. && atlas.count() == 0,
                    "unexpected Open Skies start"
                );
            }
            require!(t <= 450, "straight flight missed the first site");
            if t == 180 {
                require!(atlas.count() == 0, "site awarded on approach");
                run.capture(&mut commands, &proof, "open-skies");
            }
            if atlas.count() != 0 {
                require!(
                    atlas.count() == 1 && pos.distance(Vec3::new(0., 38., 35.)) <= 13.05,
                    "wrong site or incorrect discovery radius"
                );
                info!("Open Skies first site at {pos:?} after {t} frames");
                run.advance(Collected);
            }
        }
        Collected => {
            require!(flying, "Open Skies stopped after the first site");
            let Some(atlas) = battle.atlas.as_ref().filter(|a| a.count() == 1) else {
                error!("Open Skies lost or double-counted the first site");
                exit.write(AppExit::error());
                return;
            };
            if t == 14 {
                run.capture(&mut commands, &proof, "site-discovered");
            }
            if t == 44 {
                run.target = atlas.target;
                keys.press(Tab);
            }
            if t == 50 {
                require!(
                    atlas.target != run.target,
                    "Tab did not change the destination"
                );
                keys.press(KeyP);
                run.advance(Park);
            }
        }
        Park => {
            require!(
                battle.state == AirState::Paused
                    && flight.page == Page::Paused
                    && battle.atlas.as_ref().is_some_and(|a| a.count() == 1),
                "pause did not preserve the Open Skies atlas"
            );
            if t == 1 {
                run.paused = pos;
            }
            require!(pos == run.paused, "Open Skies moved while paused");
            if t == 15 {
                keys.press(Escape);
                run.advance(Finish);
            }
        }
        Finish => {
            require!(
                battle.state == AirState::Off && !battle.visible && flight.page == Page::Title,
                "leaving Open Skies failed"
            );
            require!(t < 360, "screenshot readback timed out");
            if t >= 20 && run.saved == run.shots.len() {
                require!(run.valid_pngs(), "screenshot verification failed");
                info!("Air Battle PASS in {} frames. Scout hit, steering, pause, zoom, restart, loss, retry, Open Skies discovery, Tab and home. {} PNGs", run.total, run.saved);
                exit.write(AppExit::Success);
            }
        }
    }
}
