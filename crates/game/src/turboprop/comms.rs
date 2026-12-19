//! Event-driven Tu-95 mix. Original radio phrases rendered offline with
//! eSpeak NG (two Russian voices), handset filtering and squelch.
use super::{noise, Clips, RATE, TAU};
use audio_narrative::music::AudioMix;
use bevy::{
    audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings, Volume},
    prelude::*,
};
use world_3d_art::{Bomber, Flight, Page, Pursuit};

// Two alternating reports, an approaching jet and the long low-frequency
// release. Keep the transient in the middle of the stereo image so a laptop
// still carries the attack if the two channels are summed.
pub(super) fn effects() -> impl Iterator<Item = Vec<f32>> {
    [burst(0), burst(1), flyby(), thunder()].into_iter()
}
fn burst(side: usize) -> Vec<f32> {
    let mut seed = 0x10203 + side as u32;
    let mut out = vec![0.; RATE * 3];
    for i in 0..8 {
        let start = (RATE as f32 * (0.012 + i as f32 * 0.077 + noise(&mut seed) * 0.003)) as usize;
        let pitch = 1. + noise(&mut seed) * 0.11;
        let mut body = 0.;
        let mut mid = 0.;
        for frame in 0..RATE * 7 / 10 {
            let t = frame as f32 / RATE as f32;
            let wind = noise(&mut seed);
            body += 0.044 * (wind - body);
            mid += 0.32 * (wind - mid);
            let crack = (wind - mid) * (-t * 135.).exp() * 0.83;
            let recoil = (TAU * pitch * (83. * t + 1.38 * (1. - (-t * 141.).exp()))).sin()
                * (-t * 44.).exp();
            let bolt = (TAU * t * 1920. * pitch).sin() * (-((t - 0.026) * 195.).abs()).exp();
            let tail = body * (1. + 0.18 * (t * 41.).cos()) * (-t * 8.3).exp();
            let shot = (1. - (-t * 2600.).exp())
                * (crack
                    + 0.81 * recoil
                    + mid * 0.80 * (-t * 31.).exp()
                    + 0.16 * bolt
                    + 1.23 * tail);
            for c in 0..2 {
                let near = c == (i + side) % 2;
                let direct = start + frame + if near { 0 } else { 12 };
                out[direct * 2 + c] += shot * if near { 1. } else { 0.73 };
                out[(direct + 1925 + c * 224) * 2 + c] += shot * 0.14;
            }
        }
    }
    out.iter_mut().for_each(|s| *s = (*s * 1.12).tanh() * 0.91);
    out
}
fn flyby() -> Vec<f32> {
    let mut seed = 0x42344;
    let mut out = Vec::with_capacity(4 * RATE);
    let (mut wind, mut p) = (0., 0.);
    for frame in 0..RATE * 2 {
        let t = frame as f32 / RATE as f32;
        let x = (t - 0.48) * 5.;
        let n = noise(&mut seed);
        wind += 0.12 * (n - wind);
        p += TAU * (535. - 219. * x.tanh()) / RATE as f32;
        let a = (t * 6.).min(1.) * ((2. - t) * 4.).min(1.) / (1. + x * x);
        let s = a * (wind * 1.5 + n * 0.106 + 0.094 * p.sin() + 0.047 * (p * 2.01).sin());
        out.extend([s * (1. - x.tanh() * 0.55), s * (1. + x.tanh() * 0.55)]);
    }
    out
}
fn thunder() -> Vec<f32> {
    let mut seed = 0xad427;
    let mut out = Vec::with_capacity(RATE * 13);
    let (mut bass, mut mid, mut deep, mut air) = (0., 0., 0., 0.);
    let mut lows = [0.; 2];
    for i in 0..RATE * 13 / 2 {
        let t = i as f32 / RATE as f32;
        let w = noise(&mut seed);
        bass += 0.019 * (w - bass);
        deep += 0.006 * (bass - deep);
        mid += 0.149 * (w - mid);
        air += 0.0015 * (w - air);
        let envelope = (1. - (-t * 570.).exp()) * ((6.5 - t) / 1.2).clamp(0., 1.);
        let crack = (w * 0.50 + mid * 1.6) * (-t * 10.).exp();
        let pulse = TAU * (39. * t + 2.8 * (1. - (-t * 24.).exp()) + 0.007 * air);
        let punch = (pulse.sin() * 0.81 + (1.99 * pulse).sin() * 0.44) * (-t * 2.6).exp();
        let billow = 1. + 0.23 * (t * 9.3).sin() + 0.14 * (t * 19.8 + 1.47).cos();
        let rumble = ((bass - deep) * 3.8 + deep * 6.1) * billow * (-t * 0.49).exp();
        let shock = (mid * 1.28 + bass * 3.3) * (-t * 1.8).exp();
        let growl =
            ((TAU * t * 63.).sin() + 0.7 * (TAU * t * 90.).sin()) * 0.148 * (-t * 0.84).exp();
        let src = (crack + punch + shock + rumble + growl) * envelope;
        // Preserve the initial crack, then leave the speech band clear
        // for the crew while the low rumble travels across the valley.
        let body = 1. - 0.74 * ((t - 0.90) / 0.55).clamp(0., 1.);
        for (c, low) in lows.iter_mut().enumerate() {
            let mut x = src;
            for (frames, mix) in [
                (8294 + c * 1283, 0.34),
                (19980 - c * 726, 0.22),
                (38080 + c * 1812, 0.156),
            ] {
                if i >= frames {
                    x += mix * out[(i - frames) * 2 + c];
                }
            }
            let full = 0.97 * (x * 1.65_f32).tanh();
            *low += 0.013 * (full - *low);
            out.push((full * body + *low * (1. - body) * 0.64) * ((6.5 - t) * 1.7).min(1.));
        }
    }
    out
}

