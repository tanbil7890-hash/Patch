//! Beyond the patrol perimeter the canal forks through four sugar counties.
//! One patch per county tile, with shared edges and no per-tree entities.
use super::{Batch, Dice, INNER, OPEN_SKIRT, Outskirts, blend, canal, ease, pigment};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(crate) fn district(p: Vec3) -> &'static str {
    if p.x.abs().max(p.z.abs()) < INNER {
        "Open skies"
    } else if p.x.abs() < 125. {
        if p.z < 0. { "Mint Sound" } else { "Rose Delta" }
    } else {
        match (p.x < 0., p.z < 0.) {
            (true, true) => "Sugar Alps",
            (false, true) => "Pear Vale",
            (true, false) => "Plum Wood",
            (false, false) => "Honey Hills",
        }
    }
}

fn channel(x: f32, z: f32) -> f32 {
    let main = 93. * (z * 0.0062).sin() - 25. * (z * 0.015).cos();
    let tide = 24. + 54. * (0.0039 * z + 0.6).cos().powi(6);
    let broad = (x - main).abs() - tide;
    let river = if x.abs() < 250. && z.abs() < 476. {
        let (old, width) = canal(z);
        // Interpolate the banks together so separated bends cannot pinch
        // the channel closed halfway between the valley and the sound.
        let t = ease((z.abs() - INNER) / 116.);
        (x - blend(old, main, t)).abs() - blend(width, tide, t)
    } else {
        broad
    };
    // The delta and the northern loch have dry islands, joined to the banks
    // by gentle sandy shallows. All water is one continuous level.
    let delta = (z - 748. - 92. * (x * 0.006).sin() + x * 0.18).abs() - 29.;
    let loch = Vec2::new((x + 775.) * 0.68, z + 780.).length()
        - 149.
        - 23. * (x * 0.022 + z * 0.013).cos();
    let island = 49. - Vec2::new(x + 742., z + 778.).length();
    river.min(delta).min(loch.max(island))
}

// One deterministic surface for the mesh, chase camera and gameplay checks.
// The high ridges live inland, with low ground around each river and lake.
pub(super) fn land(x: f32, z: f32) -> f32 {
    let edge = x.abs().max(z.abs());
    if edge > OPEN_SKIRT {
        return -3.;
    }
    let coast = 1470. - edge + 65. * (x * 0.011 - z * 0.007).cos();
    let d = channel(x, z).min(coast);
    let hill = 0.45
        + 0.24 * (x * 0.018 + z * 0.012).sin()
        + 0.21 * (z * 0.024 - x * 0.007).cos()
        + 0.10 * (x * 0.043 + z * 0.033).cos();
    let alps = ease((-x - 225.) / 370.) * ease((-z - 245.) / 300.);
    let ridges = 0.5 + 0.5 * (x * 0.019 - z * 0.013).cos();
    let hills = 6. + hill * hill * 30. + alps * (8. + ridges * 26.);
    let y = blend(1.35, hills, ease((d - 4.) / 61.));
    blend(-3., y, ease((d + 10.) / 15.))
}

pub(super) fn color(x: f32, z: f32, y: f32) -> Vec3 {
    let cold = ease((-z - 180.) / 415.);
    let west = ease((138. - x) / 285.);
    let hue = pigment(0xd89967)
        .lerp(pigment(0xac6e89), west)
        .lerp(pigment(0x87ba94).lerp(pigment(0x7585ae), west), cold);
    // Soft-edged berry, mint and caramel parcels, bent along the contours.
    let u = x + 22. * (z * 0.012).sin() + 0.18 * z;
    let v = z + 19. * (x * 0.016 + z * 0.006).sin();
    let hedges = (u.rem_euclid(89.) - 44.5)
        .abs()
        .max((v.rem_euclid(89.) - 44.5).abs());
    let parcel = ((u / 89.).floor() * 3.3 + (v / 89.).floor() * 7.6).sin();
    let furrows = 0.92 + 0.08 * (u * 0.23 + v * 0.065).cos();
    let crop = hue.lerp(pigment(0xf4cb8b), 0.32 + 0.29 * parcel) * furrows;
    let heather = pigment(0x548888).lerp(hue, 0.3 + 0.21 * (u * 0.055).sin());
    let slope = heather.lerp(crop, ease((44. - hedges) * 0.08) * ease((33. - y) / 17.));
    let ice = ease((y - 38. + (u * 0.042).cos() * 2.) / 13.);
    pigment(0xe9bc93)
        .lerp(slope, ease((y - 0.2) / 3.4))
        .lerp(pigment(0xfcebe5), ice)
}

