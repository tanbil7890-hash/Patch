//! Map the courier's completed simulation steps to the team's audio mixer.
//! The story director retains ownership of every cue in Story and Demo.
use audio_narrative::music::{FlightMix, MintBolt};
use audio_narrative::{PlayMusic, PlaySfx, Sfx, TrackId};
use bevy::prelude::*;
use shared_core::{DemoClock, DemoMoment, GameMode, SongPosition};
use world_3d_art::{AirBattle, AirState, Flight, Page};

pub struct CourierAudio;

impl Plugin for CourierAudio {
    fn build(&self, app: &mut App) {
        crate::turboprop::install(app);
        app.add_systems(PostUpdate, (courier_audio, dynamics, syrup_sounds));
    }
}

fn syrup_sounds(
    state: Res<world_3d_art::Bomber>,
    mut was: Local<(bool, bool, bool)>,
    mut sound: MessageWriter<PlaySfx>,
) {
    let now = (
        state.selected,
        state.drop_position.is_some(),
        state.impact.is_some(),
    );
    if now.0 && !was.0 {
        sound.write(PlaySfx(Sfx::UiConfirm));
    }
    if now.1 && !was.1 {
        sound.write(PlaySfx(Sfx::Shimmer));
    }
    if now.2 && !was.2 {
        sound.write(PlaySfx(Sfx::GingerbreadCrunch));
        sound.write(PlaySfx(Sfx::SlimeSplat));
    }
    *was = now;
}

#[derive(Clone, Copy, Default)]
struct Score {
    time: f32,
    passed: usize,
    hit: usize,
    pops: usize,
    shots: u32,
}

impl Score {
    // Count volley pairs, not key presses, so holds, mouse and keyboard agree.
    fn effects(self, previous: Self) -> [Option<Sfx>; 3] {
        // A restart can reset all counters and fire again in a single update.
        let prior = if self.time < previous.time {
            Self::default()
        } else {
            previous
        };
        let gate = (self.passed > prior.passed).then_some(if self.hit > prior.hit {
            Sfx::HitGood
        } else {
            Sfx::Miss
        });
        [
            gate,
            (self.pops > prior.pops).then_some(Sfx::SlimeSplat),
            (self.shots > prior.shots).then_some(Sfx::UiConfirm),
        ]
    }
}

fn track(mode: GameMode, page: Page) -> Option<TrackId> {
    match (mode, page) {
        (GameMode::Demo, _) | (_, Page::Story) => None,
        (_, Page::Title) => Some(TrackId::Title),
        (_, Page::Flying | Page::Paused) => Some(TrackId::Flight),
        (_, Page::Results) => Some(TrackId::End),
    }
}

fn courier_audio(
    mode: Res<GameMode>,
    flight: Res<Flight>,
    campaign: Res<crate::campaign::Campaign>,
    patrol: Res<AirBattle>,
    mut requested: Local<Option<TrackId>>,
    mut previous: Local<Score>,
    mut music: MessageWriter<PlayMusic>,
    mut effects: MessageWriter<PlaySfx>,
    mut bolts: MessageWriter<MintBolt>,
) {
    // Escape may switch the shared mode after this frame's flight update.
    // Wait for the new run rather than replaying a stale results screen.
    if *mode == GameMode::Full && flight.was_demo {
        return;
    }
    let next = if patrol.active() {
        Some(match patrol.state {
            AirState::Won => TrackId::End,
            AirState::Lost => TrackId::Crash,
            _ => TrackId::Flight,
        })
    } else if *mode == GameMode::Full {
        campaign.music().or_else(|| track(*mode, flight.page))
    } else {
        None
    };
    if *requested != next {
        *requested = next;
        if let Some(song) = next {
            music.write(PlayMusic(Some(song)));
        }
    }

    if next.is_none() || matches!(flight.page, Page::Title | Page::Story) {
        *previous = Score::default();
        return;
    }
    let score = Score {
        time: flight.course_time,
        passed: patrol.atlas.map_or(flight.passed, |a| a.count()),
        hit: patrol.atlas.map_or(flight.hit, |a| a.count()),
        pops: if patrol.active() {
            patrol.fight.kills
        } else {
            flight.pops()
        },
        shots: if patrol.active() {
            patrol.fight.volleys
        } else {
            flight.shots()
        },
    };
    // A pop or a shot may land in the very last step that opens Results.
    if flight.page != Page::Paused || patrol.state == AirState::Won {
        for sound in score.effects(*previous).into_iter().flatten() {
            if sound == Sfx::UiConfirm {
                bolts.write(MintBolt);
            } else {
                effects.write(PlaySfx(sound));
            }
        }
    }
    *previous = score;
}

