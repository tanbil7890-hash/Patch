//! The menu and the bookends of the demo share one tracking shot. The plane
//! flies in from above the windmill, then banks away on the last title beat.
use crate::{flight::*, geometry::*, hud::Panel};
use bevy::{light::NotShadowCaster, prelude::*};
use shared_core::DemoMoment;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub fn shot(view: &mut Presentation, moment: DemoMoment) {
    let t = view.shot;
    let arrival = 1. - ease(t / if view.demo { 2.75 } else { 1.45 });
    let exit = if view.demo && moment == DemoMoment::TitleCard {
        ease((t - 6.65) / 1.35)
    } else {
        0.
    };
    let eye = Vec3::new(
        7.4 + 0.88 * (0.19 * t).sin() - 4.4 * arrival,
        9.25 + 0.35 * (0.42 * t).sin() + 3.45 * arrival,
        22.4 + 1.35 * (0.16 * t).cos() + 6.8 * arrival,
    );
    view.camera = Transform::from_translation(eye).looking_at(Vec3::new(-5.2, 5.75, 0.), Vec3::Y);
    let offset = Vec3::new(
        1.42 + 5.6 * arrival - 5.15 * exit,
        0.14 + 0.085 * (0.68 * t).sin() + 2.68 * arrival - 0.4 * exit,
        -5.37 - 9.1 * arrival + 3.1 * exit,
    );
    view.plane = Transform::from_translation(view.camera.transform_point(offset)).with_rotation(
        view.camera.rotation
            * Quat::from_euler(
                EulerRot::YXZ,
                2.16 + 0.07 * (0.48 * t).sin() - 0.42 * arrival - 0.28 * exit,
                -0.04 - 0.16 * arrival + 0.07 * exit,
                -0.15 + 0.062 * (0.51 * t).sin() + 0.65 * arrival - 0.64 * exit,
            ),
    );
}

#[derive(Component)]
pub struct Glint {
    at: Vec3,
    phase: f32,
    size: f32,
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut sugar = Batch::default();
    for (w, h) in [(0.12, 1.), (0.7, 0.12), (0.26, 0.28)] {
        sugar.sweet(
            Vec3::ZERO,
            Vec3::new(w, h, 0.07),
            Quat::IDENTITY,
            Vec3::ONE,
            8,
        );
    }
    let mesh = meshes.add(sugar.mesh());
    let glaze = materials.add(StandardMaterial {
        unlit: true,
        base_color: Color::linear_rgb(2.55, 1.91, 1.55),
        fog_enabled: false,
        ..default()
    });
    let mut rng = Dice(0x77661);
    for _ in 0..16 {
        let at = Vec3::new(rng.range(-3.5, 3.6), rng.range(-2., 2.05), -4.7);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(glaze.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            Glint {
                at,
                phase: rng.range(0., 6.28),
                size: rng.range(0.019, 0.049),
            },
        ));
    }
}

pub fn animate(
    view: Res<Presentation>,
    f: Res<Flight>,
    moment: Res<DemoMoment>,
    mut panels: Query<(&Panel, &mut UiTransform)>,
    mut stars: Query<(&Glint, &mut Transform, &mut Visibility)>,
) {
    let show = if view.demo {
        matches!(*moment, DemoMoment::TitleCard | DemoMoment::EndCard)
    } else {
        f.page == Page::Title
    };
    let t = view.shot;
    if show {
        let delay = if view.demo { 0.48 } else { 0.05 };
        let u = ((t - delay) / 0.78).clamp(0., 1.);
        let settle = ease(u);
        for (panel, mut transform) in &mut panels {
            match panel {
                Panel::Brand => {
                    transform.scale = Vec2::splat(0.96 + 0.04 * settle);
                    transform.rotation = Rot2::degrees(-0.65 + (t * 0.45).sin() * 0.19);
                    transform.translation = Val2::new(
                        vmin(0.),
                        vmin(-3.5 * (1. - settle) + (0.51 * t).sin() * 0.19),
                    );
                }
                Panel::Menu => {
                    transform.translation =
                        Val2::new(vmin(0.), vmin(4.5 * (1. - ease((t - 0.14) / 0.75))));
                }
                _ => {}
            }
        }
    }
    for (g, mut tr, mut vis) in &mut stars {
        let cycle = (0.41 * t + g.phase).sin().max(0.).powi(22);
        if show && cycle > 0.07 {
            *vis = Visibility::Inherited;
            let p = g.at + Vec3::Y * (t * 0.42 + g.phase).sin() * 0.16;
            *tr = Transform::from_translation(view.camera.transform_point(p))
                .with_rotation(
                    view.camera.rotation * Quat::from_rotation_z(0.25 * (t + g.phase).sin()),
                )
                .with_scale(Vec3::splat(cycle * g.size));
        } else if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}
