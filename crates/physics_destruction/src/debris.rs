//! Debris rigid bodies and sugar-dust particles for gingerbread destruction.
//!
//! * [`Debris`]: a box-shaped rigid body integrated with gravity
//!   [`GRAVITY`] against [`crate::GroundHeight`]. Contacts use
//!   the box's real rotated corners, an impulse with [`RESTITUTION`] and
//!   Coulomb friction, then the body settles flat-ish and sleeps after
//!   [`SLEEP_TIME`] of being slow. A cheap sphere push-apart keeps rubble
//!   piling instead of overlapping. dt is clamped to [`MAX_DT`] and split in
//!   [`SUBSTEPS`]; everything uses `Res<Time>` (virtual time in `Update`), so
//!   `Time<Virtual>::set_relative_speed` slow-mo slows the debris too.
//! * [`Particle`]s: dust puffs, crumbs and sugar glints spawned from
//!   [`DebrisBurst`] messages (on breaks, collapses and hard landings).
//! * Caps: at most [`MAX_DEBRIS`] debris (oldest sleeping pieces fade out
//!   first, hard cap despawns) and [`MAX_PARTICLES`] particles.
//!
//! Debris can also be spawned by other crates: insert a `Transform` and a
//! [`Debris::new`] (plus any mesh) and it will fall, land and sleep.

use std::collections::HashMap;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use shared_core::DestroyAt;

use crate::destruction::{DestructionSystems, SweetRng};
use crate::GroundHeight;

/// Gravity for debris, m/s^2 (heavier than real so rubble lands snappily).
pub const GRAVITY: f32 = 22.0;
pub const MAX_DEBRIS: usize = 400;
pub const MAX_PARTICLES: usize = 300;
pub const RESTITUTION: f32 = 0.25;
pub const FRICTION: f32 = 0.6;
/// Largest frame dt simulated (a hitch never explodes the sim).
pub const MAX_DT: f32 = 1.0 / 30.0;
pub const SUBSTEPS: u32 = 2;
/// Seconds a body must stay slow on the ground before it sleeps.
pub const SLEEP_TIME: f32 = 0.5;
/// Seconds a capped-out piece takes to shrink away.
pub const FADE_TIME: f32 = 0.6;
/// Start fading old rubble once we pass this many pieces.
pub const SOFT_DEBRIS_CAP: usize = MAX_DEBRIS - 40;

const MAX_SPEED: f32 = 60.0;
const MAX_SPIN: f32 = 30.0;
const AIR_ANGULAR_DAMPING: f32 = 0.15;
const CONTACT_ANGULAR_DAMPING: f32 = 2.5;
const CONTACT_LINEAR_DAMPING: f32 = 1.2;
const SLEEP_LINEAR: f32 = 0.35;
const SLEEP_ANGULAR: f32 = 0.6;
/// Bodies older than this sleep as soon as they touch anything.
const FORCE_SLEEP_AGE: f32 = 12.0;
/// Impact speed above which the first landing kicks up dust.
const LANDING_BURST_SPEED: f32 = 4.0;
/// Corners this close to the deepest one share the contact.
const CONTACT_SLOP: f32 = 0.03;

/// A free rigid body (box) of rubble.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Debris {
    pub velocity: Vec3,
    pub angular_velocity: Vec3,
    pub half_extents: Vec3,
    pub mass: f32,
    /// Seconds since it broke off (virtual time).
    pub age: f32,
    pub sleeping: bool,
    /// Seconds spent slow and supported (sleep timer).
    pub still_time: f32,
    /// Touched the ground during the last frame.
    pub in_contact: bool,
    /// Resting on other rubble (set by the push-apart pass, read next frame).
    pub on_pile: bool,
    /// Has hit the ground at least once (landing dust is sent once).
    pub landed: bool,
    /// Remaining fade-out seconds when being removed for the cap.
    pub fading: Option<f32>,
    /// Visual scale when unfaded.
    pub base_scale: Vec3,
}

impl Debris {
    pub fn new(
        velocity: Vec3,
        angular_velocity: Vec3,
        half_extents: Vec3,
        mass: f32,
        base_scale: Vec3,
    ) -> Self {
        let finite = |v: Vec3| if v.is_finite() { v } else { Vec3::ZERO };
        Self {
            velocity: finite(velocity).clamp_length_max(MAX_SPEED),
            angular_velocity: finite(angular_velocity).clamp_length_max(MAX_SPIN),
            half_extents: if half_extents.is_finite() {
                half_extents.abs().max(Vec3::splat(0.01))
            } else {
                Vec3::splat(0.1)
            },
            mass: if mass.is_finite() && mass > 0.0 {
                mass
            } else {
                1.0
            },
            age: 0.0,
            sleeping: false,
            still_time: 0.0,
            in_contact: false,
            on_pile: false,
            landed: false,
            fading: None,
            base_scale: if base_scale.is_finite() {
                base_scale
            } else {
                Vec3::ONE
            },
        }
    }

    pub fn wake(&mut self) {
        self.sleeping = false;
        self.still_time = 0.0;
    }
}

/// What happened during one simulated frame.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct StepReport {
    /// Touched the ground.
    pub contact: bool,
    /// Largest speed into the ground at a contact.
    pub impact_speed: f32,
}

