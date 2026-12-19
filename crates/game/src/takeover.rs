//! --demo + PATCH_CAMPAIGN_TEST=<empty absolute directory>. Reuse the
//! campaign test's isolated checkpoint while running the real demo director.
use crate::campaign::{Campaign, Phase};
use audio_narrative::{dialogue::DialogueRunner, ui::UiPart};
use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        ButtonState, InputSystems,
    },
    prelude::*,
    time::TimeUpdateStrategy,
    window::PrimaryWindow,
};
use shared_core::{DemoClock, DemoMoment, DialogueActive, ExitDemoRequested, GameMode};
use std::{env, fs, path::PathBuf, time::Duration};
use world_3d_art::{AirBattle, AirState, Flight, Page};

pub fn install(app: &mut App) {
    let Some(dir) = env::var_os("PATCH_CAMPAIGN_TEST").map(PathBuf::from) else {
        return;
    };
    if app.world().get_resource::<GameMode>() != Some(&GameMode::Demo) {
        return;
    }
    if !dir.is_absolute()
        || !fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none())
        || ["PATCH_CAPTURE_DIR", "PATCH_SOAK_LOOPS", "PATCH_AIR_TEST"]
            .iter()
            .any(|k| env::var_os(k).is_some())
        || env::args_os().any(|a| a == "--present")
    {
        error!(
            "Demo takeover needs --demo alone and an empty absolute PATCH_CAMPAIGN_TEST directory"
        );
        app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
            exit.write(AppExit::error());
        });
        return;
    }
    // Air Battle listens immediately after InputSystems. Queue actual input
    // messages before it, so the menu key also follows the normal release path.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(
        16_666_667,
    )))
    .add_systems(PreUpdate, drive.before(InputSystems));
}

#[allow(clippy::too_many_arguments)]
fn drive(
    mut frame: Local<u32>,
    mut keys: MessageWriter<KeyboardInput>,
    windows: Query<Entity, With<PrimaryWindow>>,
    mode: Res<GameMode>,
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    talking: Res<DialogueActive>,
    dialogue: Res<DialogueRunner>,
    ui: Query<(&UiPart, &Node)>,
    mut departures: MessageReader<ExitDemoRequested>,
    air: Res<AirBattle>,
    flight: Res<Flight>,
    campaign: Res<Campaign>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    let n = *frame;
    let panel = ui
        .iter()
        .any(|(part, node)| *part == UiPart::BoxRoot && node.display != Display::None);
    macro_rules! check {
        ($ok:expr, $why:literal) => {
            if !($ok) {
                error!("Demo takeover FAILED at frame {n}: {}. {:?} {:?}, scene {:?}, dialogue {}, panel {}, patrol {:?}, page {:?}, campaign {:?}",
                    $why, *mode, *moment, dialogue.scene_id(), talking.0, panel, air.state, flight.page, campaign.phase);
                exit.write(AppExit::error());
                return;
            }
        };
    }
    if n == 72 {
        check!(
            *mode == GameMode::Demo
                && *moment == DemoMoment::FlightReveal
                && dialogue.scene_id() == Some("flight_reveal")
                && talking.0
                && panel
                && air.visible
                && air.state == AirState::Off
                && air.fight.elapsed > 0.3,
            "expected the demo patrol with a live dialogue box"
        );
    }
    if n >= 73 {
        check!(
            *mode == GameMode::Full
                && !talking.0
                && !dialogue.is_active()
                && !panel
                && !clock.hold
                && !flight.was_demo,
            "demo retained input or dialogue"
        );
    }
    match n {
        73 => check!(
            departures.read().count() == 1
                && air.fight.elapsed < 0.1
                && air.fight.remaining() == 6
                && air.fight.kills == 0,
            "patrol inherited the reel"
        ),
        87 => check!(
            flight.air.bank.abs() < 0.01,
            "holding launch key rolled the plane"
        ),
        165 => check!(
            air.state == AirState::Flying
                && air.visible
                && flight.page == Page::Flying
                && air.fight.elapsed > 1.
                && air.fight.volleys > 1
                && air.fight.kills > 0,
            "no player-controlled scout hit"
        ),
        175 => check!(
            air.state == AirState::Paused && flight.page == Page::Paused,
            "pause failed"
        ),
        188 => check!(
            air.state == AirState::Off
                && !air.visible
                && flight.page == Page::Title
                && campaign.phase == Phase::Off,
            "Escape did not return home"
        ),
        196 => {
            check!(
                campaign.phase == Phase::Brief
                    && campaign.chapter == 0
                    && flight.page == Page::Story
                    && air.state == AirState::Off
                    && !air.visible,
                "C did not open the first campaign briefing"
            );
            info!("Demo takeover PASS. Live dialogue to Air battle, scout hit, pause, home and campaign.");
            exit.write(AppExit::Success);
        }
        _ => {}
    }

    // Each press has exactly one release. Hold A briefly to catch launch-roll leakage.
    let (start, code, logical) = match n {
        30 | 31 => (30, KeyCode::KeyN, Key::Character("n".into())),
        72 | 87 => (72, KeyCode::KeyA, Key::Character("a".into())),
        90 | 161 => (90, KeyCode::KeyF, Key::Character("f".into())),
        165 | 166 => (165, KeyCode::KeyP, Key::Character("p".into())),
        175 | 176 => (175, KeyCode::Escape, Key::Escape),
        188 | 189 => (188, KeyCode::KeyC, Key::Character("c".into())),
        _ => return,
    };
    let Ok(window) = windows.single() else {
        error!("Demo takeover requires one primary window");
        exit.write(AppExit::error());
        return;
    };
    keys.write(KeyboardInput {
        key_code: code,
        logical_key: logical,
        state: if n == start {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        },
        text: None,
        repeat: false,
        window,
    });
}