// All the regular tiles use the same spacing along a shared side. The
// innermost strip meets the higher resolution patrol mesh at a nine metre
// pitch. Interpolate that exact polyline at the old high-detail vertices.
fn vertex(x: f32, z: f32) -> (Vec3, Vec3, Vec3) {
    let y = land(x, z);
    let n = Vec3::new(
        land(x - 2., z) - land(x + 2., z),
        4.,
        land(x, z - 2.) - land(x, z + 2.),
    )
    .normalize();
    (Vec3::new(x, y, z), n, color(x, z, y) * (0.62 + 0.38 * n.y))
}

pub(super) fn edge(x: f32, z: f32) -> (Vec3, Vec3, Vec3) {
    let along_x = z.abs() >= x.abs();
    let coord = if along_x { x } else { z };
    let a = (coord / 9.).floor() * 9.;
    let at = |s| {
        if along_x {
            vertex(s, z.signum() * INNER)
        } else {
            vertex(x.signum() * INNER, s)
        }
    };
    let (p, n, c) = at(a);
    let (q, m, d) = at(a + 9.);
    let t = (coord - a) / 9.;
    (p.lerp(q, t), n.lerp(m, t).normalize(), c.lerp(d, t))
}

#[derive(Clone, Copy)]
struct Hamlet {
    center: Vec2,
    stripe: u32,
    mill: bool,
    angle: f32,
}

impl Hamlet {
    fn at(i: i32, j: i32) -> Option<Self> {
        if !(-8..=8).contains(&i) || !(-8..=8).contains(&j) {
            return None;
        }
        let mut die = Dice(0x5a94_6bee ^ ((i + 11) as u64 * 2371 + (j + 11) as u64 * 697));
        let center = Vec2::new(
            i as f32 * 170. + die.range(-26., 26.),
            j as f32 * 170. + die.range(-26., 26.),
        );
        if center.abs().max_element() < INNER + 48. || land(center.x, center.y) < 5.5 {
            return None;
        }
        Some(Self {
            center,
            stripe: die.pick(&[0xbc586c, 0x478e90, 0xbc7245, 0x76588c, 0x506590]),
            mill: (i - j).rem_euclid(3) == 0,
            angle: die.unit() * TAU,
        })
    }

    fn cottage(self, k: usize) -> Option<Vec3> {
        let (s, c) = (self.angle + k as f32 * 1.06).sin_cos();
        let p = self.center + Vec2::new(s, c) * (21. + (k % 2) as f32 * 10.);
        let y = land(p.x, p.y);
        (y > 2.).then_some(Vec3::new(p.x, y, p.y))
    }
}

// Villages fit inside 85 m of a deterministic cell centre. Collision lookup
// visits one cell and ignores all distant props, independent of map area.
pub(super) fn rooftops(x: f32, z: f32, mut y: f32) -> f32 {
    let cell = (Vec2::new(x, z) / 170.).round().as_ivec2();
    let Some(town) = Hamlet::at(cell.x, cell.y) else {
        return y;
    };
    let d = Vec2::new(x, z).distance(town.center);
    if d < 8. {
        y = y.max(land(town.center.x, town.center.y) + if town.mill { 32. } else { 28. });
    }
    if (14. ..38.).contains(&d) {
        for k in 0..6 {
            if let Some(p) = town.cottage(k) {
                if p.xz().distance_squared(Vec2::new(x, z)) < 35. {
                    y = y.max(p.y + 9.);
                }
            }
        }
    }
    y
}

fn hut(batch: &mut Batch, p: Vec3, angle: f32, frosting: u32) {
    let rot = Quat::from_rotation_y(angle);
    let at = |x, y, z| p + rot * Vec3::new(x, y, z);
    batch.box_at(at(0., 0., 0.), Vec3::new(8., 10., 7.), rot, 0xd29267);
    batch.box_at(at(0., 5.1, 0.), Vec3::new(9., 0.6, 8.), rot, 0xffe9c7);
    for side in [-1., 1.] {
        batch.box_at(
            at(2.16 * side, 6.82, 0.),
            Vec3::new(5.7, 0.9, 8.5),
            rot * Quat::from_rotation_z(-0.63 * side),
            frosting,
        );
        batch.box_at(
            at(side * 1.99, 3.35, 3.52),
            Vec3::new(1.8, 1.56, 0.2),
            rot,
            0xffdf83,
        );
    }
    batch.box_at(at(0., 2., 3.56), Vec3::new(1.48, 4., 0.25), rot, 0x593344);
}

