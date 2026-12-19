//! Three swept-wing interceptors take turns challenging the defensive crew.
//! This is a visual encounter. It never touches damage, projectiles or scoring.
use crate::{
    bear::{DORSAL_MUZZLE, TAIL_MUZZLE, VENTRAL_MUZZLE},
    flight::Presentation,
    geometry::{pigment, Batch},
    Bomber, Flight, Page, WorldUpdate,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use Vec3 as V;

/// Per-sortie cues for the HUD and sound mixer. Counters reset on deselection.
#[derive(Resource, Default)]
pub struct Pursuit {
    pub gunning: bool,
    pub bursts: u32,
    pub swoops: u32,
    pub repelled: u32,
    start: Option<f32>,
    elapsed: f32,
}

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Pursuit>()
        .add_systems(Startup, prepare)
        .add_systems(Update, fly.after(WorldUpdate));
}

const SILVER: u32 = 0xd2dce3;
const ICE: u32 = 0xf6f8fc;
const TITANIUM: u32 = 0x8799ab;
const INK: u32 = 0x192236;
const STRIPE: u32 = 0xf8ab3f;
const TRIM: u32 = 0x934055;
const TIP: f32 = 1.37;
const PIPE: V = V::new(0., 0.049, 1.23);
const GUN: V = V::new(0., 0.02, -1.22);

// Airfoil bands run to the swept tip. A polished slat and a darker trailing
// edge let the wing's camber read as it rolls through the valley light.
fn foil(b: &mut Batch, root: V, span: V, up: V, chord: f32, thickness: f32) {
    for (a, z, color) in [
        (0., 0.12, ICE),
        (0.12, 0.73, SILVER),
        (0.73, 0.76, TITANIUM),
        (0.76, 1., 0xb8c5d1),
    ] {
        for side in [-1., 1.] {
            b.patch(5, 4, |u, v| {
                let t = a + (z - a) * v;
                let taper = 1. - 0.56 * u;
                let h = 2.6 * side * thickness * t.sqrt() * (1. - t);
                let slope = 1.3 * side * thickness * (1. - 3. * t) / t.max(0.001).sqrt();
                let section = V::Z * (t * chord) + up * h;
                let p = root + u * span + section * taper;
                let tangent = (span - 0.56 * section).normalize();
                let n = (up - V::Z * (slope / chord)) * side;
                (
                    p,
                    (n - tangent * n.dot(tangent)).normalize(),
                    pigment(color),
                )
            });
        }
    }
    let tip = root + span;
    b.rod(tip, tip + V::Z * (0.44 * chord), thickness * 0.43, TRIM);
}

