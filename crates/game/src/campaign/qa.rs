//! Opt-in keyboard playthrough. Campaign, economy and flight state are read-only.
use super::{Campaign, Phase};
use crate::proof::ProofTarget;
use bevy::{
    input::InputSystems,
    prelude::*,
    render::view::screenshot::{save_to_disk, ScreenshotCaptured},
    time::TimeUpdateStrategy,
};
use gameplay_economy::{
    market::CandyMarket,
    rhythm::{EncounterOutcome, NoteState, RhythmCombatState, LANE_KEYS},
};
use std::{env, fs, io::Read, path::PathBuf, time::Duration};
use world_3d_art::{Flight, Page};

pub(super) fn install(app: &mut App) {
    let Some(dir) = env::var_os("PATCH_CAMPAIGN_TEST").map(PathBuf::from) else {
        return;
    };
    if !dir.is_absolute() || !fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none()) {
        error!("PATCH_CAMPAIGN_TEST requires an absolute, empty directory");
        app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
            exit.write(AppExit::error());
        });
        return;
    }
    info!("Campaign keyboard test at 60 Hz in {}", dir.display());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(
        16_666_667,
    )))
    .insert_resource(Run { dir, ..default() })
    .add_systems(PreUpdate, drive.after(InputSystems));
}

#[derive(Resource, Default)]
struct Run {
    dir: PathBuf,
    paths: Vec<PathBuf>,
    saved: usize,
    phase: Option<Phase>,
    age: u32,
    total: u32,
    leaving_market: bool,
    continued: bool,
    lost: bool,
    retried: bool,
    victory: bool,
    bought: bool,
    upgraded: bool,
    holdings: u32,
    tier: u32,
    delivered: [bool; 3],
    taps: [u32; 3],
    hits: [u32; 3],
    rhythm_shot: bool,
}

impl Run {
    fn shot(&mut self, commands: &mut Commands, proof: &ProofTarget, label: &str) {
        let name = format!("{:02}-{label}.png", self.paths.len() + 1);
        info!("Campaign capture {name}");
        let path = self.dir.join(name);
        commands
            .spawn(proof.shot())
            .observe(save_to_disk(path.clone()))
            .observe(|_: On<ScreenshotCaptured>, mut run: ResMut<Run>| run.saved += 1);
        self.paths.push(path);
    }