/// Ask for a puff of dust, crumbs and sugar.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct DebrisBurst {
    pub position: Vec3,
    /// Bias direction for the spray (e.g. the debris launch direction).
    pub direction: Vec3,
    /// 0..2, roughly how violent.
    pub strength: f32,
    pub kind: BurstKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurstKind {
    /// A piece shot off by a weapon: crumbs and sugar.
    Break,
    /// A piece hit the ground hard: mostly dust.
    Landing,
    /// Ground floor kicked out: big dust and sugar.
    Collapse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleKind {
    Dust,
    Crumb,
    Sugar,
}

#[derive(Component, Debug, Clone, PartialEq)]
pub struct Particle {
    pub kind: ParticleKind,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub age: f32,
    pub lifetime: f32,
    pub base_scale: f32,
}

/// Shared particle meshes/materials (empty when headless).
#[derive(Resource, Debug, Default, Clone)]
pub struct ParticleAssets {
    pub dust_mesh: Option<Handle<Mesh>>,
    pub crumb_mesh: Option<Handle<Mesh>>,
    pub dust_materials: Vec<Handle<StandardMaterial>>,
    pub crumb_materials: Vec<Handle<StandardMaterial>>,
    pub sugar_material: Option<Handle<StandardMaterial>>,
}

/// Seeded RNG for particles and debris kicks. Always seeded (demo
/// determinism); the demo can call [`DebrisRng::reseed`] at the start of a
/// moment so every loop of the tour looks the same.
#[derive(Resource, Debug, Clone)]
pub struct DebrisRng(pub SweetRng);

impl Default for DebrisRng {
    fn default() -> Self {
        DebrisRng(SweetRng::new(shared_core::config::DEMO_SEED ^ 0x00D3_B215))
    }
}

impl DebrisRng {
    pub fn reseed(&mut self, seed: u64) {
        self.0 = SweetRng::new(seed ^ 0x00D3_B215);
    }
}

// ---------------------------------------------------------------------------
// Pure rigid-body math
// ---------------------------------------------------------------------------

/// The 8 world-space corners of a box.
pub fn box_corners(pos: Vec3, rot: Quat, he: Vec3) -> [Vec3; 8] {
    let mut out = [Vec3::ZERO; 8];
    let mut i = 0;
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                out[i] = pos + rot * (he * Vec3::new(sx, sy, sz));
                i += 1;
            }
        }
    }
    out
}

/// Deepest penetration of the box into the ground (> 0 = below ground) and
/// the averaged contact point of the corners near that depth.
pub fn ground_penetration(
    pos: Vec3,
    rot: Quat,
    he: Vec3,
    ground: fn(f32, f32) -> f32,
) -> (f32, Vec3) {
    let corners = box_corners(pos, rot, he);
    let mut pens = [0.0f32; 8];
    let mut max_pen = f32::MIN;
    for (i, c) in corners.iter().enumerate() {
        pens[i] = ground(c.x, c.z) - c.y;
        max_pen = max_pen.max(pens[i]);
    }
    let mut sum = Vec3::ZERO;
    let mut n = 0.0;
    for (i, c) in corners.iter().enumerate() {
        if pens[i] >= max_pen - CONTACT_SLOP {
            sum += *c;
            n += 1.0;
        }
    }
    (max_pen, if n > 0.0 { sum / n } else { pos })
}

/// Ground normal from finite differences of the height function.
pub fn ground_normal(ground: fn(f32, f32) -> f32, x: f32, z: f32) -> Vec3 {
    let e = 0.25;
    let dx = ground(x + e, z) - ground(x - e, z);
    let dz = ground(x, z + e) - ground(x, z - e);
    Vec3::new(-dx, 2.0 * e, -dz)
        .try_normalize()
        .unwrap_or(Vec3::Y)
}

/// The nearest rotation with one box face pointing straight down.
pub fn flat_rest_rotation(rot: Quat) -> Quat {
    let axes = [rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z];
    let mut best = Vec3::NEG_Y;
    let mut best_dot = f32::MIN;
    for a in axes {
        for s in [a, -a] {
            let d = s.dot(Vec3::NEG_Y);
            if d > best_dot {
                best_dot = d;
                best = s;
            }
        }
    }
    (Quat::from_rotation_arc(best.normalize_or_zero(), Vec3::NEG_Y) * rot).normalize()
}

/// Angle (radians) between `rot` and its flat rest pose.
pub fn tilt_from_flat(rot: Quat) -> f32 {
    rot.angle_between(flat_rest_rotation(rot))
}

/// Lift the box so no corner is below ground. Returns how far it moved.
pub fn push_out_of_ground(pos: &mut Vec3, rot: Quat, he: Vec3, ground: fn(f32, f32) -> f32) -> f32 {
    let (pen, _) = ground_penetration(*pos, rot, he, ground);
    if pen > 0.0 {
        pos.y += pen;
        pen
    } else {
        0.0
    }
}

fn inverse_inertia_world(rot: Quat, he: Vec3, mass: f32) -> Mat3 {
    let m = mass.max(1e-3);
    let he2 = he * he;
    let inv = Vec3::new(
        3.0 / (m * (he2.y + he2.z)).max(1e-6),
        3.0 / (m * (he2.x + he2.z)).max(1e-6),
        3.0 / (m * (he2.x + he2.y)).max(1e-6),
    );
    let r = Mat3::from_quat(rot);
    r * Mat3::from_diagonal(inv) * r.transpose()
}

