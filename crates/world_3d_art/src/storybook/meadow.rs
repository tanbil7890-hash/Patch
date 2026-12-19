//! The road to the refinery. Props take the place of portraits in close shots.
use crate::geometry::{pigment, Batch, Dice};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const INK: u32 = 0x322639;
const IRON: u32 = 0x47425c;
const COPPER: u32 = 0xc77a56;
const BRASS: u32 = 0xe8b574;
const BISCUIT: u32 = 0x975958;
const ICING: u32 = 0xf3dccc;
const GLAZE: u32 = 0xff90ae;
const MINT: u32 = 0x81b3ac;
const WICK: u32 = 0xffbe78;
const VIOLET: u32 = 0x776184;
const BLUE: u32 = 0x5a8197;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn block(b: &mut Batch, p: Vec3, x: f32, y: f32, z: f32, color: u32) {
    b.box_at(p, v(x, y, z), Quat::IDENTITY, color);
}

fn beam(b: &mut Batch, a: Vec3, end: Vec3, w: f32, depth: f32, col: u32) {
    let axis = end - a;
    b.box_at(
        a.lerp(end, 0.5),
        v(w, axis.length(), depth),
        Quat::from_rotation_arc(Vec3::Y, axis.normalize()),
        col,
    );
}

fn bead(b: &mut Batch, p: Vec3, r: f32, col: u32) {
    b.sweet(p, Vec3::splat(r), Quat::IDENTITY, pigment(col), 7);
}

fn glow(b: &mut Batch, p: Vec3, r: Vec3, color: u32) {
    b.sweet(p, r, Quat::IDENTITY, pigment(color) * 2.6, 10);
}

// Turn a profile of (height, radius) pairs around the vertical axis.
fn turn(b: &mut Batch, p: Vec3, profile: &[(f32, f32)], col: u32) {
    let tint = pigment(col);
    let last = profile.len() - 1;
    b.patch(24, last as u32, |u, t| {
        let j = (t * last as f32).round() as usize;
        let (h, r) = profile[j];
        let (lo, a) = profile[j.saturating_sub(1)];
        let (hi, d) = profile[(j + 1).min(last)];
        let (s, c) = (u * TAU).sin_cos();
        let n = v(c * (hi - lo), a - d, s * (hi - lo)).normalize_or(Vec3::Y);
        (p + v(c * r, h, s * r), n, tint * (0.78 + 0.22 * t))
    });
}

fn hoop(b: &mut Batch, p: Vec3, r: f32, wire: f32, col: u32) {
    let tint = pigment(col);
    b.patch(26, 6, |u, t| {
        let (s, c) = (u * TAU).sin_cos();
        let (y, a) = (t * TAU).sin_cos();
        let n = v(a * c, y, a * s);
        (p + v(c * r, 0., s * r) + wire * n, n, tint)
    });
}

fn wire(b: &mut Batch, a: Vec3, end: Vec3, dip: f32) {
    let pt = |u: f32| a.lerp(end, u) - Vec3::Y * (4. * dip * u * (1. - u));
    for i in 0..12 {
        b.rod(pt(i as f32 / 12.), pt((i + 1) as f32 / 12.), 0.022, INK);
    }
}

fn panes(b: &mut Batch, l: &mut Batch, p: Vec3, w: f32, h: f32, color: u32) {
    block(b, p, w + 0.22, h + 0.24, 0.22, INK);
    block(l, p + Vec3::Z * 0.12, w, h, 0.055, color);
    block(b, p + Vec3::Z * 0.155, 0.071, h, 0.075, IRON);
    block(b, p + v(0., h * 0.12, 0.16), w, 0.069, 0.08, IRON);
    block(
        b,
        p + v(0., -h * 0.5 - 0.11, 0.12),
        w + 0.42,
        0.16,
        0.34,
        COPPER,
    );
}

fn crate_box(b: &mut Batch, p: Vec3) {
    block(b, p + Vec3::Y * 0.54, 1.44, 1.08, 1.1, 0x985c46);
    for h in [0.13, 0.95] {
        block(b, p + Vec3::Y * h, 1.56, 0.18, 1.21, 0xd59563);
    }
    for s in [-1., 1.] {
        beam(
            b,
            p + v(-0.65 * s, 0.17, 0.57),
            p + v(0.65 * s, 0.91, 0.57),
            0.11,
            0.08,
            0xc48056,
        );
    }
}

