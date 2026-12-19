//! First light in the wrapper store. The bunk hall is west of the infirmary,
//! Licorice Ridge beyond it, and the sorting yard to the east.
use crate::geometry::{pigment, Batch, Dice};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const INK: u32 = 0x31273f;
const PLUM: u32 = 0x49344c;
const OAK: u32 = 0x84535a;
const CEDAR: u32 = 0xac7161;
const TEA: u32 = 0xc68969;
const BRASS: u32 = 0xe3ab6e;
const BONE: u32 = 0xf2d9c1;
const SNOW: u32 = 0xffeddb;
const STEEL: u32 = 0x66718c;
const PINK: u32 = 0xe293aa;
const MOSS: u32 = 0x7db1a4;
const BLUE: u32 = 0x799ec6;
const HONEY: u32 = 0xffbd6c;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn block(b: &mut Batch, p: Vec3, size: Vec3, c: u32) {
    b.box_at(p, size, Quat::IDENTITY, c);
}
fn beam(b: &mut Batch, a: Vec3, d: Vec3, w: f32, c: u32) {
    let axis = d - a;
    b.box_at(
        (a + d) * 0.5,
        v(w, axis.length() + 0.025, w),
        Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y)),
        c,
    );
}
fn bead(b: &mut Batch, p: Vec3, r: f32, c: u32) {
    b.sweet(p, Vec3::splat(r), Quat::IDENTITY, pigment(c), 7);
}
// Turn each profile from foot to crown, preserving the hard rim of a can
// and the flared shoulder of a bell. Equal-height pairs close the end discs.
fn turn(b: &mut Batch, p: Vec3, profile: &[(f32, f32)], c: u32) {
    for e in profile.windows(2) {
        let [(y0, r0), (y1, r1)] = [e[0], e[1]];
        b.patch(14, 1, |u, t| {
            let (s, k) = (TAU * u).sin_cos();
            let r = r0 + (r1 - r0) * t;
            let n = v(k * (y1 - y0), r0 - r1, s * (y1 - y0)).normalize_or(Vec3::Y);
            (
                p + v(k * r, y0 + (y1 - y0) * t, s * r),
                n,
                pigment(c) * (0.94 + 0.06 * t),
            )
        });
    }
}
fn tin(b: &mut Batch, p: Vec3, r: f32, h: f32, c: u32) {
    turn(b, p, &[(0., 0.), (0., r), (h, r), (h, 0.)], c);
}
fn arc(b: &mut Batch, p: Vec3, rx: f32, ry: f32, from: f32, to: f32, r: f32, c: u32) {
    let n = ((to - from).abs() * rx.max(ry).sqrt() * 4.5).ceil().max(6.) as usize;
    let point = |i| {
        let a = from + (to - from) * (i as f32 / n as f32);
        p + v(rx * a.cos(), ry * a.sin(), 0.)
    };
    for i in 0..n {
        b.rod(point(i), point(i + 1), r, c);
    }
}
fn face_disc(b: &mut Batch, p: Vec3, r: f32, c: u32, sides: u32) {
    b.patch(sides, 1, |u, t| {
        let (s, k) = (TAU * u).sin_cos();
        (p + v(k * r * t, s * r * t, 0.), Vec3::Z, pigment(c))
    });
}
fn lantern(b: &mut Batch, light: &mut Batch, p: Vec3, roof: f32, s: f32) {
    let at = |y| p + Vec3::Y * y * s;
    if roof > at(0.51).y {
        b.rod(at(0.5), v(p.x, roof, p.z), 0.018 * s, INK);
    }
    arc(b, at(0.41), 0.101 * s, 0.14 * s, 0., TAU, 0.023 * s, BRASS);
    for side in [-1., 1.] {
        b.candy(at(0.267 * side), v(0.23, 0.12, 0.23) * s, PLUM);
        b.candy(at(0.213 * side), v(0.244, 0.046, 0.244) * s, BRASS);
        bead(b, at(0.37 * side), 0.07 * s, BRASS);
    }
    light.sweet(
        p,
        v(0.254, 0.331, 0.254) * s,
        Quat::IDENTITY,
        pigment(HONEY),
        14,
    );
    for i in 0..6 {
        let (sa, ca) = (TAU * i as f32 / 6. + 0.27).sin_cos();
        let d = v(ca, 0., sa) * s;
        b.rod(at(-0.212) + d * 0.20, p + d * 0.267, 0.018 * s, OAK);
        b.rod(p + d * 0.267, at(0.212) + d * 0.20, 0.018 * s, OAK);
    }
}
fn crate_box(b: &mut Batch, p: Vec3, w: f32, h: f32, d: f32) {
    block(b, p + Vec3::Y * h * 0.5, v(w, h, d), OAK);
    for i in 0..4 {
        block(
            b,
            p + v(0., (i as f32 + 0.5) * h / 4., d / 2.),
            v(w - 0.04, h * 0.23, 0.04),
            if i % 2 == 0 { CEDAR } else { TEA },
        );
    }
    for side in [-1., 1.] {
        block(
            b,
            p + v(side * (w / 2. - 0.073), h * 0.5, d / 2. + 0.03),
            v(0.119, h, 0.085),
            PLUM,
        );
        block(
            b,
            p + v(0., h / 2. + side * (h / 2. - 0.054), 0.),
            v(w + 0.049, 0.109, d + 0.073),
            CEDAR,
        );
        for y in [0.085, h - 0.085] {
            bead(
                b,
                p + v(side * (w / 2. - 0.073), y, d / 2. + 0.082),
                0.026,
                BRASS,
            );
        }
    }
    beam(
        b,
        p + v(-w * 0.39, 0.11, d / 2. + 0.04),
        p + v(w * 0.39, h - 0.11, d / 2. + 0.04),
        0.095,
        OAK,
    );
}

