//! Offline tour director. Writes packed BGRA frames to a named pipe, keeping
//! playback independent of renderer throughput. This example replaces the
//! interactive director, live audio, and the capture plugin for this run only.

use audio_narrative::{
    dialogue::{DialoguePlugin, DialogueRunner, NarrativeSet, Phase},
    director::{NarrativeDirectorPlugin, HOLD_SCENE},
    ui::{DialogueUiPlugin, UiPart},
    TrackId,
};
use bevy::{
    input::InputSystems,
    prelude::*,
    render::{render_resource::TextureFormat, view::screenshot::ScreenshotCaptured},
    time::TimeUpdateStrategy,
};
use shared_core::{DemoClock, DemoMoment, GameMode, SongPosition};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::FileTypeExt,
    path::PathBuf,
    sync::mpsc::{self, SyncSender, TrySendError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use world_3d_art::Flight;

const WIDTH: u32 = 1440;
const HEIGHT: u32 = 810;
const WARMUP: u32 = 60;
const IN_FLIGHT: u32 = 6;

pub struct RecordPlugin;

#[derive(Component)]
struct FrameNumber(u32);

#[derive(Resource)]
struct Movie {
    fps: u32,
    total: u32,
    clean: bool,
    warmup: u32,
    submitted: u32,
    sent: u32,
    ready: BTreeMap<u32, Vec<u8>>,
    sender: Option<SyncSender<Vec<u8>>>,
    worker: Option<JoinHandle<io::Result<u32>>>,
    progress: Instant,
    failure: Option<String>,
}

impl Plugin for RecordPlugin {
    fn build(&self, app: &mut App) {
        crate::proof::install(app, true);
        app.init_resource::<DemoClock>()
            .init_resource::<DemoMoment>()
            .add_plugins((DialoguePlugin, DialogueUiPlugin, NarrativeDirectorPlugin, audio_narrative::captions::CaptionsPlugin));
        let Some(path) = env::var_os("PATCH_VIDEO_PIPE").map(PathBuf::from) else {
            error!("Missing PATCH_VIDEO_PIPE");
            app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::error());
            });
            return;
        };
        let fps = env::var("PATCH_VIDEO_FPS")
            .unwrap_or_else(|_| "30".into())
            .parse::<u32>()
            .unwrap_or(0);
        if app.world().get_resource::<GameMode>() != Some(&GameMode::Demo)
            || env::var_os("PATCH_CAPTURE_DIR").is_some_and(|p| !p.is_empty())
            || !(1..=120).contains(&fps)
            || !fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_fifo())
        {
            error!("Recording needs --demo, an existing FIFO at {}, integer FPS 1..120, and PATCH_CAPTURE_DIR unset", path.display());
            app.add_systems(Startup, |mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::error());
            });
            return;
        }
        let total = DemoMoment::ALL.iter().map(|m| frames(*m, fps)).sum::<u32>();
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(3);
        // Opening or writing a FIFO can block, so only the worker touches it.
        let worker = thread::spawn(move || -> io::Result<u32> {
            let mut file = OpenOptions::new().write(true).open(path)?;
            if !file.metadata()?.file_type().is_fifo() {
                return Err(io::Error::other("Destination is no longer a FIFO"));
            }
            let mut n = 0;
            for bytes in rx {
                file.write_all(&bytes)?;
                n += 1;
            }
            file.flush()?;
            Ok(n)
        });
        info!("Recording {total} packed BGRA frames at {fps} FPS, {WIDTH}x{HEIGHT}");
        app.insert_resource(Movie {
            fps,
            total,
            clean: env::var("PATCH_VIDEO_CLEAN").as_deref() != Ok("0"),
            warmup: WARMUP,
            submitted: 0,
            sent: 0,
            ready: BTreeMap::new(),
            sender: Some(tx),
            worker: Some(worker),
            progress: Instant::now(),
            failure: None,
        })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_observer(collect_frame)
        .add_systems(PreUpdate, drive.after(InputSystems))
        .add_systems(
            Update,
            fit_captions
                .after(NarrativeSet::Dialogue)
                .before(NarrativeSet::Ui),
        )
        .add_systems(Update, hide_prompt.after(NarrativeSet::Ui));
    }
}

