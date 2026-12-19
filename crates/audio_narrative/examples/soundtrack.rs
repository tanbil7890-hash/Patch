//! Offline stereo export. From the workspace root run
//! cargo run --release -p audio_narrative --example soundtrack -- <new-or-empty-dir>
use audio_narrative::{
    music::{AudioMix, CROSSFADE_SECS},
    synth::{
        air_score::Layer, flight_sounds, render_sfx_samples, render_track_samples, wav_bytes,
        SAMPLE_RATE,
    },
    Sfx, TrackId,
};
use shared_core::DemoMoment;
use std::{
    collections::HashMap,
    env,
    f32::consts::FRAC_PI_2,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

fn frames(sec: f64) -> usize {
    (sec * f64::from(SAMPLE_RATE)).round() as usize
}

fn invalid(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.into())
}

/// Test the unencoded samples. The WAV encoder would otherwise quietly clip or replace NaNs.
fn levels(name: &str, pcm: &[f32], expected: usize) -> io::Result<(f32, f64)> {
    if pcm.len() != 2 * expected || expected == 0 {
        return Err(invalid(format!(
            "{name} expected {expected} stereo frames, got {} samples",
            pcm.len()
        )));
    }
    let mut peak = 0.0_f32;
    let mut power = [0.0_f64; 2];
    for (i, &x) in pcm.iter().enumerate() {
        if !x.is_finite() {
            return Err(invalid(format!(
                "{name} has non-finite audio at frame {}",
                i / 2
            )));
        }
        peak = peak.max(x.abs());
        power[i % 2] += f64::from(x).powi(2);
    }
    if power.iter().any(|&e| e / (expected as f64) < 1e-10) {
        return Err(invalid(format!("{name} has a silent channel")));
    }
    let rms = ((power[0] + power[1]) / pcm.len() as f64).sqrt();
    Ok((peak, rms))
}

fn export(dir: &Path, name: &str, pcm: &[f32], length: usize) -> io::Result<()> {
    let (peak, rms) = levels(name, pcm, length)?;
    if peak >= 1.0 {
        return Err(invalid(format!("{name} would clip at peak {peak}")));
    }
    let bytes = wav_bytes(pcm, SAMPLE_RATE);
    if bytes.len() != 44 + 4 * length {
        return Err(invalid(format!("{name} has an unexpected WAV length")));
    }
    let mut out = File::create_new(dir.join(format!("{name}.wav")))?;
    out.write_all(&bytes)?;
    println!(
        "{name:20}  {:7.3} s    peak {:5.2} dBFS    RMS {:5.2} dBFS",
        length as f64 / f64::from(SAMPLE_RATE),
        20.0 * peak.log10(),
        20.0 * rms.log10(),
    );
    Ok(())
}

/// One constant trim for each arranged mix preserves stereo balance and dynamics.
/// Leave the six native loops exactly as the game renders them.
fn export_mix(dir: &Path, name: &str, mut pcm: Vec<f32>, secs: f64) -> io::Result<()> {
    let n = frames(secs);
    let (peak, _) = levels(name, &pcm, n)?;
    if peak > 0.96 {
        let gain = 0.96 / peak;
        for sample in &mut pcm {
            *sample *= gain;
        }
    }
    export(dir, name, &pcm, n)
}