fn cup(b: &mut Batch, p: Vec3, s: f32) {
    turn(
        b,
        p,
        &[
            (0., 0.),
            (0., 0.126 * s),
            (0.265 * s, 0.15 * s),
            (0.265 * s, 0.132 * s),
        ],
        0x95acc0,
    );
    tin(b, p + Vec3::Y * 0.209 * s, 0.14 * s, 0.036 * s, 0x3f627e);
    turn(
        b,
        p,
        &[
            (0.25 * s, 0.154 * s),
            (0.267 * s, 0.158 * s),
            (0.271 * s, 0.13 * s),
            (0.231 * s, 0.13 * s),
        ],
        BONE,
    );
    b.candy(
        p + v(-0.067, 0.247, 0.026) * s,
        v(0.031, 0.003, 0.009) * s,
        0x86b3c8,
    );
    arc(
        b,
        p + v(0.139, 0.139, 0.) * s,
        0.087 * s,
        0.082 * s,
        -PI / 2.,
        PI / 2.,
        0.018 * s,
        STEEL,
    );
}
fn bow(b: &mut Batch, p: Vec3, c: u32) {
    for sign in [-1., 1.] {
        arc(
            b,
            p + v(0.107 * sign, 0.054, 0.),
            0.103,
            0.072,
            0.,
            TAU,
            0.032,
            c,
        );
        b.rod(p, p + v(0.086 * sign, -0.16, 0.035), 0.039, c);
    }
    bead(b, p, 0.066, c);
}

// A quartet of bonbons in work smocks. Sugar seams and brass-fastened collars
// give the little silhouettes distinct identities even in the wide shot.
fn bonbon(b: &mut Batch, p: Vec3, c: u32, coat: u32, turn_y: f32, old: bool) {
    let yaw = Quat::from_rotation_y(turn_y);
    let at = |x, y, z| p + yaw * v(x, y, z);
    for side in [-1., 1.] {
        b.sweet(
            at(side * 0.19, -0.14, 0.31),
            v(0.146, 0.133, 0.212),
            yaw,
            pigment(INK),
            10,
        );
        b.rod(
            at(side * 0.18, 0.14, 0.08),
            at(side * 0.19, -0.12, 0.30),
            0.099,
            coat,
        );
    }
    b.candy(at(0., 0.28, 0.), v(0.409, 0.41, 0.364), coat);
    b.candy(
        at(0., 0.39, 0.19),
        v(0.31, 0.32, 0.205),
        if old { 0x92715e } else { 0xdcc7b3 },
    );
    b.candy(
        at(0., 0.69, 0.),
        v(0.48, 0.149, 0.437),
        if old { 0x8c435b } else { PLUM },
    );
    b.sweet(
        at(0., 1.073, 0.),
        v(0.536, 0.505, 0.483),
        yaw,
        pigment(c),
        18,
    );
    for sign in [-1., 1.] {
        b.sweet(
            at(sign * 0.413, 0.435, 0.073),
            v(0.149, 0.254, 0.165),
            yaw * Quat::from_rotation_z(-sign * 0.365),
            pigment(coat),
            10,
        );
        let hand = at(sign * 0.32, 0.325, 0.38);
        b.rod(at(sign * 0.45, 0.32, 0.128), hand, 0.103, coat);
        bead(b, hand, 0.14, c);
        if (c == PINK && sign < 0.) || (c == BLUE && sign > 0.) {
            b.rod(at(sign * 0.395, 0.322, 0.22), hand, 0.137, BONE);
            bow(
                b,
                hand + v(0., 0.06, 0.135),
                if c == PINK { SNOW } else { 0xaaa0af },
            );
        }
        b.sweet(
            at(0.302 * sign, 1.002, 0.39),
            v(0.079, 0.034, 0.022),
            yaw,
            pigment(0xb96176),
            8,
        );
        let eye = at(sign * 0.174, 1.11, 0.451);
        if old {
            let eye = at(sign * 0.174, 1.11, 0.518);
            arc(b, eye, 0.077, 0.037, PI, TAU, 0.015, INK);
            b.rod(
                eye + Vec3::X * sign * 0.131,
                at(0.5 * sign, 1.12, 0.124),
                0.014,
                PLUM,
            );
            arc(b, eye, 0.133, 0.111, 0., TAU, 0.013, PLUM);
        } else {
            b.sweet(eye, v(0.049, 0.081, 0.031), yaw, pigment(INK), 10);
            bead(b, eye + v(-0.012, 0.031, 0.024), 0.016, SNOW);
            b.rod(
                at(0.124 * sign, 1.25, 0.44),
                at(0.235 * sign, 1.206, 0.418),
                0.015,
                PLUM,
            );
        }
    }
    b.rod(
        at(-0.041, 0.952, 0.477),
        at(0.038, 0.952, 0.477),
        0.014,
        PLUM,
    );
    bead(b, at(0., 0.591, 0.402), 0.068, BRASS);
    if old {
        b.rod(at(-0.06, 1.11, 0.518), at(0.06, 1.11, 0.518), 0.014, PLUM);
        b.sweet(
            at(0., 1.45, 0.),
            v(0.742, 0.102, 0.615),
            Quat::from_rotation_z(-0.081),
            pigment(0x734055),
            18,
        );
        b.candy(at(0., 1.574, 0.), v(0.468, 0.27, 0.432), 0x613b51);
        b.candy(at(0., 1.536, 0.), v(0.47, 0.082, 0.444), BRASS);
        let flower = at(-0.336, 1.576, 0.34);
        for j in 0..5 {
            let (s, k) = (TAU * j as f32 / 5.).sin_cos();
            bead(b, flower + v(k, s, 0.) * 0.105, 0.079, BONE);
        }
        bead(b, flower + v(0., 0., 0.05), 0.084, 0xe89261);
    } else {
        // Flattened crimp at the crown, like a wrapped boiled sweet.
        for i in -2..=2 {
            let k = i as f32;
            b.sweet(
                at(k * 0.102, 1.56 - 0.018 * k.abs(), 0.),
                v(0.076, 0.143, 0.083),
                yaw * Quat::from_rotation_z(-0.25 * k),
                pigment(c),
                8,
            );
        }
        b.candy(at(0., 1.524, 0.), v(0.238, 0.048, 0.128), BRASS);
        for j in 0..3 {
            bead(
                b,
                at(-0.26 + 0.061 * j as f32, 1.314, 0.372 + 0.016 * j as f32),
                0.027,
                SNOW,
            );
        }
    }
}

