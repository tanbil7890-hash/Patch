//! Trailer captions for the demo: short titles that say what the
//! viewer is looking at, timed to each demo moment. Demo mode only, and never
//! while presentation slides are on screen.

use bevy::prelude::*;
use shared_core::{DemoClock, DemoMoment, GameMode, Presenting};

/// (moment, start second, title, detail). Each caption shows for
/// `CAPTION_SECS` unless the next one starts sooner.
pub const CAPTIONS: &[(DemoMoment, f32, &str, &str)] = &[
    (DemoMoment::TitleCard, 1.0, "Galactose Galore", "A candy war game, built in one day by a team of four"),
    (DemoMoment::FlightReveal, 1.0, "A candy war on the beat", "Flight, rhythm combat, a stock market and a story in one game"),
    (DemoMoment::FlightReveal, 8.0, "Meet the Glaze", "Frosting aliens who sort candy by color"),
    (DemoMoment::FlightReveal, 14.0, "Candy nukes", "Pink mushroom clouds with a real blast radius"),
    (DemoMoment::GingerbreadCollapse, 1.0, "Destruction physics", "Each house is 30 to 60 pieces, simulated live in Rust"),
    (DemoMoment::GingerbreadCollapse, 10.0, "Every model is code", "Our team built the scenery in Blender and Rust."),
    (DemoMoment::RhythmEncounter, 1.0, "Fight on the beat", "Four lanes, judged to the millisecond. Your guns fire on the drum."),
    (DemoMoment::RhythmEncounter, 12.0, "A story about prejudice", "The Glaze target blue and green candy. The game shows why that's wrong."),
    (DemoMoment::RhythmEncounter, 25.0, "Four candy weapons", "Licorice laser, sprinkle minigun, rock-candy rifle, gumball cannon"),
    (DemoMoment::SourPatchBeat, 1.5, "A five-chapter, hour-long story", "Choices, a strike vote, and the Sour Patch Kids night shift"),
    (DemoMoment::SourPatchBeat, 18.0, "Music written in Rust", "The game builds its own score and mixes it as you play."),
    (DemoMoment::SourPatchBeat, 34.0, "Everything is candy", "Gingerbread towns, caramel rivers, a sugar mill and a Sugar Moon"),
    (DemoMoment::MarketCrash, 1.0, "Six live candy stocks", "The market reacts to every house you break and every color targeted"),
    (DemoMoment::MarketCrash, 10.0, "Watch your blood sugar", "Heal with candy and you risk a sugar crash. Health stakes, made fun."),
    (DemoMoment::EndCard, 1.0, "Galactose Galore", "Over 46,000 lines of Rust and 300 tests. Built for Mac and Linux."),
];

pub const CAPTION_SECS: f32 = 6.5;
const FADE: f32 = 0.45;

/// Which caption is up at `t` seconds into `moment`, and its opacity.
pub fn caption_at(moment: DemoMoment, t: f32) -> Option<(&'static str, &'static str, f32)> {
    let list: Vec<_> = CAPTIONS.iter().filter(|c| c.0 == moment).collect();
    for (i, c) in list.iter().enumerate() {
        let end = list
            .get(i + 1)
            .map(|n| n.1.min(c.1 + CAPTION_SECS))
            .unwrap_or(c.1 + CAPTION_SECS)
            .min(moment.duration_secs());
        if t >= c.1 && t < end {
            let a = ((t - c.1) / FADE).min((end - t) / FADE).clamp(0.0, 1.0);
            return Some((c.2, c.3, a));
        }
    }
    None
}

#[derive(Component)]
struct CaptionRoot;
#[derive(Component)]
struct CaptionTitle;
#[derive(Component)]
struct CaptionDetail;

const ICING: (f32, f32, f32) = (1.0, 0.98, 0.95);
const GINGER: (f32, f32, f32) = (0.47, 0.27, 0.15);