fn sabre() -> Mesh {
    let mut b = Batch::default();
    // Recessed circular intake, rolled lip, belted fuselage and exhaust cone.
    let stations = [
        (-1.221, 0.001, -0.028, INK),
        (-1.250, 0.121, -0.028, 0x49576c),
        (-1.292, 0.141, -0.024, ICE),
        (-1.280, 0.163, -0.021, TRIM),
        (-1.218, 0.177, -0.016, SILVER),
        (-0.87, 0.198, 0., ICE),
        (-0.49, 0.219, 0., SILVER),
        (0.17, 0.202, 0.007, INK),
        (0.21, 0.200, 0.009, STRIPE),
        (0.47, 0.181, 0.022, INK),
        (0.51, 0.177, 0.023, SILVER),
        (0.94, 0.149, 0.043, TITANIUM),
        (1.14, 0.132, 0.049, INK),
        (1.23, 0.124, 0.049, TITANIUM),
        (1.235, 0.104, 0.049, INK),
        (1.211, 0.001, 0.049, INK),
    ];
    for pair in stations.windows(2) {
        let (z, r, h, color) = pair[0];
        let (dz, dr, dh) = (pair[1].0 - z, pair[1].1 - r, pair[1].2 - h);
        b.patch(24, 1, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let radius = r + dr * v;
            let n = V::new(c * dz, s * dz, -dr - s * dh).normalize();
            let pos = V::new(c * radius, h + dh * v + s * radius, z + dz * v);
            (pos, n, pigment(color) * if s < -0.54 { 0.75 } else { 1. })
        });
    }
    // Bubble canopy, blue highlight, windscreen bow and dorsal spine.
    for (y, z, width, height, length, col) in [
        (0.17, -0.28, 0.154, 0.102, 0.641, TITANIUM),
        (0.194, -0.45, 0.144, 0.169, 0.398, 0x213b55),
        (0.30, -0.45, 0.097, 0.07, 0.282, 0x709db1),
        (0.214, -0.635, 0.139, 0.143, 0.022, ICE),
    ] {
        b.sweet(
            V::new(0., y, z),
            V::new(width, height, length),
            Quat::IDENTITY,
            pigment(col),
            16,
        );
    }
    foil(
        &mut b,
        V::new(0., 0.13, 0.4),
        V::new(0., 0.53, 0.78),
        V::X,
        0.83,
        0.035,
    );
    for sign in [-1., 1.] {
        let x = sign * V::X;
        foil(
            &mut b,
            V::new(sign * 0.105, -0.064, -0.543),
            V::new(sign * (TIP - 0.105), 0.082, 0.91),
            V::Y,
            0.79,
            0.056,
        );
        foil(
            &mut b,
            V::new(0., 0.215, 0.738),
            V::new(0.55 * sign, 0.057, 0.395),
            V::Y,
            0.411,
            0.028,
        );
        let tank = x * 0.759 + V::new(0., -0.163, 0.131);
        b.box_at(
            tank + V::Y * 0.077,
            V::new(0.025, 0.166, 0.219),
            Quat::IDENTITY,
            TITANIUM,
        );
        b.sweet(
            tank,
            V::new(0.079, 0.082, 0.476),
            Quat::IDENTITY,
            pigment(SILVER),
            14,
        );
        b.candy(tank - V::Z * 0.395, V::new(0.046, 0.049, 0.102), TRIM);
        for i in 0..3 {
            let p = V::new(
                sign * 0.17,
                0.05 - i as f32 * 0.041,
                -1.103 + i as f32 * 0.056,
            );
            b.candy(p, V::new(0.018, 0.014, 0.057), INK);
        }
        // Twin gold bands and red wing caps, aligned to the local sweep.
        for (span, width, col) in [
            (0.89, 0.035, INK),
            (0.97, 0.122, STRIPE),
            (1.05, 0.035, INK),
            (1.329, 0.071, TRIM),
        ] {
            let u = (span - 0.105) / (TIP - 0.105);
            let chord = 0.79 * (1. - 0.56 * u);
            let p = V::new(
                span * sign,
                -0.064 + 0.082 * u,
                -0.543 + 0.91 * u + chord * 0.46,
            );
            b.box_at(
                p,
                V::new(width, 0.119 * (1. - 0.56 * u), chord * 0.78),
                Quat::IDENTITY,
                col,
            );
        }
        b.rod(
            x * 0.025 + V::new(0., 0.55, 1.073),
            x * 0.025 + V::new(0., 0.55, 1.465),
            0.029,
            STRIPE,
        );
    }
    b.mesh()
}

const COUNT: usize = 3;
const PUFFS: usize = 16;
const HIT: f32 = 0.38;
const CYCLE: f32 = 12.;

#[derive(Component, Clone, Copy)]
struct Detail(usize, Part);

#[derive(Clone, Copy, PartialEq)]
enum Station {
    Sabre,
    Tail,
    Dorsal,
    Ventral,
}

impl Station {
    // Both waist stations can cover a nearly level pass. As the aircraft
    // banks, hide the one facing away rather than tracing through the hull.
    fn salvo(self, plane: &Transform, target: V) -> Option<(V, f32)> {
        let sight = (target - plane.translation).normalize_or_zero();
        let height = sight.dot(plane.rotation * V::Y);
        let (muzzle, stagger) = match self {
            Self::Tail => (TAIL_MUZZLE, 0.),
            Self::Dorsal if height > -0.22 => (DORSAL_MUZZLE, 0.040),
            Self::Ventral if height < 0.22 => (VENTRAL_MUZZLE, 0.080),
            _ => return None,
        };
        Some((plane.transform_point(muzzle), stagger))
    }
}