// Bent brass strokes. Labels remain real geometry through the cut to the shelves.
fn label(b: &mut Batch, p: Vec3, word: &str, u: f32) {
    let width = (word.len() as f32 * 6. - 2.) * u;
    block(b, p, v(width + 5. * u, 8.75 * u, 0.066), BRASS);
    block(
        b,
        p + v(0., 0., 0.038),
        v(width + 4.45 * u, 8.04 * u, 0.042),
        INK,
    );
    for (i, ch) in word.chars().enumerate() {
        // Each pair denotes an x,y coordinate on a 4-by-6 sign-writer's grid.
        let lines: &[&str] = match ch {
            'A' => &["000516364540", "0343"],
            'E' => &["46060040", "0333"],
            'F' => &["000646", "0333"],
            'I' => &["0646", "2620", "0040"],
            'L' => &["060040"],
            'N' => &["00064046"],
            'O' => &["103041453616050110"],
            'S' => &["46160504133342413000"],
            'W' => &["0601234146"],
            'X' => &["0640", "0046"],
            _ => &[],
        };
        let point = |x: u8, y: u8| {
            p + v(
                ((x - b'0') as f32 + 6. * i as f32) * u - width / 2.,
                ((y - b'0') as f32 - 3.) * u,
                0.064,
            )
        };
        for line in lines {
            let bytes = line.as_bytes();
            for pair in bytes.windows(4).step_by(2) {
                b.rod(
                    point(pair[0], pair[1]),
                    point(pair[2], pair[3]),
                    0.39 * u,
                    SNOW,
                );
            }
        }
    }
}

fn cabinet(b: &mut Batch, l: &mut Batch) {
    let x = -4.39;
    block(b, v(x, 2.29, -3.92), v(4.76, 4.27, 0.23), INK);
    for side in [-1., 1.] {
        block(b, v(x + side * 2.33, 2.28, -3.5), v(0.15, 4.29, 0.99), OAK);
        for y in [0.44, 2.41, 4.13] {
            bead(b, v(x + side * 2.33, y, -2.99), 0.058, BRASS);
        }
    }
    for y in [0.46, 1.49, 2.48, 4.22] {
        block(b, v(x, y, -3.47), v(4.6, 0.18, 0.94), CEDAR);
        block(b, v(x, y - 0.07, -2.992), v(4.6, 0.043, 0.052), BRASS);
    }
    label(b, v(x, 2.45, -2.94), "SEASONAL", 0.054);
    label(b, v(x, 1.47, -2.94), "WAX", 0.05);
    label(b, v(x, 0.455, -2.94), "FOIL", 0.05);
    // Four staggered rows, eleven separate rolls in each.
    for row in 0..4 {
        for col in 0..11 {
            let p = v(
                x + (col as f32 - 5.) * 0.378 + if row % 2 == 0 { -0.064 } else { 0.064 },
                2.779 + row as f32 * 0.359,
                -3.129,
            );
            let paper = if (col + row) % 3 == 0 { BONE } else { SNOW };
            b.rod(p - Vec3::Z * 0.54, p, 0.184, paper);
            face_disc(b, p, 0.185, paper, 14);
            face_disc(b, p + Vec3::Z * 0.006, 0.132, 0xd7b499, 14);
            face_disc(b, p + Vec3::Z * 0.011, 0.112, SNOW, 14);
            face_disc(b, p + Vec3::Z * 0.017, 0.055, PLUM, 10);
        }
    }
    for i in 0..14 {
        let p = v(x + (i as f32 - 6.5) * 0.301, 1.58, -3.31);
        let h = [0.38, 0.59, 0.49, 0.35, 0.46][i % 5];
        tin(b, p, 0.117, h, if i % 3 == 0 { 0xe4b680 } else { BONE });
        b.rod(p + Vec3::Y * h, p + Vec3::Y * (h + 0.058), 0.019, INK);
        if matches!(i, 1 | 10 | 12) {
            l.candy(p + Vec3::Y * (h + 0.124), v(0.048, 0.107, 0.048), HONEY);
        }
    }
    for i in 0..5 {
        let p = v(x + (i as f32 - 2.) * 0.844, 0.78, -3.395);
        block(
            b,
            p,
            v(0.77, 0.46, 0.64),
            if i % 2 == 0 { STEEL } else { 0x95adb0 },
        );
        block(b, p + Vec3::Y * 0.185, v(0.77, 0.046, 0.673), BONE);
        block(b, p + Vec3::Z * 0.348, v(0.273, 0.065, 0.061), BRASS);
    }
    for (dx, h, c) in [(1.59, 0.28, BLUE), (1.97, 0.4, MOSS), (-1.63, 0.38, PINK)] {
        let p = v(x + dx, 4.31, -3.42);
        tin(b, p, 0.147, h, c);
        tin(b, p + Vec3::Y * h, 0.119, 0.054, BRASS);
    }
}

fn oculus(b: &mut Batch, l: &mut Batch) {
    // Frosted glass has its own painted dawn, behind a real lattice.
    let p = v(0.55, 3.22, -3.976);
    let r = 1.894;
    l.patch(48, 12, |u, t| {
        let (s, k) = (TAU * u).sin_cos();
        let y = s * t;
        let blush = pigment(0xffb78e).lerp(pigment(0x9b89b2), (y * 0.84 + 0.31).clamp(0., 1.));
        let c = blush.lerp(
            pigment(0xffecb4),
            ((1. - t) * 0.56 - y * 0.82).clamp(0., 1.),
        );
        (p + v(k * t * r, y * r, 0.), Vec3::Z, c)
    });
    for (rad, w, c) in [
        (r + 0.099, 0.165, PLUM),
        (r + 0.101, 0.048, BRASS),
        (r - 0.083, 0.047, BRASS),
        (0.40, 0.043, OAK),
    ] {
        let offset = if c == PLUM { 0.032 } else { 0.184 };
        arc(b, p + Vec3::Z * offset, rad, rad, 0., TAU, w, c);
    }
    for i in 0..8 {
        let a = TAU * i as f32 / 8.;
        let d = v(a.cos(), a.sin(), 0.);
        let start = p + Vec3::Z * 0.064;
        b.rod(start + d * 0.4, start + d * r, 0.034, PLUM);
        let da = a + PI / 8.;
        let u = v(da.cos(), da.sin(), 0.);
        let w = v(-u.y, u.x, 0.);
        let petal = |t: f32| start + u * (1.047 + 0.652 * t.cos()) + w * 0.335 * t.sin();
        for j in 0..18 {
            let t = TAU * j as f32 / 18.;
            b.rod(petal(t), petal(t + TAU / 18.), 0.023, 0xa76862);
        }
        b.box_at(
            start + u * 1.156,
            v(0.125, 0.125, 0.065),
            Quat::from_rotation_z(da + PI / 4.),
            BRASS,
        );
    }
    face_disc(l, p + Vec3::Z * 0.11, 0.32, 0xffefca, 24);
    block(b, v(0.55, 1.227, -3.73), v(4.124, 0.158, 0.817), CEDAR);
    for side in [-1., 1.] {
        // Cinched velvet curtains. Each fold narrows towards the brass tie.
        let edge = 0.55 + 2.39 * side;
        b.patch(30, 16, |a, t| {
            let fold = (TAU * 4. * a).sin();
            let width = 0.234 + 1.09 * (t - 0.648).abs().powf(0.85);
            let x = edge + (a - 0.5) * width - side * 0.397 * (1. - t).powi(4);
            let z = -3.468 + 0.089 * fold;
            let y = 5.56 - t * 5.12 + fold * 0.093 * t.powi(5);
            (
                v(x, y, z),
                v(-(TAU * 4. * a).cos(), 0., 0.84).normalize(),
                pigment(0xa34f69) * (0.76 + 0.24 * fold),
            )
        });
        b.candy(v(edge, 2.245, -3.47), v(0.26, 0.084, 0.218), BRASS);
        b.rod(
            v(edge, 2.23, -3.26),
            v(edge + 0.11 * side, 1.75, -3.21),
            0.023,
            BRASS,
        );
        b.candy(
            v(edge + 0.11 * side, 1.72, -3.21),
            v(0.063, 0.141, 0.063),
            BRASS,
        );
    }
}

