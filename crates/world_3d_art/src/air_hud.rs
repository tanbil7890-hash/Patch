//! Instruments for the free-flight dogfight. Project with the same camera
//! and muzzle geometry as the aircraft, including during orbit and zoom.
use crate::{
    air::{AirBattle, AirState},
    flight::{Flight, Presentation},
    geometry::rgb,
    skirmish::CONVERGENCE,
    ValleyCamera,
};
use bevy::{
    prelude::*,
    text::{FontSize, FontWeight},
};

const INK: u32 = 0x201d36;
const CREAM: u32 = 0xffe9c9;
const GOLD: u32 = 0xf1c77f;
const MINT: u32 = 0xa9e1d6;
const RED: u32 = 0xf6838b;
const MAP: f32 = 19.;
const PILOTS: usize = 8;

pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        PostUpdate,
        refresh
            .after(bevy::camera::CameraUpdateSystems)
            .before(bevy::ui::UiSystems::Layout),
    );
}

#[derive(Component, Clone, Copy)]
enum Dial {
    Cockpit,
    Shield,
    Bar,
    Stats,
    Tally,
    Heading,
    Bank,
    Help,
    Hint,
    Damage,
    Gun,
    Lead,
    Aim,
    Tag(usize),
    Arrow(usize),
    Blip(usize),
    Player,
    Cover,
    Title,
    Summary,
    Action,
    Reason,
}

fn absolute() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..default()
    }
}