/// One substep of rigid-body motion with ground contact.
pub fn step_body(
    d: &mut Debris,
    pos: &mut Vec3,
    rot: &mut Quat,
    ground: fn(f32, f32) -> f32,
    h: f32,
) -> StepReport {
    let mut report = StepReport::default();
    if d.sleeping || h.is_nan() || h <= 0.0 {
        return report;
    }
    let he = d.half_extents;
    let m = d.mass.max(1e-3);

    d.velocity.y -= GRAVITY * h;
    d.angular_velocity *= (1.0 - AIR_ANGULAR_DAMPING * h).max(0.0);
    d.velocity = d.velocity.clamp_length_max(MAX_SPEED);
    d.angular_velocity = d.angular_velocity.clamp_length_max(MAX_SPIN);

    *pos += d.velocity * h;
    let w = d.angular_velocity;
    if w.length_squared() > 1e-12 {
        *rot = (Quat::from_scaled_axis(w * h) * *rot).normalize();
    }

    // Settle flat-ish: once slow on the ground, ease toward the nearest face-down pose.
    if d.in_contact && d.velocity.length() < 1.5 && d.angular_velocity.length() < 3.0 {
        *rot = rot
            .slerp(flat_rest_rotation(*rot), (2.5 * h).min(1.0))
            .normalize();
    }

    let (pen, mut cp) = ground_penetration(*pos, *rot, he, ground);
    if pen <= 0.0 {
        return report;
    }
    pos.y += pen;
    cp.y += pen;
    report.contact = true;

    let n = ground_normal(ground, cp.x, cp.z);
    let r = cp - *pos;
    let inv_i = inverse_inertia_world(*rot, he, m);
    let vc = d.velocity + d.angular_velocity.cross(r);
    let vn = vc.dot(n);
    if vn < 0.0 {
        report.impact_speed = -vn;
        let e = if -vn > 2.0 { RESTITUTION } else { 0.0 };
        let rn = r.cross(n);
        let k = 1.0 / m + n.dot((inv_i * rn).cross(r));
        let j = -(1.0 + e) * vn / k.max(1e-6);
        d.velocity += n * (j / m);
        d.angular_velocity += inv_i * r.cross(n * j);

        // Coulomb friction along the sliding direction.
        let vc2 = d.velocity + d.angular_velocity.cross(r);
        let vt = vc2 - n * vc2.dot(n);
        let vt_len = vt.length();
        if vt_len > 1e-5 {
            let t = vt / vt_len;
            let rt = r.cross(t);
            let kt = 1.0 / m + t.dot((inv_i * rt).cross(r));
            let jt = (vt_len / kt.max(1e-6)).min(FRICTION * j);
            d.velocity -= t * (jt / m);
            d.angular_velocity -= inv_i * r.cross(t * jt);
        }
    }
    // Rolling resistance and contact damping.
    d.angular_velocity *= (1.0 - CONTACT_ANGULAR_DAMPING * h).max(0.0);
    let lateral = d.velocity - n * d.velocity.dot(n);
    d.velocity -= lateral * (CONTACT_LINEAR_DAMPING * h).min(1.0);
    report
}

/// Simulate one frame for one body: clamps dt, substeps, sleeps.
pub fn advance_debris(
    d: &mut Debris,
    pos: &mut Vec3,
    rot: &mut Quat,
    ground: fn(f32, f32) -> f32,
    dt: f32,
) -> StepReport {
    let mut report = StepReport::default();
    if !dt.is_finite() || dt <= 0.0 {
        return report;
    }
    let dt = dt.min(MAX_DT);
    d.age += dt;
    if d.sleeping {
        return report;
    }
    let (start_pos, start_rot) = (*pos, *rot);
    let h = dt / SUBSTEPS as f32;
    for _ in 0..SUBSTEPS {
        let r = step_body(d, pos, rot, ground, h);
        report.contact |= r.contact;
        report.impact_speed = report.impact_speed.max(r.impact_speed);
    }
    if !pos.is_finite()
        || !rot.is_finite()
        || !d.velocity.is_finite()
        || !d.angular_velocity.is_finite()
    {
        // Never let a NaN escape: drop the motion, keep the last good pose.
        *pos = start_pos;
        *rot = start_rot;
        d.velocity = Vec3::ZERO;
        d.angular_velocity = Vec3::ZERO;
    }
    d.in_contact = report.contact;
    let on_pile = std::mem::take(&mut d.on_pile);
    let supported = report.contact || on_pile;

    // On a pile, this frame's gravity is only cancelled later by the
    // push-apart pass, so don't count it as motion.
    let v = if on_pile && !report.contact {
        Vec3::new(
            d.velocity.x,
            (d.velocity.y.abs() - GRAVITY * dt).max(0.0),
            d.velocity.z,
        )
    } else {
        d.velocity
    };
    let slow = v.length() < SLEEP_LINEAR && d.angular_velocity.length() < SLEEP_ANGULAR;
    if supported && slow {
        d.still_time += dt;
    } else {
        d.still_time = 0.0;
    }
    if d.still_time >= SLEEP_TIME || (d.age > FORCE_SLEEP_AGE && supported) {
        put_to_sleep(d, pos, rot, ground, report.contact);
    }
    report
}

/// Freeze a body; snap small tilts flat and sit it on the ground.
fn put_to_sleep(
    d: &mut Debris,
    pos: &mut Vec3,
    rot: &mut Quat,
    ground: fn(f32, f32) -> f32,
    on_ground: bool,
) {
    d.sleeping = true;
    d.velocity = Vec3::ZERO;
    d.angular_velocity = Vec3::ZERO;
    d.still_time = 0.0;
    if tilt_from_flat(*rot) < 0.35 {
        *rot = flat_rest_rotation(*rot);
    }
    let (pen, _) = ground_penetration(*pos, *rot, d.half_extents, ground);
    if pen > 0.0 || on_ground {
        pos.y += pen;
    }
}

/// How many (dust, crumbs, sugar) particles a burst wants.
pub fn burst_counts(kind: BurstKind, strength: f32) -> (usize, usize, usize) {
    let s = if strength.is_finite() {
        strength.clamp(0.0, 2.0)
    } else {
        0.0
    };
    let (d, c, g) = match kind {
        BurstKind::Break => (2.0 + 3.0 * s, 3.0 + 5.0 * s, 2.0 + 4.0 * s),
        BurstKind::Landing => (2.0 + 4.0 * s, 1.0 + 2.0 * s, 1.0 + s),
        BurstKind::Collapse => (4.0 + 4.0 * s, 2.0 + 3.0 * s, 3.0 + 3.0 * s),
    };
    (d.round() as usize, c.round() as usize, g.round() as usize)
}

/// Scale multiplier of a particle at normalized age `t` (0..1).
pub fn particle_scale(kind: ParticleKind, t: f32, age: f32) -> f32 {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let s = match kind {
        // Billow out, then dissolve.
        ParticleKind::Dust => (1.0 + 0.8 * t.sqrt()) * (1.0 - t).powf(1.2),
        // Full size, then shrink away at the end.
        ParticleKind::Crumb => {
            if t < 0.75 {
                1.0
            } else {
                (1.0 - t) / 0.25
            }
        }
        // Twinkle while fading.
        ParticleKind::Sugar => (1.0 - t) * (0.65 + 0.35 * (age * 31.0).sin().abs()),
    };
    s.clamp(0.0, 2.0)
}

// ---------------------------------------------------------------------------
// Systems
// ---------------------------------------------------------------------------

fn flat_ground(_: f32, _: f32) -> f32 {
    0.0
}