// Two charcoal sketches on the same crimped wrapper, next to the burnt match.
fn wrapper(b: &mut Batch, p: Vec3, drone: bool) {
    let rot = Quat::from_rotation_z(-0.09) * Quat::from_rotation_x(-0.34);
    let at = |x: f32, y: f32, z: f32| p + rot * v(x, y, z);
    for k in 0..3 {
        let d = k as f32;
        b.box_at(
            at(0.04 * d, -0.035 * d, -0.03 * d),
            v(1.72, 1.16, 0.025),
            rot * Quat::from_rotation_z(0.065 * d),
            [0xf7d29a, 0xc27968, 0x904755][k],
        );
    }
    for side in [-1., 1.] {
        b.box_at(
            at(side * 0.755, 0., 0.016),
            v(0.055, 1.16, 0.014),
            rot,
            0xb45558,
        );
        for i in 0..11 {
            b.box_at(
                at(side * 0.82, i as f32 * 0.105 - 0.51, 0.018),
                v(0.068, 0.022, 0.014),
                rot,
                COPPER,
            );
        }
    }
    let stroke = |b: &mut Batch, x, y, a, d| b.rod(at(x, y, 0.029), at(a, d, 0.029), 0.013, INK);
    stroke(b, -0.62, -0.34, 0.61, -0.32);
    if drone {
        for i in -2..=2 {
            let x = i as f32 * 0.245;
            stroke(b, x - 0.08, -0.16, x + 0.09, -0.16);
            stroke(b, x - 0.08, -0.16, x - 0.05, -0.32);
            stroke(b, x + 0.09, -0.16, x + 0.06, -0.32);
        }
        stroke(b, -0.23, 0.39, 0., 0.04);
        stroke(b, 0., 0.04, 0.23, 0.39);
        stroke(b, -0.23, 0.39, 0.23, 0.39);
        stroke(b, -0.12, 0.16, 0.12, 0.16);
    } else {
        for i in 0..4 {
            let x = i as f32 * 0.24 - 0.59;
            stroke(b, x, -0.33, x, 0.);
            stroke(b, x, 0., x + 0.24, -0.10);
            b.box_at(at(x + 0.12, -0.2, 0.024), v(0.07, 0.09, 0.013), rot, INK);
        }
        for x in [-0.41, -0.29, 0., 0.10] {
            stroke(b, x, -0.05, x, 0.28);
        }
        for x in [0.36, 0.56] {
            stroke(b, x, -0.31, x + 0.04, 0.19);
        }
        stroke(b, 0.32, 0.18, 0.47, 0.37);
        stroke(b, 0.47, 0.37, 0.65, 0.19);
        b.sweet(
            at(-0.14, 0.39, 0.02),
            v(0.066, 0.066, 0.02),
            rot,
            pigment(INK),
            12,
        );
    }
    let tip = at(1.02, -0.04, 0.);
    b.rod(at(0.81, -0.56, 0.), tip, 0.025, BRASS);
    bead(b, tip, 0.042, INK);
}

fn cottage(b: &mut Batch, l: &mut Batch, p: Vec3, paint: u32, abandoned: bool) {
    block(b, p + Vec3::Y * 1.28, 4.8, 2.6, 3.45, paint);
    block(b, p + Vec3::Y * 0.19, 5., 0.38, 3.68, BISCUIT);
    for i in 0..12 {
        let h = i as f32 / 12.;
        block(
            b,
            p + Vec3::Y * (2.67 + 1.78 * h),
            4.82 * (1. - h),
            0.17,
            3.4,
            paint,
        );
    }
    for s in [-1., 1.] {
        let a = p + v(0., 4.56, 0.);
        let end = p + v(s * 2.89, 2.39, 0.);
        beam(b, a, end, 0.42, 4.18, INK);
        beam(
            b,
            a + Vec3::Y * 0.24,
            end + Vec3::Y * 0.24,
            0.29,
            4.24,
            ICING,
        );
        for i in 0..10 {
            let q = a.lerp(end, (i as f32 + 0.5) * 0.10) + v(0., 0.16, 2.1);
            b.sweet(q, v(0.22, 0.24, 0.13), Quat::IDENTITY, pigment(ICING), 7);
        }
        panes(
            b,
            l,
            p + v(1.48 * s, 1.43, 1.77),
            0.81,
            1.,
            if abandoned { 0x846370 } else { WICK },
        );
        b.rod(
            p + v(s * 2.33, 0., 1.71),
            p + v(s * 2.33, 2.38, 1.71),
            0.09,
            BRASS,
        );
    }
    let front = p + Vec3::Z * 1.79;
    block(b, front + Vec3::Y * 1.04, 1.15, 2.08, 0.13, INK);
    b.candy(front + Vec3::Y * 2.01, v(0.58, 0.42, 0.09), INK);
    let rot = Quat::from_rotation_y(if abandoned { 1.13 } else { 0. });
    let hinge = front + v(0.54, 1.08, 0.1);
    b.box_at(
        hinge - rot * Vec3::X * 0.52,
        v(1.04, 1.99, 0.13),
        rot,
        0x4d7383,
    );
    bead(b, hinge + rot * v(-0.89, 0., 0.12), 0.079, BRASS);
    b.candy(front + v(0., 3.22, 0.1), v(0.44, 0.44, 0.13), BRASS);
    glow(l, front + v(0., 3.22, 0.19), v(0.33, 0.33, 0.11), WICK);
    for i in 0..3 {
        let t = i as f32;
        block(
            b,
            p + v(0., 0.22 - t * 0.07, 2.02 + t * 0.35),
            1.44 + t * 0.24,
            0.18,
            0.41,
            COPPER,
        );
    }
    let chimney = p + v(-1.58, 3.98, -0.28);
    block(b, chimney, 0.58, 2.16, 0.66, BISCUIT);
    block(b, chimney + Vec3::Y * 1.04, 0.73, 0.2, 0.82, ICING);
}

