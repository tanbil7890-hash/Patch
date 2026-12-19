//! Lighting follows the demo clock rather than wall time, including on restart and skip.
use super::{
    flight::Presentation,
    geometry::*,
    landscape::{Sky, VEIL},
    village::MILL,
    ValleyCamera,
};
use bevy::{light::NotShadowCaster, prelude::*};
use shared_core::{config::DEMO_SEED, DemoMoment};

#[derive(Component)]
pub struct KeyLight(pub bool);
#[derive(Component)]
pub struct NightLight;
#[derive(Component)]
pub struct Lantern;
#[derive(Component)]
pub struct CloudBank;
#[derive(Resource, Clone, Copy, PartialEq, Default)]
pub struct Palette {
    twilight: f32,
    dawn: f32,
    alarm: f32,
    aerial: bool,
    chapter: u8,
}

fn ramp(t: f32) -> f32 {
    let p = t.clamp(0., 1.);
    p * p * (3. - 2. * p)
}
fn tint(day: u32, dusk: u32, weight: f32) -> Color {
    let c = pigment(day).lerp(pigment(dusk), weight);
    Color::linear_rgb(c.x, c.y, c.z)
}
fn grade(view: &Presentation, moment: DemoMoment) -> Palette {
    if !view.demo {
        return Palette::default();
    }
    let t = view.shot;
    let twilight = match moment {
        DemoMoment::RhythmEncounter => ramp((t - 26.) / 4.),
        DemoMoment::SourPatchBeat => 1.,
        DemoMoment::MarketCrash => 1. - ramp(t / 9.),
        _ => 0.,
    };
    Palette {
        aerial: false,
        chapter: 0,
        twilight,
        dawn: if moment == DemoMoment::TitleCard {
            0.23 + 0.7 * (1. - ramp(t / 5.))
        } else if moment == DemoMoment::FlightReveal {
            1. - ramp(t / 13.)
        } else {
            0.
        },
        alarm: if moment == DemoMoment::MarketCrash {
            ramp(t / 2.) * (1. - ramp((t - 9.) / 6.))
        } else {
            0.
        },
    }
}
pub fn decorations(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut rng = Dice(DEMO_SEED ^ 0x51a);
    let luminous = materials.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    // Fairy lights strung between the wafer columns on the mill promenade.
    let mut wires = Batch::default();
    let mut lights = Batch::default();
    let mut glass = Batch::default();
    let mut start = MILL + Vec3::new(-9., 0., 3.);
    for (i, end) in [
        MILL + Vec3::new(-4.5, 0., 5.6),
        MILL + Vec3::new(1., 0., 6.6),
        MILL + Vec3::new(6., 0., 4.5),
    ]
    .into_iter()
    .enumerate()
    {
        for p in [start, end] {
            let top = p + Vec3::Y * 3.35;
            wires.rod(p - Vec3::Y * 0.85, top, 0.065, 0x793420);
            wires.candy(top, Vec3::splat(0.15), 0xffc75b);
        }
        let pos = |t: f32| start.lerp(end, t) + Vec3::Y * (3.26 - 2.8 * t * (1. - t));
        for j in 0..13 {
            let p = pos(j as f32 / 13.);
            wires.rod(p, pos((j + 1) as f32 / 13.), 0.017, 0x523229);
            if j % 2 == 1 {
                let hue = [0xffba74, 0xffe2ae, 0xff9f72, 0xfcd4a6][(j / 2 + i) % 4];
                glass.candy(p - Vec3::Y * 0.12, Vec3::new(0.095, 0.145, 0.095), hue);
                lights.sweet(
                    p - Vec3::Y * 0.12,
                    Vec3::new(0.101, 0.153, 0.101),
                    Quat::IDENTITY,
                    pigment(hue) * 3.4,
                    8,
                );
            }
        }
        start = end;
    }
    let dark = materials.add(StandardMaterial {
        perceptual_roughness: 0.64,
        ..default()
    });
    commands.spawn((
        crate::Landscape, Mesh3d(meshes.add(wires.mesh())),
        MeshMaterial3d(dark.clone()),
    ));
    commands.spawn((crate::Landscape, Mesh3d(meshes.add(glass.mesh())), MeshMaterial3d(dark)));
    commands.spawn((
        crate::Landscape, Mesh3d(meshes.add(lights.mesh())),
        MeshMaterial3d(luminous),
        NotShadowCaster,
    ));
    for (offset, color) in [
        (Vec3::new(-2.4, 3.3, 4.1), 0xffba6a),
        (Vec3::new(3.6, 2.4, 2.1), 0xff8045),
        (Vec3::new(-4.7, 6.4, 0.), 0xffb347),
        (Vec3::new(-1.2, 8.5, 4.8), 0xff9658),
    ] {
        commands.spawn((
            NightLight,
            PointLight {
                color: rgb(color),
                intensity: 0.,
                range: 10.,
                radius: 0.36,
                ..default()
            },
            Transform::from_translation(MILL + offset),
        ));
    }
    // Warm pools of spun sugar hovering just above the path.
    let mote = meshes.add(Sphere::new(0.026).mesh().uv(7, 5));
    let glow = materials.add(StandardMaterial {
        emissive: LinearRgba::rgb(4., 1.8, 0.54),
        ..default()
    });
    for _ in 0..24 {
        commands.spawn((
            Lantern,
            crate::Landscape,
            Mesh3d(mote.clone()),
            MeshMaterial3d(glow.clone()),
            NotShadowCaster,
            Transform::from_translation(
                MILL + Vec3::new(
                    rng.range(-9., 5.),
                    rng.range(0.26, 3.3),
                    rng.range(3.1, 12.),
                ),
            ),
        ));
    }
}

