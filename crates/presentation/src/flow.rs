//! Pure logic: the show's state machine and the live-window geometry.
//! Nothing here touches the ECS, so all of it is unit tested directly.

use bevy::input::keyboard::KeyCode;
use bevy::math::{Rect, Vec2};
use shared_core::{DemoClock, DemoMoment};

use crate::deck::Layout;

pub const SLIDE_FADE: f32 = 0.25;
pub const FLY_IN: f32 = 1.6;
pub const FLY_OUT: f32 = 1.3;
/// Share of the fly-out spent opening the full view back down to the
/// window-slide frame; the rest closes the paper over it.
pub const FLY_OUT_SPLIT: f32 = 0.55;
/// The window-slide tilt, like a photo pinned a little crooked.
pub const TILT_DEG: f32 = -1.5;
/// Fly out this long before the end card would loop.
pub const END_MARGIN: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Intro,
    FlyIn,
    Demo,
    FlyOut,
    Outro,
}

impl Phase {
    pub fn slides_on_screen(self) -> bool {
        !matches!(self, Phase::FlyIn | Phase::Demo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Next,
    Prev,
    /// H: pause or resume the tour.
    Pause,
    /// PageDown from a clicker. A slide step on slides, a moment skip in the demo.
    ClickerNext,
    /// End: wrap up the demo now and fly out.
    EndDemo,
    Restart,
}

pub fn action_for(key: KeyCode) -> Option<Action> {
    Some(match key {
        KeyCode::PageDown => Action::ClickerNext,
        KeyCode::ArrowRight
        | KeyCode::ArrowDown
        | KeyCode::Space
        | KeyCode::Enter
        | KeyCode::NumpadEnter
        | KeyCode::KeyN => Action::Next,
        KeyCode::ArrowLeft
        | KeyCode::ArrowUp
        | KeyCode::PageUp
        | KeyCode::Backspace
        | KeyCode::KeyP => Action::Prev,
        KeyCode::KeyH => Action::Pause,
        KeyCode::Home => Action::Restart,
        KeyCode::End => Action::EndDemo,
        _ => return None,
    })
}

/// Every key the show listens to, for polling `ButtonInput`.
pub const KEYS: [KeyCode; 15] = [
    KeyCode::Home,
    KeyCode::PageDown,
    KeyCode::ArrowRight,
    KeyCode::ArrowDown,
    KeyCode::Space,
    KeyCode::Enter,
    KeyCode::NumpadEnter,
    KeyCode::KeyN,
    KeyCode::ArrowLeft,
    KeyCode::ArrowUp,
    KeyCode::PageUp,
    KeyCode::Backspace,
    KeyCode::KeyP,
    KeyCode::KeyH,
    KeyCode::End,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub phase: Phase,
    /// Index into `Deck::slides`.
    pub slide: usize,
    /// The slide fading out, while a crossfade runs.
    pub from_slide: Option<usize>,
    /// Seconds since the slide last changed.
    pub fade: f32,
    /// Seconds in the current phase.
    pub t: f32,
    pub paused: bool,
}

impl State {
    pub fn new() -> Self {
        Self {
            phase: Phase::Intro,
            slide: 0,
            from_slide: None,
            // The first slide is simply there when the app opens.
            fade: SLIDE_FADE,
            t: 0.0,
            paused: false,
        }
    }

    fn goto(mut self, slide: usize) -> Self {
        self.from_slide = Some(self.slide);
        self.slide = slide;
        self.fade = 0.0;
        self
    }

    fn enter(mut self, phase: Phase) -> Self {
        self.phase = phase;
        self.t = 0.0;
        self
    }

    /// 0..1 progress of the current slide crossfade.
    pub fn fade_k(&self) -> f32 {
        smoothstep(self.fade / SLIDE_FADE)
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Input {
    pub action: Option<Action>,
    /// The demo tour reached its end (see `tour_finished`).
    pub tour_done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub state: State,
    /// Skip to the next demo moment (clicker during the demo).
    pub skip_moment: bool,
}

/// Advance the show. `intro_len` slides come before the demo, `len` in all.
pub fn step(s: State, intro_len: usize, len: usize, input: Input, dt: f32) -> Outcome {
    if input.action == Some(Action::Restart) && matches!(s.phase, Phase::Intro | Phase::Outro) {
        return Outcome {
            state: State::new(),
            skip_moment: false,
        };
    }
    let mut s = s;
    s.t += dt;
    s.fade += dt;
    if s.fade >= SLIDE_FADE {
        s.from_slide = None;
    }
    let mut skip_moment = false;
    let next = matches!(input.action, Some(Action::Next | Action::ClickerNext));
    let prev = input.action == Some(Action::Prev);
    s = match s.phase {
        Phase::Intro => {
            if next {
                if s.slide + 1 < intro_len {
                    s.goto(s.slide + 1)
                } else {
                    s.enter(Phase::FlyIn)
                }
            } else if prev && s.slide > 0 {
                s.goto(s.slide - 1)
            } else {
                s
            }
        }
        Phase::FlyIn => {
            if s.t >= FLY_IN {
                s.enter(Phase::Demo)
            } else {
                s
            }
        }
        Phase::Demo => {
            if input.action == Some(Action::Pause) {
                s.paused = !s.paused;
            }
            if input.action == Some(Action::ClickerNext) {
                skip_moment = true;
            }
            if input.action == Some(Action::EndDemo) || (input.tour_done && !s.paused) {
                s.paused = false;
                s.enter(Phase::FlyOut)
            } else {
                s
            }
        }
        Phase::FlyOut => {
            if s.t >= FLY_OUT {
                let mut s = s.enter(Phase::Outro);
                s.slide = intro_len.min(len.saturating_sub(1));
                s.from_slide = None;
                s.fade = 0.0;
                s
            } else {
                s
            }
        }
        Phase::Outro => {
            if next && s.slide + 1 < len {
                s.goto(s.slide + 1)
            } else if prev && s.slide > intro_len {
                s.goto(s.slide - 1)
            } else {
                s
            }
        }
    };
    Outcome {
        state: s,
        skip_moment,
    }
}

/// Has the tour played out? `loops_at_start` is `DemoClock.loops` at fly-in.
pub fn tour_finished(moment: DemoMoment, clock: &DemoClock, loops_at_start: u32) -> bool {
    clock.loops > loops_at_start
        || (moment == DemoMoment::EndCard
            && clock.in_moment >= DemoMoment::EndCard.duration_secs() - END_MARGIN)
}

/// Title-shot time while slides are up: runs normally while the glider
/// arrives (2.75 s), then eases to a stop short of the shot's exit (6.65 s in
/// `world_3d_art::opening`). Never runs backwards, since clouds and lanterns
/// read the same clock. Slope 1 at the join, so there is no jolt.
pub fn hover_time(s: f32) -> f32 {
    const KNEE: f32 = 3.6;
    const SPAN: f32 = 2.6;
    if s < KNEE {
        s.max(0.0)
    } else {
        KNEE + SPAN * (1.0 - (-(s - KNEE) / SPAN).exp())
    }
}

// ---------------------------------------------------------------- easing

pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn smootherstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

// ---------------------------------------------------------------- geometry

/// Where the live view sits on a slide: the hole, its tilt, how visible its frame is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    pub rect: Rect,
    pub tilt_deg: f32,
    pub frame_alpha: f32,
}

impl Hole {
    pub fn none_at(center: Vec2) -> Self {
        Self {
            rect: Rect::from_center_size(center, Vec2::ZERO),
            tilt_deg: 0.0,
            frame_alpha: 0.0,
        }
    }

    pub fn is_closed(&self) -> bool {
        self.rect.width() < 0.5 || self.rect.height() < 0.5
    }
}

pub fn full_rect(window: Vec2) -> Rect {
    Rect::from_corners(Vec2::ZERO, window)
}

/// The "photo pinned to the slide": ~46% of the width, 16:9, right of centre.
pub fn window_slide_rect(window: Vec2) -> Rect {
    // The camera is fixed in vertical field of view. Follow its projected
    // centre as the presenter moves from a laptop to a 16:9 projector.
    let w = (window.x * 0.46)
        .max(window.y * 0.81)
        .min(window.x * 0.57)
        .min(window.y * 0.70 * 16.0 / 9.0);
    let h = w * 9.0 / 16.0;
    let cx = (window.x * 0.5 + window.y * 0.30).min(window.x * 0.99 - w * 0.5);
    Rect::from_center_size(Vec2::new(cx, window.y * 0.435), Vec2::new(w, h))
}

/// The title camera returns after the show. Frame the whole plane again.
pub fn closing_rect(window: Vec2) -> Rect {
    window_slide_rect(window)
}

pub fn slide_hole(layout: Layout, window: Vec2) -> Option<Hole> {
    match layout {
        Layout::Window => Some(Hole {
            rect: window_slide_rect(window),
            tilt_deg: TILT_DEG,
            frame_alpha: 1.0,
        }),
        Layout::Closing => Some(Hole {
            rect: closing_rect(window),
            tilt_deg: 0.8,
            frame_alpha: 1.0,
        }),
        _ => None,
    }
}

pub fn lerp_rect(a: Rect, b: Rect, k: f32) -> Rect {
    Rect {
        min: a.min.lerp(b.min, k),
        max: a.max.lerp(b.max, k),
    }
}

fn lerp_hole(a: Hole, b: Hole, k: f32) -> Hole {
    Hole {
        rect: lerp_rect(a.rect, b.rect, k),
        tilt_deg: a.tilt_deg + (b.tilt_deg - a.tilt_deg) * k,
        frame_alpha: a.frame_alpha + (b.frame_alpha - a.frame_alpha) * k,
    }
}

/// Crossfade between two slides' holes. A slide without a hole grows the
/// other one from (or shrinks it to) its own centre.
pub fn blend_holes(from: Option<Hole>, to: Option<Hole>, k: f32, window: Vec2) -> Hole {
    match (from, to) {
        (None, None) => Hole::none_at(window * 0.5),
        (Some(a), None) => lerp_hole(a, Hole::none_at(a.rect.center()), k),
        (None, Some(b)) => lerp_hole(Hole::none_at(b.rect.center()), b, k),
        (Some(a), Some(b)) => lerp_hole(a, b, k),
    }
}

/// The hole during the fly-in / demo / fly-out, `t` in seconds into the phase.
/// `start` is the hole the fly-in opens from (the last intro slide's hole).
pub fn flight_hole(phase: Phase, t: f32, window: Vec2, start: Hole) -> Hole {
    let full = Hole {
        rect: full_rect(window),
        tilt_deg: 0.0,
        frame_alpha: 0.0,
    };
    let pinned = Hole {
        rect: window_slide_rect(window),
        tilt_deg: TILT_DEG,
        frame_alpha: 1.0,
    };
    match phase {
        Phase::FlyIn => {
            let e = smootherstep(t / FLY_IN);
            let mut h = lerp_hole(start, full, e);
            // The frame is gone well before the view fills the screen.
            h.frame_alpha = start.frame_alpha * (1.0 - smoothstep(t / (FLY_IN * 0.6)));
            h
        }
        Phase::FlyOut => {
            let p = t / FLY_OUT;
            if p < FLY_OUT_SPLIT {
                lerp_hole(full, pinned, smootherstep(p / FLY_OUT_SPLIT))
            } else {
                let q = smootherstep((p - FLY_OUT_SPLIT) / (1.0 - FLY_OUT_SPLIT));
                let mut h = lerp_hole(pinned, Hole::none_at(pinned.rect.center()), q);
                h.tilt_deg = TILT_DEG;
                h.frame_alpha = 1.0 - smoothstep((q - 0.6) / 0.4);
                h
            }
        }
        _ => full,
    }
}

/// Spec-shaped helper: the hole rect for a fly phase at normalised time `t` (0..1).
pub fn hole_rect(phase: Phase, t: f32, window: Vec2) -> Rect {
    let start = slide_hole(Layout::Window, window).unwrap_or(Hole::none_at(window * 0.5));
    let secs = match phase {
        Phase::FlyIn => t * FLY_IN,
        Phase::FlyOut => t * FLY_OUT,
        _ => t,
    };
    match phase {
        Phase::FlyIn | Phase::FlyOut | Phase::Demo => flight_hole(phase, secs, window, start).rect,
        Phase::Intro | Phase::Outro => Hole::none_at(window * 0.5).rect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Vec2 = Vec2::new(1440.0, 810.0);

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn rect_close(a: Rect, b: Rect) -> bool {
        close(a.min.x, b.min.x)
            && close(a.min.y, b.min.y)
            && close(a.max.x, b.max.x)
            && close(a.max.y, b.max.y)
    }

    fn press(s: State, a: Action) -> State {
        step(
            s,
            6,
            14,
            Input {
                action: Some(a),
                tour_done: false,
            },
            1.0 / 60.0,
        )
        .state
    }

    fn idle(s: State, secs: f32) -> State {
        let mut s = s;
        let n = (secs * 60.0).ceil() as usize;
        for _ in 0..n {
            s = step(s, 6, 14, Input::default(), 1.0 / 60.0).state;
        }
        s
    }

    #[test]
    fn easing_endpoints() {
        for f in [smoothstep, smootherstep] {
            assert!(close(f(0.0), 0.0));
            assert!(close(f(1.0), 1.0));
            assert!(close(f(0.5), 0.5));
            assert!(close(f(-3.0), 0.0));
            assert!(close(f(7.0), 1.0));
        }
        // Smootherstep starts and lands flat.
        assert!(smootherstep(0.01) < 0.0001);
        assert!(1.0 - smootherstep(0.99) < 0.0001);
    }

    #[test]
    fn fly_in_reaches_full_screen() {
        let start = slide_hole(Layout::Window, W).unwrap();
        let h0 = flight_hole(Phase::FlyIn, 0.0, W, start);
        assert!(rect_close(h0.rect, window_slide_rect(W)));
        assert!(close(h0.tilt_deg, TILT_DEG));
        let h1 = flight_hole(Phase::FlyIn, FLY_IN, W, start);
        assert!(rect_close(h1.rect, full_rect(W)));
        assert!(close(h1.tilt_deg, 0.0));
        assert!(close(h1.frame_alpha, 0.0));
        assert!(rect_close(hole_rect(Phase::FlyIn, 1.0, W), full_rect(W)));
        assert!(rect_close(hole_rect(Phase::Demo, 0.3, W), full_rect(W)));
        // Grows monotonically.
        let mut last = 0.0;
        for i in 0..=32 {
            let a = flight_hole(Phase::FlyIn, FLY_IN * i as f32 / 32.0, W, start)
                .rect
                .width();
            assert!(a + 1e-3 >= last);
            last = a;
        }
    }

    #[test]
    fn fly_out_closes_at_window_spot() {
        let pinned = window_slide_rect(W);
        assert!(rect_close(hole_rect(Phase::FlyOut, 0.0, W), full_rect(W)));
        assert!(rect_close(
            hole_rect(Phase::FlyOut, FLY_OUT_SPLIT, W),
            pinned
        ));
        let end = flight_hole(Phase::FlyOut, FLY_OUT, W, Hole::none_at(W * 0.5));
        assert!(end.is_closed());
        assert!((end.rect.center() - pinned.center()).length() < 1e-2);
        assert!(close(end.frame_alpha, 0.0));
    }

    #[test]
    fn slide_rects_fit_on_screen_and_are_16_9() {
        for win in [
            W,
            Vec2::new(1920.0, 1080.0),
            Vec2::new(1024.0, 768.0),
            Vec2::new(800.0, 300.0),
        ] {
            for r in [window_slide_rect(win), closing_rect(win)] {
                assert!(
                    r.min.x >= 0.0 && r.min.y >= 0.0 && r.max.x <= win.x && r.max.y <= win.y,
                    "{r:?} in {win}"
                );
                assert!(close(r.width() / r.height(), 16.0 / 9.0));
            }
        }
        let r = window_slide_rect(W);
        assert!(close(r.width() / W.x, 0.46));
        assert!(r.center().x > W.x * 0.5);
    }

    #[test]
    fn blend_grows_from_nothing() {
        let to = slide_hole(Layout::Window, W);
        let h = blend_holes(None, to, 0.0, W);
        assert!(h.is_closed());
        assert!((h.rect.center() - to.unwrap().rect.center()).length() < 1e-3);
        assert!(rect_close(
            blend_holes(None, to, 1.0, W).rect,
            to.unwrap().rect
        ));
        assert!(blend_holes(None, None, 0.5, W).is_closed());
    }

    #[test]
    fn keys_map() {
        for k in [
            KeyCode::ArrowRight,
            KeyCode::ArrowDown,
            KeyCode::Space,
            KeyCode::Enter,
            KeyCode::KeyN,
        ] {
            assert_eq!(action_for(k), Some(Action::Next));
        }
        assert_eq!(action_for(KeyCode::PageDown), Some(Action::ClickerNext));
        for k in [
            KeyCode::ArrowLeft,
            KeyCode::ArrowUp,
            KeyCode::PageUp,
            KeyCode::Backspace,
            KeyCode::KeyP,
        ] {
            assert_eq!(action_for(k), Some(Action::Prev));
        }
        assert_eq!(action_for(KeyCode::KeyH), Some(Action::Pause));
        assert_eq!(action_for(KeyCode::Escape), None);
        assert_eq!(action_for(KeyCode::Digit1), None);
        for k in KEYS {
            assert!(action_for(k).is_some());
        }
    }

    #[test]
    fn whole_show_flow() {
        let mut s = State::new();
        assert_eq!(s.phase, Phase::Intro);
        // Back from the first slide stays put.
        s = press(s, Action::Prev);
        assert_eq!(s.slide, 0);
        for i in 1..6 {
            s = press(s, Action::Next);
            assert_eq!(s.slide, i);
            assert_eq!(s.from_slide, Some(i - 1));
        }
        s = press(s, Action::Prev);
        assert_eq!(s.slide, 4);
        s = press(s, Action::ClickerNext);
        assert_eq!(s.slide, 5);
        s = press(s, Action::Next);
        assert_eq!(s.phase, Phase::FlyIn);
        // Keys during the fly-in do nothing.
        s = press(s, Action::Next);
        assert_eq!(s.phase, Phase::FlyIn);
        s = idle(s, FLY_IN + 0.05);
        assert_eq!(s.phase, Phase::Demo);
        assert!(!s.phase.slides_on_screen());
        // Pause holds off the end of the tour.
        s = press(s, Action::Pause);
        assert!(s.paused);
        s = step(
            s,
            6,
            14,
            Input {
                action: None,
                tour_done: true,
            },
            0.016,
        )
        .state;
        assert_eq!(s.phase, Phase::Demo);
        s = press(s, Action::Pause);
        assert!(!s.paused);
        let o = step(
            s,
            6,
            14,
            Input {
                action: Some(Action::ClickerNext),
                tour_done: false,
            },
            0.016,
        );
        assert!(o.skip_moment);
        assert_eq!(o.state.phase, Phase::Demo);
        s = step(
            s,
            6,
            14,
            Input {
                action: None,
                tour_done: true,
            },
            0.016,
        )
        .state;
        assert_eq!(s.phase, Phase::FlyOut);
        assert!(s.phase.slides_on_screen());
        s = idle(s, FLY_OUT + 0.05);
        assert_eq!(s.phase, Phase::Outro);
        assert_eq!(s.slide, 6);
        // Back from the first outro slide stays in the outro.
        s = press(s, Action::Prev);
        assert_eq!(s.slide, 6);
        for _ in 0..20 {
            s = press(s, Action::Next);
        }
        assert_eq!(s.slide, 13);
        assert_eq!(s.phase, Phase::Outro);
    }

    #[test]
    fn end_key_finishes_demo() {
        let mut s = State {
            phase: Phase::Demo,
            ..State::new()
        };
        s = press(s, Action::EndDemo);
        assert_eq!(s.phase, Phase::FlyOut);
    }

    #[test]
    fn crossfade_settles() {
        let mut s = press(State::new(), Action::Next);
        assert!(s.fade_k() < 0.05);
        s = idle(s, SLIDE_FADE + 0.05);
        assert!(close(s.fade_k(), 1.0));
        assert_eq!(s.from_slide, None);
        assert!(close(State::new().fade_k(), 1.0));
    }

    #[test]
    fn tour_end_detection() {
        let end = DemoMoment::EndCard.duration_secs();
        let c = DemoClock {
            in_moment: end - END_MARGIN + 0.1,
            hold: false,
            loops: 0,
        };
        assert!(tour_finished(DemoMoment::EndCard, &c, 0));
        assert!(!tour_finished(DemoMoment::MarketCrash, &c, 0));
        let early = DemoClock {
            in_moment: end - END_MARGIN - 0.5,
            ..c
        };
        assert!(!tour_finished(DemoMoment::EndCard, &early, 0));
        let c = DemoClock {
            in_moment: 0.1,
            hold: false,
            loops: 1,
        };
        assert!(tour_finished(DemoMoment::TitleCard, &c, 0));
        assert!(!tour_finished(DemoMoment::TitleCard, &c, 1));
    }

    #[test]
    fn hover_never_reaches_exit() {
        let mut last = hover_time(0.0);
        for i in 1..20_000 {
            let s = i as f32 * 0.01;
            let h = hover_time(s);
            assert!(h < 6.5, "{s} -> {h}");
            assert!(h >= last && h - last < 0.011, "jump at {s}");
            last = h;
        }
        assert!(hover_time(100.0) > 2.75, "the glider has arrived");
    }
}