fn dynamics(
    mode: Res<GameMode>,
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    song: Res<SongPosition>,
    source: Res<audio_narrative::beat::BeatClockState>,
    flight: Res<Flight>,
    mut mix: ResMut<FlightMix>,
    bomber: Res<world_3d_art::Bomber>,
    patrol: Res<AirBattle>,
    mut last: Local<Option<(DemoMoment, i64)>>,
    mut bolts: MessageWriter<MintBolt>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    if *mode == GameMode::Full {
        *last = None;
        *mix = if flight.page == Page::Flying {
            FlightMix {
                active: true,
                alternate_motor: bomber.selected,
                power: flight.air.throttle,
                rush: ((flight.air.speed - 4.) / 8.).clamp(0., 1.),
                bank: (flight.air.bank.sin().abs() * 1.4).min(1.),
                pursuit: if patrol.active() {
                    0.70 + 0.30 * (1. - patrol.fight.health / 100.)
                } else {
                    flight.threat()
                },
            }
        } else {
            default()
        };
        return;
    }
    // The scripted pass has the same forces as the displayed bank and acceleration.
    let t = clock.in_moment;
    *mix = match *moment {
        DemoMoment::FlightReveal => FlightMix {
            active: true,
            alternate_motor: false,
            power: 0.56,
            rush: (t / 6.).min(0.9),
            bank: (1.13 * t).sin().abs(),
            pursuit: (t / 18.).powi(3).min(1.),
        },
        DemoMoment::GingerbreadCollapse => FlightMix {
            active: true,
            alternate_motor: false,
            power: 0.08,
            rush: 0.05,
            bank: 0.12,
            pursuit: (1. - t / 9.).max(0.),
        },
        _ => default(),
    };
    let beat = if song.playing {
        song.beat
    } else {
        f64::from(t) * 2.
    };
    let now = (*moment, beat.floor() as i64);
    if *moment == DemoMoment::RhythmEncounter {
        if song.playing && source.track != Some(TrackId::Battle) {
            *last = None;
            return;
        }
        // The device clock can jitter back over a whole beat. Never replay a volley.
        if last.is_some_and(|(cue, index)| cue == now.0 && index >= now.1) {
            return;
        }
        if now.1 >= 0 {
            bolts.write(MintBolt);
        }
    }
    if *moment == DemoMoment::GingerbreadCollapse {
        let collapse = (*moment, i64::from(t >= 3.25));
        if t >= 3.25 && *last == Some((*moment, 0)) {
            sfx.write(PlaySfx(Sfx::GingerbreadCrunch));
        }
        *last = Some(collapse);
    } else {
        *last = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrative_owns_story_and_demo_and_pause_keeps_the_flight_track() {
        use GameMode::{Demo, Full};
        assert_eq!(track(Full, Page::Title), Some(TrackId::Title));
        assert_eq!(track(Full, Page::Flying), Some(TrackId::Flight));
        assert_eq!(track(Full, Page::Paused), Some(TrackId::Flight));
        assert_eq!(track(Full, Page::Results), Some(TrackId::End));
        assert_eq!(track(Full, Page::Story), None);
        assert_eq!(track(Demo, Page::Flying), None);
        assert_eq!(track(Demo, Page::Title), None);
    }

    #[test]
    fn one_shot_per_change_even_when_actions_share_a_frame() {
        let hit = Score {
            time: 2.,
            passed: 1,
            hit: 1,
            pops: 1,
            shots: 2,
        };
        assert_eq!(
            hit.effects(Score::default()),
            [
                Some(Sfx::HitGood),
                Some(Sfx::SlimeSplat),
                Some(Sfx::UiConfirm)
            ]
        );
        assert_eq!(hit.effects(hit), [None; 3]);
        let miss = Score {
            time: 4.,
            passed: 2,
            ..hit
        };
        assert_eq!(miss.effects(hit), [Some(Sfx::Miss), None, None]);
        let restart = Score {
            time: 0.01,
            shots: 1,
            ..default()
        };
        assert_eq!(restart.effects(miss), [None, None, Some(Sfx::UiConfirm)]);
    }
}