fn tower(b: &mut Batch, t: Hamlet) {
    let p = Vec3::new(t.center.x, land(t.center.x, t.center.y), t.center.y);
    let top = |height| p + Vec3::Y * height;
    let cream = 0xffe5bd;
    for band in 0..6 {
        let h = band as f32;
        let color = pigment(if band % 2 == 0 { t.stripe } else { cream });
        b.patch(9, 1, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let r = 6. - 0.4 * (h + v);
            (
                top((h + v) * 4. - 4.) + Vec3::new(r * c, 0., r * s),
                Vec3::new(c, 0.1, s).normalize(),
                color,
            )
        });
    }
    b.rod(top(19.8), top(21.), 5.4, 0x664252);
    b.rod(top(21.), top(24.2), 3.7, 0xffcc72);
    b.sweet(
        top(24.2),
        Vec3::new(5.3, 3.6, 5.3),
        Quat::IDENTITY,
        pigment(t.stripe),
        8,
    );
    if t.mill {
        let yaw = Quat::from_rotation_y(t.angle);
        let hub = top(18.) + yaw * Vec3::Z * 6.;
        for i in 0..4 {
            let rot = yaw * Quat::from_rotation_z(i as f32 * FRAC_PI_2 + 0.4);
            b.box_at(
                hub + rot * Vec3::Y * 7.,
                Vec3::new(0.69, 14., 0.6),
                rot,
                0x663b45,
            );
            b.box_at(
                hub + rot * Vec3::new(1.66, 9., 0.),
                Vec3::new(3., 10., 0.5),
                rot,
                cream,
            );
            for y in [6., 10., 13.] {
                b.box_at(
                    hub + rot * Vec3::new(1.66, y, 0.),
                    Vec3::new(3.1, 0.76, 0.63),
                    rot,
                    t.stripe,
                );
            }
        }
        b.sweet(hub, Vec3::splat(1.94), yaw, pigment(0xe9a64d), 8);
    }
}

// Layered icing on little firs in the west. The eastern fruit is round,
// often arranged in alternating rows of pear and apricot.
fn orchard(b: &mut Batch, p: Vec2, die: &mut Dice) {
    let conifers = p.x < 0.;
    let tint = if conifers {
        die.pick(&[0x39776d, 0x44627b, 0x487f81])
    } else {
        die.pick(&[0xda9875, 0xda7d8e, 0xb5be7c, 0xe8b160])
    };
    let icing = pigment(if p.y < -350. { 0xffedd4 } else { 0x98c2ad });
    for k in 0..8 {
        let (s, c) = (k as f32 * 2.4).sin_cos();
        let d = if conifers {
            Vec2::new(s, c) * (k as f32).sqrt() * 8.
        } else {
            Vec2::new((k / 2) as f32 - 1.5, (k % 2) as f32 - 0.5) * 11.
        };
        let q = p + d;
        let y = land(q.x, q.y);
        if y < 2. {
            continue;
        }
        let pos = Vec3::new(q.x, y, q.y);
        let h = die.range(7., 13.);
        let col = pigment(tint) * die.range(0.82, 1.14);
        if conifers {
            for (base, r, shade) in [(-0.22, 0.49, col), (0.28, 0.38, col.lerp(icing, 0.6))] {
                b.patch(6, 1, |u, v| {
                    let (s, c) = (TAU * u).sin_cos();
                    let radius = (1. - 0.96 * v) * r;
                    let local = Vec3::new(c * radius, base + 0.72 * v, s * radius);
                    (
                        pos + local * h,
                        Vec3::new(c, r / 0.72, s).normalize(),
                        shade * (0.6 + v * 0.5),
                    )
                });
            }
        } else {
            b.sweet(
                pos + Vec3::Y * h * 0.30,
                Vec3::new(4.8, h * 0.55, 4.8),
                Quat::IDENTITY,
                col,
                6,
            );
        }
    }
}

// Ochre envelopes with vertical striped gores and little wicker baskets.
// These are well above the ordinary survey circuit.
fn balloon(b: &mut Batch, p: Vec3, stripe: u32) {
    b.patch(24, 8, |u, v| {
        let (s, c) = (TAU * u).sin_cos();
        let (a, r) = ((v - 0.5) * 3.06).sin_cos();
        let w = r * (10. + 2.3 * a);
        let tint = pigment(stripe).lerp(pigment(0xffeecb), 0.48 + 0.47 * (TAU * u * 8.).cos());
        (
            p + Vec3::new(w * c, a * 13., w * s),
            Vec3::new(r * c, a * 0.8 - r * 0.16, r * s).normalize(),
            tint,
        )
    });
    for d in [-1., 1.] {
        b.rod(
            p + Vec3::new(d * 3.4, -11., 0.),
            p + Vec3::new(d * 1.4, -16., 0.),
            0.22,
            0x684055,
        );
    }
    b.box_at(
        p - Vec3::Y * 17.,
        Vec3::new(4., 3., 3.),
        Quat::IDENTITY,
        0xaf754d,
    );
}