#[derive(Resource)]
pub(super) struct Voices([Handle<AudioSource>; 8]);

pub(super) fn prepare(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Voices(std::array::from_fn(|i| {
        server.load(format!("audio/crew/{i}.ogg"))
    })));
}
#[derive(Component)]
pub(crate) struct Voice;
#[derive(Component)]
pub(crate) struct Report {
    base: f32,
    duck: f32,
    thunder: bool,
}
#[derive(Default)]
pub(super) struct Radio {
    elapsed: f32,
    next: f32,
    schedule: u32,
    last_burst: u32,
    last_pass: u32,
    repelled: u32,
    smoke_until: f32,
    dropped: bool,
    struck: bool,
    post_impact: bool,
    crossed: bool,
    last_age: f32,
}

impl Radio {
    fn update(&mut self, b: &Bomber, patrol: &Pursuit, dt: f32) -> Option<usize> {
        self.elapsed += dt;
        if patrol.repelled > self.repelled {
            // The hit aircraft trails smoke for 2.25 s.
            self.smoke_until = self.elapsed + 2.25;
        }
        self.repelled = patrol.repelled;
        let line = if b.impact.is_some() && !self.struck {
            self.struck = true;
            self.dropped = true;
            self.next = self.elapsed + 1.48;
            self.post_impact = true;
            return None;
        } else if b.drop_position.is_some() && !self.dropped {
            self.dropped = true;
            5
        } else if self.elapsed < self.next {
            return None;
        } else if std::mem::take(&mut self.post_impact) {
            self.schedule = 2;
            6
        } else if b.contrails && !self.crossed {
            self.crossed = true;
            4
        } else {
            self.schedule += 1;
            match self.schedule {
                1 => 0,
                2 => 1,
                n if n % 3 == 0 => 2,
                n if n % 3 == 1 => {
                    if self.elapsed < self.smoke_until {
                        3
                    } else {
                        1
                    }
                }
                _ => 7,
            }
        };
        self.next = self.elapsed
            + match line {
                // Keep the first exchange tight. Leave space for the guns
                // between later calls and the blast after a release.
                0 | 6 => 2.85,
                1 => 3.60,
                2 | 4 => 4.10,
                5 => 6.,
                _ => 4.65,
            };
        Some(line)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn mix(
    mut cmd: Commands,
    clips: Option<Res<Clips>>,
    voices: Res<Voices>,
    b: Res<Bomber>,
    f: Res<Flight>,
    patrol: Res<Pursuit>,
    master: Res<AudioMix>,
    mut radio: Local<Radio>,
    mut active: Query<(&mut Report, &mut AudioSink)>,
    playing: Query<(Entity, Has<Voice>), Or<(With<Voice>, With<Report>)>>,
) {
    let Some(clips) = clips else {
        return;
    };
    // Strictly scoped to the selected aircraft. In particular no Story,
    // live presentation, or ordinary flight can hear the radio.
    if !b.visible || !b.selected || f.page != Page::Flying {
        for (e, _) in &playing {
            cmd.entity(e).try_despawn();
        }
        if !b.visible || !b.selected {
            *radio = default();
        }
        return;
    }
    let gain = master.sfx.clamp(0., 1.);
    let dt = (f.course_time - radio.last_age).clamp(0., 0.15);
    radio.last_age = f.course_time;
    if radio.elapsed == 0. && b.impact.is_some() && b.age > 0.1 {
        radio.struck = true; // switching back over an already flattened map
        radio.dropped = true;
    }
    let impact = b.impact.is_some() && !radio.struck;
    let line = radio.update(&b, &patrol, dt);
    if impact || line.is_some() {
        for (e, voice) in &playing {
            if voice || impact {
                cmd.entity(e).try_despawn();
            }
        }
    }
    // Account for the new line before deferred commands have spawned
    // its player. Restore the full attack as soon as playback finishes.
    let speaking = line.is_some() || (!impact && playing.iter().any(|(_, voice)| voice));
    let background = if speaking { 0.50 } else { 1. };
    // A call may start halfway through a gun burst or flyby. Ramp any
    // active reports too, leaving the initial impact at full volume.
    for (mut report, mut sink) in &mut active {
        if !report.thunder {
            report.duck += (background - report.duck) * (1. - (-dt * 28.).exp());
            sink.set_volume(Volume::Linear(gain * report.base * report.duck));
        }
    }
    if let Some(index) = line {
        cmd.spawn((
            Voice,
            AudioPlayer::new(voices.0[index].clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain * 0.68)),
        ));
    }
    let mut sound = |index: usize, level: f32, rate: f32| {
        let thunder = index == 9;
        let duck = if thunder { 1. } else { background };
        cmd.spawn((
            Report {
                base: level,
                duck,
                thunder,
            },
            AudioPlayer::new(clips.0[index].clone()),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(gain * level * duck))
                .with_speed(rate),
        ));
    };
    if impact {
        sound(9, 0.87, 1.);
    }
    if patrol.bursts != radio.last_burst && (!radio.struck || b.age > 1.1) {
        sound(
            6 + (patrol.bursts as usize % 2),
            0.42,
            0.97 + 0.02 * (patrol.bursts % 4) as f32,
        );
    }
    if patrol.swoops != radio.last_pass && (!radio.struck || b.age > 1.1) {
        sound(8, 0.24, 1.);
    }
    radio.last_burst = patrol.bursts;
    radio.last_pass = patrol.swoops;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_and_boom_decay_without_clipping() {
        for x in effects() {
            assert!(x.len().is_multiple_of(2) && x.iter().all(|v| v.is_finite()));
            let peak = x.iter().map(|s| s.abs()).fold(0., f32::max);
            assert!(peak > 0.45 && peak <= 1.25, "peak {peak}");
            assert!(x[x.len() - 30..].iter().all(|s| s.abs() < 0.02));
        }
    }
}

