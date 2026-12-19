//! Performance-friendly pools for the scripted set pieces. No per-frame entity churn.
use crate::{flight::*, geometry::*, sprinkles, village::*};
use bevy::{light::NotShadowCaster, prelude::*};
use shared_core::{config::DEMO_SEED, DemoMoment, GingerbreadDestroyedEvent, SongPosition};
use std::f32::consts::TAU;

#[derive(Component)]
pub enum Fx {
    Saucer(usize),
    GlazeRay,
    Beam(i32),
    Bolt(usize, bool),
    Burst(usize),
    Debris(Vec3, f32, bool),
    Dash(usize),
}
#[derive(Resource, Default)]
pub struct Blast {
    point: Vec3,
    start: Option<f32>,
}

pub fn prepare(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    commands.init_resource::<Blast>();
    for i in 0..sprinkles::SAUCERS {
        commands.spawn((
            Fx::Saucer(i),
            model(&server, "glaze"),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    let sphere = meshes.add(Sphere::new(1.).mesh().uv(10, 6));
    let bead = meshes.add(Cuboid::new(1., 1., 1.));
    let laser = meshes.add(Cylinder::new(1., 1.).mesh().resolution(10));
    let mut mat = |hex: u32, glow: f32| {
        let c = pigment(hex) * glow;
        mats.add(StandardMaterial {
            base_color: rgb(hex),
            emissive: LinearRgba::rgb(c.x, c.y, c.z),
            perceptual_roughness: 0.45,
            ..default()
        })
    };
    let mint = mat(0x48ffea, 3.2);
    let berry = mat(0xff1767, 3.2);
    let icing = mat(0xfff0c9, 0.24);
    let cookie = mat(0xbd5724, 0.);
    let dots = [
        mat(0xff4777, 0.12),
        mat(0xfbc643, 0.44),
        mat(0x2dddd1, 0.28),
        icing.clone(),
        cookie,
    ];
    let mut spawn = |tag, mesh: Handle<Mesh>, material: Handle<StandardMaterial>| {
        commands.spawn((
            tag,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    };
    spawn(Fx::GlazeRay, laser.clone(), berry);
    for side in [-1, 1] {
        spawn(Fx::Beam(side), laser.clone(), mint.clone());
    }
    let core = mat(0xfff6ba, 4.);
    for i in 0..sprinkles::BOLTS {
        spawn(Fx::Bolt(i, false), laser.clone(), mint.clone());
        spawn(Fx::Bolt(i, true), sphere.clone(), core.clone());
    }
    let mut rng = Dice(DEMO_SEED ^ 0x1177);
    for i in 0..112 {
        let angle = rng.unit() * TAU;
        let radius = rng.range(1.4, 6.8);
        let v = Vec3::new(
            angle.cos() * radius,
            rng.range(1., 7.9),
            angle.sin() * radius,
        );
        let dust = i < 26;
        spawn(
            Fx::Debris(v, rng.range(0.5, 1.42), dust),
            if dust { sphere.clone() } else { bead.clone() },
            if dust {
                icing.clone()
            } else {
                dots[i % dots.len()].clone()
            },
        );
    }
    for i in 0..38 {
        spawn(Fx::Burst(i), sphere.clone(), dots[i % 4].clone());
    }
    for i in 0..28 {
        spawn(
            Fx::Dash(i),
            sphere.clone(),
            if i % 3 == 0 {
                dots[1].clone()
            } else {
                icing.clone()
            },
        );
    }
}

fn shard(index: usize, elapsed: f32) -> Transform {
    // Each part shares the building origin. Rotate about its own center of mass.
    let (pivot, axis, angle, travel, h) = match index {
        0 => (
            Vec3::new(-1.29, 3.82, 0.),
            Vec3::Z,
            0.92,
            Vec3::new(-2.25, 0., 1.23),
            0.78,
        ),
        1 => (
            Vec3::new(1.18, 3.8, 0.),
            Vec3::Z,
            -0.86,
            Vec3::new(2.58, 0., -0.8),
            0.62,
        ),
        2 => (
            Vec3::new(0., 2.57, 1.88),
            Vec3::X,
            1.4,
            Vec3::new(0.13, 0., 1.5),
            0.45,
        ),
        3 => (
            Vec3::new(0., 2.57, -1.74),
            Vec3::X,
            -1.49,
            Vec3::new(-0.09, 0., -1.94),
            0.36,
        ),
        _ => (Vec3::new(0., 1.38, 0.), Vec3::Y, 0.09, Vec3::ZERO, 0.37),
    };
    let t = (elapsed - index as f32 * 0.065).max(0.);
    let progress = (t / (1.51 + 0.07 * index as f32)).min(1.);
    let collapse = progress * progress;
    let wobble = ((t - 1.4) * 12.).sin().abs() * ((t - 1.4).max(0.) * -4.).exp() * progress;
    let q = Quat::from_axis_angle(axis, angle * (progress * (2. - progress)) + 0.05 * wobble);
    let yaw = Quat::from_rotation_y(HOUSE_YAW);
    let shift = travel * progress + Vec3::Y * ((h - pivot.y) * collapse + 0.44 * wobble);
    let scale = if index == 4 {
        Vec3::new(1., 1. - 0.76 * collapse, 1.)
    } else {
        Vec3::ONE
    };
    Transform::from_translation(HOUSE + yaw * (pivot + shift - q * (pivot * scale)))
        .with_rotation(yaw * q)
        .with_scale(scale)
}
fn ray(a: Vec3, b: Vec3, r: f32) -> Transform {
    let delta = b - a;
    Transform::from_translation((a + b) * 0.5)
        .with_rotation(Quat::from_rotation_arc(
            Vec3::Y,
            delta.normalize_or(Vec3::NEG_Z),
        ))
        .with_scale(Vec3::new(r, delta.length().max(0.001), r))
}
fn saucer(i: usize, t: f32) -> Vec3 {
    let k = i as f32 - 1.;
    Vec3::new(
        k * 5.25 + 1.34 * (1.63 * t + k).sin(),
        8.5 + 1.58 * (1.8 * t + k * 2.7).sin(),
        -2.6 + 2.7 * (0.94 * t + 2.9 * k).sin(),
    )
}

fn saucer_blocks_plane(plane: Vec3, eye: Vec3, pos: Vec3) -> bool {
    let boom = eye - plane;
    let offset = pos - plane;
    let t = offset.dot(boom) / boom.length_squared().max(1e-6);
    if t < 0. {
        return false;
    }
    // Protect the full wingspan at the plane, tapering to the saucer radius at the eye.
    let t = t.min(1.);
    let clearance = 1.7 + 1.8 * (1. - t);
    (offset - boom * t).length_squared() < clearance * clearance
}

pub fn animate(
    bomber: Res<crate::Bomber>,
    patrol: Res<crate::AirBattle>,
    view: Res<Presentation>,
    f: Res<Flight>,
    campaign: Res<crate::CampaignView>,
    moment: Res<DemoMoment>,
    song: Res<SongPosition>,
    mut broken: MessageReader<GingerbreadDestroyedEvent>,
    mut blast: ResMut<Blast>,
    mut objects: Query<(&Fx, &mut Transform, &mut Visibility), Without<Fragment>>,
    mut pieces: Query<(&Fragment, &mut Transform), Without<Fx>>,
) {
    let t = view.shot;
    let is = |m| view.demo && *moment == m;
    let staged = !view.demo && campaign.locked();
    let battle = staged && campaign.battle;
    let finale = staged && campaign.finale && !campaign.battle && !campaign.market;
    let falling = is(DemoMoment::GingerbreadCollapse);
    let flying = !patrol.active() && !view.demo && matches!(f.page, Page::Flying | Page::Paused);
    let running = flying || patrol.visible || (staged && view.plane_visible);
    let collapse = if falling { t - 3.25 } else { -1. };
    for (frag, mut tr) in &mut pieces {
        *tr = shard(frag.0, collapse);
    }
    for event in broken.read() {
        blast.point = event.position;
        blast.start = Some(f.seconds);
    }
    let (age, center) = if falling {
        (collapse, HOUSE + Vec3::Y * 2.28)
    } else {
        (blast.start.map_or(-1., |s| f.seconds - s), blast.point)
    };
    let beat = if song.playing {
        song.beat as f32
    } else {
        t * 2.
    };
    let phase = beat.rem_euclid(1.);
    let target = saucer((beat.floor().max(0.) as usize) % 3, t);
    let beat_secs = if song.playing {
        60. / (song.bpm as f32).max(1.)
    } else {
        0.5
    };
    let launch_time = t - phase * beat_secs;
    let demo_hit = saucer(
        (beat.floor().max(0.) as usize) % 3,
        launch_time + 0.58 * beat_secs,
    );
    let invader = HOUSE + Vec3::new(-3.6, 8.1 + 0.58 * t.sin(), -0.9);
    for (kind, mut tr, mut vis) in &mut objects {
        let mut show = true;
        match *kind {
            Fx::Saucer(i) => {
                let pos = if flying {
                    let pos = sprinkles::saucer(i, f.course_time);
                    show = !f.volley.popped[i]
                        && f.air.pos.distance_squared(pos) < 55. * 55.
                        && !saucer_blocks_plane(f.air.pos, view.camera.translation, pos);
                    pos
                } else if battle && i < 3 {
                    saucer(i, t)
                } else if falling && i == 0 {
                    invader
                } else if !patrol.visible && is(DemoMoment::FlightReveal) && i < 3 {
                    Vec3::new(
                        -15. + 8. * i as f32,
                        14. + (t + i as f32).cos(),
                        -46. + t * 1.15,
                    )
                } else {
                    show = false;
                    Vec3::ZERO
                };
                *tr = Transform::from_translation(pos).with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    0.21 * (t + i as f32).sin(),
                    -0.12,
                    0.18 * (t * 1.45 + i as f32).sin(),
                ));
            }
            Fx::GlazeRay => {
                if falling && (2.74..3.45).contains(&t) {
                    let a = invader - Vec3::Y * 1.3125;
                    let b = HOUSE + Vec3::Y * 4.5;
                    let q = (t - 2.74) / 0.51;
                    *tr = ray(a.lerp(b, (q - 0.4).max(0.)), a.lerp(b, q.min(1.)), 0.093);
                } else if battle && (0.56..0.79).contains(&phase) {
                    let a = target - Vec3::Y * 1.3125;
                    let b = view.plane.translation + Vec3::new(1.6, -0.4, 0.);
                    let q = (phase - 0.56) / 0.20;
                    *tr = ray(a.lerp(b, (q - 0.36).max(0.)), a.lerp(b, q.min(1.)), 0.063);
                } else {
                    show = false;
                }
            }
            Fx::Beam(side) => {
                show = battle && phase < 0.58;
                if show {
                    let a = crate::campaign::battle_plane(launch_time).transform_point(Vec3::new(
                        side as f32 * 0.94,
                        -0.29,
                        -0.60,
                    ));
                    let q = phase / 0.58;
                    *tr = ray(
                        a.lerp(demo_hit, (q - 0.32).max(0.)),
                        a.lerp(demo_hit, q),
                        0.065,
                    );
                }
            }
            Fx::Bolt(i, head) => {
                let bolt = f.volley.bolts[i];
                show = flying && bolt.life > 0.;
                if show {
                    *tr = if head {
                        Transform::from_translation(bolt.position).with_scale(Vec3::splat(0.105))
                    } else {
                        let tail = bolt.position
                            - bolt.velocity * (sprinkles::LIFE - bolt.life).min(0.076);
                        ray(tail, bolt.position, 0.063)
                    };
                }
            }
            Fx::Burst(i) => {
                let pop = flying && f.volley.burst_left > 0.;
                let ring = !pop && f.feedback > 0. && f.clean && flying;
                show = (battle && phase >= 0.58) || ring || pop || finale;
                if show {
                    let a = i as f32 * 2.4;
                    let (q, pos) = if finale {
                        // Two staggered showers of sprinkles behind the winning aircraft.
                        let wave = t * 0.64 + 0.5 * (i % 2) as f32;
                        let x = if i % 2 == 0 { -0.8 } else { 5.6 };
                        let y = 1.1 + 0.4 * campaign.cleared.min(3) as f32;
                        (
                            wave.fract(),
                            view.camera.transform_point(Vec3::new(x, y, -11.)),
                        )
                    } else if pop {
                        (1. - f.volley.burst_left / 0.64, f.volley.burst)
                    } else if ring {
                        (
                            1. - f.feedback / 0.88,
                            crate::campaign::ring(f.chapter, f.passed.saturating_sub(1)),
                        )
                    } else {
                        ((phase - 0.58) / 0.42, demo_hit)
                    };
                    let p = pos
                        + Vec3::new(a.cos(), a.sin(), (a * 1.7).sin() * 0.45)
                            * ((if ring { 2.5 } else { 0.86 }) + q * 1.85)
                        - Vec3::Y * q * q * 0.78;
                    *tr = Transform::from_translation(p)
                        .with_rotation(Quat::from_rotation_z(a + q * 4.))
                        .with_scale(Vec3::new(0.075, 0.20, 0.075) * (1. - q).max(0.01));
                }
            }
            Fx::Debris(v, k, dust) => {
                show = age >= 0. && age < 4.9;
                if show {
                    let a = age * 0.83;
                    let p = if dust {
                        center + v * 0.51 * (1. - (-2.5 * a).exp()) + Vec3::Y * (a * 0.91 - 1.)
                    } else {
                        let mut p = center + v * a - Vec3::Y * (5.45 * a * a);
                        let floor = super::landscape::ground(p.x, p.z) + k * 0.058;
                        if p.y < floor {
                            let b = (floor - p.y) / 11.;
                            p.y = floor + 0.33 * (b * 11.).sin().abs() * (-4. * b).exp();
                            p.x = center.x + v.x * (a - b * 0.42).clamp(0., 1.7);
                        }
                        p
                    };
                    let size = if dust {
                        Vec3::splat(0.46 * k * (1. - (-6. * a).exp()) * (1. - a / 4.1).max(0.001))
                    } else {
                        Vec3::new(0.29, 0.16, 0.17) * k * (4.9 - age).min(1.)
                    };
                    *tr = Transform::from_translation(p)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, k * a * 4., k, 2.2 * a))
                        .with_scale(size.max(Vec3::splat(0.003)));
                }
            }
            Fx::Dash(i) => {
                show = running && !bomber.selected;
                if show {
                    let lane = if i % 2 == 0 { -1. } else { 1. };
                    let q = (view.object_time * 1.9 + (i / 2) as f32 / 14.).fract();
                    let p = view.plane.transform_point(Vec3::new(
                        lane * (1.65 + q * 0.33),
                        0.18 + 0.07 * (i as f32 * 4.).sin(),
                        0.18 + q * 3.7,
                    ));
                    *tr = Transform::from_translation(p)
                        .with_rotation(view.plane.rotation)
                        .with_scale(
                            Vec3::new(0.035, 0.035, 0.135 + f.air.throttle * 0.13)
                                * (1. - q).max(0.04),
                        );
                }
            }
        }
        let v = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != v {
            *vis = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_missed_saucer_crosses_the_banked_replay_sightline() {
        // Courier Flight at 5.30 s, including 1.60 s on the title screen.
        let plane = Vec3::new(-2.88, 7.52, 43.53);
        let eye = Vec3::new(-3.56, 9.79, 53.43);
        let pos = sprinkles::saucer(0, 3.70);
        assert!(saucer_blocks_plane(plane, eye, pos));
    }

    #[test]
    fn saucer_clearance_tapers_and_follows_the_camera() {
        let plane = Vec3::ZERO;
        let eye = Vec3::Z * 10.;
        let blocked = |pos| saucer_blocks_plane(plane, eye, pos);
        assert!(!blocked(Vec3::NEG_Z * 2.));
        assert!(!blocked(Vec3::new(4., 0., 5.)));
        assert!(blocked(Vec3::new(2.5, 0., 2.)));
        assert!(!blocked(Vec3::new(2.5, 0., 9.)));
        assert!(blocked(eye));
        assert!(!blocked(eye + Vec3::Z * 3.));
        let side = Vec3::X * 5.;
        assert!(!blocked(side));
        assert!(saucer_blocks_plane(plane, Vec3::X * 10., side));
    }

    #[test]
    fn five_shards_reset_without_drift() {
        for i in 0..5 {
            let reset = shard(i, -1.);
            assert!(reset.translation.distance(HOUSE) < 0.0001);
            assert!(shard(i, 8.).translation.is_finite());
            assert_eq!(reset, shard(i, 0.));
        }
    }
}