fn bounds(i: i32) -> (f32, f32, u32) {
    if i == 0 {
        return (-INNER, INNER, 80);
    }
    let span = (OPEN_SKIRT - INNER) * 0.25;
    let near = INNER + span * (i.abs() - 1) as f32;
    let n = if i.abs() == 4 { 16 } else { 34 };
    if i < 0 {
        (-near - span, -near, n)
    } else {
        (near, near + span, n)
    }
}

fn terrain(i: i32, j: i32) -> Batch {
    let mut b = Batch::default();
    let (x0, x1, nx) = bounds(i);
    let (z0, z1, nz) = bounds(j);
    b.patch(nx, nz, |u, v| vertex(blend(x0, x1, u), blend(z0, z1, v)));
    // Low flat water cuts through the bank mesh, so no transparent shell or
    // per-frame water simulation is needed for the branching river network.
    b.patch(nx / 2, nz / 2, |u, v| {
        let x = blend(x0, x1, u);
        let z = blend(z0, z1, v);
        let wave =
            0.5 + 0.25 * (x * 0.041 - z * 0.075).cos() + 0.17 * (x * 0.014 + z * 0.025).sin();
        let water = pigment(0x276387).lerp(pigment(0x6ac6bb), wave);
        (Vec3::new(x, 0.045, z), Vec3::Y, water)
    });
    b
}

pub(super) fn build(mut tile: impl FnMut(&'static str, Batch, Outskirts)) {
    let mut sky = Batch::default();
    let mut die = Dice(0xf123_84e7);
    for i in -4i32..=4 {
        for j in -4i32..=4 {
            let layer = i.abs().max(j.abs());
            if layer == 0 {
                continue;
            }
            let kind = if layer == 1 {
                Outskirts::Shared
            } else {
                Outskirts::County
            };
            tile("Sugar counties", terrain(i, j), kind);
            if layer > 3 {
                continue;
            }

            let (x0, x1, _) = bounds(i);
            let (z0, z1, _) = bounds(j);
            let mut props = Batch::default();
            for a in -8..=8 {
                for b in -8..=8 {
                    let x = 170. * a as f32;
                    let z = 170. * b as f32;
                    if !(x0..x1).contains(&x) || !(z0..z1).contains(&z) {
                        continue;
                    }
                    if let Some(town) = Hamlet::at(a, b) {
                        tower(&mut props, town);
                        for k in 0..6 {
                            if let Some(p) = town.cottage(k) {
                                hut(&mut props, p, k as f32 * 1.06 + town.angle, town.stripe);
                            }
                        }
                    }
                    for sign in [-1., 1.] {
                        let p = Vec2::new(x + sign * die.range(50., 77.), z + die.range(51., 83.));
                        if p.abs().max_element() > INNER + 24. {
                            orchard(&mut props, p, &mut die);
                        }
                    }
                }
            }
            if die.unit() < 0.42 {
                let p = Vec3::new(die.range(x0, x1), die.range(135., 194.), die.range(z0, z1));
                balloon(&mut sky, p, die.pick(&[0x9e4668, 0x528885, 0xc8835c]));
            }
            for _ in 0..3 {
                let center = Vec3::new(die.range(x0, x1), die.range(172., 294.), die.range(z0, z1));
                for s in -2i32..=2 {
                    let r = (21. - s.abs() as f32 * 5.) * die.range(0.8, 1.14);
                    let p = center + Vec3::new(s as f32 * 19., r * 0.55, 0.);
                    sky.sweet(
                        p,
                        Vec3::new(r * 1.58, r * 0.64, r),
                        Quat::IDENTITY,
                        pigment(0xffedef) * 1.33,
                        8,
                    );
                }
            }
            tile("Beacon villages", props, Outskirts::County);
        }
    }
    tile("High cotton", sky, Outskirts::County);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battlefield::{elevation, soil};

    #[test]
    fn counties_share_the_inner_tile_edges_and_leave_room_to_fly() {
        for i in -40..=40 {
            for s in [-INNER, INNER] {
                let p = i as f32 * 9.;
                for (x, z) in [(p, s), (s, p)] {
                    assert!(edge(x, z).0.distance(vertex(x, z).0) < 0.001);
                    assert_eq!(soil(x, z), land(x, z));
                }
            }
        }
        for i in -62..=62 {
            for j in -62..=62 {
                let (x, z) = (i as f32 * 20., j as f32 * 20.);
                let floor = elevation(x, z);
                assert!(floor.is_finite() && floor >= 0. && floor < 108.);
            }
        }
    }
}