fn rise(t: f32, start: f32, end: f32) -> f32 {
    let u = ((t - start) / (end - start)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn gain(layer: Layer, t: f32) -> f32 {
    let swell = |a, b, c, d| rise(t, a, b) * (1. - rise(t, c, d));
    match layer {
        Layer::Rush => swell(1., 8., 33.6, 38.) * (1. - 0.6 * swell(16.8, 19.2, 21.6, 25.2)),
        Layer::Bank => {
            0.78 * swell(3.6, 5.4, 6., 8.4)
                + swell(9.6, 11.4, 12., 14.4)
                + 0.68 * swell(15.6, 17.4, 18., 20.4)
                + swell(21.6, 23.4, 24., 26.4)
                + 0.85 * swell(27.6, 29.4, 30., 32.4)
                + 0.7 * swell(33., 34.8, 35.4, 37.8)
        }
        Layer::Pursuit => swell(12., 13.2, 16.8, 18.) + swell(25., 27.6, 33.6, 35.),
    }
}

// Follow courier_audio::dynamics over a single continuous Flight cue, including
// the cottage cut. Release the parts under the crossfade into Battle.
fn tour_target(layer: Layer, t: f32) -> f32 {
    let collapse = t - DemoMoment::FlightReveal.duration_secs();
    if collapse < 0. {
        match layer {
            Layer::Rush => (t / 6.).min(0.9),
            Layer::Bank => (1.13 * t).sin().abs(),
            Layer::Pursuit => (t / 18.).powi(3).min(1.),
        }
    } else if collapse < DemoMoment::GingerbreadCollapse.duration_secs() {
        match layer {
            Layer::Rush => 0.05,
            Layer::Bank => 0.12,
            Layer::Pursuit => (1. - collapse / 9.).max(0.),
        }
    } else {
        0.
    }
}

fn flight_mixes(flight: &[f32]) -> io::Result<(Vec<f32>, Vec<f32>)> {
    let mut mix = flight.to_vec();
    // Flight bridges two shots and now outlasts its native loop. Repeat the
    // instruments, keeping their gain envelopes on the unbroken scene clock.
    let flight_secs = f64::from(DemoMoment::FlightReveal.duration_secs())
        + f64::from(DemoMoment::GingerbreadCollapse.duration_secs());
    let length = frames(flight_secs) + frames(f64::from(CROSSFADE_SECS));
    let mut tour: Vec<f32> = flight.iter().copied().cycle().take(2 * length).collect();
    // Same attack and release as FlightLoop::update, evaluated per sample.
    let attack = -(-10.0 / SAMPLE_RATE as f32).exp_m1();
    let release = -(-7.5 / SAMPLE_RATE as f32).exp_m1();
    for layer in Layer::ALL {
        let stem = layer.render();
        levels("Flight layer", &stem, frames(38.4))?;
        for (i, (frame, src)) in mix
            .chunks_exact_mut(2)
            .zip(stem.chunks_exact(2))
            .enumerate()
        {
            let volume = gain(layer, i as f32 / SAMPLE_RATE as f32);
            frame[0] += src[0] * volume;
            frame[1] += src[1] * volume;
        }
        let mut level = 0.;
        for (i, (frame, src)) in tour
            .chunks_exact_mut(2)
            .zip(stem.chunks_exact(2).cycle())
            .enumerate()
        {
            let target = tour_target(layer, i as f32 / SAMPLE_RATE as f32);
            level += (target - level) * if target > level { attack } else { release };
            frame[0] += src[0] * level;
            frame[1] += src[1] * level;
        }
    }
    Ok((mix, tour))
}

fn accent(mix: &mut [f32], start: usize, sfx: Sfx, volume: f32) {
    overlay(mix, start, &render_sfx_samples(sfx), volume);
}

fn overlay(mix: &mut [f32], start: usize, clip: &[f32], volume: f32) {
    for (out, &x) in mix.iter_mut().skip(2 * start).zip(clip) {
        *out += x * volume;
    }
}

fn tour(tracks: &HashMap<TrackId, Vec<f32>>) -> io::Result<Vec<f32>> {
    use DemoMoment::*;
    let total = frames(f64::from(DemoMoment::total_tour_secs()));
    let mut mix = vec![0.; total * 2];
    let mut cursor = 0;
    let mut cues = Vec::new();
    for moment in DemoMoment::ALL {
        // The narrative director keeps Flight running across the cut to the cottage.
        let music = match moment {
            TitleCard => TrackId::Title,
            FlightReveal | GingerbreadCollapse => TrackId::Flight,
            RhythmEncounter => TrackId::Battle,
            SourPatchBeat => TrackId::Lullaby,
            MarketCrash => TrackId::Crash,
            EndCard => TrackId::End,
        };
        if cues.last().map(|&(_, id)| id) != Some(music) {
            cues.push((cursor, music));
        }
        match moment {
            TitleCard | EndCard => accent(&mut mix, cursor + frames(0.48), Sfx::Shimmer, 0.26),
            GingerbreadCollapse => accent(
                &mut mix,
                cursor + frames(3.25),
                Sfx::GingerbreadCrunch,
                0.65,
            ),
            RhythmEncounter => {
                // One volley on each whole Battle beat, including beat zero.
                // The export uses unity music gain, so preserve the live bus ratio.
                let bolt = flight_sounds::mint_bolt();
                let bus = AudioMix::default();
                let volume = 0.33 * bus.sfx / bus.music;
                let beat_secs = 60. / music.bpm();
                let beats = (f64::from(moment.duration_secs()) / beat_secs).ceil() as usize;
                for beat in 0..beats {
                    overlay(
                        &mut mix,
                        cursor + frames(beat as f64 * beat_secs),
                        &bolt,
                        volume,
                    );
                }
                // Bolts meet their targets 58% of a beat after launch.
                for (beat, sound) in [
                    (8., Sfx::HitGood),
                    (24., Sfx::HitPerfect),
                    (56., Sfx::SlimeSplat),
                ] {
                    let impact = (beat + 0.58) * 60. / music.bpm();
                    accent(&mut mix, cursor + frames(impact), sound, 0.45);
                }
            }
            MarketCrash => accent(&mut mix, cursor, Sfx::MarketSting, 0.50),
            _ => {}
        }
        cursor += frames(f64::from(moment.duration_secs()));
    }
    if cursor != total {
        return Err(invalid(
            "Demo frame drift between the cue sheet and the shared clock",
        ));
    }

    // Start the incoming track on the exact frame of its cue. Let the previous
    // track spill across the boundary so crossfades never shorten the tour.
    let fade = frames(f64::from(CROSSFADE_SECS));
    for (i, &(start, track)) in cues.iter().enumerate() {
        let end = cues.get(i + 1).map_or(total, |&(at, _)| at);
        let stop = (end + fade).min(total);
        let source = &tracks[&track];
        let span = &mut mix[2 * start..2 * stop];
        // Match the in-game looping player when a shot, including its
        // outgoing crossfade, runs longer than one native music loop.
        for (j, (frame, src)) in span
            .chunks_exact_mut(2)
            .zip(source.chunks_exact(2).cycle())
            .enumerate()
        {
            let volume = if i > 0 && j < fade {
                (FRAC_PI_2 * j as f32 / fade as f32).sin()
            } else if start + j >= end {
                (FRAC_PI_2 * (start + j - end) as f32 / fade as f32).cos()
            } else {
                1.
            };
            frame[0] += src[0] * volume;
            frame[1] += src[1] * volume;
        }
    }
    let tail = frames(1.5);
    let attack = frames(0.04);
    for i in 0..attack * 2 {
        mix[i] *= rise((i / 2) as f32, 0., attack as f32);
    }
    for i in 0..tail * 2 {
        mix[2 * total - 1 - i] *= rise((i / 2) as f32, 0., tail as f32);
    }
    Ok(mix)
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let dir = match (args.next(), args.next()) {
        (Some(path), None) if !path.is_empty() => PathBuf::from(path),
        _ => return Err(invalid("Pass one new or empty soundtrack output directory")),
    };
    fs::create_dir_all(&dir)?;
    if fs::read_dir(&dir)?.next().transpose()?.is_some() {
        return Err(invalid(
            "Choose an empty output directory. No files were written.",
        ));
    }

    let mut tracks = HashMap::new();
    for id in TrackId::ALL {
        let pcm = render_track_samples(id);
        export(&dir, &format!("{id:?}"), &pcm, frames(id.length_secs()))?;
        tracks.insert(id, pcm);
    }
    let (pursuit, demo_flight) = flight_mixes(&tracks[&TrackId::Flight])?;
    export_mix(&dir, "Peppermint Pursuit", pursuit, 38.4)?;
    // The six original loops and the separate Pursuit arrangement are on disk.
    tracks.insert(TrackId::Flight, demo_flight);
    export_mix(
        &dir,
        "Valley Tour",
        tour(&tracks)?,
        f64::from(DemoMoment::total_tour_secs()),
    )
}