fn refinery(b: &mut Batch, l: &mut Batch, p: Vec3) {
    for i in 0..4 {
        let d = i as f32;
        let base = p + v(d * 5.2 - 7.8, 0., -0.75 * d);
        block(
            b,
            base + Vec3::Y * 2.75,
            5.2,
            5.5,
            4.8,
            [BISCUIT, 0x9a686b, BLUE, BISCUIT][i],
        );
        for j in -1..=1 {
            panes(
                b,
                l,
                base + v(j as f32 * 1.54, 3.93, 2.46),
                0.94,
                1.71,
                if j == 0 { 0xf69566 } else { 0xffda9e },
            );
        }
        beam(
            b,
            base + v(-2.8, 5.47, 0.),
            base + v(2.8, 6.83, 0.),
            0.34,
            5.26,
            IRON,
        );
        beam(
            b,
            base + v(-2.8, 5.66, 0.),
            base + v(2.8, 7.02, 0.),
            0.12,
            5.37,
            BLUE,
        );
        block(b, base + v(2.41, 6.03, 0.), 0.23, 1.55, 4.8, COPPER);
        let stack = base + v(-0.64, 0., -0.83);
        let h = [10., 14.2, 12.5, 10.9][i];
        turn(
            b,
            stack,
            &[(5., 0.91), (h, 0.59), (h + 0.08, 0.59)],
            0x824c54,
        );
        for j in 0..4 {
            let y = j as f32 * 0.82;
            hoop(
                b,
                stack + Vec3::Y * (h - y),
                0.64 + y * 0.032,
                0.13,
                if j % 2 == 0 { BRASS } else { ICING },
            );
        }
        for j in 0..6 {
            let u = j as f32;
            b.sweet(
                stack + v(0.29 * u * u / 3., h + 0.55 + 0.79 * u, 0.),
                v(1.34, 1.12, 1.) * (0.42 + 0.14 * u),
                Quat::IDENTITY,
                pigment(0xb49dba),
                9,
            );
        }
    }
    let tower = p + v(3.9, 0., 3.2);
    for s in [-1., 1.] {
        beam(
            b,
            tower + Vec3::X * s,
            tower + v(0.64 + s * 0.91, 9.46, 0.),
            0.22,
            0.43,
            INK,
        );
        beam(
            b,
            tower + v(s, 1., 0.),
            tower + v(0.52 - s, 6.3, 0.),
            0.17,
            0.23,
            COPPER,
        );
        beam(
            b,
            tower + v(0.62, 10.53, 0.),
            tower + v(0.62 + s * 1.46, 9.34, 0.),
            0.29,
            2.26,
            BLUE,
        );
    }
    block(b, tower + v(0.42, 6.85, 0.), 2.8, 0.31, 2.6, IRON);
    let bell = tower + v(0.61, 7.41, 0.);
    b.rod(bell + Vec3::Y, bell + Vec3::Y * 2.47, 0.12, INK);
    turn(
        b,
        bell,
        &[
            (0., 0.86),
            (0.16, 0.87),
            (0.32, 0.66),
            (1.12, 0.53),
            (1.36, 0.41),
            (1.48, 0.),
        ],
        BRASS,
    );
    hoop(b, bell + Vec3::Y * 0.2, 0.79, 0.067, COPPER);
    bead(b, bell - Vec3::Y * 0.05, 0.24, COPPER);
    // Conveyor and hand-sorted crystals.
    let belt = p + v(-1., 1.09, 5.06);
    block(b, belt, 18., 0.4, 1.06, INK);
    for i in 0..27 {
        let q = belt + Vec3::X * ((i as f32 - 13.) * 0.65);
        block(b, q + Vec3::Y * 0.21, 0.58, 0.11, 1.19, IRON);
        bead(b, q + Vec3::Z * 0.54, 0.11, BRASS);
        if i % 2 == 0 {
            b.box_at(
                q + Vec3::Y * 0.41,
                v(0.36, 0.36, 0.36),
                Quat::from_rotation_z(0.58),
                [MINT, GLAZE, ICING][i % 3],
            );
        }
        if i % 4 == 0 {
            block(b, q - Vec3::Y * 0.56, 0.18, 1.1, 0.84, COPPER);
        }
    }
    for i in 0..3 {
        let q = p + v(6.5 + i as f32 * 1.34, 0., 6.);
        turn(
            b,
            q,
            &[(0., 0.5), (0.77, 0.58), (1.41, 0.51), (1.42, 0.)],
            0x754251,
        );
        for h in [0.12, 0.72, 1.29] {
            hoop(b, q + Vec3::Y * h, 0.54, 0.062, COPPER);
        }
    }
    wrapper(b, p + v(7.84, 1.97, 6.16), false);
}