#[derive(Clone, Copy)]
enum Part {
    Hull,
    Flame,
    Wake(f32),
    Tracer(Station, usize),
    Flash(Station),
    Spark(usize),
    Smoke(usize),
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let hull = meshes.add(sabre());
    let bead = meshes.add(Sphere::new(1.).mesh().uv(9, 6));
    let skin = mats.add(StandardMaterial {
        metallic: 0.24,
        perceptual_roughness: 0.36,
        cull_mode: None,
        ..default()
    });
    let mut glow = |hex: u32, scale: f32| {
        let tint = pigment(hex) * scale;
        mats.add(StandardMaterial {
            base_color: Color::linear_rgb(tint.x, tint.y, tint.z),
            unlit: true,
            ..default()
        })
    };
    let hot = glow(0xffd283, 4.3);
    let pink = glow(0xff765e, 3.1);
    let ice = glow(0xaadaff, 2.8);
    let mut mist = |c: u32, a: f32| {
        mats.add(StandardMaterial {
            base_color: crate::geometry::rgb(c).with_alpha(a),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })
    };
    let vapor = mist(0xa5d4ee, 0.38);
    let smoke = mist(0x403547, 0.53);
    for i in 0..COUNT {
        commands.spawn((
            Name::new(format!("Silver Sabre {}", i + 1)),
            Detail(i, Part::Hull),
            Mesh3d(hull.clone()),
            MeshMaterial3d(skin.clone()),
            Visibility::Hidden,
            NotShadowCaster,
        ));
        let mut effect = |kind, mat: &Handle<StandardMaterial>| {
            commands.spawn((
                Detail(i, kind),
                Mesh3d(bead.clone()),
                MeshMaterial3d(mat.clone()),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        };
        effect(Part::Flame, &ice);
        for sign in [-1., 1.] {
            effect(Part::Wake(sign), &vapor);
        }
        for station in [
            Station::Sabre,
            Station::Tail,
            Station::Dorsal,
            Station::Ventral,
        ] {
            let mat = if station == Station::Sabre {
                &pink
            } else {
                &hot
            };
            effect(Part::Flash(station), mat);
            for k in 0..3 {
                effect(Part::Tracer(station, k), mat);
            }
        }
        for k in 0..10 {
            effect(Part::Spark(k), &hot);
        }
        for k in 0..PUFFS {
            effect(Part::Smoke(k), &smoke);
        }
    }
}

// A closing turn, a short firing solution, then a climbing overtake.
// The spline is in flight-path coordinates, independent of roll or camera orbit.
fn circuit(phase: f32) -> V {
    const KNOTS: [V; 12] = [
        V::new(3.57, 1.12, 6.38),
        V::new(5.02, 1.39, 3.48),
        V::new(6.35, 2.63, -5.35),
        V::new(4.95, 1.52, -15.1),
        V::new(2.44, 1.42, -22.8),
        V::new(4.53, 2.52, -28.7),
        V::new(13.5, 4.9, -26.4),
        V::new(20.3, 6.35, -15.7),
        V::new(21.45, 7.62, -0.8),
        V::new(14.5, 6.47, 12.6),
        V::new(8.66, 3.58, 15.42),
        V::new(4.72, 1.36, 10.53),
    ];
    let x = phase.rem_euclid(CYCLE);
    let knot = |n: usize| KNOTS[(x as usize + n) % KNOTS.len()];
    let (a, b, c, d) = (knot(11), knot(0), knot(1), knot(2));
    let t = x.fract();
    b + 0.5 * t * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) + d - a)))
}

#[derive(Default, Clone, Copy)]
struct Jet {
    pose: Transform,
    phase: f32,
    hit: bool,
    // Record the actual exhaust line, so smoke stays in world space even
    // if the player rolls or turns sharply during an overtake.
    puffs: [Option<(V, f32)>; PUFFS],
    next: usize,
    last: f32,
}