pub fn light_cues(
    view: Res<Presentation>,
    moment: Res<DemoMoment>,
    mut previous: Local<Option<Palette>>,
    book: Res<crate::StoryShot>,
    mut global: ResMut<GlobalAmbientLight>,
    mut lights: Query<
        (&KeyLight, &mut DirectionalLight, &mut Transform),
        (Without<CloudBank>, Without<Lantern>),
    >,
    mut lamps: Query<&mut PointLight, With<NightLight>>,
    air: Res<crate::AirBattle>,
    mut camera: Query<
        (&mut DistanceFog, &mut bevy::post_process::bloom::Bloom),
        With<ValleyCamera>,
    >,
    sky: Query<&MeshMaterial3d<StandardMaterial>, With<Sky>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut motion: Query<(&mut Transform, Has<Lantern>), Or<(With<CloudBank>, With<Lantern>)>>,
) {
    let t = view.object_time;
    let mut palette = grade(&view, *moment);
    palette.aerial = air.visible;
    palette.chapter = book.chapter;
    palette.twilight = match book.chapter {
        1 => 0.15,
        2 => 0.53,
        3 => 0.69,
        4 => 0.28,
        5 => 1.,
        _ => palette.twilight,
    };
    let Palette {
        twilight: night,
        dawn,
        alarm,
        aerial,
        chapter,
    } = palette;
    for (mut tr, mote) in &mut motion {
        if mote {
            let phase = t * 0.74 + tr.translation.x * 6.14 + tr.translation.z;
            tr.translation.y = 3.24 + phase.sin() * 1.15;
            tr.scale = Vec3::splat((0.57 + 0.38 * (phase * 1.8).cos()) * (0.76 + 0.46 * night));
        } else {
            tr.translation = view.camera.translation;
            tr.rotation = Quat::from_rotation_y(0.0026 * t);
        }
    }
    if *previous == Some(palette) {
        return;
    }
    let was_story = previous.is_some_and(|prev| prev.chapter != 0);
    *previous = Some(palette);
    // Fog start/end, haze, lantern-side key and the cool fill.
    let mood = match chapter {
        1 => Some((25., 109., 0xbe8f9e, 0xffc999, 0x95bafa)),
        2 => Some((18., 96., 0x746583, 0xf9b776, 0x92baff)),
        3 => Some((18., 90., 0x756783, 0xf2ad94, 0xa7bded)),
        4 => Some((21., 102., 0x8f819d, 0xf6cb9d, 0x98b5ff)),
        5 => Some((21., 111., 0x34325b, 0xe1b0bb, 0x93a2ff)),
        _ => None,
    };

    // Aerial views get a little extra diffuse light on moving silhouettes.
    // The cool light faces the tail. Only the low amber key casts shadows.
    for (key, mut light, mut tr) in &mut lights {
        if let Some((_, _, _, main, fill)) = mood {
            let origin = if key.0 {
                Vec3::new(-15., 19., 16.)
            } else {
                Vec3::new(17., 14., -21.)
            };
            *tr = Transform::from_translation(origin).looking_at(Vec3::ZERO, Vec3::Y);
            light.color = rgb(if key.0 { main } else { fill });
            light.illuminance = if key.0 {
                7300. - 3700. * night
            } else {
                4300. - 1800. * night
            };
            continue;
        }
        if was_story {
            let origin = if key.0 {
                Vec3::new(-26., 13.2, -32.)
            } else {
                Vec3::new(16., 31., 27.)
            };
            *tr = Transform::from_translation(origin).looking_at(Vec3::ZERO, Vec3::Y);
        }
        if key.0 {
            light.color = tint(0xffbc83, 0xabbafa, night);
            light.illuminance = 6950. + 850. * dawn - 4610. * night;
        } else {
            light.color = tint(0xa9c2ff, 0x928fe6, night);
            light.illuminance = 4370. - 1830. * night + if aerial { 580. } else { 0. };
        }
    }
    global.brightness = 515. - 185. * night + if aerial { 58. } else { 0. };
    global.color = tint(0xb3b9ef, 0x858fda, night);
    for mut point in &mut lamps {
        point.intensity = 6700. + 18300. * night;
    }

    // The fog is the same colour as the dome at zero elevation. Keep the
    // long-range falloff selected by battlefield::show for the outer map.
    let shift = Vec3::ONE.lerp(Vec3::new(0.22, 0.24, 0.56), night)
        * Vec3::ONE.lerp(Vec3::new(1.16, 1.03, 0.99), dawn)
        * Vec3::ONE.lerp(Vec3::new(1.18, 0.82, 0.93), alarm);
    for (mut fog, mut bloom) in &mut camera {
        let c = pigment(VEIL) * shift;
        // The far hills extend past the fog range on both maps. Retain a
        // little of their own colour and shading beyond the last cascade.
        fog.color = Color::linear_rgba(c.x, c.y, c.z, 0.81);
        if let Some((start, end, haze, _, _)) = mood {
            fog.color = rgb(haze).with_alpha(0.88);
            fog.falloff = FogFalloff::Linear { start, end };
        } else if was_story {
            fog.falloff = FogFalloff::Linear {
                start: 24.,
                end: 142.,
            };
        }
        bloom.intensity = 0.075 + 0.035 * night + 0.008 * dawn;
    }
    for handle in &sky {
        if let Some(mut mat) = materials.get_mut(&handle.0) {
            mat.base_color = Color::linear_rgb(shift.x, shift.y, shift.z);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_can_seek_without_sticky_lighting() {
        let mut view = Presentation {
            demo: true,
            shot: 7.,
            ..default()
        };
        assert_eq!(grade(&view, DemoMoment::SourPatchBeat).twilight, 1.);
        assert_eq!(grade(&view, DemoMoment::TitleCard).twilight, 0.);
        view.demo = false;
        assert_eq!(grade(&view, DemoMoment::SourPatchBeat).twilight, 0.);
    }
}
