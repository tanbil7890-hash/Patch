//! The demo setlist as one shared resource, plus a small director that walks
//! through it on a timer.
//!
//! Every crate reacts to the current `DemoMoment` (e.g. with
//! `resource_changed::<DemoMoment>` or by comparing to last frame). The
//! director only runs in `GameMode::Demo`. Keys: Right/N = skip ahead,
//! R = restart the tour, Escape = leave the demo for the full game.

use bevy::prelude::*;

use crate::GameMode;

/// The breathtaking-moments setlist, in order.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DemoMoment {
    /// "This is a tiny slice" title card.
    #[default]
    TitleCard,
    FlightReveal,
    GingerbreadCollapse,
    RhythmEncounter,
    SourPatchBeat,
    MarketCrash,
    /// "There's much more" end card; loops back to TitleCard.
    EndCard,
}

impl DemoMoment {
    pub const ALL: [DemoMoment; 7] = [
        DemoMoment::TitleCard,
        DemoMoment::FlightReveal,
        DemoMoment::GingerbreadCollapse,
        DemoMoment::RhythmEncounter,
        DemoMoment::SourPatchBeat,
        DemoMoment::MarketCrash,
        DemoMoment::EndCard,
    ];

    /// Default on-screen time for each moment. The whole tour is about 3 min.
    pub fn duration_secs(self) -> f32 {
        // About three minutes in all, cut like a trailer. Flight stays at 20 s
        // because the reveal flight path is timed to it.
        match self {
            DemoMoment::TitleCard => 8.0,
            DemoMoment::FlightReveal => 20.0,
            DemoMoment::GingerbreadCollapse => 20.0,
            DemoMoment::RhythmEncounter => 38.0,
            DemoMoment::SourPatchBeat => 50.0,
            DemoMoment::MarketCrash => 22.0,
            DemoMoment::EndCard => 14.0,
        }
    }

    pub fn next(self) -> DemoMoment {
        let i = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn total_tour_secs() -> f32 {
        Self::ALL.iter().map(|m| m.duration_secs()).sum()
    }
}

/// Time spent in the current moment, and whether the timer may advance it.
/// A crate that needs longer (e.g. the rhythm encounter waits for the song)
/// sets `hold = true` and clears it when done.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct DemoClock {
    pub in_moment: f32,
    pub hold: bool,
    /// Completed loops of the tour (soak testing).
    pub loops: u32,
}

/// Request to leave demo mode for the full game (Escape in demo mode).
#[derive(Message, Debug, Clone, Copy)]
pub struct ExitDemoRequested;

pub struct DemoDirectorPlugin;

impl Plugin for DemoDirectorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DemoMoment>()
            .init_resource::<DemoClock>()
            .add_message::<ExitDemoRequested>()
            .add_systems(
                Update,
                (demo_keys, advance_demo)
                    .chain()
                    .run_if(resource_equals(GameMode::Demo)),
            );
    }
}

/// Pure step function so it can be unit tested without a window.
pub fn step_demo(moment: &mut DemoMoment, clock: &mut DemoClock, dt: f32) -> bool {
    clock.in_moment += dt;
    if !clock.hold && clock.in_moment >= moment.duration_secs() {
        advance(moment, clock);
        return true;
    }
    false
}

fn advance(moment: &mut DemoMoment, clock: &mut DemoClock) {
    if *moment == DemoMoment::EndCard {
        clock.loops += 1;
    }
    *moment = moment.next();
    clock.in_moment = 0.0;
    clock.hold = false;
}

fn advance_demo(time: Res<Time>, mut moment: ResMut<DemoMoment>, mut clock: ResMut<DemoClock>) {
    let mut m = *moment;
    if step_demo(&mut m, &mut clock, time.delta_secs()) {
        *moment = m;
        info!("demo moment -> {:?}", m);
    }
}

fn demo_keys(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut moment: ResMut<DemoMoment>,
    mut clock: ResMut<DemoClock>,
    mut mode: ResMut<GameMode>,
    mut exit: MessageWriter<ExitDemoRequested>,
    presenting: Option<Res<crate::Presenting>>,
) {
    let Some(keys) = keys else { return };
    // The live presenter owns navigation through slides and transitions.
    if presenting
        .as_deref()
        .is_some_and(|p| p.active || p.slides_on_screen)
    {
        return;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyN) {
        let mut m = *moment;
        advance(&mut m, &mut clock);
        *moment = m;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        *moment = DemoMoment::TitleCard;
        clock.in_moment = 0.0;
        clock.hold = false;
    }
    // In a live pitch, Esc must never drop out of the show mid-demo.
    if keys.just_pressed(KeyCode::Escape) {
        *mode = GameMode::Full;
        exit.write(ExitDemoRequested);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tour_is_about_three_minutes() {
        let t = DemoMoment::total_tour_secs();
        assert!((150.0..=200.0).contains(&t), "tour is {t}s");
    }

    #[test]
    fn walks_setlist_in_order_and_loops() {
        let mut m = DemoMoment::TitleCard;
        let mut c = DemoClock::default();
        let mut seen = vec![m];
        let frames = ((DemoMoment::total_tour_secs() + 5.0) * 60.0) as usize;
        for _ in 0..frames {
            if step_demo(&mut m, &mut c, 1.0 / 60.0) {
                seen.push(m);
            }
        }
        assert_eq!(&seen[..7], &DemoMoment::ALL);
        assert_eq!(seen[7], DemoMoment::TitleCard);
        assert_eq!(c.loops, 1);
    }

    #[test]
    fn hold_blocks_advance() {
        let mut m = DemoMoment::RhythmEncounter;
        let mut c = DemoClock {
            hold: true,
            ..default()
        };
        for _ in 0..10_000 {
            assert!(!step_demo(&mut m, &mut c, 0.1));
        }
        c.hold = false;
        assert!(step_demo(&mut m, &mut c, 0.1));
        assert_eq!(m, DemoMoment::SourPatchBeat);
    }

    #[test]
    fn director_runs_headless() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(crate::SharedCorePlugin)
            .insert_resource(GameMode::Demo)
            .add_plugins(DemoDirectorPlugin);
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(*app.world().resource::<DemoMoment>(), DemoMoment::TitleCard);
    }
}