fn ground_fn(ground: Option<Res<GroundHeight>>) -> fn(f32, f32) -> f32 {
    ground.map(|g| g.0).unwrap_or(flat_ground)
}

fn build_particle_assets(
    mut assets: ResMut<ParticleAssets>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    if assets.dust_mesh.is_some() {
        return;
    }
    let dust = match Sphere::new(0.5).mesh().ico(1) {
        Ok(m) => meshes.add(m),
        Err(_) => meshes.add(Sphere::new(0.5)),
    };
    assets.dust_mesh = Some(dust);
    assets.crumb_mesh = Some(meshes.add(Cuboid::new(1.0, 1.0, 1.0)));
    let soft = |c: Color| StandardMaterial {
        base_color: c,
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        alpha_mode: AlphaMode::Blend,
        ..default()
    };
    // Powdered sugar, strawberry sugar, toasted caramel dust.
    assets.dust_materials = vec![
        materials.add(soft(Color::srgba(1.0, 0.95, 0.87, 0.5))),
        materials.add(soft(Color::srgba(1.0, 0.85, 0.9, 0.45))),
        materials.add(soft(Color::srgba(0.92, 0.78, 0.6, 0.45))),
    ];
    let crumb = |r: f32, g: f32, b: f32| StandardMaterial {
        base_color: Color::srgb(r, g, b),
        perceptual_roughness: 0.9,
        ..default()
    };
    assets.crumb_materials = vec![
        materials.add(crumb(0.6, 0.34, 0.15)),
        materials.add(crumb(0.48, 0.26, 0.11)),
        materials.add(crumb(0.97, 0.94, 0.9)),
    ];
    assets.sugar_material = Some(materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.98, 1.0),
        emissive: LinearRgba::rgb(2.6, 2.5, 3.0),
        perceptual_roughness: 0.2,
        ..default()
    }));
}

/// Blasts also kick existing rubble (and wake it).
fn blast_debris(
    mut blasts: MessageReader<DestroyAt>,
    mut rng: ResMut<DebrisRng>,
    mut q: Query<(&Transform, &mut Debris)>,
) {
    for b in blasts.read() {
        if b.radius.is_nan() || b.radius <= 0.0 || !b.position.is_finite() {
            continue;
        }
        let reach = b.radius * 1.2;
        let force = if b.force.is_finite() {
            b.force.clamp(0.0, 60.0)
        } else {
            0.0
        };
        for (tf, mut d) in &mut q {
            // Pieces broken by this same blast already got their launch.
            if d.age <= 0.0 {
                continue;
            }
            let off = tf.translation - b.position;
            let dist = off.length();
            if dist >= reach {
                continue;
            }
            let speed = force * (1.0 - dist / reach) * 0.6;
            let dir = off.try_normalize().unwrap_or(Vec3::Y);
            d.velocity =
                (d.velocity + dir * speed + Vec3::Y * speed * 0.4).clamp_length_max(MAX_SPEED);
            d.angular_velocity =
                (d.angular_velocity + rng.0.unit_vec() * speed * 0.3).clamp_length_max(MAX_SPIN);
            d.wake();
        }
    }
}

fn integrate_debris(
    time: Res<Time>,
    ground: Option<Res<GroundHeight>>,
    mut commands: Commands,
    mut q: Query<(Entity, &mut Transform, &mut Debris)>,
    mut bursts: MessageWriter<DebrisBurst>,
) {
    let dt = time.delta_secs();
    if dt.is_nan() || dt <= 0.0 {
        return;
    }
    let g = ground_fn(ground);
    for (e, mut tf, mut d) in &mut q {
        if let Some(f) = d.fading {
            let f = f - dt.min(MAX_DT);
            if f <= 0.0 {
                commands.entity(e).try_despawn();
                continue;
            }
            d.fading = Some(f);
            tf.scale = d.base_scale * (f / FADE_TIME).clamp(0.0, 1.0);
        }
        if d.sleeping {
            d.age += dt.min(MAX_DT);
            continue;
        }
        let mut pos = tf.translation;
        let mut rot = tf.rotation;
        let rep = advance_debris(&mut d, &mut pos, &mut rot, g, dt);
        if rep.contact && !d.landed {
            d.landed = true;
            if rep.impact_speed > LANDING_BURST_SPEED {
                bursts.write(DebrisBurst {
                    position: Vec3::new(pos.x, g(pos.x, pos.z), pos.z),
                    direction: Vec3::Y,
                    strength: (rep.impact_speed / 14.0).clamp(0.2, 1.0),
                    kind: BurstKind::Landing,
                });
            }
        }
        tf.translation = pos;
        tf.rotation = rot;
    }
}