fn centered(width: f32, height: f32) -> Node {
    Node {
        width: vmin(width),
        height: vmin(height),
        margin: UiRect::left(vmin(-0.5 * width)).with_top(vmin(-0.5 * height)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..absolute()
    }
}

fn plate(node: Node) -> impl Bundle {
    (
        Node {
            border_radius: BorderRadius::all(vmin(1.8)),
            border: UiRect::all(vmin(0.24)),
            padding: UiRect::axes(vmin(1.65), vmin(1.)),
            flex_direction: FlexDirection::Column,
            row_gap: vmin(0.48),
            ..node
        },
        BackgroundColor(rgb(INK).with_alpha(0.91)),
        BorderColor::all(rgb(CREAM)),
        BoxShadow::new(
            rgb(INK).with_alpha(0.35),
            px(0.),
            vmin(0.46),
            px(0.),
            vmin(0.16),
        ),
    )
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    use Dial::*;
    let copy: Handle<Font> = assets.load("fonts/Nunito.ttf");
    let heading: Handle<Font> = assets.load("fonts/LilitaOne.ttf");
    let label = |size: f32, color, big: bool| {
        (
            Text::new(""),
            TextFont::from_font_size(FontSize::VMin(size))
                .with_font(if big { heading.clone() } else { copy.clone() })
                .with_font_weight(FontWeight(if big { 400 } else { 850 })),
            TextLayout::no_wrap(),
            TextColor(rgb(color)),
        )
    };
    let full = || Node {
        width: percent(100.),
        height: percent(100.),
        display: Display::None,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..absolute()
    };
    commands
        .spawn((Cockpit, full(), GlobalZIndex(100), Pickable::IGNORE))
        .with_children(|p| {
            p.spawn((
                Damage,
                Node {
                    display: Display::Flex,
                    border: UiRect::all(vmin(1.4)),
                    ..full()
                },
                BorderColor::all(Color::NONE),
                Pickable::IGNORE,
            ));

            // Projected tags and hollow direction chevrons are behind the sights.
            for i in 0..PILOTS {
                p.spawn((
                    Tag(i),
                    label(1.72, CREAM, false),
                    Node {
                        margin: UiRect::left(vmin(-3.3)).with_top(vmin(-5.1)),
                        border_radius: BorderRadius::MAX,
                        padding: UiRect::axes(vmin(0.85), vmin(0.18)),
                        ..absolute()
                    },
                    BackgroundColor(rgb(0x843955).with_alpha(0.93)),
                    TextShadow {
                        offset: Vec2::Y,
                        color: rgb(INK),
                    },
                ));
                p.spawn((Arrow(i), centered(3., 3.))).with_children(|a| {
                    for sign in [-1., 1.] {
                        a.spawn((
                            Node {
                                top: vmin(1.5 + sign * 0.59),
                                border_radius: BorderRadius::MAX,
                                ..centered(2.2, 0.64)
                            },
                            BackgroundColor(rgb(RED)),
                            Outline::new(vmin(0.13), px(0.), rgb(INK)),
                            UiTransform::from_rotation(Rot2::degrees(-sign * 38.)),
                        ));
                    }
                });
            }
            for (dial, size, color) in [(Gun, 3.8, MINT), (Lead, 2.45, GOLD), (Aim, 1.1, CREAM)] {
                let diamond = matches!(dial, Lead);
                let dot = matches!(dial, Aim);
                p.spawn((
                    dial,
                    Node {
                        border: UiRect::all(vmin(0.32)),
                        border_radius: if diamond {
                            BorderRadius::all(vmin(0.33))
                        } else {
                            BorderRadius::MAX
                        },
                        ..centered(size, size)
                    },
                    BorderColor::all(rgb(color)),
                    Outline::new(vmin(0.16), px(0.), rgb(INK)),
                    BackgroundColor(if dot { rgb(CREAM) } else { Color::NONE }),
                    UiTransform::from_rotation(Rot2::degrees(if diamond { 45. } else { 0. })),
                ))
                .with_children(|s| {
                    if matches!(dial, Gun) {
                        s.spawn((
                            Node {
                                width: vmin(0.62),
                                height: vmin(0.62),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(rgb(CREAM)),
                            Outline::new(vmin(0.15), px(0.), rgb(INK)),
                        ));
                    }
                });
            }
            p.spawn(plate(Node {
                left: vw(2.),
                top: vh(2.5),
                ..absolute()
            }))
            .with_children(|card| {
                card.spawn((Shield, label(2.36, CREAM, true)));
                card.spawn((
                    Node {
                        width: percent(100.),
                        height: vmin(0.78),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rgb(0x7b4957)),
                ))
                .with_child((
                    Bar,
                    Node {
                        height: percent(100.),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rgb(MINT)),
                ));
                card.spawn((Stats, label(1.81, CREAM, false)));
            });
            p.spawn(plate(Node {
                right: vw(2.),
                top: vh(2.5),
                ..absolute()
            }))
            .with_child((Tally, label(2.26, CREAM, true)));
            p.spawn((
                Heading,
                label(2.1, CREAM, true),
                TextShadow {
                    offset: Vec2::Y,
                    color: rgb(INK),
                },
                BackgroundColor(rgb(INK).with_alpha(0.8)),
                Node {
                    top: vh(2.7),
                    padding: UiRect::axes(vmin(1.8), vmin(0.5)),
                    border_radius: BorderRadius::MAX,
                    ..absolute()
                },
            ));
            p.spawn((
                Bank,
                Node {
                    left: vw(50.),
                    top: vh(10.3),
                    ..centered(7., 1.)
                },
            ))
            .with_children(|a| {
                for x in [1.38, 5.62] {
                    a.spawn((
                        Node {
                            left: vmin(x),
                            border_radius: BorderRadius::MAX,
                            ..centered(2.76, 0.36)
                        },
                        BackgroundColor(rgb(CREAM)),
                        Outline::new(vmin(0.12), px(0.), rgb(INK)),
                    ));
                }
                a.spawn((
                    Node {
                        width: vmin(0.85),
                        height: vmin(0.85),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rgb(GOLD)),
                    Outline::new(vmin(0.12), px(0.), rgb(INK)),
                ));
            });

            // Fixed north-up chart, matching the entire +/- 310 m arena.
            p.spawn((
                Node {
                    left: vw(2.),
                    bottom: vh(3.),
                    width: vmin(MAP),
                    height: vmin(MAP),
                    border_radius: BorderRadius::all(vmin(2.)),
                    border: UiRect::all(vmin(0.22)),
                    ..absolute()
                },
                BorderColor::all(rgb(CREAM)),
                BackgroundColor(rgb(INK).with_alpha(0.85)),
            ))
            .with_children(|map| {
                for (w, h) in [(MAP - 1., 0.12), (0.12, MAP - 1.), (MAP * 0.56, MAP * 0.56)] {
                    map.spawn((
                        Node {
                            left: percent(50.),
                            top: percent(50.),
                            border: UiRect::all(vmin(0.1)),
                            border_radius: BorderRadius::MAX,
                            ..centered(w, h)
                        },
                        BorderColor::all(rgb(CREAM).with_alpha(0.31)),
                    ));
                }
                for i in 0..PILOTS {
                    map.spawn((
                        Blip(i),
                        Node {
                            border_radius: BorderRadius::MAX,
                            ..centered(1.14, 1.14)
                        },
                        BackgroundColor(rgb(RED)),
                        Outline::new(vmin(0.12), px(0.), rgb(INK)),
                    ));
                }
                map.spawn((
                    Player,
                    Node {
                        border_radius: BorderRadius::MAX,
                        ..centered(1.45, 1.45)
                    },
                    BackgroundColor(rgb(CREAM)),
                    Outline::new(vmin(0.18), px(0.), rgb(INK)),
                ))
                .with_child((
                    Node {
                        top: vmin(-0.38),
                        ..centered(0.34, 1.55)
                    },
                    BackgroundColor(rgb(CREAM)),
                ));
            });
            for (dial, bottom, color) in [(Hint, 9., GOLD), (Help, 3., CREAM)] {
                p.spawn((
                    dial,
                    label(1.94, color, false),
                    Node {
                        bottom: vh(bottom),
                        padding: UiRect::axes(vmin(1.8), vmin(0.64)),
                        border_radius: BorderRadius::MAX,
                        ..absolute()
                    },
                    BackgroundColor(rgb(INK).with_alpha(0.92)),
                ));
            }
        });
    commands
        .spawn((
            Cover,
            full(),
            GlobalZIndex(110),
            BackgroundColor(rgb(INK).with_alpha(0.49)),
        ))
        .with_children(|p| {
            p.spawn(plate(Node {
                align_items: AlignItems::Center,
                ..default()
            }))
            .with_children(|card| {
                for (dial, size, color) in [
                    (Title, 6., GOLD),
                    (Reason, 2.5, CREAM),
                    (Summary, 2.6, MINT),
                    (Action, 2.1, CREAM),
                ] {
                    card.spawn((
                        dial,
                        label(size, color, matches!(dial, Title)),
                        Node {
                            margin: UiRect::axes(vmin(1.5), vmin(0.65)),
                            ..default()
                        },
                    ));
                }
            });
        });
}

fn display(node: &mut Node, show: bool) {
    node.display = if show { Display::Flex } else { Display::None };
}

fn place(node: &mut Node, p: Vec2) {
    node.left = px(p.x);
    node.top = px(p.y);
}

fn chart(node: &mut Node, p: Vec3, span: f32) {
    let position = |v: f32| percent((50. + v * (50. / span)).clamp(5., 95.));
    node.left = position(p.x);
    node.top = position(p.z);
}

// Keep arrows off the corner instruments. Rear targets stay on the correct
// side because the direction comes from view coordinates, not clip-space W.
fn edge(size: Vec2, camera_point: Vec3) -> (Vec2, Rot2) {
    let mut direction = Vec2::new(camera_point.x, -camera_point.y);
    if camera_point.z > 0. && direction.x.abs() < camera_point.z * 0.2 {
        direction.y = direction.y.abs() + camera_point.z * 0.3;
    }
    let d = direction.normalize_or(Vec2::Y);
    let extent = size * Vec2::new(0.462, 0.343);
    let offset = d / (d.abs() / extent).max_element();
    let mut p = 0.5 * size + offset;
    let unit = size.min_element() * 0.01;
    if p.x < size.x * 0.02 + (MAP + 3.) * unit {
        p.y = p.y.min(size.y * 0.97 - (MAP + 3.) * unit);
    }
    (p, Rot2::radians(d.to_angle()))
}

#[allow(clippy::type_complexity)]
fn refresh(
    bomber: Res<crate::Bomber>,
    battle: Res<AirBattle>,
    f: Res<Flight>,
    view: Res<Presentation>,
    cameras: Query<&Camera, With<ValleyCamera>>,
    mut widgets: Query<(
        &Dial,
        &mut Node,
        &mut UiTransform,
        Option<&mut Text>,
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
    )>,
) {
    use Dial::*;
    let live = battle.state == AirState::Flying && !f.hidden;
    let modal = battle.state != AirState::Off && battle.state != AirState::Flying;
    let camera = cameras.single().ok();
    let size = camera
        .and_then(|c| c.logical_viewport_size())
        .unwrap_or(Vec2::new(1440., 810.))
        .max(Vec2::ONE);
    let wide = size.x > size.y * 1.64 && size.x >= 1060.;
    let unit = size.min_element() * 0.01;
    let eye = GlobalTransform::from(view.camera);
    let project = |world| {
        camera?
            .world_to_viewport(&eye, world)
            .ok()
            .filter(|p| p.is_finite())
    };
    let atlas = battle.atlas;
    // The stamp circuit still fills the chart at launch. Ease the scale
    // out with distance, so the pilot never sticks to its edge out west.
    let distance = f.air.pos.x.abs().max(f.air.pos.z.abs());
    let span = if atlas.is_some() {
        (distance + 90.).clamp(310., battle.limit() + 90.)
    } else {
        battle.limit()
    };
    let fight = &battle.fight;
    let speed = f.air.speed * 2.4;
    let origin = view.plane.transform_point(Vec3::new(0., -0.29, -0.60));
    let sight = view.plane.transform_point(Vec3::NEG_Z * CONVERGENCE) - origin;
    let lead = if live && !f.hide_lead {
        fight.lead(&view.plane, speed.min(30.))
    } else {
        None
    };
    let aim =
        origin + sight.normalize_or_zero() * lead.map_or(sight.length(), |p| p.distance(origin));
    let lock = lead.is_some_and(|p| {
        (p - origin)
            .normalize_or_zero()
            .dot(sight.normalize_or_zero())
            > 0.996
    });
    let mut tags: [Option<(Vec2, f32)>; PILOTS] = [None; PILOTS];
    let mut arrows: [Option<(Vec2, Rot2)>; PILOTS] = [None; PILOTS];
    if live {
        if let Some(map) = atlas {
            let i = map.target;
            let world = crate::atlas::SITES[i].1;
            if let Some(p) = project(world).filter(|p| {
                p.x > unit * 4.
                    && p.x < size.x - unit * 4.
                    && p.y > size.y * 0.17
                    && p.y < size.y * 0.83
            }) {
                tags[i] = Some((p, world.distance(view.plane.translation)));
            } else {
                let local = view.camera.rotation.inverse() * (world - view.camera.translation);
                arrows[i] = Some(edge(size, local));
            }
        }
        for (i, pilot) in fight.pilots.iter().take(PILOTS).enumerate() {
            if pilot.ally || pilot.hp <= 0. {
                continue;
            }
            let world = pilot.pose.translation;
            let visible = project(world).filter(|p| {
                p.x > 4. * unit
                    && p.x < size.x - 4. * unit
                    && p.y > size.y * 0.17
                    && p.y < size.y * 0.83
                    && !(p.x < (MAP + 6.) * unit && p.y > size.y * 0.97 - MAP * unit)
            });
            if let Some(p) = visible {
                let crowd = tags
                    .iter()
                    .flatten()
                    .any(|(q, _)| (q.x - p.x).abs() < unit * 7.5 && (q.y - p.y).abs() < unit * 2.6);
                // A range tag sits above its contact. If a closer escort
                // passes behind that tag, keep only the red dot on radar.
                let label = p - Vec2::Y * (3.8 * unit);
                let overlaps_escort =
                    fight
                        .pilots
                        .iter()
                        .filter(|a| a.ally && a.hp > 0.)
                        .any(|escort| {
                            let pos = escort.pose.translation;
                            let distance = view.camera.translation.distance(pos);
                            if distance > view.camera.translation.distance(world) {
                                return false;
                            }
                            let span = (290. / distance.max(1.)).clamp(2., 22.);
                            project(pos).is_some_and(|q| {
                                (q.x - label.x).abs() < unit * (span + 3.5)
                                    && (q.y - label.y).abs() < unit * (0.5 * span + 1.45)
                            })
                        });
                if !crowd && !overlaps_escort {
                    tags[i] = Some((p, world.distance(view.plane.translation)));
                }
            } else {
                let local = view.camera.rotation.inverse() * (world - view.camera.translation);
                let (p, rot) = edge(size, local);
                if !arrows
                    .iter()
                    .flatten()
                    .any(|(q, _)| q.distance(p) < 3. * unit)
                {
                    arrows[i] = Some((p, rot));
                }
            }
        }
    }
    let time = fight.elapsed as u32;
    for (&dial, mut node, mut transform, text, bg, border) in &mut widgets {
        let set = |s: String| {
            if let Some(mut text) = text {
                if text.0 != s {
                    text.0 = s;
                }
            }
        };
        match dial {
            Cockpit => display(&mut node, live),
            Cover => display(&mut node, modal),
            Title if modal => set(if battle.state == AirState::Paused {
                "Flight paused"
            } else if battle.state == AirState::Won {
                if atlas.is_some() { "Atlas complete!" } else { "Skies clear!" }
            } else {
                "Flight lost"
            }
            .into()),
            Reason if modal => {
                display(&mut node, !battle.reason.is_empty());
                set(battle.reason.into());
            }
            Summary if modal && atlas.is_some() => set(format!("{} / 8 stamps     {}:{:02}", atlas.unwrap().count(), time / 60, time % 60)),
            Summary if modal => set(format!(
                "{} downed     {} volleys     {}:{:02}",
                fight.kills,
                fight.volleys,
                time / 60,
                time % 60
            )),
            Action if modal => set(if battle.state == AirState::Paused {
                "P / Enter   Resume      R   Restart      Esc   Home"
            } else {
                "Enter / R   Fly again      Esc   Home"
            }
            .into()),
            _ if !live => continue,
            Shield if atlas.is_some() && bomber.gunning && !bomber.ready() => set("Turret burst".into()),
            Shield if atlas.is_some() => set(crate::battlefield::district(f.air.pos).into()),
            Bar if atlas.is_some() => {
                node.width = percent(12.5 * atlas.unwrap().count() as f32);
                if let Some(mut bg) = bg { bg.0 = rgb(GOLD); }
            }
            Shield => set(format!("Shield   {:.0}%", fight.health.clamp(0., 100.))),
            Bar => {
                node.width = percent(fight.health.clamp(0., 100.));
                if let Some(mut bg) = bg {
                    bg.0 = rgb(if fight.health < 30. { RED } else { MINT });
                }
            }
            Stats => set(format!(
                "{:.1} m/s    Alt {:.0} m    Pwr {:.0}%",
                speed,
                f.air.pos.y,
                f.air.throttle * 100.
            )),
            Tally if atlas.is_some() => set(format!("Stamps    {} / 8", atlas.unwrap().count())),
            Tally => set(format!(
                "{} Glaze left    {} downed    {}:{:02}",
                fight.remaining(),
                fight.kills,
                time / 60,
                time % 60
            )),
            Heading => {
                let head = (f.air.heading.to_degrees().round() as i32).rem_euclid(360);
                let compass =
                    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][((head + 22) / 45 % 8) as usize];
                set(format!("{compass}   {head:03}"));
            }
            Bank => transform.rotation = Rot2::radians(-f.air.bank),
            Damage => {
                if let Some(mut edge) = border {
                    *edge = BorderColor::all(
                        rgb(RED).with_alpha((fight.hit_flash / 0.34).clamp(0., 1.)),
                    );
                }
            }
            Help if atlas.is_some() && bomber.selected => set(bomber.hint().into()),
            Help if atlas.is_some() => set(if wide {
                "Fly through the rings in any order    Tab  Next site    M  Aim    C  Look    P  Pause"
            } else { "Tab  Next site    M  Aim    P  Pause" }.into()),
            Help => set(if wide {
                concat!(
                    "W/S  Pitch   A/D  Roll   Q/E  Rudder   Shift/Ctrl  Power   ",
                    "F  Fire   L  Lead   M  Aim   C  Look   Z  Zoom   P  Pause"
                )
            } else if size.x >= size.y * 1.22 {
                "WASD  Fly    Q/E  Rudder    F  Fire    M  Aim    Z  Zoom    P  Pause"
            } else {
                "WASD  Fly     F  Fire     P  Pause"
            }
            .into()),
            Hint => {
                let pos = f.air.pos;
                let dir = view.plane.rotation * Vec3::NEG_Z;
                // At full throttle the heavy airframe needs about 265 m
                // for a quarter turn, plus time for the pilot to react.
                let near_edge = battle.limit() - if f.air.heavy {
                    (speed * 9.5).max(110.)
                } else {
                    (speed * 4.).max(65.)
                };
                let outward = (pos.x.abs() > near_edge && pos.x * dir.x > 0.)
                    || (pos.z.abs() > near_edge && pos.z * dir.z > 0.);
                let hint =
                    if pos.y < crate::battlefield::floor(&f.air, pos) + 8. && dir.y <= 0. {
                        "Pull up   W"
                    } else if pos.y > 89. && dir.y > 0. && !f.air.heavy {
                        "Descend   S"
                    } else if outward {
                        "Turn back   Ctrl to slow"
                    } else if let Some(map) = atlas {
                    display(&mut node,true);
                    set(map.label(pos));
                    continue;
                } else if fight.confirmed > 0. {
                        "Hit!"
                    } else if fight.hit_flash > 0. {
                        "Shield hit"
                    } else if lock {
                        "On target   F to fire"
                    } else if lead.is_some() {
                        "Aim for the gold diamond"
                    } else if fight.elapsed < 8. {
                        "Red contacts are Glaze"
                    } else {
                        ""
                    };
                display(&mut node, !hint.is_empty());
                set(hint.into());
            }
            Player => {
                chart(&mut node, view.plane.translation, span);
                transform.rotation = Rot2::radians(f.air.heading);
            }
            Blip(i) if atlas.is_some() => {
                let map = atlas.unwrap();
                display(&mut node, !map.found(i));
                chart(&mut node, crate::atlas::SITES[i].1, span);
                if let Some(mut bg) = bg {
                    bg.0 = rgb(if map.target == i { GOLD } else { MINT });
                }
            }
            Blip(i) => {
                let pilot = fight.pilots.get(i).filter(|p| p.hp > 0.);
                display(&mut node, pilot.is_some());
                if let Some(p) = pilot {
                    chart(&mut node, p.pose.translation, span);
                    if let Some(mut bg) = bg {
                        bg.0 = rgb(if p.ally { MINT } else { RED });
                    }
                }
            }
            Tag(i) => {
                if let Some(mut bg) = bg {
                    bg.0 = rgb(if atlas.is_some() { 0x335b6a } else { 0x843955 }).with_alpha(0.93);
                }
                display(&mut node, tags[i].is_some());
                if let Some((p, dist)) = tags[i] {
                    place(&mut node, p);
                    set(format!("{dist:.0} m"));
                }
            }
            Arrow(i) => {
                display(&mut node, arrows[i].is_some());
                if let Some((p, rot)) = arrows[i] {
                    place(&mut node, p);
                    transform.rotation = rot;
                }
            }
            Gun | Lead | Aim => {
                let point = match dial {
                    Gun => atlas.is_none().then_some(aim),
                    Lead => lead,
                    _ => f.chase.aim_point(&f.air),
                }
                .and_then(project);
                display(&mut node, point.is_some());
                if let Some(p) = point {
                    place(&mut node, p);
                }
            }
            _ => {}
        }
    }
}