    fn verify_images(&self) -> bool {
        self.paths.iter().all(|path| {
            let mut header = [0; 24];
            fs::File::open(path)
                .and_then(|mut f| f.read_exact(&mut header))
                .is_ok()
                && header[..8] == *b"\x89PNG\r\n\x1a\n"
                && header[16..20] == 1440u32.to_be_bytes()
                && header[20..24] == 810u32.to_be_bytes()
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn drive(
    proof: Res<ProofTarget>,
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    c: Res<Campaign>,
    flight: Res<Flight>,
    market: Res<CandyMarket>,
    combat: Res<RhythmCombatState>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    use Phase::*;
    keys.clear();
    keys.release_all();
    run.total += 1;
    let i = c.chapter;
    if run.phase != Some(c.phase) {
        run.phase = Some(c.phase);
        run.age = 0;
        run.rhythm_shot = false;
        info!("Campaign frame {} chapter {} {:?}: rings {}, points {}/{}, score {}, medals {:?}, reason {:?}",
            run.total, i+1, c.phase, c.rings, c.points, c.goal, c.score, c.medals, c.reason);
    }
    run.age += 1;
    let age = run.age;
    macro_rules! require {
        ($ok:expr, $message:literal) => {
            if !($ok) {
                error!("Campaign test failed: {} at {:?} chapter {}, frame {} (+{}), page {:?}, reason {:?}, taps {:?}, hits {:?}, captures {}/{}",
                    $message, c.phase, i + 1, run.total, age, flight.page, c.reason,
                    run.taps, run.hits, run.saved, run.paths.len());
                exit.write(AppExit::error());
                return;
            }
        };
    }
    let limit = match c.phase {
        Flight => 1_500,
        Battle => 4_200,
        _ => 600,
    };
    require!(age < limit && run.total < 21_600, "timeout");
    require!(i < 3 || matches!(c.phase, Off | Victory), "invalid chapter");
    match c.phase {
        Off => {
            require!(flight.page == Page::Title, "expected the home screen");
            if run.victory {
                if age == 20 {
                    run.shot(&mut commands, &proof, "home");
                }
                if age > 20 && run.saved == run.paths.len() {
                    require!(
                        run.verify_images(),
                        "screenshot missing or wrong resolution"
                    );
                    info!("Campaign PASS in {} frames. Three deliveries, market continue, purchase, upgrade, loss and retry. Taps {:?}, hits {:?}, {} PNGs",
                        run.total, run.taps, run.hits, run.saved);
                    exit.write(AppExit::Success);
                }
            } else {
                if age == 100 {
                    let label = if run.leaving_market {
                        "continue"
                    } else {
                        "title"
                    };
                    run.shot(&mut commands, &proof, label);
                }
                if age == 112 {
                    keys.press(KeyC);
                }
            }
        }
        Brief => {
            require!(
                !run.leaving_market || run.continued,
                "continue lost the market checkpoint"
            );
            if age == 36 {
                run.shot(&mut commands, &proof, &format!("brief-{}", i + 1));
            }
            if age == 48 {
                keys.press(Enter);
            }
        }
        Flight => {
            if age == 170 {
                require!(
                    flight.page == Page::Flying && flight.course_time > 2.,
                    "flight did not launch"
                );
                run.shot(&mut commands, &proof, &format!("flight-{}", i + 1));
            }
            // Keep the controls neutral. Every route has a safe path at cruise.
        }
        Market => {
            require!(
                i != 0 || age < 28 || run.continued,
                "Escape did not return to the title"
            );
            if age == 8 {
                require!(
                    c.goal > 0 && c.points >= c.goal && c.rings > 0,
                    "delivery missed its target"
                );
                require!(market.terminal_open, "market closed");
                run.delivered[i] = true;
            }
            if i == 0 && !run.leaving_market {
                if age == 22 {
                    run.leaving_market = true;
                    keys.press(Escape);
                }
                return;
            }
            if i == 0 {
                if age == 14 {
                    require!(!market.packed_snack, "C bought a snack on Continue");
                    run.continued = true;
                    run.holdings = market.holdings.iter().sum();
                    run.tier = combat.weapon_tier;
                    keys.press(KeyB);
                }
                if age == 21 {
                    require!(
                        market.holdings.iter().sum::<u32>() == run.holdings + 1,
                        "B did not buy one unit"
                    );
                    run.bought = true;
                    keys.press(KeyU);
                }
                if age == 30 {
                    require!(combat.weapon_tier == run.tier + 1, "U did not upgrade");
                    run.upgraded = true;
                    run.shot(&mut commands, &proof, "market");
                }
            }
            if age == 48 {
                keys.press(Enter);
            }
        }
        Duel => {
            if i == 0 && run.lost {
                require!(
                    (combat.judge_offset_secs - 0.005).abs() < 1e-6,
                    "retry lost player calibration"
                );
                run.retried = true;
            }
            if age == 26 && !run.lost {
                run.shot(&mut commands, &proof, "duel");
            }
            if age == 40 {
                keys.press(Enter);
            }
        }
        Battle => {
            let Some(enc) = combat.active.as_ref() else {
                return;
            };
            require!(!enc.auto_play, "automatic battle assistance enabled");
            require!(enc.alien_index == i, "wrong opponent");
            if i == 0 && !run.lost {
                // Change the offset, then let the shield expire to exercise recovery.
                if age == 20 {
                    keys.press(KeyCode::BracketRight);
                }
                return;
            }
            let hits = enc.perfects + enc.goods + enc.bads;
            run.hits[i] = run.hits[i].max(hits);
            if !run.rhythm_shot && hits >= 3 {
                run.rhythm_shot = true;
                run.shot(&mut commands, &proof, &format!("battle-{}", i + 1));
            }
            if enc.using_fallback_chart || enc.outcome != EncounterOutcome::Ongoing {
                return;
            }
            // The judge will advance one frame in Update. Read the actual
            // adopted chart since later chapters change lane assignments.
            for (note, state) in enc.beatmap.notes.iter().zip(&enc.note_states) {
                let until = enc.beatmap.note_time(note) - enc.song_time_secs;
                if *state == NoteState::Pending && (-0.04..=1.0 / 60.0).contains(&until) {
                    let Some(&lane) = LANE_KEYS.get(note.lane as usize) else {
                        continue;
                    };
                    keys.press(lane);
                    run.taps[i] += 1;
                }
            }
        }
        Lost => {
            if age == 1 {
                require!(
                    i == 0 && !run.lost && run.delivered[0] && run.taps[0] == 0,
                    "unexpected loss"
                );
                run.lost = true;
            }
            if age == 24 {
                run.shot(&mut commands, &proof, "lost");
            }
            if age == 42 {
                keys.press(Enter);
            }
        }
        Cleared => {
            require!(
                run.hits[i] > 0 && c.score > 0,
                "clear without scored inputs"
            );
            if age == 26 && i == 0 {
                run.shot(&mut commands, &proof, "cleared");
            }
            if age == 42 {
                keys.press(Enter);
            }
        }
        Victory => {
            require!(
                run.continued && run.bought && run.upgraded && run.retried,
                "missed a checkpoint"
            );
            require!(
                run.delivered.iter().all(|&ok| ok) && run.hits.iter().all(|&n| n > 0),
                "missing chapter"
            );
            require!(
                c.score > 0 && c.medals.iter().all(|&m| m > 0),
                "bad final score or medals"
            );
            if age == 40 {
                run.victory = true;
                run.shot(&mut commands, &proof, "victory");
            }
            if age == 68 {
                keys.press(Enter);
            }
        }
    }
}