fn cot(b: &mut Batch, x: f32, dye: u32) {
    let p = v(x, 0.658, -1.162);
    block(b, p, v(2.083, 0.75, 3.333), 0xb99578);
    for i in 0..6 {
        block(
            b,
            p + v(0., 0., i as f32 * 0.546 - 1.36),
            v(2.135, 0.793, 0.057),
            if i % 2 == 0 { OAK } else { TEA },
        );
    }
    b.candy(p + v(0., 0.389, 0.), v(1.11, 0.218, 1.795), BONE);
    b.candy(p + v(0., 0.59, -1.176), v(0.886, 0.227, 0.466), SNOW);
    // Quilted blanket folded over the front of the bale.
    b.patch(28, 13, |u, t| {
        let (a, y) = if t < 0.54 {
            (0.206 + t * 2.711, 0.591)
        } else {
            (1.67 + 0.063 * (t * PI).sin(), 0.591 - (t - 0.54) * 1.596)
        };
        let fold = (TAU * (u * 5. + t * 0.27)).sin();
        let c = if (0.107..0.209).contains(&u) || (0.791..0.893).contains(&u) || t > 0.901 {
            BONE
        } else {
            dye
        };
        (
            p + v((u - 0.5) * 2.18, y + 0.035 * fold, a + 0.018 * fold),
            v(0.19 * fold, (1. - t) * 1.6, t).normalize(),
            pigment(c) * (0.94 + 0.06 * fold),
        )
    });
    for side in [-1., 1.] {
        let top = p + v(side * 1.05, 1.148, -1.56);
        b.rod(top - Vec3::Y * 1.6, top, 0.076, PLUM);
        bead(b, top, 0.098, BRASS);
    }
    b.rod(
        p + v(-1.054, 0.979, -1.56),
        p + v(1.054, 0.979, -1.56),
        0.062,
        BRASS,
    );
    for k in -5..=5 {
        b.rod(
            p + v(k as f32 * 0.18, -0.111, 1.716),
            p + v(k as f32 * 0.18, -0.245, 1.712),
            0.021,
            BONE,
        );
    }
}

// Return walls keep the adjacent locations out of the wide shots.
fn returns(b: &mut Batch, x: f32, z: f32, w: f32) {
    for sign in [-1., 1.] {
        let side = x + w * sign;
        block(b, v(side, 3.1, z), v(0.212, 6.25, 8.15), 0x56405b);
        for j in -4..=4 {
            block(
                b,
                v(side - sign * 0.165, 3.09, z + j as f32 * 0.933),
                v(0.139, 6.27, 0.102),
                PLUM,
            );
        }
        for y in [0.596, 3.291, 5.945] {
            block(b, v(side - sign * 0.194, y, z), v(0.158, 0.184, 8.179), OAK);
        }
    }
}

fn ward(b: &mut Batch, l: &mut Batch) {
    returns(b, 0., -0.273, 7.367);
    block(b, v(0., 0.047, -0.5), v(15., 0.162, 9.), INK);
    for i in 0..24 {
        block(
            b,
            v((i as f32 - 11.5) * 0.62, 0.16, -0.5),
            v(0.607, 0.132, 9.),
            [0x976868, 0x885864, 0x815263][i % 3],
        );
    }
    for i in 0..28 {
        let x = (i as f32 - 13.5) * 0.534;
        if !(3.57..5.98).contains(&x) {
            block(
                b,
                v(x, 3.11, -4.217),
                v(0.525, 5.95, 0.326),
                [0x60465a, 0x755263, 0x714f63][i % 3],
            );
        } else {
            block(b, v(x, 5.27, -4.217), v(0.525, 1.7, 0.326), PLUM);
        }
    }
    for x in [-7.31, -1.894, 3.246, 6.283, 7.267] {
        block(b, v(x, 3.12, -3.932), v(0.202, 5.98, 0.307), PLUM);
        block(b, v(x, 0.494, -3.807), v(0.303, 0.554, 0.354), CEDAR);
        block(b, v(x, 5.411, -3.807), v(0.309, 0.525, 0.325), OAK);
    }
    block(b, v(0., 5.72, -3.83), v(14.95, 0.342, 0.44), OAK);
    // Doorway looking onto the sleeping street.
    arc(b, v(4.762, 3.05, -3.96), 1.435, 1.415, 0., PI, 0.157, INK);
    arc(b, v(4.762, 3.05, -3.801), 1.38, 1.35, 0., PI, 0.049, BRASS);
    for x in [3.357, 6.18] {
        block(b, v(x, 1.65, -3.925), v(0.19, 2.92, 0.241), INK);
        block(b, v(x, 1.65, -3.793), v(0.043, 2.92, 0.04), BRASS);
    }
    b.rod(v(-7.32, 4.943, -2.823), v(-7.32, 4.943, 3.45), 0.109, OAK);
    b.rod(
        v(-7.32, 4.943, -2.823),
        v(7.32, 4.943, -2.823),
        0.105,
        0x855960,
    );
    for x in [-6.43, -2.52, 3.47, 6.41] {
        tin(b, v(x, 4.88, -2.821), 0.162, 0.144, BRASS);
    }
    cabinet(b, l);
    oculus(b, l);
    for (x, y, z, s) in [
        (-5.71, 3.568, -0.08, 1.17),
        (-1.986, 3.647, -1.412, 0.834),
        (2.928, 3.61, -1.78, 1.02),
        (5.937, 3.243, -2.31, 1.163),
    ] {
        lantern(b, l, v(x, y, z), 5.74, s);
    }
    cot(b, -1.426, 0x7492b0);
    cot(b, 1.426, 0xbb7189);
    bonbon(b, v(-1.439, 1.306, -0.059), BLUE, 0x4b5d84, 0.38, false);
    bonbon(b, v(1.389, 1.306, -0.052), PINK, 0x8b4763, -0.37, false);
    crate_box(b, v(4.486, 0.232, -2.157), 1.53, 0.537, 0.995);
    bonbon(b, v(4.486, 0.811, -2.079), MOSS, 0x405967, -0.56, false);
    crate_box(b, v(0., 0.232, 0.822), 1.264, 0.793, 1.05);
    label(b, v(0., 0.745, 1.432), "FOIL", 0.041);

    b.candy(v(0., 1.073, 1.069), v(0.356, 0.057, 0.202), BONE);
    for sign in [-1., 1.] {
        let p = v(sign * 0.12, 1.157, 1.065);
        b.box_at(
            p,
            v(0.185, 0.071, 0.247),
            Quat::from_rotation_y(sign * 0.23),
            0xdd9861,
        );
        for k in -1..=1 {
            bead(b, p + v(0., 0.038, k as f32 * 0.078), 0.016, OAK);
        }
    }
    crate_box(b, v(-4.819, 0.236, -1.057), 1.51, 0.734, 1.06);
    cup(b, v(-4.637, 0.989, -1.05), 1.638);
    for i in 0..3 {
        let p = v(-4.86, 1.027 + i as f32 * 0.116, -1.17);
        block(
            b,
            p,
            v(0.509, 0.108, 0.717),
            if i % 2 == 0 { MOSS } else { BONE },
        );
    }
}