impl Jet {
    fn advance(&mut self, i: usize, f: &Flight, b: &Bomber, pursuit: &mut Pursuit, dt: f32) {
        let t = pursuit.elapsed;
        let phase = (t + 4. * i as f32 + 1.6).rem_euclid(CYCLE) - 2.;
        let air = &f.air;
        let direction = Quat::from_euler(EulerRot::YXZ, -air.heading, air.pitch, 0.);
        let side = if i == 1 { -1. } else { 1. };
        let prev = self.phase;
        self.phase = phase;
        let first = t == 0.;
        if (first && self.defensive()) || (prev < -0.56 && phase >= -0.56) {
            // Resolve a burst once. Steady flight helps the gunner stay on
            // the tail, while reversing a bank can spoil a passing shot.
            let pass = (t / CYCLE).floor() as usize;
            let aim = [0.91, 0.25, 0.68][(i + pass) % 3];
            self.hit = aim - 0.43 * air.bank.sin().abs() - 0.17 * air.pitch.abs() > 0.45;
            pursuit.bursts += 1;
        }
        if !first && prev < 0.73 && phase >= 0.73 {
            pursuit.swoops += 1;
        }
        if !first && self.hit && prev < HIT && phase >= HIT {
            pursuit.repelled += 1;
        }
        let bank = ((phase - HIT) * 2.45).clamp(0., std::f32::consts::PI).sin();
        let flyby = if self.hit { bank } else { 0. };
        let mut local = circuit(phase);
        local.x = (local.x + flyby * 0.30) * side;
        local.y += if i == 2 { 0.45 } else { 0. };
        let mut pos = air.pos + direction * local;
        let ground = if b.flattened_at(pos) {
            0.06
        } else if b.wide {
            crate::battlefield::elevation(pos.x, pos.z)
        } else {
            crate::ground(pos.x, pos.z)
        };
        pos.y = pos.y.max(ground + 2.4);
        let heading = direction * V::NEG_Z;
        let motion = if first {
            heading
        } else {
            (pos - self.pose.translation).normalize_or(heading)
        };
        let to_target = (air.pos - pos).normalize_or(heading);
        let track = (1. - phase.abs()).clamp(0., 1.) * 0.66;
        let nose = motion.lerp(to_target, track).normalize_or(heading);
        let roll = side
            * (0.52 * (TAU * phase / CYCLE - 0.35).sin()
                - 1.38 * flyby
                - 0.9 * ((phase - 4.) * 1.1).clamp(0., std::f32::consts::PI).sin());
        let mut desired = Transform::from_translation(pos).looking_to(nose, V::Y);
        desired.rotation *= Quat::from_rotation_z(roll);
        if !first {
            desired.rotation = self
                .pose
                .rotation
                .slerp(desired.rotation, 1. - (-10. * dt).exp());
        }
        self.pose = desired;
        if self.hit && (HIT..HIT + 2.25).contains(&phase) && t - self.last > 0.048 {
            self.puffs[self.next] = Some((self.pose.transform_point(PIPE), t));
            self.next = (self.next + 1) % PUFFS;
            self.last = t;
        }
    }

    fn defensive(&self) -> bool {
        (-0.56..HIT).contains(&self.phase)
    }