// The live tour can hold for a long conversation, but the offline
// soundtrack cannot. Keep the script and pauses intact. Show entire lines
// as subtitles during the two dense scenes and allow more time for longer lines.
fn fit_captions(mut runner: ResMut<DialogueRunner>) {
    if runner.phase != Phase::Typing {
        return;
    }
    let chars = runner.typewriter.len() as f32;
    let delay = match runner.root_id() {
        Some(HOLD_SCENE) => 0.75 + 0.026 * chars,
        Some("market_crash") => 0.90 + 0.038 * chars,
        _ => return,
    };
    runner.typewriter.finish();
    runner.phase = Phase::LineDone;
    runner.wait = 0.;
    if let Some(scene) = runner.scene.as_mut() {
        scene.auto = delay;
    }
}

fn hide_prompt(mut ui: Query<(&UiPart, &mut Node)>) {
    for (part, mut node) in &mut ui {
        if *part == UiPart::Continue {
            node.display = Display::None;
        }
    }
}

// Valley Tour.wav starts each track on its corresponding cut. The collapse
// continues the previous flight track, even through the visual transition.
fn song_at(cue: DemoMoment, t: f64) -> SongPosition {
    use DemoMoment::*;
    let (track, seconds) = match cue {
        TitleCard => (TrackId::Title, t),
        FlightReveal => (TrackId::Flight, t),
        GingerbreadCollapse => (TrackId::Flight, t + f64::from(FlightReveal.duration_secs())),
        RhythmEncounter => (TrackId::Battle, t),
        SourPatchBeat => (TrackId::Lullaby, t),
        MarketCrash => (TrackId::Crash, t),
        EndCard => (TrackId::End, t),
    };
    let bpm = track.bpm();
    SongPosition {
        seconds,
        bpm,
        beat: seconds * bpm / 60.,
        playing: true,
    }
}

fn frames(cue: DemoMoment, fps: u32) -> u32 {
    (cue.duration_secs() * fps as f32).round() as u32
}

fn sample(mut index: u32, fps: u32) -> (DemoMoment, f64) {
    for cue in DemoMoment::ALL {
        let duration = frames(cue, fps);
        if index < duration {
            return (cue, index as f64 / fps as f64);
        }
        index -= duration;
    }
    unreachable!("frame index beyond end of tour")
}

// Every valley shot has a lit scene, including the opening and the end card.
// An unavailable render surface can still return a correctly sized black image.
fn blank_frame(bytes: &[u8]) -> bool {
    bytes
        .chunks_exact(4)
        .all(|p| p[0] < 8 && p[1] < 8 && p[2] < 8)
}

// The GPU readback is asynchronous. Capture ownership is attached to this
// screenshot entity, so unrelated requests can never enter the video stream.
fn collect_frame(
    mut event: On<ScreenshotCaptured>,
    labels: Query<&FrameNumber>,
    mut movie: ResMut<Movie>,
) {
    let Ok(FrameNumber(index)) = labels.get(event.event().entity) else {
        return;
    };
    let image = &mut event.event_mut().image;
    let format = image.texture_descriptor.format;
    if (image.width(), image.height()) != (WIDTH, HEIGHT) {
        movie.failure = Some(format!(
            "Camera changed to {}x{} at frame {index}, expected {WIDTH}x{HEIGHT}",
            image.width(),
            image.height()
        ));
        return;
    }
    let Some(mut bytes) = image
        .data
        .take()
        .filter(|b| b.len() == (WIDTH * HEIGHT * 4) as usize)
    else {
        movie.failure = Some(format!(
            "Invalid packed data at frame {index}, format {format:?}"
        ));
        return;
    };
    match format {
        TextureFormat::Bgra8UnormSrgb | TextureFormat::Bgra8Unorm => {}
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm => {
            for pixel in bytes.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }
        _ => {
            movie.failure = Some(format!(
                "Unsupported image format {format:?} at frame {index}"
            ));
            return;
        }
    }
    if blank_frame(&bytes) {
        movie.failure = Some(format!(
            "Blank render at frame {index}. Keep the recording window visible and retry."
        ));
        return;
    }
    if *index < movie.sent || movie.ready.insert(*index, bytes).is_some() {
        movie.failure = Some(format!("Duplicate readback for frame {index}"));
    }
}