fn raid(b: &mut Batch, l: &mut Batch) {
    let at = |x, y, z| v(-21. + x, y, 2. + z);
    returns(b, -21., 3.667, 7.7);
    block(b, at(0., 0.046, 2.767), v(16., 0.162, 12.43), PLUM);
    block(b, at(0., 6.396, 0.43), v(15.567, 0.287, 6.24), INK);
    for x in [-6.631, 6.631] {
        beam(b, at(x, 5.915, 1.652), at(x, 6.062, -2.05), 0.294, INK);
    }
    for i in -7..=7 {
        block(
            b,
            at(i as f32, 0.124, 3.369),
            v(0.973, 0.023, 10.079),
            0x563949,
        );
    }
    for i in -13..=13 {
        let x = i as f32 * 0.57;
        block(
            b,
            at(x, 3.05, -2.316),
            v(0.553, 6.1, 0.27),
            if i % 2 == 0 { 0x514159 } else { 0x5a435d },
        );
    }
    for x in [-7.45, -2.05, 2.05, 7.45] {
        block(b, at(x, 3.27, -1.968), v(0.297, 6.47, 0.358), INK);
        for sign in [-1., 1.] {
            beam(
                b,
                at(x, 4.067, -1.945),
                at(x + sign * 1.74, 6.131, -1.94),
                0.211,
                OAK,
            );
        }
    }
    for y in [3.98, 5.91] {
        block(b, at(0., y, -2.082), v(15.395, 0.198, 0.297), INK);
    }
    for i in -4..=4 {
        let p = at(1.57 * i as f32, 4.906, -2.068);
        block(
            l,
            p,
            v(1.183, 1.442, 0.072),
            if i % 3 == 0 { 0xe48889 } else { 0xa391b3 },
        );
        block(b, p + Vec3::Z * 0.085, v(0.074, 1.487, 0.063), INK);
        block(b, p + Vec3::Z * 0.085, v(1.241, 0.064, 0.061), INK);
    }
    for (x, c) in [(-4.245, BLUE), (0., MOSS), (4.245, PINK)] {
        for sign in [-1., 1.] {
            let top = at(x + sign * 1.78, 3.454, 0.36);
            b.rod(top - Vec3::Y * 3.36, top, 0.093, INK);
            bead(b, top, 0.128, BRASS);
        }
        for y in [0.87, 2.42] {
            let p = at(x, y, -0.316);
            block(b, p - Vec3::Y * 0.169, v(3.65, 0.204, 1.527), CEDAR);
            b.candy(p + v(0., 0.079, 0.), v(1.79, 0.273, 0.843), BONE);
            b.candy(p + v(-1.208, 0.293, 0.), v(0.474, 0.205, 0.666), SNOW);
            block(b, p + v(0.448, 0.202, 0.066), v(2.33, 0.293, 1.652), c);
            for k in -4..=4 {
                let dx = 0.321 * k as f32;
                let spill = p + v(dx, 0.347, 0.723);
                if x > 0. && k > 0 {
                    continue;
                }
                let h = if x > 0. {
                    0.08
                } else {
                    0.345 + 0.185 * (k as f32 * 2.21 + y).sin()
                };
                b.candy(spill, v(0.349, 0.219, 0.416), 0xe894ae);
                b.candy(
                    spill + v(0., -h, 0.251),
                    v(0.121, h + 0.039, 0.107),
                    0xf2a8b9,
                );
            }
        }
    }
    // The off-centre clapper belongs to the four-minute bell.
    block(b, at(0., 5.892, 1.716), v(14.73, 0.277, 0.263), OAK);
    let bell = at(0., 3.646, 1.716);
    b.rod(bell + Vec3::Y * 1.045, bell + Vec3::Y * 2.287, 0.079, INK);
    turn(
        b,
        bell,
        &[
            (0., 0.77),
            (0.146, 0.757),
            (0.237, 0.625),
            (0.882, 0.444),
            (1.054, 0.343),
            (1.132, 0.),
        ],
        BRASS,
    );
    tin(b, bell + Vec3::Y * 0.13, 0.77, 0.068, OAK);
    b.rod(
        bell + Vec3::Y * 0.247,
        bell + v(-0.21, -0.22, 0.),
        0.066,
        PLUM,
    );
    bead(b, bell + v(-0.21, -0.214, 0.), 0.164, TEA);
    for side in [-1., 1.] {
        lantern(b, l, at(side * 3.448, 3.852, 1.714), 5.9, 1.195);
        beam(
            b,
            at(side * 5.596, 0.18, 3.494),
            at(side * 3.983, 1.553, 2.274),
            0.204,
            CEDAR,
        );
    }
    let mut d = Dice(771);
    for _ in 0..32 {
        let p = at(d.range(-6., 6.), 0.193, d.range(0.8, 4.7));
        b.candy(
            p,
            v(d.range(0.176, 0.746), 0.104, d.range(0.214, 0.571)),
            d.pick(&[PINK, 0xf4b3c7, 0xb86688]),
        );
    }
    // A fleet of tiny confectioners' nozzles hangs askew over the wet rows.
    for (x, y, z) in [
        (-4.92, 4.326, 0.93),
        (-2.09, 3.601, 1.948),
        (2.53, 4.076, 1.45),
    ] {
        let p = at(x, y, z);
        b.candy(p, v(0.603, 0.373, 0.57), 0xb26082);
        b.candy(p, v(0.796, 0.128, 0.756), PLUM);
        turn(b, p, &[(-0.49, 0.122), (-0.264, 0.35)], PINK);
        for j in -2..=2 {
            bead(
                l,
                p + v(0.229 * j as f32, 0., 0.75 - 0.054 * (j * j) as f32),
                0.058,
                0xff8a9e,
            );
        }
        for j in 0..5 {
            bead(
                l,
                p + v(-0.13 * j as f32, -0.55 - j as f32 * 0.182, 0.),
                0.082 - 0.011 * j as f32,
                0xffb6c6,
            );
        }
    }
}