    fn detail(&self, part: Part, view: &Presentation, t: f32) -> Option<Transform> {
        let pose = self.pose;
        let phase = self.phase;
        let line = |a: V, b: V, r: f32| {
            let delta = b - a;
            Transform::from_translation((a + b) * 0.5)
                .with_rotation(Quat::from_rotation_arc(V::Z, delta.normalize_or(V::Z)))
                .with_scale(V::new(r, r, delta.length() * 0.5))
        };
        let bead = |p, r| Transform::from_translation(p).with_scale(V::splat(r));
        let back = pose.rotation * V::Z;
        match part {
            Part::Hull => Some(pose),
            Part::Flame => {
                let p = pose.transform_point(PIPE);
                Some(line(
                    p - back * 0.09,
                    p + back * (0.27 + 0.07 * (t * 43.).sin()),
                    0.086,
                ))
            }
            Part::Wake(sign) => {
                let p = pose.transform_point(V::new(TIP * sign, 0.018, 0.695));
                let amount = pose.right().y.abs();
                Some(line(
                    p,
                    p + back * (0.62 + 2.62 * amount),
                    0.009 + amount * 0.019,
                ))
            }
            Part::Tracer(station, _) | Part::Flash(station) => {
                let friendly = station != Station::Sabre;
                let (origin, dest, offset) = if friendly {
                    if !self.defensive() {
                        return None;
                    }
                    let (origin, stagger) = station.salvo(&view.plane, pose.translation)?;
                    (origin, pose.translation, phase + 0.56 + stagger)
                } else {
                    if !(-1.05..0.08).contains(&phase) {
                        return None;
                    }
                    (
                        pose.transform_point(GUN),
                        view.plane.transform_point(V::new(0.98, 0.79, 2.77)),
                        phase + 1.05,
                    )
                };
                let k = if let Part::Tracer(_, k) = part {
                    k
                } else {
                    let amount = (offset * 8.4).fract();
                    return (amount < 0.5).then(|| bead(origin, 0.18 - amount * 0.26));
                };
                // A little dispersion and staggered pulses keep each round legible.
                let clock = offset * 3.2 + k as f32 / 3.;
                let u = clock.fract();
                let angle = clock.floor() * 1.73 + k as f32 * 2.3;
                let aim = dest
                    + V::new(angle.sin(), angle.cos(), 0.)
                        * if friendly && self.hit {
                            0.18
                        } else if friendly {
                            1.62
                        } else {
                            0.56
                        };
                let point = |s: f32| origin.lerp(aim, s);
                Some(line(
                    point((u - 0.15).max(0.)),
                    point(u + 0.015),
                    if station == Station::Tail {
                        0.032
                    } else {
                        0.024
                    },
                ))
            }
            Part::Spark(k) => {
                let age = phase - HIT;
                if !self.hit || !(0.0..0.42).contains(&age) {
                    return None;
                }
                let a = k as f32 * 2.4;
                let p = pose.transform_point(PIPE);
                let v = V::new(a.cos() * 3.1, a.sin() * 3.8, 3. + 0.49 * k as f32);
                Some(line(
                    p + v * age,
                    p + v * (age + 0.092),
                    0.055 * (1. - age / 0.42),
                ))
            }
            Part::Smoke(k) => {
                let (point, when) = self.puffs[k]?;
                let u = (t - when) / 0.74;
                if !(0.0..1.).contains(&u) {
                    return None;
                }
                // Stretch each wisp to its newer neighbour. Overlap their rounded
                // ends so even fast climbing passes leave a continuous curl.
                let drift = |p: V, age: f32, index: usize| {
                    let h = index as f32 * 2.4;
                    p + V::new(h.cos() * 0.14, 0.64 + 0.16 * h.sin(), 0.) * age
                };
                let a = drift(point, u, k);
                let next = (k + 1) % PUFFS;
                let end = match self.puffs[next] {
                    Some((p, time)) if time > when => drift(p, (t - time) / 0.74, next),
                    _ if t - when < 0.09 => pose.transform_point(PIPE),
                    _ => return None,
                };
                let r = (0.126 + u * 0.41) * (1. - u.powi(4));
                if a.distance_squared(end) < 0.0001 {
                    return Some(bead(a, r));
                }
                let overlap = (end - a) * 0.14 + (end - a).normalize() * r * 0.54;
                Some(line(a - overlap, end + overlap, r))
            }
        }
    }
}