fn flats(b: &mut Batch, l: &mut Batch) {
    let mut rng = Dice(0x8895317);
    // A scalloped procession of sugar hills framing the distant chimneys.
    for i in 0..23 {
        let a = i as f32 * 0.184 - 2.;
        let base = v(46. * a.sin(), -1., -49. * a.cos());
        b.sweet(
            base,
            v(10., rng.range(6., 15.), 9.),
            Quat::IDENTITY,
            pigment(rng.pick(&[0x875775, 0x557982, 0xb57581, 0x728aa0])),
            15,
        );
    }
    b.patch(5, 78, |u, t| {
        let z = 15. - 54. * t;
        let x = 1.2 + 2.2 * (z * 0.21).sin() + (0.5 - u) * 3.41;
        (
            v(x, 0.041 + 0.028 * (PI * u).sin(), z),
            Vec3::Y,
            pigment(0xbc8275) * (0.70 + 0.27 * (PI * u).sin()),
        )
    });
    for i in 0..80 {
        let x = rng.range(-24., 26.);
        let z = rng.range(-28., 10.);
        if (x > -21. && x < 19. && z < -13.)
            || x.abs() < 4.6
            || (x < 0. && x > -11. && z > -12.)
            || (z > -7. && x < 18.)
        {
            continue;
        }
        let size = rng.range(0.59, 2.08);
        gumdrop(b, l, v(x, 0., z), size, i % 2 == 0, x > 3.9);
    }
    for (x, z, r, green) in [
        (5.3, -3., 1.12, true),
        (8., -4.35, 1.5, false),
        (11., -4., 1.28, true),
        (14., -2., 1.62, true),
        (5.7, 1.2, 0.79, false),
        (12.1, 1., 0.94, false),
    ] {
        gumdrop(b, l, v(x, 0., z), r, green, true);
    }
    b.rod(v(4.22, 0.11, 8.), v(3.82, 0.11, -15.), 0.13, GLAZE);
    for _ in 0..108 {
        let p = v(rng.range(-14., 18.), 0.047, rng.range(-14., 6.));
        let col = rng.pick(&[ICING, GLAZE, 0xead183, MINT]);
        b.sweet(
            p,
            v(0.14, 0.074, 0.083),
            Quat::from_rotation_y(rng.range(-PI, PI)),
            pigment(col),
            6,
        );
    }
    cottage(b, l, v(-6.3, 0., -6.8), 0x557b8c, true);
    for (i, x) in [-18., -12., -6., 0.].into_iter().enumerate() {
        cottage(
            b,
            l,
            v(x, 0., -17. - i as f32 * 0.62),
            if i % 2 == 0 { 0xba7279 } else { BLUE },
            false,
        );
    }
    let a = v(-10.1, 2.56, -2.35);
    let end = v(-5.98, 2.32, -2.15);
    for q in [a, end] {
        b.rod(q * v(1., 0., 1.), q + Vec3::Y * 0.12, 0.065, INK);
        bead(b, q + Vec3::Y * 0.13, 0.105, BRASS);
    }
    wire(b, a, end, 0.29);
    for i in 0..2 {
        let q = a.lerp(end, 0.36 + i as f32 * 0.14) - Vec3::Y * 0.28;
        block(b, q - Vec3::Y * 0.34, 0.27, 0.71, 0.08, MINT);
        b.candy(q + v(0.09, -0.67, 0.), v(0.23, 0.14, 0.091), MINT);
        for h in [0.06, 0.19] {
            block(b, q - Vec3::Y * h, 0.28, 0.065, 0.087, ICING);
        }
        block(b, q + v(0., 0., 0.071), 0.061, 0.19, 0.046, BRASS);
    }
    refinery(b, l, v(7.6, 0., -30.));
    // A little steel soup ladle, bent halfway up its wooden handle.
    for i in 0..23 {
        let x = rng.range(-3.2, 3.2);
        b.candy(
            v(x, 0., rng.range(-1.75, 0.45)),
            v(1.09, rng.range(0.27, 0.73), 0.97),
            0xedacc1,
        );
        if i % 2 == 0 {
            b.candy(v(x, 0., 1.65), v(0.57, 0.16, 0.43), 0xe88ca7);
        }
    }
    b.candy(v(0., 0., 0.), v(1.79, 0.97, 1.19), 0xffcada);
    let bowl = v(0.29, 0.99, 0.65);
    let tilt = Quat::from_rotation_x(0.76);
    b.sweet(bowl, v(0.51, 0.23, 0.44), tilt, pigment(0x9eb4c8), 24);
    b.sweet(
        bowl + tilt * Vec3::Y * 0.13,
        v(0.44, 0.153, 0.38),
        tilt,
        pigment(0x4c4d67),
        24,
    );
    let bend = bowl + v(-0.84, 0.43, 0.01);
    b.rod(bowl + v(-0.29, 0.16, 0.), bend, 0.066, ICING);
    b.rod(bend, bend + v(0.12, 0.51, 0.), 0.067, ICING);
    let end = bend + v(0.21, 0.97, 0.);
    b.rod(bend + v(0.09, 0.42, 0.), end, 0.105, 0x83474c);
    bead(b, end, 0.112, BRASS);
}

fn gumdrop(b: &mut Batch, l: &mut Batch, p: Vec3, r: f32, green: bool, marked: bool) {
    let col = if green { 0x499587 } else { 0xb84863 };
    turn(
        b,
        p,
        &[
            (0., r),
            (r * 0.37, r),
            (r * 1.13, 0.83 * r),
            (1.42 * r, 0.62 * r),
            (1.53 * r, 0.36 * r),
            (1.56 * r, 0.),
        ],
        col,
    );
    for i in 0..17 {
        let a = i as f32 * 2.4;
        let y = (i % 5) as f32 * 0.206 + 0.36;
        let d = 1.055 - y * 0.2;
        bead(
            b,
            p + r * v(d * a.cos(), y, d * a.sin()),
            0.044 * r,
            if green { 0x9ec8ac } else { 0xdf8b86 },
        );
    }
    if green && marked {
        for s in [-1., 1.] {
            for i in 0..8 {
                let point = |k: f32| {
                    let t = k * 0.25 - 1.;
                    let x = 0.41 * s * t;
                    let y = 0.76 + 0.45 * t;
                    let a = 1.087 - 0.226 * y;
                    p + r * v(x, y, (a * a - x * x).sqrt() + 0.015)
                };
                l.rod(point(i as f32), point(i as f32 + 1.), r * 0.069, GLAZE);
            }
        }
    }
}