fn cottage(b: &mut Batch, l: &mut Batch, p: Vec3, tower: bool, swing: bool) {
    block(b, p + v(0., 1.346, 0.), v(4.313, 2.686, 3.547), 0x92575b);
    block(b, p + v(0., 0.274, 0.), v(4.487, 0.512, 3.69), PLUM);
    for j in 0..9 {
        let k = j as f32;
        block(
            b,
            p + v(0., 2.746 + 0.171 * k, 0.),
            v(4.037 - 0.452 * k, 0.188, 3.541),
            if j % 2 == 0 { CEDAR } else { OAK },
        );
    }
    b.rod(
        p + v(0., 4.323, -2.211),
        p + v(0., 4.323, 2.215),
        0.122,
        OAK,
    );
    for sign in [-1., 1.] {
        let center = p + v(sign * 1.235, 3.358, 0.);
        let roof = Quat::from_rotation_z(-0.623 * sign);
        b.box_at(
            center,
            v(3.168, 0.28, 4.387),
            roof,
            if tower { 0x623c5d } else { 0x495070 },
        );
        b.box_at(
            center + v(0., 0.178, 2.129),
            v(3.259, 0.228, 0.172),
            roof,
            BONE,
        );
        for j in 0..6 {
            b.candy(
                center + roof * v(sign * 1.426, 0.167, 0.713 * j as f32 - 1.77),
                v(0.247, 0.218, 0.435),
                0xe7b3c6,
            );
        }
        block(
            b,
            p + v(2.055 * sign, 1.524, 1.789),
            v(0.159, 2.132, 0.205),
            TEA,
        );
        // Shingles, a turned gable and a shuttered side window.
        for k in 0..5 {
            let d = (k as f32 - 2.) * 0.582;
            b.box_at(
                center + roof * v(d, 0.128, 0.),
                v(0.086, 0.125, 4.149),
                roof,
                if tower { 0x975572 } else { 0x614969 },
            );
            let edge = center + roof * v(d, 0.089, 2.225);
            b.candy(edge, v(0.151, 0.219, 0.083), BONE);
            if k % 2 == 0 {
                bead(b, edge - Vec3::Y * 0.158, 0.107, BRASS);
            }
        }
        let side = p + v(sign * 2.191, 1.298, -0.32);
        block(b, side, v(0.169, 1.183, 1.043), PLUM);
        block(
            l,
            side + Vec3::X * sign * 0.089,
            v(0.076, 0.94, 0.832),
            if tower { 0xdc8193 } else { HONEY },
        );
        for rot in [0., 0.451, -0.451] {
            b.box_at(
                side + Vec3::X * sign * 0.149,
                v(0.085, 0.134, 1.18),
                Quat::from_rotation_x(rot),
                CEDAR,
            );
        }
        let win = p + v(1.318 * sign, 1.594, 1.808);
        block(b, win + v(0., -0.614, 0.032), v(1.126, 0.121, 0.357), TEA);
        block(b, win + v(0., 0.603, 0.039), v(1.179, 0.128, 0.305), CEDAR);
        block(b, win, v(0.965, 1.183, 0.168), PLUM);
        block(
            l,
            win + Vec3::Z * 0.102,
            v(0.736, 0.896, 0.07),
            if tower { 0xeb8a96 } else { HONEY },
        );
        block(b, win + Vec3::Z * 0.17, v(0.074, 1.03, 0.075), OAK);
        block(b, win + Vec3::Z * 0.17, v(0.847, 0.085, 0.074), OAK);
    }
    block(b, p + v(0., 0.88, 1.874), v(1.211, 1.74, 0.27), INK);
    b.candy(p + v(0., 1.71, 1.873), v(0.608, 0.554, 0.135), INK);
    arc(b, p + v(0., 1.706, 2.016), 0.612, 0.54, 0., PI, 0.065, TEA);
    for i in -2..=2 {
        let x = i as f32 * 0.223;
        block(
            b,
            p + v(x, 0.96, 2.022),
            v(0.209, 1.541, 0.044),
            if tower { 0x543245 } else { 0x634156 },
        );
    }
    block(b, p + v(0., 0.149, 2.138), v(1.542, 0.304, 0.798), OAK);
    bead(b, p + v(0.373, 0.957, 2.079), 0.084, BRASS);
    let med = p + v(0., 3.111, 1.848);
    face_disc(l, med, 0.34, HONEY, 16);
    arc(b, med, 0.352, 0.352, 0., TAU, 0.085, PLUM);
    if swing {
        for x in [0.672, 1.971] {
            b.rod(
                p + v(x, 4.39 - x * 0.725, 2.178),
                p + v(x, 0.955, 2.371),
                0.036,
                BRASS,
            );
        }
        block(b, p + v(1.347, 0.906, 2.362), v(1.562, 0.172, 0.762), CEDAR);
        block(b, p + v(1.347, 1.14, 2.04), v(1.548, 0.376, 0.127), TEA);
    }
    if tower {
        let tip = p + Vec3::Y * 4.126;
        turn(
            b,
            tip,
            &[
                (0., 0.788),
                (0.485, 0.741),
                (0.75, 0.547),
                (2.957, 0.215),
                (3.232, 0.122),
            ],
            0xce6481,
        );
        for j in 0..5 {
            let h = 0.651 + j as f32 * 0.525;
            tin(
                b,
                tip + Vec3::Y * h,
                0.61 - j as f32 * 0.086,
                0.112,
                0xf0b2b9,
            );
        }
        l.sweet(
            tip + Vec3::Y * 3.437,
            v(0.294, 0.373, 0.294),
            Quat::IDENTITY,
            pigment(0xffa5b7) * 2.8,
            14,
        );
        arc(
            b,
            tip + Vec3::Y * 3.437,
            0.458,
            0.458,
            0.,
            TAU,
            0.038,
            BRASS,
        );
        for j in 0..9 {
            let a = TAU * j as f32 / 9.;
            let p = tip + v(a.cos() * 0.63, 0.447, a.sin() * 0.63);
            b.rod(
                p,
                tip + v(a.cos() * 0.151, 3.096, a.sin() * 0.151),
                0.049,
                PINK,
            );
        }
    } else {
        // Broken chimney and frosting which has set in long sheets overnight.
        b.box_at(
            p + v(1.25, 3.942, 0.02),
            v(0.583, 1.751, 0.689),
            Quat::from_rotation_z(-0.259),
            OAK,
        );
        for j in -4..=4 {
            let x = 0.477 * j as f32;
            b.candy(
                p + v(x, 4.265 - x.abs() * 0.723, 2.247),
                v(0.431, 0.207 + (x * 2.).cos().abs() * 0.361, 0.205),
                PINK,
            );
        }
    }
}