fn fly(
    f: Res<Flight>,
    mut b: ResMut<Bomber>,
    view: Res<Presentation>,
    mut pursuit: ResMut<Pursuit>,
    mut jets: Local<[Jet; COUNT]>,
    mut parts: Query<(&Detail, &mut Transform, &mut Visibility)>,
) {
    if !b.visible
        || !b.selected
        || b.scripted
        || !view.plane_visible
        || view.demo
        || !matches!(f.page, Page::Flying | Page::Paused)
    {
        if pursuit.start.is_some() {
            b.gunning = false;
            *pursuit = default();
            *jets = default();
            for (_, _, mut visibility) in &mut parts {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    }
    if f.page == Page::Paused {
        return;
    }
    let first = pursuit.start.is_none();
    let start = *pursuit.start.get_or_insert(f.course_time);
    let elapsed = f.course_time - start;
    let dt = elapsed - pursuit.elapsed;
    if !first && dt <= 0. {
        return;
    }
    pursuit.elapsed = elapsed;
    for (i, jet) in jets.iter_mut().enumerate() {
        jet.advance(i, &f, &b, &mut pursuit, dt);
    }
    pursuit.gunning = jets.iter().any(Jet::defensive);
    b.gunning = pursuit.gunning;
    for (piece, mut transform, mut visibility) in &mut parts {
        let jet = &jets[piece.0];
        if let Some(pose) = jet.detail(piece.1, &view, elapsed) {
            *transform = pose;
            *visibility = Visibility::Inherited;
        } else if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_muzzle_points_follow_the_banked_airframe_and_respect_their_arcs() {
        let plane = Transform::from_xyz(3., 156., -22.).with_rotation(Quat::from_rotation_z(0.89));
        let rear = plane.transform_point(V::Z * 7.);
        for (station, muzzle) in [
            (Station::Tail, TAIL_MUZZLE),
            (Station::Dorsal, DORSAL_MUZZLE),
            (Station::Ventral, VENTRAL_MUZZLE),
        ] {
            assert_eq!(
                station.salvo(&plane, rear).unwrap().0,
                plane.transform_point(muzzle)
            );
        }
        let up = plane.rotation * V::Y * 4.;
        assert!(Station::Dorsal.salvo(&plane, rear - up).is_none());
        assert!(Station::Ventral.salvo(&plane, rear + up).is_none());
        assert!(Station::Dorsal.salvo(&plane, rear + up).is_some());
        assert!(Station::Ventral.salvo(&plane, rear - up).is_some());
    }

    #[test]
    fn staggered_salvos_at_altitude_and_a_clean_return_to_the_menu() {
        let mut app = App::new();
        let mut flight = Flight::default();
        flight.launch();
        flight.air.pos.y = 540.;
        let mut bomber = Bomber::default();
        bomber.visible = true;
        bomber.selected = true;
        bomber.wide = true;
        let mut view = Presentation::default();
        view.plane_visible = true;
        app.insert_resource(flight)
            .insert_resource(bomber)
            .insert_resource(view)
            .init_resource::<Pursuit>()
            .add_systems(Update, fly);
        let id = app
            .world_mut()
            .spawn((
                Detail(0, Part::Hull),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        for frame in 0..=330 {
            let mut f = app.world_mut().resource_mut::<Flight>();
            f.course_time = frame as f32 / 30.;
            f.air.pos.z -= 0.56;
            app.update();
            let pose = app.world().get::<Transform>(id).unwrap();
            assert!(pose.translation.y > 538. && pose.rotation.is_normalized());
            if frame == 0 {
                assert!(app.world().resource::<Bomber>().gunning);
                assert_eq!(app.world().resource::<Pursuit>().repelled, 0);
            }
        }
        let cues = app.world().resource::<Pursuit>();
        assert_eq!((cues.bursts, cues.swoops, cues.repelled), (3, 3, 2));
        let before = app.world().get::<Transform>(id).unwrap().translation;
        app.world_mut().resource_mut::<Flight>().page = Page::Paused;
        app.update();
        assert_eq!(
            app.world().get::<Transform>(id).unwrap().translation,
            before
        );
        app.world_mut().resource_mut::<Flight>().page = Page::Title;
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(id).unwrap(),
            Visibility::Hidden
        );
        assert_eq!(app.world().resource::<Pursuit>().bursts, 0);
        assert!(!app.world().resource::<Bomber>().gunning);
    }
}