fn vat(b: &mut Batch, l: &mut Batch, i: usize) {
    let q = v(-10. + i as f32 * 4., 0., -1.5);
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            block(b, q + v(s * 0.78, 0.35, t * 0.77), 0.21, 0.69, 0.21, INK);
        }
    }
    turn(
        b,
        q,
        &[
            (0.32, 0.69),
            (0.42, 1.03),
            (0.78, 1.35),
            (1.71, 1.48),
            (1.84, 1.54),
        ],
        COPPER,
    );
    for (y, r, c) in [
        (0.71, 1.33, INK),
        (1.6, 1.48, 0x87444a),
        (1.82, 1.52, BRASS),
    ] {
        hoop(b, q + Vec3::Y * y, r, 0.075, c);
    }
    for j in 0..17 {
        let a = j as f32 * TAU / 17.;
        bead(b, q + v(1.47 * a.cos(), 1.43, 1.47 * a.sin()), 0.052, BRASS);
    }
    b.sweet(
        q + Vec3::Y * 1.71,
        v(1.49, 0.15, 1.49),
        Quat::IDENTITY,
        pigment(if i % 2 == 0 { 0xcb7441 } else { 0xaa512b }),
        24,
    );
    for j in 0..8 {
        let a = j as f32 * 2.38;
        let pt = q + v(a.cos() * 0.99, 1.826, a.sin() * 0.99);
        b.candy(pt, v(0.13, 0.051, 0.13), 0xe98645);
    }
    let paddle = q + v(0.28, 1.72, -0.28);
    let top = paddle + v(-0.79 + 0.41 * (i % 3) as f32, 1.88, 0.06);
    beam(b, paddle, paddle.lerp(top, 0.36), 0.38, 0.16, 0x733943);
    b.rod(paddle.lerp(top, 0.29), top, 0.068, BRASS);
    bead(b, top, 0.116, BISCUIT);
    let badge = q + v(0., 1.17, 1.46);
    b.candy(badge, v(0.42, 0.42, 0.1), BRASS);
    b.candy(badge + Vec3::Z * 0.05, v(0.36, 0.36, 0.082), INK);
    // Enamel numerals on each copper kettle.
    for (j, (x, y, horizontal)) in [
        (0., 0.21, true),
        (0.12, 0.105, false),
        (0.12, -0.105, false),
        (0., -0.21, true),
        (-0.12, -0.105, false),
        (-0.12, 0.105, false),
        (0., 0., true),
    ]
    .into_iter()
    .enumerate()
    {
        if [6, 91, 79, 102, 109, 125][i] & (1 << j) != 0 {
            let (w, h) = if horizontal {
                (0.256, 0.052)
            } else {
                (0.052, 0.216)
            };
            block(l, badge + v(x, y, 0.14), w, h, 0.035, ICING);
        }
    }
    let outlet = q + v(-0.81, 0.92, 1.11);
    b.rod(outlet, outlet + Vec3::Z * 0.72, 0.137, INK);
    b.rod(
        outlet + Vec3::Z * 0.45,
        outlet + v(-0.14, 0.56, 0.45),
        0.046,
        BRASS,
    );
    bead(b, outlet + v(-0.14, 0.56, 0.45), 0.153, 0xd34f54);
    if i == 3 {
        let dial = q + v(1.15, 1.76, 0.9);
        block(b, dial, 0.27, 1.22, 0.21, INK);
        block(b, dial + Vec3::Z * 0.11, 0.19, 1.1, 0.029, ICING);
        block(
            l,
            dial + v(-0.041, -0.088, 0.136),
            0.05,
            0.88,
            0.04,
            0xe43842,
        );
        for j in 0..8 {
            block(
                b,
                dial + v(0.067, 0.455 - j as f32 * 0.122, 0.137),
                0.05,
                0.022,
                0.02,
                INK,
            );
        }
        b.candy(q + v(-0.53, 1.85, 0.4), v(0.43, 0.41, 0.43), 0xe7893c);
        glow(l, q + v(-0.73, 2.1, 0.682), v(0.077, 0.075, 0.032), WICK);
        block(b, q + v(-0.86, 0.26, 3.04), 1.19, 0.31, 2.44, INK);
        block(b, q + v(-0.86, 0.435, 3.04), 1.04, 0.058, 2.32, 0xbc5d2c);
    }
}