fn ridge(b: &mut Batch, l: &mut Batch) {
    for (x, y, z, swing) in [(-24.5, 1.537, -23.6, false), (-16.777, 2.09, -24.648, true)] {
        let p = v(x, y, z);
        b.sweet(
            v(x, -0.835, z),
            v(7.835, y + 0.924, 7.718),
            Quat::IDENTITY,
            pigment(0x776384),
            24,
        );
        block(b, p - Vec3::Y * 0.265, v(5.83, 0.523, 5.156), 0x695775);
        cottage(b, l, p, true, swing);
        for side in [-1., 1.] {
            let left = p + v(-3.486 * side, -0.462, 0.036);
            for j in -3..=3 {
                let k = left + v(0., 0., j as f32 * 0.604);
                block(b, k + Vec3::Y * 0.556, v(0.106, 1.312, 0.122), PLUM);
                bead(b, k + Vec3::Y * 1.21, 0.106, TEA);
            }
            for dy in [0.366, 0.868] {
                block(b, left + Vec3::Y * dy, v(0.088, 0.122, 3.77), OAK);
            }
        }
    }
    // Low shrubs and a signal wire between the occupied buildings.
    let drop = |k: f32| {
        v(
            -24.45 + 7.63 * k,
            5.27 + 0.463 * k - 1.54 * (PI * k).sin(),
            -23.8 - 0.831 * k,
        )
    };
    for j in 0..19 {
        let a = j as f32 / 19.;
        b.rod(drop(a), drop(a + 1. / 19.), 0.035, INK);
        if matches!(j, 7 | 9 | 11) {
            let p = drop(a);
            lantern(b, l, p - Vec3::Y * 0.446, p.y, 0.589);
        }
    }
    let mut brush = Dice(559);
    for _ in 0..43 {
        let p = v(brush.range(-37., -4.), 0., brush.range(-32., -17.));
        if (-28.5..-12.6).contains(&p.x) && p.z > -25.7 {
            continue;
        }
        let h = brush.range(0.48, 1.726);
        let c = brush.pick(&[0x806588, 0x5e597a, 0x946379]);
        b.candy(p, v(h * 0.736, h, h * 0.74), c);
        b.candy(
            p + Vec3::Y * h * 0.83,
            v(h * 0.429, 0.207, h * 0.51),
            0xd3afb9,
        );
    }
    let mut d = Dice(89532);
    for _ in 0..49 {
        let x = d.range(-45., 41.);
        let z = d.range(-44., -30.);
        let h = d.range(2., 6.);
        b.sweet(
            v(x, -0.53, z),
            v(h * 0.462, h, h * 0.513),
            Quat::IDENTITY,
            pigment(d.pick(&[0x545171, 0x666182, 0x776480, 0x794e73])),
            10,
        );
    }
    for x in [1.94, 7.764, 16.79, 23.57, 30.37, 36.387] {
        cottage(b, l, v(x, 0., -13.813 + d.range(-3., 0.)), false, false);
    }
}