fn drive(
    proof: Res<crate::proof::ProofTarget>,
    mut commands: Commands,
    mut movie: ResMut<Movie>,
    mut moment: ResMut<DemoMoment>,
    mut clock: ResMut<DemoClock>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut flight: ResMut<Flight>,
    mut song: ResMut<SongPosition>,
    mut exit: MessageWriter<AppExit>,
) {
    let m = &mut *movie;
    if let Some(error) = m.failure.take() {
        error!("Video capture failed: {error}");
        m.sender.take();
        exit.write(AppExit::error());
        return;
    }
    if m.worker.as_ref().is_some_and(|w| w.is_finished()) {
        let result = m.worker.take().unwrap().join();
        match result {
            Ok(Ok(n)) if n == m.total && m.sent == m.total => {
                info!("Finished all {n} video frames and closed the pipe");
                exit.write(AppExit::Success);
            }
            bad => {
                error!("Video writer stopped at {}/{}: {bad:?}", m.sent, m.total);
                exit.write(AppExit::error());
            }
        }
        return;
    }
    // Only drain consecutive readbacks. Bound both the GPU and writer queues,
    // and hold the sample on a slow reader instead of dropping or duplicating it.
    while let Some(bytes) = m.ready.remove(&m.sent) {
        match m.sender.as_ref().unwrap().try_send(bytes) {
            Ok(()) => {
                m.sent += 1;
                m.progress = Instant::now();
                if m.sent % (m.fps * 5) == 0 {
                    info!("Video queued {}/{} frames", m.sent, m.total);
                }
            }
            Err(TrySendError::Full(bytes)) => {
                m.ready.insert(m.sent, bytes);
                break;
            }
            Err(TrySendError::Disconnected(_)) => {
                m.failure = Some("FIFO reader or writer disconnected".into());
                return;
            }
        }
    }
    if m.sent == m.total {
        // Drop the last sender so the writer drains, flushes and returns EOF.
        m.sender.take();
    }
    if m.progress.elapsed() > Duration::from_secs(45) && m.warmup == 0 {
        error!(
            "Video stalled at frame {} of {}. Check the FIFO reader and render target.",
            m.sent, m.total
        );
        exit.write(AppExit::error());
        return;
    }

    keys.reset_all();
    mouse.reset_all();

    let warm = m.warmup > 0;
    if warm {
        m.warmup -= 1;
        m.progress = Instant::now();
    }
    let submit = !warm && m.submitted < m.total && m.submitted - m.sent < IN_FLIGHT;
    let index = if submit {
        m.submitted
    } else {
        m.submitted.saturating_sub(1)
    };
    let (cue, seconds) = sample(index, m.fps);
    flight.hidden = m.clean && !matches!(cue, DemoMoment::TitleCard | DemoMoment::EndCard);
    if *moment != cue {
        *moment = cue;
        info!("Movie cue {cue:?} at frame {index}");
    }
    *song = song_at(cue, seconds);
    clock.in_moment = seconds as f32;
    clock.hold = true;
    virtual_time.advance_to(Duration::from_secs_f64(index as f64 / m.fps as f64));
    if submit {
        commands.spawn((proof.shot(), FrameNumber(index)));
        m.submitted += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn black_capture_is_rejected_regardless_of_alpha_or_channel_order() {
        assert!(blank_frame(&[0, 0, 0, 255, 0, 0, 0, 0]));
        assert!(!blank_frame(&[0, 0, 0, 255, 0, 0, 48, 255]));
        assert!(!blank_frame(&[60, 0, 0, 255]));
    }

    #[test]
    fn score_continues_through_collapse_and_restarts_on_battle() {
        let end = song_at(DemoMoment::FlightReveal, 20.);
        assert_eq!(end, song_at(DemoMoment::GingerbreadCollapse, 0.));
        assert_eq!(song_at(DemoMoment::RhythmEncounter, 0.).beat, 0.);
        assert_eq!(song_at(DemoMoment::RhythmEncounter, 15.).beat, 32.);
    }
    #[test]
    fn all_cue_boundaries_are_frame_exact() {
        for fps in [1, 24, 30, 60, 120] {
            let mut start = 0;
            for cue in DemoMoment::ALL {
                assert_eq!(sample(start, fps), (cue, 0.0));
                start += frames(cue, fps);
                let (last, t) = sample(start - 1, fps);
                assert_eq!(last, cue);
                assert!(t < f64::from(cue.duration_secs()));
            }
            assert_eq!(start, (DemoMoment::total_tour_secs() * fps as f32).round() as u32);
        }
    }
}