#[cfg(test)]
mod radio_tests {
    use super::{Bomber, Pursuit, Radio};
    use bevy::prelude::Vec3;

    const DT: f32 = 1. / 60.;

    fn calls(r: &mut Radio, b: &Bomber, p: &Pursuit, ticks: usize) -> Vec<(usize, usize)> {
        (0..ticks)
            .filter_map(|t| r.update(b, p, DT).map(|id| (t, id)))
            .collect()
    }

    #[test]
    fn crew_reports_are_spaced_and_keep_coming() {
        let mut p = Pursuit::default();
        p.repelled = 1;
        let seq = calls(&mut Radio::default(), &Bomber::default(), &p, 1800);
        assert_eq!(seq.first(), Some(&(0, 0)));
        assert!(seq.len() >= 7, "{seq:?}");
        assert_eq!(seq[1].1, 1);
        assert!((135..=225).contains(&seq[1].0));
        // The first repulse happened at the start of this flight. By
        // the next report the aircraft is no longer trailing smoke.
        assert!(seq[2..].iter().all(|&(_, id)| matches!(id, 1 | 2 | 7)));
        for pair in seq.windows(2) {
            let gap = pair[1].0 - pair[0].0;
            assert!((60..=301).contains(&gap), "{pair:?}");
        }
        assert!(1800 - seq.last().unwrap().0 <= 301);
    }

    #[test]
    fn call_smoke_only_for_a_recent_breakaway() {
        let (mut r, b, mut p) = (Radio::default(), Bomber::default(), Pursuit::default());
        let _ = calls(&mut r, &b, &p, 600);
        p.repelled += 1;
        let responses = calls(&mut r, &b, &p, 900);
        assert_eq!(responses[0].1, 3);
        assert_eq!(responses.iter().filter(|&&(_, line)| line == 3).count(), 1);
    }

    #[test]
    fn sustained_contrails_prompt_one_altitude_call() {
        let (mut r, mut b, p) = (Radio::default(), Bomber::default(), Pursuit::default());
        assert_eq!(r.update(&b, &p, DT), Some(0));
        b.contrails = true;
        let seq = calls(&mut r, &b, &p, 900);
        let mut altitude = seq.iter().filter(|&&(_, id)| id == 4);
        assert!(altitude.next().is_some_and(|&(t, _)| t <= 301));
        assert!(altitude.next().is_none());
    }

    #[test]
    fn release_interrupts_then_impact_pauses_and_reports_resume() {
        let (mut r, mut b, p) = (Radio::default(), Bomber::default(), Pursuit::default());
        assert_eq!(r.update(&b, &p, DT), Some(0));
        b.drop_position = Some(Vec3::Y);
        assert_eq!(calls(&mut r, &b, &p, 30), [(0, 5)]);
        b.drop_position = None;
        b.impact = Some(Vec3::ZERO);
        let seq = calls(&mut r, &b, &p, 540);
        assert!(seq.len() >= 2, "{seq:?}");
        assert_eq!(seq[0].1, 6);
        assert!((60..=121).contains(&seq[0].0));
        assert!((60..=301).contains(&(seq[1].0 - seq[0].0)));
        // With no repelled fighter the crew warns of incoming fire (1)
        // instead of announcing a smoking aircraft (3).
        assert_eq!(seq.iter().map(|&(_, id)| id).collect::<Vec<_>>(), [6, 2, 1]);
    }
}