fn spawn(mut commands: Commands, assets: Option<Res<AssetServer>>) {
    let (display, copy) = match assets.as_deref() {
        Some(a) => (
            TextFont::from_font_size(30.0).with_font(a.load("fonts/LilitaOne.ttf")),
            TextFont::from_font_size(19.0).with_font(a.load("fonts/Nunito.ttf")),
        ),
        None => (TextFont::from_font_size(30.0), TextFont::from_font_size(19.0)),
    };
    commands
        .spawn((
            CaptionRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Vw(25.0),
                width: Val::Vw(50.0),
                top: Val::Vh(11.0),
                padding: UiRect::axes(Val::VMin(2.6), Val::VMin(1.3)),
                border: UiRect::all(Val::VMin(0.5)),
                border_radius: BorderRadius::all(Val::VMin(2.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(GINGER.0, GINGER.1, GINGER.2, 0.0)),
            BorderColor::all(Color::srgba(ICING.0, ICING.1, ICING.2, 0.0)),
            GlobalZIndex(550),
        ))
        .with_children(|p| {
            p.spawn((
                CaptionTitle,
                Text::new(""),
                display,
                TextColor(Color::srgba(ICING.0, ICING.1, ICING.2, 0.0)),
            ));
            p.spawn((
                CaptionDetail,
                Text::new(""),
                copy,
                TextColor(Color::srgba(1.0, 0.88, 0.67, 0.0)),
            ));
        });
}

#[allow(clippy::type_complexity)]
fn update(
    mode: Option<Res<GameMode>>,
    moment: Option<Res<DemoMoment>>,
    clock: Option<Res<DemoClock>>,
    presenting: Option<Res<Presenting>>,
    mut root: Query<(&mut Node, &mut BackgroundColor, &mut BorderColor), With<CaptionRoot>>,
    mut title: Query<(&mut Text, &mut TextColor), (With<CaptionTitle>, Without<CaptionDetail>)>,
    mut detail: Query<(&mut Text, &mut TextColor), (With<CaptionDetail>, Without<CaptionTitle>)>,
) {
    let demo = mode.as_deref() == Some(&GameMode::Demo);
    let slides = presenting.as_deref().is_some_and(|p| p.slides_on_screen);
    let cap = match (demo && !slides, moment.as_deref(), clock.as_deref()) {
        (true, Some(m), Some(c)) => caption_at(*m, c.in_moment),
        _ => None,
    };
    for (mut node, mut bg, mut border) in &mut root {
        // Give the logo and the two gameplay panels their own space.
        let (left,width,top) = match moment.as_deref() {
            Some(DemoMoment::TitleCard | DemoMoment::EndCard) => (50.,47.,7.),
            Some(DemoMoment::MarketCrash) => (31.5,35.,3.),
            Some(DemoMoment::RhythmEncounter) => (29.,41.,3.),
            _ => (25.,50.,11.),
        };
        if node.left != Val::Vw(left) {
            node.left=Val::Vw(left);
            node.width=Val::Vw(width);
            node.top=Val::Vh(top);
        }
        let want = if cap.is_some() { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
        let a = cap.map_or(0.0, |c| c.2);
        bg.0 = Color::srgba(GINGER.0, GINGER.1, GINGER.2, 0.93 * a);
        border.set_all(Color::srgba(ICING.0, ICING.1, ICING.2, a));
    }
    if let Some((t, d, a)) = cap {
        for (mut text, mut color) in &mut title {
            if text.0 != t {
                text.0 = t.to_string();
            }
            color.0 = Color::srgba(ICING.0, ICING.1, ICING.2, a);
        }
        for (mut text, mut color) in &mut detail {
            if text.0 != d {
                text.0 = d.to_string();
            }
            color.0 = Color::srgba(1.0, 0.88, 0.67, a);
        }
    }
}

pub struct CaptionsPlugin;

impl Plugin for CaptionsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn).add_systems(Update, update);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_moment_has_a_caption_that_fits_inside_it() {
        for m in DemoMoment::ALL {
            let mine: Vec<_> = CAPTIONS.iter().filter(|c| c.0 == m).collect();
            assert!(!mine.is_empty(), "{m:?} has no caption");
            for c in mine {
                assert!(c.1 < m.duration_secs(), "{m:?} caption starts after the moment ends");
                assert!(c.2.len() <= 40 && c.3.len() <= 80, "caption too long: {}", c.2);
            }
        }
    }

    #[test]
    fn captions_fade_in_and_out() {
        let (_, _, a0) = caption_at(DemoMoment::FlightReveal, 1.0).unwrap();
        let (_, _, a1) = caption_at(DemoMoment::FlightReveal, 3.0).unwrap();
        assert!(a0 < 0.05 && a1 > 0.99);
        assert!(caption_at(DemoMoment::FlightReveal, 0.5).is_none());
    }

    #[test]
    fn no_ai_tell_words_or_em_dashes() {
        for c in CAPTIONS {
            for s in [c.2, c.3] {
                assert!(!s.contains('\u{2014}'), "em dash in {s}");
                for w in ["delve", "tapestry", "testament", "seamless", "journey"] {
                    assert!(!s.to_lowercase().contains(w), "{w} in {s}");
                }
            }
        }
    }
}