/// Cheap sphere push-apart so rubble piles up instead of overlapping. Only
/// awake bodies move; sleeping ones act as the pile they land on. A sleeper
/// left hanging above the ground (its support faded, despawned or got blown
/// away) is woken so it drops.
fn separate_debris(
    ground: Option<Res<GroundHeight>>,
    mut q: Query<(Entity, &mut Transform, &mut Debris)>,
) {
    const CELL: f32 = 1.0;
    /// Clearance above which a sleeper must be resting on something.
    const HANG: f32 = 0.05;
    struct Item {
        e: Entity,
        p: Vec3,
        r: f32,
        sleeping: bool,
        fading: bool,
        hanging: bool,
    }
    let g = ground_fn(ground);
    let items: Vec<Item> = q
        .iter()
        .map(|(e, t, d)| {
            let hanging = d.sleeping
                && ground_penetration(t.translation, t.rotation, d.half_extents, g).0 < -HANG;
            Item {
                e,
                p: t.translation,
                r: d.half_extents.min_element().clamp(0.03, 0.45),
                sleeping: d.sleeping,
                fading: d.fading.is_some(),
                hanging,
            }
        })
        .collect();
    if items.iter().all(|i| i.sleeping && !i.hanging) {
        return;
    }
    let key = |p: Vec3| {
        (
            (p.x / CELL).floor() as i32,
            (p.y / CELL).floor() as i32,
            (p.z / CELL).floor() as i32,
        )
    };
    let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    for (i, it) in items.iter().enumerate() {
        if it.p.is_finite() {
            grid.entry(key(it.p)).or_default().push(i);
        }
    }
    let neighbours = |i: usize, f: &mut dyn FnMut(usize)| {
        let (cx, cy, cz) = key(items[i].p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &j in list {
                            if j != i {
                                f(j);
                            }
                        }
                    }
                }
            }
        }
    };
    for (i, it) in items.iter().enumerate() {
        if !it.p.is_finite() {
            continue;
        }
        if it.sleeping {
            if !it.hanging {
                continue;
            }
            let mut held = false;
            neighbours(i, &mut |j| {
                let o = &items[j];
                let dvec = it.p - o.p;
                let dist = dvec.length();
                if !o.fading && dist < it.r + o.r + HANG && (dist < 1e-4 || dvec.y / dist > 0.3) {
                    held = true;
                }
            });
            if !held {
                if let Ok((_, _, mut d)) = q.get_mut(it.e) {
                    d.wake();
                }
            }
            continue;
        }
        let mut corr = Vec3::ZERO;
        let mut supported = false;
        neighbours(i, &mut |j| {
            let o = &items[j];
            let dvec = it.p - o.p;
            let dist = dvec.length();
            let overlap = it.r + o.r - dist;
            if overlap <= 0.001 {
                return;
            }
            let n = if dist > 1e-4 { dvec / dist } else { Vec3::Y };
            corr += n * overlap * if o.sleeping { 1.0 } else { 0.5 };
            if n.y > 0.5 {
                supported = true;
            }
        });
        if corr == Vec3::ZERO {
            continue;
        }
        let Ok((_, mut tf, mut d)) = q.get_mut(it.e) else {
            continue;
        };
        let corr = corr.clamp_length_max(0.2);
        let mut pos = tf.translation + corr;
        push_out_of_ground(&mut pos, tf.rotation, d.half_extents, g);
        tf.translation = pos;
        if let Some(n) = corr.try_normalize() {
            let vn = d.velocity.dot(n);
            if vn < 0.0 {
                d.velocity -= n * vn;
            }
        }
        if supported {
            d.on_pile = true;
        }
    }
}