fn yard(b: &mut Batch, l: &mut Batch) {
    for i in 0..17 {
        block(
            b,
            v(15.23 + i as f32 * 0.593, 0.084, -0.733),
            v(0.579, 0.197, 6.451),
            [OAK, 0x976165, 0x855365][i % 3],
        );
    }
    crate_box(b, v(19.677, 0.186, -1.092), 1.926, 1.012, 1.427);
    bonbon(b, v(19.679, 1.329, -0.764), 0xd4b698, 0x665560, 0.087, true);
    crate_box(b, v(20.978, 0.181, -0.94), 0.81, 0.699, 1.078);
    let t = v(20.881, 0.924, -0.717);
    turn(
        b,
        t,
        &[
            (0., 0.168),
            (0.134, 0.204),
            (0.471, 0.18),
            (0.708, 0.207),
            (0.78, 0.134),
        ],
        0x487782,
    );
    for y in [0.047, 0.662] {
        tin(b, t + Vec3::Y * y, 0.207, 0.067, BRASS);
    }
    tin(b, t + Vec3::Y * 0.756, 0.149, 0.118, STEEL);
    tin(b, t + Vec3::Y * 0.857, 0.155, 0.062, BONE);
    arc(
        b,
        t + v(0.177, 0.427, 0.),
        0.149,
        0.223,
        -PI / 2.,
        PI / 2.,
        0.037,
        PLUM,
    );
    cup(b, v(20.326, 1.214, -0.706), 1.082);
    crate_box(b, v(18.156, 0.187, -1.123), 1.115, 0.727, 1.07);
    let mut dice = Dice(20241);
    for i in 0..29 {
        let h = dice.range(0.161, 0.413);
        let p = v(
            18.161 + dice.range(-0.436, 0.448),
            0.912,
            -1.187 + dice.range(-0.458, 0.447),
        );
        b.box_at(
            p,
            v(0.137, h, 0.151),
            Quat::from_rotation_z(dice.range(-0.752, 0.762)),
            [0xeabccc, 0x96b3c2, BONE, 0xd7b782][i % 4],
        );
        if i % 6 == 0 {
            bead(l, p + Vec3::Y * h * 0.51, 0.027, 0xffedb4);
        }
    }
    b.rod(
        v(18.13, 1.045, -0.934),
        v(17.725, 1.507, -0.902),
        0.055,
        BRASS,
    );
    b.rod(
        v(17.571, 0.175, -2.301),
        v(17.571, 4.184, -2.301),
        0.116,
        PLUM,
    );
    arc(
        b,
        v(18.104, 4.183, -2.301),
        0.532,
        0.541,
        0.,
        PI,
        0.065,
        PLUM,
    );
    lantern(b, l, v(18.636, 3.188, -2.292), 4.19, 1.481);
    for i in 0..11 {
        let p = v(14.58 + i as f32 * 1.039, 0.148, -3.88);
        block(b, p + Vec3::Y * 0.635, v(0.132, 1.342, 0.152), PLUM);
        bead(b, p + Vec3::Y * 1.287, 0.132, BRASS);
    }
    for h in [0.614, 1.154] {
        block(b, v(19.895, h, -3.784), v(10.74, 0.138, 0.098), OAK);
    }
    for x in [14.8, 27.37, 29.9, 33.2, 37.15] {
        let h = dice.range(4.957, 9.36);
        let p = v(x, 0., -21.473 + dice.range(-2., 3.));
        turn(b, p, &[(0., 1.381), (1.845, 1.19), (h, 0.543)], 0x694f69);
        for y in [h - 1.389, h - 0.736, h - 0.088] {
            tin(b, p + Vec3::Y * y, 0.738, 0.221, 0x997281);
        }
        for i in 0..7 {
            let t = i as f32;
            b.candy(
                p + v(t * 0.752, h + 0.471 + t * 0.544, 0.),
                v(0.791 + t * 0.329, 0.743 + t * 0.104, 1.05),
                0xb3a0b8,
            );
        }
    }
}

pub(super) fn build(_chapter: u8, set: &mut Batch, light: &mut Batch) {
    ward(set, light);
    raid(set, light);
    ridge(set, light);
    yard(set, light);
}

pub(super) fn shot(_chapter: u8, scene: &str, t: f32) -> (Vec3, Vec3, f32) {
    // Eye, aim, vertical angle and travel. The low sightlines reserve the
    // lower third for the dialogue panel without lifting the camera overhead.
    let (eye, aim, fov, travel) = match scene {
        "ch3_start" => (v(-23.67, 4.38, 16.074), v(-21.526, 2.053, 2.3), 33.25, 0.68),
        "glaze_night_raid" => (
            v(-21.625, 3.172, 14.366),
            v(-21., 2.041, 2.291),
            36.72,
            0.654,
        ),
        "ch3_why" => (v(-0.91, 2.897, 5.062), v(0.01, 1.745, -0.07), 36.5, 0.323),
        "ch3_fizz" => (v(2.16, 2.741, 5.53), v(3.029, 1.521, -1.27), 31.6, 0.327),
        "ch3_choice_count" => (
            v(-3.687, 2.987, 2.003),
            v(-4.372, 2.529, -3.273),
            38.4,
            0.128,
        ),
        "ch3_choice_sit" => (
            v(2.625, 2.48, 4.215),
            v(0.405, 1.839, -0.086),
            34.475,
            0.165,
        ),
        "ch3_choice_arm" => (v(2.694, 2.42, 4.254), v(2.665, 1.656, -0.766), 37.11, 0.213),
        "ch3_fizz_arm" => (v(0.872, 2.849, 4.453), v(0.267, 1.728, 0.18), 39.57, 0.246),
        "ch3_ridge_news" => (
            v(-19.416, 5.548, -5.115),
            v(-20.841, 4.704, -23.983),
            37.79,
            0.765,
        ),
        "ch3_plan" => (
            v(-28.049, 6.431, -10.794),
            v(-20.928, 4.29, -24.012),
            46.93,
            0.421,
        ),
        "ch3_go" => (v(0.1, 2.27, 3.479), v(1.147, 1.974, -0.026), 34.73, 0.198),
        "old_tart_story" => (
            v(18.404, 2.82, 5.757),
            v(19.681, 1.703, -0.96),
            32.936,
            0.314,
        ),
        _ => (v(0.937, 3.07, 9.627), v(-0.183, 1.534, -1.15), 38.67, 0.412),
    };
    let drift = (0.119 * t).sin();
    let approach = 1. - (-0.105 * t.max(0.)).exp();
    (
        eye + v(
            drift * travel,
            0.071 * (0.132 * t).sin(),
            -travel * 0.64 * approach,
        ),
        aim + v(0.036 * drift, 0., 0.),
        fov,
    )
}

// The water changes hands only on the line where Fizz puts it down.
#[derive(Component)]
pub(super) struct TinCup(f32);

pub(super) fn water(
    p: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    material: Handle<StandardMaterial>,
) {
    let mut b = Batch::default();
    cup(&mut b, Vec3::ZERO, 1.15);
    let shape = meshes.add(b.mesh());
    for side in [-1., 1.] {
        p.spawn((
            TinCup(side),
            Mesh3d(shape.clone()),
            MeshMaterial3d(material.clone()),
        ));
    }
}

pub(super) fn place_water(book: Res<super::StoryShot>, mut cups: Query<(&TinCup, &mut Transform)>) {
    if book.chapter != 3 {
        return;
    }
    let set_down = book.scene == "ch3_fizz_arm" && book.line < 11;
    for (TinCup(side), mut tr) in &mut cups {
        let side = *side;
        let hand =
            v(4.486, 0.811, -2.079) + Quat::from_rotation_y(-0.56) * v(side * 0.32, 0.24, 0.58);
        tr.translation = if set_down {
            v(-0.096 + side * 0.319, 1.043, 0.641 - side * 0.031)
        } else if book.scene == "ch3_fizz_arm" && side > 0. {
            v(1.389, 1.306, -0.052) + Quat::from_rotation_y(-0.37) * v(0.32, 0.24, 0.58)
        } else {
            hand
        };
        tr.rotation = Quat::from_rotation_y(if side < 0. { PI } else { 0. });
    }
}