fn mill(b: &mut Batch, l: &mut Batch) {
    // Salt-dark boards, dusty skylights, an empty catwalk.
    for i in 0..27 {
        block(
            b,
            v(0., -0.027, 11. - i as f32 * 0.72),
            33.,
            0.1,
            0.71,
            [0x674654, 0x604151, 0x633e46][i % 3],
        );
    }
    block(b, v(0., 5.8, -7.), 34., 11.6, 0.61, 0x5f4054);
    for side in [-1., 1.] {
        block(b, v(side * 16.3, 5.8, -0.1), 0.48, 11.6, 14., 0x594559);
    }
    for y in [0.4, 3.5, 8.9, 10.6] {
        block(b, v(0., y, -6.53), 33., 0.32, 0.4, INK);
    }
    for j in -4..=4 {
        let x = j as f32 * 3.76;
        block(b, v(x, 5.65, -6.29), 0.41, 11.5, 0.52, IRON);
        beam(
            b,
            v(x - 1.6, 8.82, -6.19),
            v(x, 10.47, -6.19),
            0.17,
            0.2,
            COPPER,
        );
        beam(
            b,
            v(x, 10.47, -6.19),
            v(x + 1.6, 8.82, -6.19),
            0.17,
            0.2,
            COPPER,
        );
        if j < 4 {
            panes(
                b,
                l,
                v(x + 1.88, 6.34, -6.5),
                2.35,
                3.59,
                [0x958fb5, 0xe7ab81, 0xd08771][(j + 4) as usize % 3],
            );
            block(b, v(x + 1.88, 6.34, -6.21), 2.52, 0.17, 0.17, IRON);
        }
        b.rod(v(x, 0., -4.56), v(x, 5.08, -4.56), 0.078, BRASS);
        if j % 2 == 0 {
            b.rod(v(x, 7.2, 0.), v(x, 5.85, 0.), 0.046, INK);
            turn(
                b,
                v(x, 5.6, 0.),
                &[(0., 0.68), (0.08, 0.7), (0.41, 0.25), (0.51, 0.14)],
                INK,
            );
            glow(l, v(x, 5.58, 0.), v(0.46, 0.15, 0.46), WICK);
        }
    }
    for (height, z, w, r, c) in [
        (3.99, -5.39, 1.86, 0.32, INK),
        (5.1, -4.56, 0.09, 0.1, BRASS),
        (4.56, -4.56, 0.05, 0.05, COPPER),
        (7.31, 0., 0.4, 0.32, IRON),
    ] {
        block(b, v(0., height, z), 32., r, w, c);
    }
    for j in 0..6 {
        let x = j as f32 * 4. - 10.;
        b.rod(v(x, 0., -5.88), v(x, 3.25, -5.88), 0.23, COPPER);
        for h in [0.31, 1.83, 2.99] {
            hoop(b, v(x, h, -5.88), 0.25, 0.061, BRASS);
        }
        let a = v(x, 3.21, -5.88);
        let end = v(x + 2., 3.21, -5.88);
        b.rod(a, end, 0.22, COPPER);
        bead(b, a, 0.225, COPPER);
        bead(b, end, 0.225, COPPER);
        b.rod(end, end - Vec3::Y * 1.01, 0.22, COPPER);
        vat(b, l, j);
    }
    // Cold rinse station and the gauze tied in a bow.
    let rinse = v(-4.3, 0., 4.4);
    block(b, rinse + Vec3::Y * 0.48, 3.27, 0.96, 1.54, 0x436679);
    block(b, rinse + Vec3::Y, 3.54, 0.16, 1.76, ICING);
    block(b, rinse + Vec3::Y * 1.101, 3.32, 0.062, 1.55, 0x76c9cf);
    let tap = rinse + v(-0.54, 1.95, -0.72);
    b.rod(tap - Vec3::Y, tap, 0.096, BRASS);
    b.rod(tap, tap + Vec3::Z * 0.82, 0.095, BRASS);
    bead(b, tap, 0.1, BRASS);
    b.rod(
        tap + Vec3::Z * 0.82,
        tap + v(0., -0.816, 0.82),
        0.037,
        0xb7e4eb,
    );
    for r in [0.17, 0.32, 0.46] {
        hoop(b, tap + v(0., -0.812, 0.82), r, 0.013, ICING);
    }
    let aid = rinse + Vec3::X * 2.68;
    crate_box(b, aid);
    let tin = aid + v(0., 1.47, -0.45);
    block(b, tin, 1.19, 0.72, 0.16, ICING);
    block(b, tin + Vec3::Z * 0.09, 1.09, 0.63, 0.04, MINT);
    block(b, tin + Vec3::Z * 0.13, 0.34, 0.091, 0.04, ICING);
    block(b, tin + Vec3::Z * 0.13, 0.094, 0.37, 0.04, ICING);
    block(b, aid + v(0., 1.21, 0.), 1.19, 0.26, 0.82, MINT);
    let knot = aid + v(0.12, 1.66, 0.23);
    b.candy(knot - Vec3::Y * 0.17, v(0.32, 0.21, 0.19), ICING);
    for s in [-1., 1.] {
        let edge = knot + v(0.23 * s, 0.14, 0.);
        b.rod(knot, edge, 0.029, ICING);
        b.rod(edge, edge - v(0., 0.16, 0.), 0.029, ICING);
        b.rod(edge - v(0., 0.16, 0.), knot, 0.029, ICING);
        b.rod(knot, knot + v(0.17 * s, -0.29, 0.22), 0.034, ICING);
    }
    bead(b, knot, 0.061, WICK);
    // An eye below a torn pastry bag, trailed by its survey beam.
    let eye = v(-9.25, 4.18, 0.17);
    turn(
        b,
        eye,
        &[
            (0., 0.26),
            (0.37, 0.58),
            (1.34, 0.97),
            (1.64, 0.85),
            (1.94, 0.21),
            (2.25, 0.43),
        ],
        0xc780a3,
    );
    hoop(b, eye + Vec3::Y * 1.94, 0.25, 0.09, BRASS);
    hoop(b, eye + Vec3::Y * 0.35, 0.58, 0.062, INK);
    b.candy(eye, v(0.45, 0.46, 0.46), INK);
    glow(l, eye + v(0., -0.17, 0.289), Vec3::splat(0.25), 0xff497d);
    let end = eye + v(-0.3, -4.13, 2.3);
    l.rod(eye, end, 0.027, 0xf55594);
    hoop(l, end, 0.42, 0.024, GLAZE);
    block(b, v(-9.25, 6.98, 0.16), 2.34, 0.26, 1.87, IRON);
    for j in 0..6 {
        block(
            b,
            v(-10.1 + j as f32 * 0.33, 6.81, 0.16),
            0.15,
            0.12,
            1.84,
            INK,
        );
    }
    let desk = v(4.04, 0., 4.34);
    crate_box(b, desk);
    let clip = desk + v(-0.09, 1.81, -0.1);
    block(b, clip, 1.13, 1.44, 0.13, 0x743e44);
    block(b, clip + Vec3::Z * 0.081, 0.96, 1.19, 0.045, 0xf1a8ac);
    block(b, clip + v(0., 0.58, 0.13), 0.49, 0.18, 0.08, BRASS);
    for i in 0..4 {
        block(
            b,
            clip + v(0., 0.27 - i as f32 * 0.081, 0.11),
            0.75,
            0.025,
            0.031,
            BISCUIT,
        );
    }
    for s in [-1., 1.] {
        b.sweet(
            clip + v(0.071 * s, -0.23, 0.14),
            v(0.091, 0.17, 0.035),
            Quat::from_rotation_z(-0.64 * s),
            pigment(0xb53354),
            9,
        );
    }
    let trays = desk + v(4.2, 0., 0.);
    for i in 0..3 {
        let q = trays + Vec3::X * (i as f32 * 1.58);
        crate_box(b, q);
        block(b, q + Vec3::Y * 1.13, 1.55, 0.15, 1.04, IRON);
        block(b, q + Vec3::Y * 1.21, 1.41, 0.057, 0.92, 0xde8642);
    }
    wrapper(b, trays + v(1.58, 1.79, 0.), true);
}

