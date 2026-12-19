//! Lighting follows the demo clock rather than wall time, including on restart and skip.
use super::{flight::Presentation, geometry::*, landscape::Sky, village::MILL, ValleyCamera};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use shared_core::{config::DEMO_SEED, DemoMoment};
use std::f32::consts::TAU;

#[derive(Component)]
pub struct KeyLight(pub bool);
#[derive(Component)]
pub struct NightLight;
#[derive(Component)]
pub struct AfterDark;
#[derive(Component)]
pub struct Lantern;
#[derive(Component)]
pub struct CloudBank;
#[derive(Resource, Clone, Copy, PartialEq, Default)]
pub struct Palette {
    twilight: f32,
    dawn: f32,
    alarm: f32,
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
    let mut sprinkles = Batch::default();
    for _ in 0..970 {
        let a = rng.unit() * TAU;
        let y = rng.range(0.074, 0.94);
        let r = (1. - y * y).sqrt();
        let center = Vec3::new(a.cos() * r, y, a.sin() * r) * 195.;
        let size = rng.range(0.062, 0.40);
        let color = pigment(rng.pick(&[0xffc864, 0xe2feff, 0xffcded])) * 3.4;
        sprinkles.sweet(center, Vec3::splat(size), Quat::IDENTITY, color, 6);
        if size > 0.35 {
            sprinkles.sweet(
                center,
                Vec3::new(0.092, 1.18, 0.092),
                Quat::IDENTITY,
                color,
                6,
            );
        }
    }
    let luminous = materials.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Name::new("Sugar stars"),
        Mesh3d(meshes.add(sprinkles.mesh())),
        MeshMaterial3d(luminous.clone()),
        AfterDark,
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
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
                let hue = [0xffba51, 0x51ffee, 0xff5d6f, 0xffedb0][(j / 2 + i) % 4];
                glass.candy(p - Vec3::Y * 0.12, Vec3::new(0.095, 0.145, 0.095), hue);
                lights.sweet(
                    p - Vec3::Y * 0.12,
                    Vec3::new(0.101, 0.153, 0.101),
                    Quat::IDENTITY,
                    pigment(hue) * 6.,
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
        Mesh3d(meshes.add(wires.mesh())),
        MeshMaterial3d(dark.clone()),
    ));
    commands.spawn((Mesh3d(meshes.add(glass.mesh())), MeshMaterial3d(dark)));
    commands.spawn((
        Mesh3d(meshes.add(lights.mesh())),
        MeshMaterial3d(luminous),
        AfterDark,
        Visibility::Hidden,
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
    let mote = meshes.add(Sphere::new(0.04).mesh().uv(7, 5));
    let glow = materials.add(StandardMaterial {
        emissive: LinearRgba::rgb(6., 2., 0.21),
        ..default()
    });
    for _ in 0..52 {
        commands.spawn((
            Lantern,
            Mesh3d(mote.clone()),
            MeshMaterial3d(glow.clone()),
            AfterDark,
            NotShadowCaster,
            Visibility::Hidden,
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
    mut global: ResMut<GlobalAmbientLight>,
    mut lights: Query<(&KeyLight, &mut DirectionalLight)>,
    mut lamps: Query<&mut PointLight, With<NightLight>>,
    mut star: Query<&mut Visibility, With<AfterDark>>,
    mut camera: Query<
        (&mut DistanceFog, &mut bevy::post_process::bloom::Bloom),
        With<ValleyCamera>,
    >,
    sky: Query<&MeshMaterial3d<StandardMaterial>, With<Sky>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut motion: Query<(&mut Transform, Has<Lantern>), Or<(With<CloudBank>, With<Lantern>)>>,
) {
    let t = view.object_time;
    let palette = grade(&view, *moment);
    let Palette {
        twilight: night,
        dawn,
        alarm,
    } = palette;
    for (mut tr, mote) in &mut motion {
        if mote {
            if night > 0.15 {
                let phase = t * 1.47 + tr.translation.x * 6.14 + tr.translation.z;
                tr.translation.y = 3.12 + phase.sin() * 1.76;
                tr.scale = Vec3::splat(0.66 + 0.43 * (phase * 1.8).cos());
            }
        } else {
            tr.rotation = Quat::from_rotation_y(0.006 * t);
        }
    }
    if *previous == Some(palette) {
        return;
    }
    *previous = Some(palette);
    for (key, mut light) in &mut lights {
        if key.0 {
            light.color = if dawn > 0. {
                tint(0xffedd7, 0xffb364, dawn)
            } else {
                tint(0xffedd7, 0x94aeff, night)
            };
            light.illuminance = 11_800. - night * 10_580. - dawn * 2_400.;
        } else {
            light.color = tint(0xb7dfff, 0x7772fc, night);
            light.illuminance = 3600. - night * 2170.;
        }
    }
    global.brightness = 468. - night * 231.;
    global.color = tint(0xfff2f4, 0x8291ff, night);
    for mut point in &mut lamps {
        point.intensity = night * 34500.;
    }
    for mut v in &mut star {
        *v = if night > 0.26 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (mut fog, mut bloom) in &mut camera {
        let day = pigment(0xc4dcf6).lerp(pigment(0xffbc84), dawn);
        let c = day
            .lerp(pigment(0x4d488b), night)
            .lerp(pigment(0xe98d97), alarm * 0.6);
        fog.color = Color::linear_rgb(c.x, c.y, c.z);
        bloom.intensity = 0.045 + 0.14 * night + 0.035 * dawn;
    }
    for handle in &sky {
        if let Some(mut mat) = materials.get_mut(&handle.0) {
            let c = Vec3::ONE.lerp(Vec3::new(0.069, 0.045, 0.23), night)
                * Vec3::ONE.lerp(Vec3::new(2.1, 0.85, 0.62), dawn)
                * Vec3::ONE.lerp(Vec3::new(1.38, 0.51, 0.74), alarm);
            mat.base_color = Color::linear_rgb(c.x, c.y, c.z);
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
