//! A parcel of spun sugar unfolds into a crown, skipping caramel ridges,
//! and a few curls of candyfloss. Only transforms change after startup.
use crate::{
    bomber::{surface, Bomber},
    flight::Presentation,
    geometry::{pigment, Batch, Dice},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const LEMON: u32 = 0xffdf85;
const CREAM: u32 = 0xfff0cf;
const HONEY: u32 = 0xf39a42;
const BERRY: u32 = 0xd64566;
const MINT: u32 = 0x70dacf;
const TOAST: u32 = 0xa74b22;
const SEGMENTS: usize = 160;
const SWEEP: f32 = 3.6;

fn ease(x: f32) -> f32 {
    let q = x.clamp(0., 1.);
    q * q * (3. - 2. * q)
}

fn radial(angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(c, 0., s)
}

#[derive(Component, Clone, Copy)]
pub(super) enum Piece {
    Bonbon,
    SugarDust,
    Crown,
    Crest(usize),
    Confetti {
        direction: Vec3,
        start: f32,
        duration: f32,
        loft: f32,
        distance: f32,
        tumble: f32,
        size: f32,
    },
    Cloud {
        direction: Vec3,
        start: f32,
        duration: f32,
        size: f32,
    },
}

// The paper stripes follow the twist of the wrapper. Use separate patches
// so each printed stripe has a sharp edge even in close-up.
fn wrapped() -> Mesh {
    let mut b = Batch::default();
    for i in 0..8 {
        let tint = if i % 2 == 0 { BERRY } else { 0xfb9e35 };
        for (from, to, col) in [(0., 0.65, tint), (0.65, 0.87, CREAM), (0.87, 1., LEMON)] {
            let color = pigment(col);
            b.patch(5, 18, |u, v| {
                let phi = (v - 0.5) * PI * 0.944;
                let (x, r) = phi.sin_cos();
                let angle = (i as f32 + from + u * (to - from)) * TAU / 8. + phi * 0.89;
                let (s, c) = angle.sin_cos();
                let normal = Vec3::new(x * 0.8, r * s, r * c).normalize();
                let gloss = (normal.dot(Vec3::new(-0.4, 0.64, 0.656)).max(0.)).powi(24);
                (
                    Vec3::new(0.916 * x, 0.716 * r * s, 0.716 * r * c),
                    normal,
                    color * (0.92 + 0.12 * r) + Vec3::splat(0.15 * gloss),
                )
            });
        }
    }
    for side in [-1., 1.] {
        // Crimped foil fans and warm gold ties.
        b.patch(64, 10, |u, v| {
            let a = u * TAU;
            let (s, c) = (side * (a + 1.55 * v)).sin_cos();
            let fold = (8. * a).cos();
            let r = (0.16 + 0.35 * v.powf(1.55)) * (1. + 0.16 * fold);
            let pos = Vec3::new(side * (0.855 + v * (0.77 + 0.04 * fold)), s * r, c * r);
            let normal = Vec3::new(-0.5 * side, s, c).normalize();
            let tint = if v > 0.91 {
                pigment(CREAM)
            } else {
                pigment(0xc0484b).lerp(pigment(LEMON), 0.5 + 0.5 * fold)
            };
            (pos, normal, tint)
        });
        for (x, r, color) in [
            (0.884, 0.238, TOAST),
            (0.935, 0.224, LEMON),
            (0.998, 0.217, HONEY),
        ] {
            b.sweet(
                Vec3::X * (side * x),
                Vec3::new(0.063, r, r),
                Quat::IDENTITY,
                pigment(color),
                12,
            );
        }
    }
    // A narrow belt of bright sugar pearls around the seam.
    for j in 0..18 {
        let (s, c) = (TAU * j as f32 / 18.).sin_cos();
        b.candy(
            Vec3::new(0., s * 0.716, c * 0.716),
            Vec3::splat(0.052),
            LEMON,
        );
    }
    b.mesh()
}

fn dust() -> Mesh {
    let mut b = Batch::default();
    for i in 0..16 {
        let q = i as f32 / 16.;
        let offset = radial(i as f32 * 2.4) * (0.29 + q * 0.55);
        let p = offset + Vec3::Y * (0.83 + q * 3.14);
        b.sweet(
            p,
            Vec3::new(0.053, 0.17, 0.053) * (1. - 0.8 * q),
            Quat::IDENTITY,
            pigment(if i % 3 == 0 { LEMON } else { CREAM }) * 1.42,
            6,
        );
    }
    b.mesh()
}

fn crown() -> Mesh {
    let mut b = Batch::default();
    let rim = |a: f32| {
        let peak = (0.5 + 0.5 * (a * 11.).cos()).powi(2);
        0.36 + 0.13 * (3. * a).sin() + peak * (0.46 + 0.14 * (7. * a).cos())
    };
    b.patch(176, 14, |u, v| {
        let angle = -TAU * u;
        let dir = radial(angle);
        let h = rim(angle);
        let lift = v * v;
        let r = 0.23 + 0.88 * v - 0.24 * lift + 0.1 * h * lift;
        let normal = (Vec3::Y * (0.88 - 0.48 * v) - dir * (2. * v * h)).normalize();
        let color = pigment(TOAST)
            .lerp(pigment(HONEY), v)
            .lerp(pigment(LEMON), ease(3.1 * (v - 0.57)))
            .lerp(pigment(CREAM) * 1.5, ease(15. * (v - 0.93)));
        (dir * r + Vec3::Y * (h * lift), normal, color)
    });
    for i in 0..11 {
        let angle = i as f32 * TAU / 11.;
        let h = rim(angle);
        let dir = radial(angle);
        let tip = dir * (0.87 + 0.1 * h) + Vec3::Y * h;
        b.candy(tip, Vec3::splat(0.065), LEMON);
        b.sweet(
            tip + dir * 0.09 + Vec3::Y * (0.14 + 0.08 * h),
            Vec3::new(0.036, 0.065, 0.036),
            Quat::IDENTITY,
            pigment(CREAM) * 1.5,
            8,
        );
    }
    b.mesh()
}

// A segment runs along local +X with the wake trailing along +Z.
// Its ends overlap the next segment slightly to hide turns on rough ground.
fn crest(variant: usize) -> Mesh {
    let mut b = Batch::default();
    let phase = variant as f32 * 1.91;
    b.patch(4, 10, |u, v| {
        let (s, c) = (v * TAU).sin_cos();
        let h = (0.83 + 0.17 * (u * TAU + phase).sin()) * (0.4 + c * 0.67);
        let tail = if s > 0. { 1.12 } else { 0.55 };
        let p = Vec3::new((u - 0.5) * 1.06, h - 0.16 * s, s * tail);
        let color = pigment(TOAST)
            .lerp(pigment(HONEY), ease(c + 0.58))
            .lerp(pigment(LEMON), ease((c - 0.38) * 2.))
            .lerp(pigment(CREAM) * 1.65, ease((c - 0.77) * 4.));
        (p, Vec3::new(0., c, s), color)
    });
    b.sweet(
        Vec3::new(0., 0.13, 1.39),
        Vec3::new(0.54, 0.20, 0.32),
        Quat::IDENTITY,
        pigment(LEMON) * 1.18,
        8,
    );
    if variant != 0 {
        for i in 0..3 {
            let x = -0.34 + 0.24 * i as f32;
            let y = 1.17 + 0.28 * (phase + x * 5.).cos();
            b.sweet(
                Vec3::new(x, y, 0.15),
                Vec3::new(0.105, 0.18, 0.115),
                Quat::IDENTITY,
                pigment(CREAM) * 1.42,
                6,
            );
        }
    }
    b.mesh()
}

// A handful tumbles as one. A pair of chewy sugar beads follow the
// chocolate strands, catching bright pinpoints as they turn.
fn handful(variant: usize) -> Mesh {
    let mut b = Batch::default();
    let colors = [BERRY, MINT, LEMON, 0x95a9ff, 0xffac88, CREAM];
    if variant == 0 {
        for (h, r) in [(0., 0.63), (-1.23, 0.33), (-2.04, 0.18)] {
            let p = Vec3::Y * h;
            b.sweet(
                p,
                Vec3::new(r, 1.45 * r, r),
                Quat::IDENTITY,
                pigment(HONEY),
                8,
            );
            b.sweet(
                p + Vec3::new(0.56, 0.58, 0.57) * r,
                Vec3::new(0.17, 0.38, 0.17) * r,
                Quat::IDENTITY,
                pigment(CREAM) * 1.8,
                6,
            );
        }
    } else {
        for i in 0..4 {
            let j = variant + i * 3;
            let p = radial(i as f32 * 2.3) * (0.81 + 0.24 * i as f32)
                + Vec3::Y * (i as f32 * 0.76 - 1.);
            let angle = Quat::from_euler(
                EulerRot::XYZ,
                0.46 * i as f32,
                0.3 * j as f32,
                j as f32 * 1.1,
            );
            let color = pigment(colors[(variant + i) % colors.len()]);
            b.sweet(p, Vec3::new(0.22, 0.63, 0.22), angle, color * 1.45, 8);
        }
        for y in [1.85, -2.] {
            b.sweet(
                Vec3::Y * y,
                Vec3::splat(0.245),
                Quat::IDENTITY,
                pigment(LEMON) * 1.73,
                6,
            );
        }
    }
    b.mesh()
}

fn floss() -> Mesh {
    let mut b = Batch::default();
    for (p, r, col) in [
        (Vec3::ZERO, 1., 0xf5ad89),
        (Vec3::new(-0.61, 0.08, 0.12), 0.77, 0xffcbb2),
        (Vec3::new(0.61, 0.18, -0.33), 0.74, 0xffc47d),
        (Vec3::new(0., 0.61, 0.41), 0.58, 0xffeace),
    ] {
        b.sweet(
            p,
            Vec3::new(1., 0.94, 0.95) * r,
            Quat::IDENTITY,
            pigment(col),
            10,
        );
    }
    b.mesh()
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let foil = materials.add(StandardMaterial {
        perceptual_roughness: 0.32,
        metallic: 0.13,
        cull_mode: None,
        emissive: LinearRgba::rgb(0.12, 0.046, 0.017),
        ..default()
    });
    let spun = materials.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let vapor = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        base_color: Color::srgba(1., 1., 1., 0.18),
        ..default()
    });
    let mut spawn = |piece: Piece, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>| {
        commands.spawn((
            piece,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    };
    spawn(Piece::Bonbon, &meshes.add(wrapped()), &foil);
    spawn(Piece::SugarDust, &meshes.add(dust()), &spun);
    spawn(Piece::Crown, &meshes.add(crown()), &spun);

    let crests: [_; 4] = std::array::from_fn(|v| meshes.add(crest(v)));
    let handfuls: [_; 5] = std::array::from_fn(|v| meshes.add(handful(v)));
    let clouds = meshes.add(floss());
    let mut rng = Dice(0xd06b_b07b);
    for i in 0..SEGMENTS {
        spawn(
            Piece::Crest(i),
            rng.pick(&[&crests[0], &crests[0], &crests[1], &crests[2], &crests[3]]),
            &spun,
        );
    }
    for i in 0..56 {
        let syrup = i % 3 == 0;
        let long = rng.unit();
        let piece = Piece::Confetti {
            direction: radial(i as f32 * 2.39996 + rng.range(-0.24, 0.24)),
            start: rng.range(0., 0.35),
            duration: 1.61 + long * 1.81,
            loft: 8. + long * long * 27.,
            distance: rng.range(11., 46.),
            tumble: rng.range(-6., 6.),
            size: rng.range(0.54, 1.23),
        };
        spawn(piece, &handfuls[if syrup { 0 } else { 1 + i % 4 }], &spun);
    }
    for i in 0..13 {
        spawn(
            Piece::Cloud {
                direction: radial(i as f32 * 2.4),
                start: 0.26 + i as f32 * 0.137,
                duration: rng.range(3.3, 4.7),
                size: rng.range(3.8, 6.1),
            },
            &clouds,
            &vapor,
        );
    }
}

// Use one height sample at each joint. Adjacent pieces share exactly the
// same endpoints even as the front rolls over a bridge or a steep bank.
struct Front {
    nodes: [Vec3; SEGMENTS],
    strength: f32,
    size: f32,
}
impl Front {
    fn new(wide: bool, center: Vec3, radius: f32, age: f32, k: f32) -> Self {
        let nodes = std::array::from_fn(|i| {
            let a = i as f32 * TAU / SEGMENTS as f32;
            let lift =
                0.43 + 0.32 * (a * 13. - age * 7.8).sin() + 0.25 * (a * 7. + age * 9.4).cos();
            let mut p = center + radial(a) * radius;
            p.y = surface(wide, p.x, p.z) + k * (0.17 + lift * 1.9);
            p
        });
        Self {
            nodes,
            strength: ease(radius / (5. * k)) * ease((SWEEP - age) / 0.44),
            size: k * (1. - 0.26 * ease(age / SWEEP)),
        }
    }
    fn span(&self, i: usize, wide: bool, eye: Vec3, age: f32) -> Option<Transform> {
        let a = self.nodes[i];
        let b = self.nodes[(i + 1) % SEGMENTS];
        let p = (a + b) * 0.5;
        let edge = if wide {
            Vec2::splat(395.)
        } else {
            Vec2::new(71., 112.)
        };
        let room = (edge - p.xz().abs()).min_element();
        let taper = ease(room / (6. * self.size)) * ease((eye.distance(p) / self.size - 6.) / 9.);
        let w = self.size * self.strength * taper;
        if w < 0.002 {
            return None;
        }
        let delta = b - a;
        let slope = delta.y.atan2(delta.xz().length());
        let theta = (i as f32 + 0.5) * TAU / SEGMENTS as f32;
        let roll = Quat::from_rotation_y(-FRAC_PI_2 - theta) * Quat::from_rotation_z(slope);
        let bounce = 0.5 + 0.5 * (age * 10.5 + theta * 9.).cos();
        Some(
            Transform::from_translation(p)
                .with_rotation(roll)
                .with_scale(Vec3::new(
                    delta.length(),
                    w * (1.65 + 1.41 * bounce),
                    3.45 * w,
                )),
        )
    }
}

fn airborne(piece: Piece, p: Vec3, wide: bool, k: f32) -> Option<Transform> {
    let height = (p.y - surface(wide, p.x, p.z)).max(0.) / k;
    let t = height * 0.17;
    let yaw = 0.37 * (t * 0.49).sin();
    let rotation = match piece {
        Piece::Bonbon => Quat::from_euler(EulerRot::YZX, yaw, 0.29 * (t * 0.67).cos(), -t),
        Piece::SugarDust => Quat::from_rotation_y(t),
        _ => return None,
    };
    Some(
        Transform::from_translation(p)
            .with_rotation(rotation)
            .with_scale(Vec3::splat(k)),
    )
}

fn splash(
    piece: Piece,
    center: Vec3,
    age: f32,
    k: f32,
    wide: bool,
    eye: Vec3,
) -> Option<Transform> {
    let (pos, rotation, scale) = match piece {
        Piece::Crown if age < 1.84 => {
            let q = age / 1.84;
            let r = 0.91 + 16.4 * q * (2. - q);
            let h = 0.13 + 14.4 * (4. * q * (1. - q)) * (1.3 - 0.72 * q);
            let clear = ease((eye.distance(center) / k - r - 1.) / 7.);
            (
                center,
                Quat::from_rotation_y(q * 0.31),
                Vec3::new(r, h, r) * k * clear,
            )
        }
        Piece::Confetti {
            direction,
            start,
            duration,
            loft,
            distance,
            tumble,
            size,
        } => {
            let t = age - start;
            let bounce_time = 0.65;
            if t <= 0. || t >= duration + bounce_time {
                return None;
            }
            let q = (t / duration).min(1.);
            let bounce = ((t - duration) / bounce_time).max(0.);
            let reach = distance * (q * (1.25 - 0.25 * q) + 0.073 * bounce);
            let mut p = center + direction * (reach * k);
            let floor = surface(wide, p.x, p.z);
            let arc = 4. * q * (1. - q);
            let skip = 0.39 * bounce * (1. - bounce);
            let rise = loft * (arc + skip);
            p.y = (center.y + (floor - center.y) * q + rise * k).max(floor) + 0.29 * k;
            let visible = ease(t * 7.) * ease(1. - bounce) * ease((eye.distance(p) / k - 2.3) / 4.);
            let flip = Quat::from_euler(EulerRot::ZYX, tumble * t, t * 1.33, -t * tumble * 0.64);
            (p, flip, Vec3::splat(k * size * visible))
        }
        Piece::Cloud {
            direction,
            start,
            duration,
            size,
        } => {
            let q = (age - start) / duration;
            if !(0.0..1.).contains(&q) {
                return None;
            }
            // Rise in loose corkscrews, leaving a clear space in the middle.
            let wind = Quat::from_rotation_y(0.95 * q + start * 0.17);
            let offset = wind * direction * (3.4 + 9.4 * q)
                + Vec3::new(7.6 * q * q, 1.3 + q * (57. - 6. * q), -3. * q);
            let p = center + offset * k;
            let shape =
                ease(q * 3.5) * ease((1. - q) * 2.4) * ease((eye.distance(p) / k - 7.) / 13.);
            (
                p,
                wind,
                Vec3::new(1., 0.82 + 0.7 * q, 1.) * (size * k * shape),
            )
        }
        _ => return None,
    };
    (scale.min_element() > 0.002).then(|| {
        Transform::from_translation(pos)
            .with_rotation(rotation)
            .with_scale(scale)
    })
}

pub(super) fn animate(
    state: Res<Bomber>,
    view: Res<Presentation>,
    mut active: Local<bool>,
    mut pieces: Query<(&Piece, &mut Transform, &mut Visibility)>,
) {
    let age = state.age;
    let k = if state.wide { 1. } else { 0.47 };
    let falling = state.drop_position.filter(|_| state.visible && state.scripted);
    let impact = state
        .impact
        .filter(|_| state.visible && state.scripted && (0.0..6.7).contains(&age));
    let show = falling.is_some() || impact.is_some();
    if !show && !*active {
        return;
    }
    *active = show;
    let eye = view.camera.translation;
    let front = impact
        .filter(|_| age < SWEEP && state.radius > 0.01)
        .map(|center| Front::new(state.wide, center, state.radius, age, k));
    for (&piece, mut transform, mut visibility) in &mut pieces {
        let pose = match piece {
            Piece::Bonbon | Piece::SugarDust => {
                falling.and_then(|p| airborne(piece, p, state.wide, k))
            }
            Piece::Crest(i) => front.as_ref().and_then(|f| f.span(i, state.wide, eye, age)),
            _ => impact.and_then(|p| splash(piece, p, age, k, state.wide, eye)),
        };
        let target = if let Some(pose) = pose {
            transform.set_if_neq(pose);
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighboring_segments_meet_on_both_maps() {
        for (wide, k, r) in [(false, 0.47, 37.), (true, 1., 220.)] {
            let front = Front::new(wide, Vec3::ZERO, r, 1., k);
            for i in 0..SEGMENTS {
                let t = front.span(i, wide, Vec3::Y * 160., 1.).unwrap();
                for (u, j) in [(-0.5, i), (0.5, (i + 1) % SEGMENTS)] {
                    assert!(t.transform_point(Vec3::X * u).distance(front.nodes[j]) < 0.002);
                }
            }
        }
    }
    #[test]
    fn crown_keeps_clear_of_the_camera_and_settles() {
        let at = |time, eye| splash(Piece::Crown, Vec3::ZERO, time, 1., true, eye);
        assert!(at(0.65, Vec3::ZERO).is_none());
        assert!(at(0.65, Vec3::Y * 62.).is_some());
        assert!(at(2., Vec3::Y * 62.).is_none());
    }
}