fn gate(b: &mut Batch, l: &mut Batch) {
    let p = v(31., 0., 0.);
    for s in [-1., 1.] {
        block(b, p + v(8.5 * s, 2.21, -1.), 9., 4.42, 2.7, 0x824a54);
        block(b, p + v(8.5 * s, 4.49, -1.), 9.35, 0.31, 3.26, IRON);
        for i in 0..3 {
            let q = p + v((5.4 + i as f32 * 2.95) * s, 2.51, 0.36);
            panes(b, l, q, 1.45, 2.22, WICK);
            let top = q + v(0., 4.2, -1.4);
            b.rod(top - Vec3::Y * 2.6, top, 0.48, BISCUIT);
            hoop(b, top, 0.5, 0.13, BRASS);
        }
        let post = p + v(s * 4.27, 3.27, 0.31);
        block(b, post, 0.97, 6.54, 0.95, IRON);
        block(b, post + Vec3::Y * 3.3, 1.27, 0.24, 1.29, BRASS);
        glow(l, post + Vec3::Y * 3.91, Vec3::splat(0.45), WICK);
    }
    for i in -8..=8 {
        let x = i as f32 * 0.45;
        b.rod(p + Vec3::X * x, p + v(x, 3.35, 0.), 0.072, INK);
    }
    for h in [0.6, 2.71] {
        block(b, p + Vec3::Y * h, 8.5, 0.13, 0.14, INK);
    }
    let ticker = p + v(0., 4.59, 0.3);
    block(b, ticker, 7.68, 3.46, 0.91, BRASS);
    block(b, ticker + Vec3::Z * 0.30, 7.46, 3.27, 0.44, INK);
    for row in 0..4 {
        let color = [WICK, MINT, GLAZE, VIOLET][row];
        let q = ticker + v(-3.19, 1.14 - row as f32 * 0.76, 0.56);
        b.box_at(
            q,
            Vec3::splat(0.46),
            Quat::from_rotation_z(PI * 0.25),
            color,
        );
        for i in 0..16 {
            let x = 0.74 + i as f32 * 0.378;
            let h = 0.13 + ((row * 7 + i * 13 + i * i) % 11) as f32 * 0.038;
            block(b, q + Vec3::X * x, 0.348, 0.67, 0.055, IRON);
            block(l, q + v(x, 0.5 * h - 0.26, 0.047), 0.205, h, 0.041, color);
        }
    }
    let poster = p + v(-4.25, 2.41, 0.93);
    block(b, poster, 1.85, 2.48, 0.14, GLAZE);
    block(b, poster + Vec3::Z * 0.087, 1.69, 2.31, 0.03, ICING);
    for (i, col) in [0xf35395, 0xf6a7bb, 0xc63948, 0x4277bb, 0x63af56]
        .into_iter()
        .enumerate()
    {
        let q = poster + v(-0.32, 0.84 - i as f32 * 0.42, 0.116);
        block(b, q, 0.81, 0.29, 0.023, col);
        for s in [-1., 1.] {
            let a = q + v(0.78 - 0.13 * s, 0.14, 0.019);
            let end = q + v(if i < 2 { 0.78 } else { 0.78 + 0.13 * s }, -0.12, 0.019);
            b.rod(a, end, 0.027, if i < 2 { MINT } else { INK });
        }
    }
    // Pay packets, a stray coin and the long licorice barrel.
    for i in -1..=1 {
        crate_box(b, p + v(i as f32 * 1.62, 0., 2.13));
    }
    for i in 0..2 {
        let q = p + v(-1.89 + i as f32 * 0.89, 1.12, 2.09);
        block(b, q, 0.81, 0.065, 0.58, 0xc88e61);
        for s in [-1., 1.] {
            b.rod(
                q + v(0.39 * s, 0.04, -0.27),
                q + v(0., 0.04, 0.06),
                0.011,
                BISCUIT,
            );
        }
        b.candy(q + Vec3::Y * 0.045, v(0.074, 0.035, 0.074), 0x9c3647);
    }
    for x in [-0.46, -0.14, 0.24] {
        b.candy(p + v(x, 1.174, 2.36), v(0.141, 0.052, 0.141), BRASS);
    }
    let tool = p + v(1.52, 1.4, 2.14);
    b.rod(tool - Vec3::X * 1.09, tool + Vec3::X * 1.12, 0.198, INK);
    for i in [-1., -0.51, 0.48, 0.81, 1.08] {
        b.rod(
            tool + Vec3::X * i,
            tool + Vec3::X * (i + 0.072),
            0.236,
            BRASS,
        );
    }
    b.candy(tool + Vec3::X * 1.13, v(0.084, 0.22, 0.22), INK);
    glow(l, tool + Vec3::X * 1.17, Vec3::splat(0.118), GLAZE);
    block(b, tool - v(0.68, 0.19, 0.), 0.28, 0.35, 0.27, BISCUIT);
    for i in -2..=2 {
        glow(
            l,
            tool + v(i as f32 * 0.126, 0., 0.182),
            Vec3::splat(0.038),
            MINT,
        );
    }
}

