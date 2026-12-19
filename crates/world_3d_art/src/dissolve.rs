//! Join the authored cameras without taking over the clock or advancing dialogue.
use crate::{flight::Presentation, geometry::rgb, StoryShot};
use bevy::prelude::*;
use shared_core::{DemoClock, DemoMoment, Presenting};

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        direct
            .after(crate::bomber::stage)
            .before(crate::flight::animate)
            .in_set(crate::WorldUpdate),
    );
}

#[derive(Component)]
struct Veil;

fn setup(mut commands: Commands) {
    // Below all text, rhythm lanes, and slides. The centre stays legible even
    // at the darkest point, where the violet haze is mostly at the edges.
    commands.spawn((
        Veil,
        Node {
            position_type: PositionType::Absolute,
            left: px(0.),
            top: px(0.),
            width: vw(100.),
            height: vh(100.),
            ..default()
        },
        BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::FarthestCorner,
            vec![
                ColorStop::percent(rgb(0x302445), 0.),
                ColorStop::percent(rgb(0x211c3a), 54.),
                ColorStop::percent(rgb(0x130f2c), 100.),
            ],
        )),
        GlobalZIndex(-2),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

fn ease(q: f32) -> f32 {
    let q = q.clamp(0., 1.);
    q * q * (3. - 2. * q)
}

#[derive(Clone, Copy)]
struct Lens {
    pose: Transform,
    fov: f32,
}

impl Lens {
    fn glide_time(self, next: Lens) -> Option<f32> {
        let offset = next.pose.translation - self.pose.translation;
        let turn = self.pose.rotation.angle_between(next.pose.rotation);
        let rack = (next.fov - self.fov).abs();
        // Adjacent angles over the same table, bench, or doorway are safe.
        // A different room or a reverse angle needs a direct cut.
        if offset.length() > 3.35
            || offset.y.abs() > 1.7
            || turn > 26f32.to_radians()
            || rack > 13f32.to_radians()
        {
            return None;
        }
        Some((0.28 + 0.077 * offset.length() + 0.34 * turn).min(0.65))
    }

    fn mix(self, next: Lens, amount: f32) -> Lens {
        let t = ease(amount);
        Lens {
            pose: Transform {
                translation: self.pose.translation.lerp(next.pose.translation, t),
                rotation: self.pose.rotation.slerp(next.pose.rotation, t),
                ..next.pose
            },
            fov: self.fov + (next.fov - self.fov) * t,
        }
    }
}

struct Glide {
    from: Lens,
    elapsed: f32,
    duration: f32,
}

#[derive(Default)]
struct Cuts {
    demo: Option<DemoMoment>,
    demo_release: f32,
    chapter: u8,
    chapter_release: f32,
    scene: String,
    line: usize,
    last: Option<Lens>,
    glide: Option<Glide>,
}

impl Cuts {
    fn leave_story(&mut self) {
        // Remember the last chapter across the playable breaks. Reopening
        // the same chapter via B should resume without a second fade.
        self.chapter_release = 0.;
        self.last = None;
        self.glide = None;
    }

    fn tour(&mut self, moment: DemoMoment, shot: f32, held: bool) -> f32 {
        let remaining = moment.duration_secs() - shot;
        if self.demo != Some(moment) {
            // A normal cut (including the end-card loop) arrives at t=0.
            // The presenter flies into the first shot under its own paper
            // animation. Starting cold or seeking to a still needs no veil.
            self.demo_release = if self.demo.is_some_and(|prev| prev.next() == moment) {
                0.38
            } else {
                0.
            };
            self.demo = Some(moment);
        }
        let reveal = if self.demo_release > 0. && shot < self.demo_release {
            ease(1. - shot / self.demo_release)
        } else {
            self.demo_release = 0.;
            0.
        };
        // A hold can run well beyond its nominal end. Never let a paused
        // conversation sit under a closing vignette.
        let approach = if held || remaining < 0. {
            0.
        } else {
            ease(1. - remaining / 0.24)
        };
        reveal.max(approach)
    }

    fn story(&mut self, book: &StoryShot, raw: Lens, dt: f32) -> (Lens, f32) {
        if self.chapter != book.chapter {
            self.chapter_release = if self.chapter == 0 { 0. } else { 0.42 };
            self.chapter = book.chapter;
            self.last = None;
            self.glide = None;
        }
        let opacity = ease(self.chapter_release / 0.42);
        self.chapter_release = (self.chapter_release - dt).max(0.);
        let new_scene = self.scene != book.scene;
        if new_scene {
            self.scene.clone_from(&book.scene);
        }
        if let Some(prev) = self.last {
            // A few scripted close-ups change within the same scene.
            // Ordinary line changes and the camera's gentle drift pass through.
            let reframe = self.line != book.line
                && self.glide.is_none()
                && (prev.pose.translation.distance_squared(raw.pose.translation) > 0.16
                    || (prev.fov - raw.fov).abs() > 0.01);
            if new_scene || reframe {
                self.glide = prev.glide_time(raw).map(|duration| Glide {
                    from: prev,
                    elapsed: 0.,
                    duration,
                });
            }
        }
        self.line = book.line;
        let mut result = raw;
        if let Some(glide) = &mut self.glide {
            glide.elapsed += dt;
            if glide.elapsed < glide.duration && glide.from.glide_time(raw).is_some() {
                // Track the live end pose so the last sample flows straight
                // into the authored camera move without a frozen frame.
                result = glide.from.mix(raw, glide.elapsed / glide.duration);
            } else {
                self.glide = None;
            }
        }
        self.last = Some(result);
        (result, opacity)
    }
}

fn direct(
    mut view: ResMut<Presentation>,
    book: Res<StoryShot>,
    moment: Res<DemoMoment>,
    clock: Res<DemoClock>,
    presenting: Option<Res<Presenting>>,
    time: Res<Time>,
    mut cuts: Local<Cuts>,
    mut veil: Query<(&mut Visibility, &mut BackgroundGradient), With<Veil>>,
) {
    let strength = if view.demo && !presenting.is_some_and(|p| p.slides_on_screen) {
        cuts.leave_story();
        cuts.tour(*moment, clock.in_moment, clock.hold)
    } else if !view.demo && book.chapter != 0 {
        cuts.demo = None;
        let raw = Lens {
            pose: view.camera,
            fov: view.fov,
        };
        let (smooth, opacity) = cuts.story(&book, raw, time.delta_secs());
        if smooth.pose != raw.pose || smooth.fov != raw.fov {
            view.camera = smooth.pose;
            view.fov = smooth.fov;
        }
        opacity
    } else {
        cuts.leave_story();
        cuts.demo = None;
        0.
    };
    for (mut vis, mut gradient) in &mut veil {
        if strength < 0.002 {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        vis.set_if_neq(Visibility::Inherited);
        if let Some(Gradient::Radial(fill)) = gradient.0.first_mut() {
            for (stop, alpha) in fill.stops.iter_mut().zip([0.43, 0.58, 0.79]) {
                stop.color.set_alpha(alpha * strength);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(x: f32) -> Lens {
        Lens {
            pose: Transform::from_xyz(x, 2., 5.),
            fov: 40f32.to_radians(),
        }
    }

    #[test]
    fn all_seven_demo_cuts_clear_quickly() {
        let mut cuts = Cuts::default();
        assert_eq!(cuts.tour(DemoMoment::TitleCard, 0., false), 0.);
        for moment in DemoMoment::ALL {
            assert_eq!(cuts.tour(moment, 2., false), 0.);
            assert!(cuts.tour(moment, moment.duration_secs() - 0.01, false) > 0.97);
            assert_eq!(cuts.tour(moment.next(), 0., false), 1.);
            assert_eq!(cuts.tour(moment.next(), 0.45, false), 0.);
        }
        let hold = DemoMoment::SourPatchBeat;
        assert_eq!(cuts.tour(hold, hold.duration_secs() - 0.01, true), 0.);
        assert_eq!(cuts.tour(hold, 40., true), 0.);
        assert_eq!(cuts.tour(hold.next(), 6., true), 0.);
        assert_eq!(cuts.tour(DemoMoment::TitleCard, 0., false), 0.);
    }

    #[test]
    fn movement_stays_on_one_set_and_the_veil_only_marks_a_new_chapter() {
        let mut cuts = Cuts::default();
        let mut book = StoryShot {
            chapter: 3,
            scene: "ch3_why".into(),
            ..default()
        };
        assert_eq!(cuts.story(&book, look(0.), 0.05).1, 0.);
        book.scene = "ch3_fizz".into();
        let (near, dip) = cuts.story(&book, look(2.), 0.08);
        assert!((0.001..1.99).contains(&near.pose.translation.x));
        assert_eq!(dip, 0.);
        book.scene = "ch3_ridge_news".into();
        let (far, dip) = cuts.story(&book, look(-20.), 0.08);
        assert_eq!(far.pose, look(-20.).pose);
        assert_eq!(dip, 0.);
        cuts.leave_story();
        assert_eq!(cuts.story(&book, look(-20.), 0.05).1, 0.);
        cuts.leave_story();
        book.chapter = 4;
        book.scene = "ch4_start".into();
        assert_eq!(cuts.story(&book, look(1.), 0.25).1, 1.);
        book.line += 1;
        assert!(cuts.story(&book, look(1.), 0.25).1 < 0.5);
        assert_eq!(cuts.story(&book, look(1.), 0.05).1, 0.);
    }
}