fn spawn_bursts(
    mut commands: Commands,
    mut bursts: MessageReader<DebrisBurst>,
    assets: Res<ParticleAssets>,
    mut rng: ResMut<DebrisRng>,
    live: Query<(), With<Particle>>,
) {
    let mut count = live.iter().count();
    for b in bursts.read() {
        if !b.position.is_finite() {
            continue;
        }
        let (nd, nc, ns) = burst_counts(b.kind, b.strength);
        let total = nd + nc + ns;
        let room = MAX_PARTICLES.saturating_sub(count);
        if room == 0 || total == 0 {
            continue;
        }
        let scale = (room as f32 / total as f32).min(1.0);
        let take = |n: usize| ((n as f32) * scale).floor() as usize;
        let (nd, nc, ns) = (take(nd), take(nc), take(ns));
        let s = if b.strength.is_finite() {
            b.strength.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let dir = b.direction.try_normalize().unwrap_or(Vec3::Y);
        let rng = &mut rng.0;
        let spawn = |commands: &mut Commands,
                     p: Particle,
                     pos: Vec3,
                     mesh: Option<Handle<Mesh>>,
                     mat: Option<Handle<StandardMaterial>>| {
            let mut ec = commands.spawn((
                Transform::from_translation(pos)
                    .with_scale(Vec3::splat(p.base_scale * particle_scale(p.kind, 0.0, 0.0))),
                Visibility::default(),
                NotShadowCaster,
                p,
            ));
            if let (Some(mesh), Some(mat)) = (mesh, mat) {
                ec.insert((Mesh3d(mesh), MeshMaterial3d(mat)));
            }
        };
        for _ in 0..nd {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let ring = Vec3::new(a.cos(), 0.0, a.sin());
            let velocity = ring * rng.range(1.0, 2.8) * (0.6 + 0.4 * s)
                + Vec3::Y * rng.range(0.3, 1.4)
                + dir * s * 1.2;
            let off = rng.unit_vec() * 0.3;
            let p = Particle {
                kind: ParticleKind::Dust,
                velocity,
                spin: Vec3::ZERO,
                age: 0.0,
                lifetime: rng.range(1.4, 2.4),
                base_scale: rng.range(0.6, 1.2) * (0.7 + 0.3 * s),
            };
            let mat = if assets.dust_materials.is_empty() {
                None
            } else {
                Some(
                    assets.dust_materials[rng.below(assets.dust_materials.len() as u32) as usize]
                        .clone(),
                )
            };
            spawn(
                &mut commands,
                p,
                b.position + Vec3::new(off.x, off.y.abs() * 0.5, off.z),
                assets.dust_mesh.clone(),
                mat,
            );
        }
        for _ in 0..nc {
            let mut v = rng.unit_vec();
            v.y = v.y.abs() + 0.3;
            let velocity =
                v.normalize_or_zero() * rng.range(2.5, 6.5) * (0.6 + 0.5 * s) + dir * 2.0 * s;
            let p = Particle {
                kind: ParticleKind::Crumb,
                velocity,
                spin: rng.unit_vec() * rng.range(5.0, 15.0),
                age: 0.0,
                lifetime: rng.range(1.0, 1.8),
                base_scale: rng.range(0.05, 0.12),
            };
            let mat = if assets.crumb_materials.is_empty() {
                None
            } else {
                Some(
                    assets.crumb_materials[rng.below(assets.crumb_materials.len() as u32) as usize]
                        .clone(),
                )
            };
            spawn(&mut commands, p, b.position, assets.crumb_mesh.clone(), mat);
        }
        for _ in 0..ns {
            let mut v = rng.unit_vec();
            v.y = v.y.abs();
            let p = Particle {
                kind: ParticleKind::Sugar,
                velocity: v * rng.range(1.5, 4.0) + dir * s,
                spin: Vec3::ZERO,
                age: 0.0,
                lifetime: rng.range(0.7, 1.4),
                base_scale: rng.range(0.025, 0.05),
            };
            spawn(
                &mut commands,
                p,
                b.position,
                assets.crumb_mesh.clone(),
                assets.sugar_material.clone(),
            );
        }
        count += nd + nc + ns;
    }
}

fn update_particles(
    time: Res<Time>,
    ground: Option<Res<GroundHeight>>,
    mut commands: Commands,
    mut q: Query<(Entity, &mut Transform, &mut Particle)>,
) {
    let dt = time.delta_secs().min(MAX_DT);
    if dt.is_nan() || dt <= 0.0 {
        return;
    }
    let g = ground_fn(ground);
    for (e, mut tf, mut p) in &mut q {
        p.age += dt;
        if p.age >= p.lifetime || !tf.translation.is_finite() {
            commands.entity(e).try_despawn();
            continue;
        }
        let (grav, drag) = match p.kind {
            ParticleKind::Dust => (0.5, 2.2),
            ParticleKind::Crumb => (GRAVITY, 0.2),
            ParticleKind::Sugar => (2.5, 1.2),
        };
        p.velocity.y -= grav * dt;
        p.velocity /= 1.0 + drag * dt;
        let mut pos = tf.translation + p.velocity * dt;
        let floor = g(pos.x, pos.z)
            + match p.kind {
                ParticleKind::Dust => p.base_scale * 0.3,
                _ => p.base_scale * 0.5,
            };
        if pos.y < floor {
            pos.y = floor;
            if p.velocity.y < 0.0 {
                p.velocity.y *= -0.3;
                p.velocity.x *= 0.6;
                p.velocity.z *= 0.6;
                p.spin *= 0.6;
            }
        }
        tf.translation = pos;
        if p.spin != Vec3::ZERO {
            tf.rotation = (Quat::from_scaled_axis(p.spin * dt) * tf.rotation).normalize();
        }
        let t = p.age / p.lifetime.max(1e-3);
        tf.scale = Vec3::splat(p.base_scale * particle_scale(p.kind, t, p.age));
    }
}

/// Keep debris and particle counts bounded.
fn enforce_caps(
    mut commands: Commands,
    mut debris: Query<(Entity, &mut Debris)>,
    particles: Query<(Entity, &Particle)>,
) {
    let total = debris.iter().count();
    if total > SOFT_DEBRIS_CAP {
        // Eviction order: already fading, then sleeping, then awake; oldest first.
        let mut list: Vec<(Entity, u8, f32)> = debris
            .iter()
            .map(|(e, d)| {
                let prio = if d.fading.is_some() {
                    0
                } else if d.sleeping {
                    1
                } else {
                    2
                };
                (e, prio, d.age)
            })
            .collect();
        list.sort_by(|a, b| a.1.cmp(&b.1).then(b.2.total_cmp(&a.2)).then(a.0.cmp(&b.0)));
        let hard = total.saturating_sub(MAX_DEBRIS);
        for (e, _, _) in &list[..hard] {
            commands.entity(*e).try_despawn();
        }
        let rest = &list[hard..];
        let fading = rest.iter().filter(|x| x.1 == 0).count();
        let need = (rest.len() - fading).saturating_sub(SOFT_DEBRIS_CAP);
        for (e, _, _) in rest.iter().filter(|x| x.1 != 0).take(need) {
            if let Ok((_, mut d)) = debris.get_mut(*e) {
                d.fading = Some(FADE_TIME);
            }
        }
    }

    let n = particles.iter().count();
    if n > MAX_PARTICLES {
        let mut list: Vec<(Entity, f32)> = particles
            .iter()
            .map(|(e, p)| (e, p.age / p.lifetime.max(1e-3)))
            .collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (e, _) in list.iter().take(n - MAX_PARTICLES) {
            commands.entity(*e).try_despawn();
        }
    }
}

pub struct DebrisPlugin;

impl Plugin for DebrisPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .add_message::<DebrisBurst>()
            .init_resource::<DebrisRng>()
            .init_resource::<ParticleAssets>()
            .add_systems(Startup, build_particle_assets)
            .add_systems(
                Update,
                (
                    blast_debris,
                    integrate_debris,
                    separate_debris,
                    spawn_bursts,
                    update_particles,
                    enforce_caps,
                )
                    .chain()
                    .in_set(DestructionSystems::Simulate),
            );
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn hills(x: f32, z: f32) -> f32 {
        0.6 * (x * 0.7).sin() + 0.4 * (z * 0.5).cos()
    }

    /// Simulate a body; returns (body, pos, rot, seconds until asleep, worst corner depth).
    fn simulate(
        mut d: Debris,
        mut pos: Vec3,
        mut rot: Quat,
        ground: fn(f32, f32) -> f32,
        dt: f32,
        seconds: f32,
    ) -> (Debris, Vec3, Quat, Option<f32>, f32) {
        let mut t = 0.0;
        let mut slept = None;
        let mut worst = 0.0f32;
        while t < seconds {
            advance_debris(&mut d, &mut pos, &mut rot, ground, dt);
            t += dt.min(MAX_DT);
            for c in box_corners(pos, rot, d.half_extents) {
                worst = worst.max(ground(c.x, c.z) - c.y);
            }
            if d.sleeping && slept.is_none() {
                slept = Some(t);
            }
        }
        (d, pos, rot, slept, worst)
    }

    fn brick() -> Debris {
        Debris::new(
            Vec3::ZERO,
            Vec3::ZERO,
            Vec3::new(0.7, 0.45, 0.14),
            200.0,
            Vec3::ONE,
        )
    }

    #[test]
    fn falling_box_lands_and_sleeps_flat() {
        let mut d = brick();
        d.velocity = Vec3::new(3.0, 4.0, -1.0);
        d.angular_velocity = Vec3::new(4.0, 2.0, -3.0);
        let (d, pos, rot, slept, worst) = simulate(
            d,
            Vec3::new(0.0, 5.0, 0.0),
            Quat::from_rotation_x(0.7),
            flat_ground,
            1.0 / 60.0,
            8.0,
        );
        assert!(slept.is_some_and(|t| t < 6.0), "slept at {slept:?}");
        assert!(d.sleeping);
        assert!(worst < 1e-3, "penetration {worst}");
        assert!(
            tilt_from_flat(rot) < 0.05,
            "rests flat-ish: tilt {}",
            tilt_from_flat(rot)
        );
        let (pen, _) = ground_penetration(pos, rot, d.half_extents, flat_ground);
        assert!(pen.abs() < 0.02, "sits on the ground, pen {pen}");
        assert!(pos.y < 0.8);
    }

    #[test]
    fn never_tunnels_through_hills_even_fast() {
        let mut rng = SweetRng::new(5);
        for k in 0..40 {
            let mut d = Debris::new(
                Vec3::new(rng.signed() * 20.0, -60.0, rng.signed() * 20.0),
                rng.unit_vec() * 20.0,
                Vec3::new(
                    rng.range(0.05, 0.8),
                    rng.range(0.05, 0.6),
                    rng.range(0.05, 0.5),
                ),
                rng.range(5.0, 300.0),
                Vec3::ONE,
            );
            d.velocity.y = -rng.range(10.0, 80.0);
            let dt = [1.0 / 60.0, 1.0 / 30.0, 0.25, 1.0 / 144.0][k % 4];
            let (d, _, _, slept, worst) = simulate(
                d,
                Vec3::new(rng.signed() * 10.0, 8.0, rng.signed() * 10.0),
                Quat::IDENTITY,
                hills,
                dt,
                16.0,
            );
            assert!(worst < 1e-3, "case {k}: penetration {worst}");
            assert!(d.sleeping, "case {k}: still awake after 16 s ({slept:?})");
        }
    }

    #[test]
    fn bounce_is_damped() {
        // Dropped from 5 m, it must not bounce back above ~ restitution^2 of the drop.
        let mut d = brick();
        let mut pos = Vec3::new(0.0, 5.0, 0.0);
        let mut rot = Quat::IDENTITY;
        let mut landed = false;
        let mut max_after = 0.0f32;
        for _ in 0..240 {
            let r = advance_debris(&mut d, &mut pos, &mut rot, flat_ground, 1.0 / 60.0);
            if r.contact {
                landed = true;
            }
            if landed {
                max_after = max_after.max(pos.y);
            }
        }
        assert!(landed);
        assert!(max_after < 0.45 + 5.0 * 0.1, "bounced to {max_after}");
    }

    #[test]
    fn hitch_is_clamped() {
        let mut d = brick();
        d.velocity = Vec3::new(10.0, 0.0, 0.0);
        let mut pos = Vec3::new(0.0, 50.0, 0.0);
        let mut rot = Quat::IDENTITY;
        advance_debris(&mut d, &mut pos, &mut rot, flat_ground, 5.0);
        assert!(pos.x <= 10.0 * MAX_DT + 1e-4, "moved {}", pos.x);
        assert!((d.age - MAX_DT).abs() < 1e-6);
        // Zero / NaN dt do nothing.
        let before = pos;
        advance_debris(&mut d, &mut pos, &mut rot, flat_ground, 0.0);
        advance_debris(&mut d, &mut pos, &mut rot, flat_ground, f32::NAN);
        assert_eq!(pos, before);
    }

    #[test]
    fn nan_input_is_sanitized() {
        let d = Debris::new(Vec3::NAN, Vec3::INFINITY, Vec3::NAN, f32::NAN, Vec3::NAN);
        assert!(d.velocity.is_finite() && d.angular_velocity.is_finite());
        assert!(d.half_extents.min_element() > 0.0 && d.mass > 0.0);
    }

    #[test]
    fn flat_rest_rotation_points_a_face_down() {
        let mut rng = SweetRng::new(8);
        for _ in 0..200 {
            let q = Quat::from_scaled_axis(rng.unit_vec() * rng.range(0.0, 3.1));
            let f = flat_rest_rotation(q);
            let down_axes = [f * Vec3::X, f * Vec3::Y, f * Vec3::Z];
            assert!(down_axes.iter().any(|a| a.dot(Vec3::NEG_Y).abs() > 0.999));
            assert!(q.angle_between(f) <= 0.97, "never more than ~55 deg away");
        }
        assert!(tilt_from_flat(Quat::IDENTITY) < 1e-4);
    }

    #[test]
    fn particle_scale_is_bounded_and_ends_small() {
        for kind in [ParticleKind::Dust, ParticleKind::Crumb, ParticleKind::Sugar] {
            for k in 0..=100 {
                let t = k as f32 / 100.0;
                let s = particle_scale(kind, t, t * 2.0);
                assert!((0.0..=2.0).contains(&s));
            }
            assert!(particle_scale(kind, 1.0, 2.0) < 0.05);
            assert!(particle_scale(kind, f32::NAN, 0.0).is_finite());
        }
        assert!(
            particle_scale(ParticleKind::Dust, 0.2, 0.3)
                > particle_scale(ParticleKind::Dust, 0.0, 0.0) * 0.9
        );
    }

    #[test]
    fn burst_counts_scale_with_strength() {
        let (a, b, c) = burst_counts(BurstKind::Break, 0.0);
        let (x, y, z) = burst_counts(BurstKind::Break, 2.0);
        assert!(x + y + z > a + b + c);
        let (x2, y2, z2) = burst_counts(BurstKind::Break, 50.0);
        assert_eq!((x, y, z), (x2, y2, z2));
        assert!(burst_counts(BurstKind::Landing, f32::NAN).0 > 0);
    }

    // ---- app ----

    fn app(ground: fn(f32, f32) -> f32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(GroundHeight(ground))
            .add_plugins(DebrisPlugin);
        app.update();
        app
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    #[test]
    fn debris_cap_is_enforced() {
        let mut app = app(flat_ground);
        let mut rng = SweetRng::new(1);
        for i in 0..700 {
            let pos = Vec3::new(
                rng.signed() * 30.0,
                rng.range(0.5, 6.0),
                rng.signed() * 30.0,
            );
            let mut d = Debris::new(
                Vec3::ZERO,
                rng.unit_vec(),
                Vec3::splat(0.2),
                10.0,
                Vec3::splat(0.4),
            );
            if i < 300 {
                d.sleeping = true;
                d.age = 50.0 + i as f32;
            }
            app.world_mut().spawn((Transform::from_translation(pos), d));
        }
        app.update();
        assert!(count::<Debris>(&mut app) <= MAX_DEBRIS);
        for _ in 0..120 {
            app.update();
            assert!(count::<Debris>(&mut app) <= MAX_DEBRIS);
        }
        // Fades settle the count at or below the soft cap.
        assert!(count::<Debris>(&mut app) <= SOFT_DEBRIS_CAP);
        let mut q = app.world_mut().query::<(&Transform, &Debris)>();
        for (t, d) in q.iter(app.world()) {
            assert!(t.translation.is_finite());
            for c in box_corners(t.translation, t.rotation, d.half_extents) {
                assert!(c.y >= -1e-3, "corner below ground: {c}");
            }
        }
    }

    #[test]
    fn particle_cap_is_enforced_and_particles_expire() {
        let mut app = app(hills);
        for i in 0..200 {
            app.world_mut().write_message(DebrisBurst {
                position: Vec3::new(i as f32 * 0.1, 2.0, 0.0),
                direction: Vec3::X,
                strength: 2.0,
                kind: BurstKind::Collapse,
            });
        }
        app.update();
        let n = count::<Particle>(&mut app);
        assert!(n > 100 && n <= MAX_PARTICLES, "{n} particles");
        for _ in 0..240 {
            app.update();
            assert!(count::<Particle>(&mut app) <= MAX_PARTICLES);
            let mut q = app.world_mut().query::<(&Transform, &Particle)>();
            for (t, _) in q.iter(app.world()) {
                assert!(t.translation.y >= hills(t.translation.x, t.translation.z) - 1e-3);
            }
        }
        assert_eq!(count::<Particle>(&mut app), 0, "all particles expired");
    }

    #[test]
    fn hard_landing_kicks_up_dust_and_blast_wakes_rubble() {
        let mut app = app(flat_ground);
        let mut d = brick();
        d.velocity = Vec3::new(0.0, -15.0, 0.0);
        let e = app
            .world_mut()
            .spawn((Transform::from_xyz(0.0, 3.0, 0.0), d))
            .id();
        for _ in 0..180 {
            app.update();
        }
        let d = app.world().get::<Debris>(e).expect("debris").clone();
        assert!(d.landed && d.sleeping);
        // Landing dust was spawned at some point (some may have expired already);
        // check via a fresh blast that wakes the sleeping brick.
        app.world_mut().write_message(DestroyAt {
            position: Vec3::new(-1.0, 0.0, 0.0),
            radius: 3.0,
            force: 20.0,
        });
        app.update();
        let d = app.world().get::<Debris>(e).expect("debris").clone();
        assert!(!d.sleeping);
        assert!(d.velocity.x > 0.0);
        for _ in 0..600 {
            app.update();
        }
        assert!(app.world().get::<Debris>(e).expect("debris").sleeping);
    }

    #[test]
    fn landing_dust_is_spawned() {
        let mut app = app(flat_ground);
        let mut d = brick();
        d.velocity = Vec3::new(0.0, -15.0, 0.0);
        app.world_mut()
            .spawn((Transform::from_xyz(0.0, 1.5, 0.0), d));
        let mut seen = 0;
        for _ in 0..30 {
            app.update();
            seen = seen.max(count::<Particle>(&mut app));
        }
        assert!(seen > 0, "landing dust");
    }

    #[test]
    fn slow_motion_slows_debris() {
        let fall = |speed: f32| {
            let mut app = app(flat_ground);
            app.world_mut()
                .resource_mut::<Time<Virtual>>()
                .set_relative_speed(speed);
            let e = app
                .world_mut()
                .spawn((Transform::from_xyz(0.0, 20.0, 0.0), brick()))
                .id();
            for _ in 0..30 {
                app.update();
            }
            20.0 - app.world().get::<Transform>(e).expect("tf").translation.y
        };
        let normal = fall(1.0);
        let slow = fall(0.25);
        assert!(normal > 3.0 * slow, "normal {normal} vs slow-mo {slow}");
    }

    #[test]
    fn rubble_piles_instead_of_overlapping() {
        let mut app = app(flat_ground);
        let mut ids = Vec::new();
        for k in 0..6 {
            let d = Debris::new(Vec3::ZERO, Vec3::ZERO, Vec3::splat(0.25), 10.0, Vec3::ONE);
            ids.push(
                app.world_mut()
                    .spawn((Transform::from_xyz(0.0, 1.0 + k as f32 * 0.8, 0.0), d))
                    .id(),
            );
        }
        for _ in 0..900 {
            app.update();
        }
        let ys: Vec<f32> = ids
            .iter()
            .map(|e| app.world().get::<Transform>(*e).expect("tf").translation.y)
            .collect();
        let max_y = ys.iter().cloned().fold(0.0, f32::max);
        assert!(max_y > 0.6, "something sits on top of the pile ({ys:?})");
        for e in &ids {
            assert!(app.world().get::<Debris>(*e).expect("d").sleeping);
        }
    }

    #[test]
    fn rubble_drops_when_its_support_goes() {
        let mut app = app(flat_ground);
        let he = Vec3::splat(0.25);
        let low = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 0.3, 0.0),
                Debris::new(Vec3::ZERO, Vec3::ZERO, he, 10.0, Vec3::ONE),
            ))
            .id();
        let high = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 1.2, 0.0),
                Debris::new(Vec3::ZERO, Vec3::ZERO, he, 10.0, Vec3::ONE),
            ))
            .id();
        for _ in 0..300 {
            app.update();
        }
        let y = |app: &App, e: Entity| app.world().get::<Transform>(e).expect("tf").translation.y;
        assert!(y(&app, high) > 0.6, "stacked: {}", y(&app, high));
        assert!(app.world().get::<Debris>(high).expect("d").sleeping);
        app.world_mut().entity_mut(low).despawn();
        for _ in 0..300 {
            app.update();
        }
        assert!(
            (y(&app, high) - 0.25).abs() < 0.05,
            "fell to the ground: {}",
            y(&app, high)
        );
        assert!(app.world().get::<Debris>(high).expect("d").sleeping);
    }
}