pub(super) fn build(chapter: u8, set: &mut Batch, light: &mut Batch) {
    if chapter == 1 {
        flats(set, light);
    } else {
        mill(set, light);
        gate(set, light);
    }
}

pub(super) fn shot(chapter: u8, scene: &str, t: f32) -> (Vec3, Vec3, f32) {
    let (eye, focus, fov) = match scene {
        "prologue_sky" => (v(0., 2.41, 6.2), v(-5., 4.23, -11.4), 48.),
        "prologue_ladle" => (v(1.3, 2.19, 4.59), v(-0.11, 1.22, 0.35), 36.),
        "prologue_fine" => (v(-2.64, 1.76, 6.13), v(0., 1.03, 0.), 42.),
        "prologue_rejoin" => (v(-0.4, 3.01, 7.2), v(-5.78, 2.19, -5.22), 39.),
        "gumdrop_flats" => (v(4.93, 3.76, 12.46), v(2.51, 1.29, -4.1), 46.),
        "refinery_line" => (v(2.41, 4.56, -8.1), v(8.81, 3.64, -26.), 52.),
        "lemmy_wrappers" => (v(14.93, 3.04, -20.35), v(15.44, 1.81, -23.84), 37.),
        "hint_ch1" => (v(7.38, 3.2, 8.82), v(8.76, 1.69, -4.), 43.),
        _ if chapter == 1 => (v(2.32, 2.89, 8.72), v(0.14, 1.36, -2.6), 46.),
        "ch2_burn" => (v(4.31, 3.87, 4.46), v(2., 1.58, -1.4), 40.),
        "ch2_burn_trough" => (v(-5.43, 3.05, 8.1), v(-4.54, 1.19, 4.6), 38.),
        "ch2_burn_tin" | "ch2_bandage" => (v(-2.63, 2.39, 7.11), v(-1.75, 1.42, 4.44), 37.),
        "ch2_burn_lever" => (v(0.02, 2.15, 4.9), v(1.51, 0.94, 0.33), 42.),
        "ch2_brittle" => (v(-1.3, 2.82, 10.01), v(3.09, 3.28, -3.47), 49.),
        "ch2_brittle_step" => (v(-0.29, 2.26, 7.82), v(-1.19, 1.33, 4.4), 43.),
        "ch2_brittle_stir" => (v(0.13, 4.38, 4.46), v(2.12, 1.76, -1.55), 44.),
        "ch2_brittle_paper" | "ch2_brittle_fizz" => (v(3.02, 2.38, 7.33), v(3.95, 1.65, 4.25), 39.),
        "ch2_scout" => (v(-6.21, 3.29, 9.11), v(-9., 2.98, 0.), 49.),
        "ch2_lemmy_drone" => (v(10.56, 3.18, 7.58), v(9.78, 1.65, 4.31), 36.),
        "ch2_payday" => (v(29.32, 2.92, 4.98), v(29.93, 1.11, 2.07), 35.),
        "first_trade" | "trade_none" => (v(28.4, 2.52, 12.23), v(31., 3.59, 0.), 42.),
        "trade_gingerbread" | "trade_licorice" => (v(33.4, 3.88, 10.1), v(31., 4.05, 0.1), 39.),
        "glaze_posters" => (v(25.63, 2.63, 6.23), v(26.95, 2.17, 0.93), 39.),
        "licorice_laser" | "hint_ch2" => (v(34.53, 2.45, 6.42), v(32.48, 1.19, 2.14), 37.),
        "laser_take" | "laser_sure" => (v(33.51, 2.25, 4.91), v(32.44, 1.26, 2.09), 38.),
        _ => (v(4.38, 5.63, 14.69), v(0.56, 2.06, -1.99), 49.),
    };
    let r = eye.distance(focus);
    let sway = v(
        (t * 0.16).sin() * 0.024,
        (t * 0.22).sin() * 0.007,
        (t * 0.14).cos() * 0.017,
    );
    (eye + r * sway, focus, fov)
}
