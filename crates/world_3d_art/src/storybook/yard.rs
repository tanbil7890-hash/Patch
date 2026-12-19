//! The Sorting Yard. A depot on the ridge, lit after closing time.
use crate::geometry::{pigment, Batch, Dice};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const INK: u32 = 0x322638;
const IRON: u32 = 0x4c465e;
const BLUE: u32 = 0x7495bd;
const LIME: u32 = 0x8bb78d;
const PINK: u32 = 0xe389a2;
const RED: u32 = 0xb45167;
const WHEAT: u32 = 0xc38a63;
const HONEY: u32 = 0xe5b172;
const OAK: u32 = 0x844e46;
const CRUST: u32 = 0x603d41;
const ICE: u32 = 0xdcd1c0;
const PAPER: u32 = 0xffe6ba;
const BRASS: u32 = 0xb97c59;
const GLASS: u32 = 0xffc07f;
const RIBBON: u32 = 0x537482;
const FLAVORS: [u32; 4] = [PINK, RED, LIME, BLUE];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

// The same local axes let us turn the houses on their sides, tip the
// ledger towards the reader and tilt individual drawings on the gate.
#[derive(Clone, Copy)]
struct Frame(Vec3, Quat);

fn at(x: f32, y: f32, z: f32) -> Frame {
    Frame(v(x, y, z), Quat::IDENTITY)
}

impl Frame {
    fn point(self, p: Vec3) -> Vec3 {
        self.0 + self.1 * p
    }
    fn offset(self, x: f32, y: f32, z: f32) -> Self {
        Self(self.point(v(x, y, z)), self.1)
    }
    fn turn(self, q: Quat) -> Self {
        Self(self.0, self.1 * q)
    }
    fn board(self, b: &mut Batch, p: Vec3, size: Vec3, col: u32) {
        b.box_at(self.point(p), size, self.1, col);
    }
    fn candy(self, b: &mut Batch, p: Vec3, radius: Vec3, col: u32) {
        b.sweet(self.point(p), radius, self.1, pigment(col), 8);
    }
    fn rod(self, b: &mut Batch, a: Vec3, end: Vec3, r: f32, col: u32) {
        b.rod(self.point(a), self.point(end), r, col);
    }
    // A closed frustum about local Y. Two separate caps give the corners
    // sharp enamel highlights while leaving the barrel smooth.
    fn tin(self, b: &mut Batch, bottom: f32, top: f32, height: f32, col: u32) {
        let paint = pigment(col);
        b.patch(14, 1, |u, t| {
            let (s, c) = (TAU * u).sin_cos();
            let r = bottom + (top - bottom) * t;
            let n = v(c, (bottom - top) / height, s).normalize();
            (self.point(v(c * r, height * t, s * r)), self.1 * n, paint)
        });
        for (y, r, sign) in [(0., bottom, -1.), (height, top, 1.)] {
            b.patch(14, 1, |u, t| {
                let (s, c) = (TAU * u * sign).sin_cos();
                let q = (1. - t) * r;
                (
                    self.point(v(c * q, y, s * q)),
                    self.1 * Vec3::Y * sign,
                    paint,
                )
            });
        }
    }
    fn face(self, b: &mut Batch, p: Vec3, r: f32, depth: f32, col: u32) {
        self.offset(p.x, p.y, p.z)
            .turn(Quat::from_rotation_x(FRAC_PI_2))
            .tin(b, r, r, depth, col);
    }
}

// Small painted lettering on the bin fronts, wrappers, and vote placard.
// Each pair of digits addresses one of the points on a three-by-five grid.
fn paint(b: &mut Batch, frame: Frame, text: &str, h: f32, ink: u32) {
    for (i, ch) in text.bytes().enumerate() {
        let lines: &[&[u8]] = match ch {
            b'P' => &[&[0, 4, 24, 22, 2]],
            b'I' => &[&[4, 24], &[14, 10], &[0, 20]],
            b'N' => &[&[0, 4, 20, 24]],
            b'K' => &[&[0, 4], &[24, 2, 20]],
            b'R' => &[&[0, 4, 24, 22, 2, 20]],
            b'E' => &[&[24, 4, 0, 20], &[2, 12]],
            b'D' => &[&[0, 4, 14, 23, 21, 10, 0]],
            b'G' => &[&[24, 4, 0, 20, 22, 12]],
            b'B' => &[&[0, 4, 24, 23, 12, 21, 20, 0], &[2, 12]],
            b'L' => &[&[4, 0, 20]],
            b'U' => &[&[4, 0, 20, 24]],
            b'V' => &[&[4, 10, 24]],
            b'O' => &[&[0, 4, 24, 20, 0]],
            b'T' => &[&[4, 24], &[14, 10]],
            b'H' => &[&[4, 0], &[2, 22], &[24, 20]],
            _ => &[],
        };
        let pen = |a: u8| {
            let x = (i as f32 - (text.len() - 1) as f32 / 2.) * 0.82;
            v(
                x + (a / 10) as f32 * 0.25 - 0.25,
                (a % 10) as f32 * 0.25 - 0.5,
                0.,
            ) * h
        };
        for path in lines {
            for stroke in path.windows(2) {
                frame.rod(b, pen(stroke[0]), pen(stroke[1]), h * 0.055, ink);
            }
        }
    }
}

fn lantern(b: &mut Batch, light: &mut Batch, p: Vec3, r: f32, color: u32) {
    let bulb = Frame(p, Quat::IDENTITY);
    bulb.candy(light, Vec3::ZERO, v(1., 1.32, 1.) * r, color);
    for y in [-1.19, 1.19] {
        bulb.offset(0., y * r - 0.08 * r, 0.)
            .tin(b, r * 0.57, r * 0.57, r * 0.16, INK);
    }
    bulb.rod(
        b,
        v(0., -1.22 * r, 0.),
        v(0., -1.91 * r, 0.),
        0.086 * r,
        BRASS,
    );
    bulb.candy(b, v(0., -1.90 * r, 0.), Vec3::splat(r * 0.16), RED);
}

fn garland(b: &mut Batch, light: &mut Batch, a: Vec3, end: Vec3, sag: f32, count: usize) {
    let pos = |i: usize| {
        let u = i as f32 / (count * 2) as f32;
        a.lerp(end, u) - Vec3::Y * (4. * u * (1. - u) * sag)
    };
    for i in 0..count * 2 {
        let p = pos(i);
        b.rod(p, pos(i + 1), 0.024, INK);
        if i % 2 == 1 {
            b.rod(p, p - Vec3::Y * 0.29, 0.022, INK);
            lantern(
                b,
                light,
                p - Vec3::Y * 0.43,
                0.177,
                [GLASS, 0xffaf82, 0xffda9a][i % 3],
            );
        }
    }
}

fn barrel(b: &mut Batch, p: Frame, col: u32) {
    p.tin(b, 0.49, 0.49, 0.94, col);
    for y in [0.04, 0.75, 0.91] {
        p.offset(0., y, 0.).tin(b, 0.51, 0.51, 0.061, IRON);
    }
    p.board(b, v(0., 0.43, 0.48), v(0.50, 0.30, 0.037), PAPER);
    p.candy(b, v(0., 0.43, 0.504), v(0.12, 0.099, 0.025), RED);
}
fn crate_seat(b: &mut Batch, p: Frame) {
    p.board(b, v(0., 0.39, 0.), v(1., 0.78, 0.93), OAK);
    for i in 0..4 {
        p.board(
            b,
            v(i as f32 * 0.24 - 0.36, 0.39, 0.47),
            v(0.22, 0.76, 0.025),
            WHEAT,
        );
    }
    for y in [0.08, 0.70] {
        p.board(b, v(0., y, 0.50), v(1.04, 0.135, 0.065), BRASS);
    }
    p.offset(0., 0.39, 0.55)
        .turn(Quat::from_rotation_z(0.53))
        .board(b, Vec3::ZERO, v(1.08, 0.115, 0.055), HONEY);
}

fn district(b: &mut Batch, light: &mut Batch, rng: &mut Dice) {
    // The valley's sugar silos fade into rounded violet hills.
    for i in 0..15 {
        let x = i as f32 * 11. - 77.;
        let h = rng.range(11., 29.);
        let z = rng.range(-77., -63.);
        b.sweet(
            v(x, 0., z),
            v(16., h, 14.),
            Quat::IDENTITY,
            pigment(rng.pick(&[0x615973, 0x514e6b, 0x695e7b])),
            12,
        );
    }
    for i in 0..16 {
        let x = i as f32 * 7.8 - 58.;
        let h = rng.range(6., 11.4);
        let z = rng.range(-42., -31.);
        let mill = at(x, 0., z);
        let col = rng.pick(&[0x6d4756, 0x7a5761, 0x514761, 0x57465a]);
        mill.board(b, v(0., h * 0.5, 0.), v(7.6, h, 7.), col);
        mill.board(b, v(0., h, 0.), v(8., 0.39, 7.5), IRON);
        for (dx, height) in [(-2.1, h + 2.), (1.9, h + 6.)] {
            let tower = mill.offset(dx, h, 0.);
            tower.tin(b, 1.42, 1.40, height * 0.37, IRON);
            tower
                .offset(0., height * 0.37, 0.)
                .tin(b, 1.58, 0.35, 1.38, col);
            for y in [0.35, height * 0.35] {
                tower.offset(0., y, 0.).tin(b, 1.47, 1.47, 0.19, BRASS);
            }
            if dx > 0. {
                let tube = tower.offset(0., height * 0.37 + 0.67, 0.);
                let ext = rng.range(3.5, 8.8);
                tube.tin(b, 0.57, 0.42, ext, CRUST);
                for j in 0..4 {
                    tube.offset(0., ext * (0.18 + 0.25 * j as f32), 0.)
                        .tin(b, 0.55, 0.55, 0.32, 0xab7e78);
                }
                tube.candy(light, v(0., ext, 0.), Vec3::splat(0.16), 0xff8856);
            }
        }
        for row in 0..3 {
            for bay in 0..5 {
                let bay = v(bay as f32 * 1.33 - 2.66, h - 1.32 - 1.87 * row as f32, 3.53);
                mill.board(b, bay, v(0.92, 1.26, 0.12), INK);
                if rng.unit() > 0.37 {
                    mill.board(light, bay + Vec3::Z * 0.071, v(0.65, 0.85, 0.06), 0xe29970);
                }
            }
        }
    }
    for side in [-1., 1.] {
        let p = at(side * 33., 0., -9.);
        p.board(b, v(0., 3.1, 0.), v(10., 6.2, 24.), 0x704756);
        for i in 0..5 {
            let pier = p.offset(-4. * side, 0., i as f32 * 4.8 - 9.6);
            pier.tin(b, 2., 1.68, 9., 0x635068);
            pier.offset(0., 8.9, 0.).tin(b, 2.09, 0.33, 2.2, IRON);
            for y in [1., 7.8] {
                pier.offset(0., y, 0.).tin(b, 2.1, 2.08, 0.27, BRASS);
            }
        }
    }
    for z in [-25., -21.] {
        for side in [-1., 1.] {
            b.rod(v(side * 27., 7., z), v(side * 27., 0., z), 0.28, IRON);
        }
        b.rod(v(-27., 6.8, z), v(27., 6.8, z), 0.31, BRASS);
    }
    for i in 0..9 {
        let x = -26. + i as f32 * 6.5;
        b.rod(v(x, 8.9, -21.), v(x, 0., -21.), 0.14, IRON);
        if i < 8 {
            garland(b, light, v(x, 8.9, -21.), v(x + 6.5, 8.9, -21.), 0.67, 3);
        }
    }
    // The yard apron is built from staggered slabs of cocoa and wafer.
    at(0., 0., 0.).board(b, v(0., 0.02, -4.), v(58., 0.24, 43.), 0x615363);
    for row in 0..12 {
        for col in 0..9 {
            let p = at(
                col as f32 * 6.0 - 24. + (row % 2) as f32 * 2.,
                0.143,
                row as f32 * 3.34 - 22.,
            );
            p.board(
                b,
                Vec3::ZERO,
                v(5.965, 0.07, 3.31),
                rng.pick(&[0x776574, 0x786573, 0x816a75, 0x705e6a]),
            );
        }
    }
    for x in [-9.2, 9.2] {
        for i in 0..36 {
            let z = i as f32 - 19.;
            at(x, 0.20, z).board(b, Vec3::ZERO, v(2.35, 0.105, 0.24), CRUST);
        }
        for dx in [-0.81, 0.81] {
            at(x + dx, 0.29, -1.5).board(b, Vec3::ZERO, v(0.12, 0.13, 36.), IRON);
        }
    }
}

// A cracked public-address horn, with a brass lip and a black throat.
fn horn(b: &mut Batch, f: Frame) {
    let bell = f.turn(Quat::from_rotation_x(FRAC_PI_2));
    bell.tin(b, 0.20, 0.63, 0.89, BRASS);
    bell.offset(0., 0.88, 0.).tin(b, 0.69, 0.69, 0.12, HONEY);
    bell.offset(0., 0.995, 0.).tin(b, 0.58, 0.58, 0.023, CRUST);
    bell.offset(0., 1.015, 0.).tin(b, 0.31, 0.31, 0.032, INK);
    bell.offset(0., 1.04, 0.).tin(b, 0.16, 0.11, 0.20, BRASS);
}

fn wreck(b: &mut Batch, side: f32, r: &mut Dice) {
    let house = at(4.62 * side, 2.20, -3.38)
        .turn(Quat::from_rotation_y(0.12 * side))
        .turn(Quat::from_rotation_z(-side * 1.32));
    house.board(b, v(0., 2.60, 0.), v(4.78, 5.2, 4.1), OAK);
    for i in 0..8 {
        let y = 0.36 + i as f32 * 0.64;
        house.board(
            b,
            v(0., y, 2.054),
            v(4.58, 0.592, 0.135),
            r.pick(&[0xa15c4d, 0x955044, 0xad6850, 0xa3644e]),
        );
    }
    for s in [-1., 1.] {
        house.board(b, v(2.19 * s, 2.55, 2.16), v(0.25, 5.14, 0.33), INK);
        for i in 0..10 {
            let y = i as f32 * 0.53;
            house.candy(b, v(2.30 * s, y, 2.25), v(0.19, 0.37, 0.21), 0xb7afb0);
        }
        let roof = house
            .offset(s * 1.33, 6.02, 0.)
            .turn(Quat::from_rotation_z(-0.57 * s));
        roof.board(b, Vec3::ZERO, v(3.33, 0.55, 4.99), IRON);
        roof.board(b, v(0., 0.29, 0.), v(3.48, 0.14, 5.13), 0xb8acac);
        for i in 0..8 {
            roof.candy(
                b,
                v(i as f32 * 0.43 - 1.51, 0.16, 2.5),
                v(0.30, r.range(0.21, 0.47), 0.20),
                0xb8acac,
            );
        }
    }
    for y in [0.49, 2.65, 4.82] {
        house.board(b, v(0., y, 2.16), v(4.8, 0.18, 0.24), 0x43313c);
        for x in [-2., -1.24, 1.24, 2.] {
            house.face(b, v(x, y, 2.26), 0.074, 0.10, BRASS);
        }
    }
    for y in [1.52, 3.82] {
        house.face(b, v(0., y, 2.13), 0.85, 0.11, BRASS);
        house.face(b, v(0., y, 2.24), 0.69, 0.10, INK);
        for dir in [Vec3::X, Vec3::Y] {
            house.rod(
                b,
                v(0., y, 2.35) - dir * 0.73,
                v(0., y, 2.35) + dir * 0.73,
                0.069,
                IRON,
            );
        }
    }
    for i in 0..27 {
        let x = side * r.range(5.3, 11.4);
        let z = r.range(0., 3.96);
        let f = at(x, 0.33, z)
            .turn(Quat::from_rotation_y(r.range(-1.6, 1.6)))
            .turn(Quat::from_rotation_z(r.range(-0.41, 0.41)));
        if i % 5 == 0 {
            f.board(b, Vec3::ZERO, v(2.4, 0.23, 0.28), INK);
            f.rod(b, v(0.74, 0.11, 0.), v(0.74, 0.34, 0.), 0.034, IRON);
        } else {
            f.board(
                b,
                Vec3::ZERO,
                v(r.range(0.31, 1.16), 0.27, r.range(0.32, 0.63)),
                r.pick(&[OAK, WHEAT, ICE, CRUST]),
            );
        }
    }
}

fn sorter(b: &mut Batch, light: &mut Batch) {
    let stand = at(0., 0.18, -2.75);
    stand.board(b, v(0., 1.57, 0.), v(6.29, 3.16, 0.94), 0x49394a);
    for x in [-2.94, 2.94] {
        stand.board(b, v(x, 2.16, 0.), v(0.34, 4.34, 1.), IRON);
        stand.board(b, v(x, 4.30, 0.), v(0.62, 0.26, 1.21), BRASS);
        for y in [1., 2., 3., 4.] {
            stand.face(b, v(x, y, 0.50), 0.093, 0.10, HONEY);
        }
    }
    stand.board(b, v(0., 3.67, 0.), v(6.16, 0.42, 1.61), IRON);
    for i in 0..16 {
        stand.candy(
            b,
            v(-2.76 + i as f32 * 0.368, 3.88, 0.64),
            v(0.33, 0.13, 0.30),
            0xbaaeb0,
        );
    }
    let panel = stand
        .offset(0., 2.96, 0.74)
        .turn(Quat::from_rotation_z(-0.061));
    panel.board(b, Vec3::ZERO, v(4.65, 1.89, 0.64), BRASS);
    panel.board(b, v(0., 0., 0.31), v(4.46, 1.73, 0.13), 0xb76a7b);
    panel.board(b, v(-0.31, 0., 0.40), v(2.35, 1.27, 0.09), INK);
    for (i, col) in FLAVORS.into_iter().enumerate() {
        panel.face(
            if i == 1 { light } else { b },
            v(-1.13 + i as f32 * 0.54, 0.02, 0.45),
            0.157,
            0.067,
            col,
        );
    }
    for i in 0..5 {
        panel.board(
            b,
            v(1.49, 0.26 - i as f32 * 0.15, 0.43),
            v(0.85, 0.075, 0.086),
            CRUST,
        );
    }
    let split = [
        v(0.28, 0.94, 0.46),
        v(-0.05, 0.38, 0.49),
        v(0.26, 0.13, 0.5),
        v(0.08, -0.16, 0.5),
        v(0.23, -0.36, 0.5),
        v(-0.17, -0.89, 0.45),
    ];
    for s in split.windows(2) {
        panel.rod(b, s[0], s[1], 0.047, INK);
    }
    for x in [-2.05, 2.06] {
        for y in [-0.64, 0.62] {
            panel.face(b, v(x, y, 0.37), 0.071, 0.077, HONEY);
        }
    }
    stand.rod(b, v(0., 3.5, 0.), v(0., 5., 0.), 0.13, IRON);
    horn(
        b,
        stand
            .offset(0., 4.84, 0.)
            .turn(Quat::from_rotation_y(-0.34)),
    );
    for side in [-1., 1.] {
        stand.rod(
            b,
            v(side * 0.1, 4.32, 0.),
            v(side * 2.92, 3.84, 0.),
            0.09,
            INK,
        );
        lantern(
            b,
            light,
            stand.point(v(side * 2.54, 3.19, 0.94)),
            0.216,
            GLASS,
        );
    }

    // Only the first bin has a pillow. The other enamel floors are bare.
    for (i, col) in FLAVORS.into_iter().enumerate() {
        let x = i as f32 * 2.57 - 3.855;
        let p = at(x, 0.18, 0.79);
        p.board(b, v(0., 0.13, 0.), v(2.42, 0.26, 2.44), IRON);
        p.board(b, v(0., 0.30, 0.), v(2.23, 0.12, 2.29), col);
        p.board(b, v(0., 0.93, -1.15), v(2.36, 1.66, 0.19), col);
        p.board(b, v(0., 1.78, -1.15), v(2.46, 0.13, 0.26), BRASS);
        p.board(b, v(0., 0.62, 1.19), v(2.40, 0.97, 0.18), col);
        p.board(b, v(0., 1.14, 1.19), v(2.5, 0.125, 0.24), HONEY);
        for side in [-1., 1.] {
            let dx = side * 1.117;
            p.board(b, v(dx, 0.70, 0.), v(0.14, 0.87, 2.29), col);
            p.rod(b, v(dx, 1.78, -1.15), v(dx, 1.14, 1.19), 0.067, BRASS);
            for z in [-0.76, -0.34, 0.10, 0.49, 0.92] {
                p.rod(b, v(dx, 1.06, z), v(dx, 1.47 - 0.276 * z, z), 0.042, BRASS);
            }
            p.face(b, v(1.04 * side, 0.67, 1.26), 0.062, 0.071, IRON);
        }
        p.board(b, v(0., 0.68, 1.30), v(1.78, 0.56, 0.072), PAPER);
        paint(
            b,
            p.offset(0., 0.68, 1.35),
            ["PINK", "RED", "GREEN", "BLUE"][i],
            0.335,
            INK,
        );
        // Faded paint marks the waiting lines stretching towards the tracks.
        let line = p.offset(0., 0.008, 2.05);
        line.board(b, Vec3::ZERO, v(2.04, 0.009, 0.13), col);
        for stripe in 0..6 {
            let tick = line.offset(0., 0., 0.51 + stripe as f32 * 1.48);
            for side in [-1., 1.] {
                tick.board(b, v(side, 0., 0.), v(0.093, 0.012, 0.89), col);
                tick.candy(b, v(side * 0.19, 0., 0.25), v(0.082, 0.009, 0.186), col);
            }
        }
        if i == 0 {
            p.candy(b, v(0., 0.56, 0.), v(0.97, 0.33, 0.92), 0xff9cb1);
            for x in [-0.49, 0., 0.49] {
                p.candy(
                    b,
                    v(x, 0.856 - x * x * 0.66, 0.),
                    v(0.077, 0.046, 0.077),
                    HONEY,
                );
            }
        }
    }
    for side in [-1., 1.] {
        let p = at(5.72 * side, 0.19, -0.53);
        p.tin(b, 0.4, 0.3, 0.6, IRON);
        p.rod(b, Vec3::ZERO, v(0., 5.01, 0.), 0.09, BRASS);
        p.candy(b, v(0., 5.05, 0.), Vec3::splat(0.19), HONEY);
        garland(
            b,
            light,
            p.point(v(0., 4.96, 0.)),
            v(0., 4.69, -2.75),
            0.64,
            4,
        );
    }
}

// Soft sugar lozenges sit with their arms tucked in and their feet hanging.
// Their two little wrapper twists match the silhouettes on the gate.
fn sitter(b: &mut Batch, p: Frame, color: u32, size: f32) {
    let oval = |b: &mut Batch, q: Vec3, r: Vec3, c: u32| p.candy(b, q * size, r * size, c);
    oval(b, v(0., 0.36, 0.), v(0.33, 0.38, 0.27), color);
    oval(b, v(0., 0.84, 0.), v(0.41, 0.37, 0.34), color);
    for d in [-1., 1.] {
        oval(b, v(0.24 * d, 1.13, 0.), v(0.12, 0.18, 0.12), color);
        oval(b, v(0.144 * d, 0.86, 0.318), v(0.045, 0.064, 0.029), INK);
        oval(
            b,
            v(0.144 * d - 0.009, 0.89, 0.342),
            Vec3::splat(0.015),
            PAPER,
        );
        oval(b, v(0.226 * d, 0.779, 0.278), v(0.065, 0.026, 0.015), PINK);
        oval(b, v(0.15 * d, 0.09, 0.23), v(0.115, 0.109, 0.23), color);
        oval(b, v(0.15 * d, -0.049, 0.374), v(0.111, 0.195, 0.092), color);
        oval(b, v(0.15 * d, -0.201, 0.437), v(0.13, 0.099, 0.17), IRON);
        let elbow = v(0.285 * d, 0.26, 0.209) * size;
        let hand = v(-0.031 * d, 0.34 + d * 0.043, 0.29) * size;
        p.rod(
            b,
            v(0.27 * d, 0.47, 0.08) * size,
            elbow,
            0.075 * size,
            color,
        );
        p.rod(b, elbow, hand, 0.074 * size, color);
        p.candy(b, elbow, Vec3::splat(0.083 * size), color);
        p.candy(b, hand, Vec3::splat(0.095 * size), color);
    }
    oval(b, v(0., 0.731, 0.328), v(0.054, 0.016, 0.016), INK);
    oval(b, v(0., 0.58, 0.04), v(0.343, 0.079, 0.301), PAPER);
    for (x, y) in [(-0.18, 1.03), (-0.09, 1.11), (0.04, 1.06)] {
        oval(b, v(x, y, 0.242), Vec3::splat(0.023), PAPER);
    }
}

fn bench(b: &mut Batch, light: &mut Batch) {
    let f = at(-16., 0.19, 1.);
    f.board(b, v(0., 2.44, -2.29), v(11., 4.9, 0.46), 0x635167);
    for x in -7..=7 {
        f.board(
            b,
            v(x as f32 * 0.72, 2.35, -2.04),
            v(0.65, 4.52, 0.09),
            0x726076,
        );
    }
    f.board(b, v(0., 4.8, -1.06), v(11.53, 0.41, 3.29), IRON);
    // The stepped loading bay parapet masks the far side of the gate
    // during the high dolly over the sorting lanes.
    f.board(b, v(0., 6.64, -2.38), v(11., 3.45, 0.46), 0x635167);
    for i in -3..=3 {
        let window = f.offset(i as f32 * 1.52, 6.53, -2.09);
        window.board(b, Vec3::ZERO, v(1.38, 2.09, 0.17), INK);
        for side in [-1., 1.] {
            window.board(
                light,
                v(0., side * 0.49, 0.087),
                v(1.21, 0.85, 0.084),
                0xc88a72,
            );
        }
    }
    f.board(b, v(0., 8.32, -2.30), v(11.49, 0.34, 1.35), IRON);
    let door = f.offset(0., 0., -1.92);
    door.board(b, v(0., 2., 0.), v(3.28, 4., 0.23), INK);
    for side in [-1., 1.] {
        door.board(b, v(side * 0.77, 1.94, 0.14), v(1.43, 3.85, 0.136), RIBBON);
        door.board(b, v(side * 1.72, 2.01, 0.04), v(0.21, 4.11, 0.27), WHEAT);
        for i in 0..5 {
            door.candy(
                b,
                v(side * 1.72, 3.97 - i as f32 * 0.73, 0.22),
                v(0.2, 0.43, 0.13),
                ICE,
            );
        }
        door.face(b, v(side * 0.24, 2.43, 0.23), 0.093, 0.11, HONEY);
        let window = f.offset(side * 3.6, 2.74, -1.94);
        window.board(b, Vec3::ZERO, v(2.37, 2.48, 0.26), INK);
        for i in [-1., 1.] {
            for j in [-1., 1.] {
                window.board(
                    light,
                    v(i * 0.52, j * 0.54, 0.14),
                    v(0.93, 0.96, 0.075),
                    0xd89577,
                );
            }
        }
        f.board(b, v(side * 2.68, 2.22, -0.66), v(0.15, 4.43, 0.15), CRUST);
        lantern(b, light, f.point(v(side * 2.68, 2.41, -0.5)), 0.244, GLASS);
        f.board(b, v(side * 1.78, 0.38, 0.), v(0.13, 0.76, 0.63), IRON);
        f.board(b, v(side * 1.78, 1., -0.40), v(0.14, 1.88, 0.14), IRON);
    }
    for i in 0..9 {
        door.candy(
            b,
            v(i as f32 * 0.42 - 1.68, 4.07, 0.24),
            v(0.33, 0.32 + (i % 3) as f32 * 0.13, 0.25),
            ICE,
        );
    }
    f.board(b, v(0., 0.74, 0.), v(4.41, 0.16, 0.72), WHEAT);
    f.board(b, v(0., 1.53, -0.42), v(4.41, 0.38, 0.11), OAK);
    for (x, col, size) in [
        (-1.11, BLUE, 1.02),
        (0., LIME, 0.82),
        (1.11, 0xdc9864, 0.98),
    ] {
        sitter(
            b,
            f.offset(x, 0.82, 0.).turn(Quat::from_rotation_y(-0.19 * x)),
            col,
            size,
        );
    }
    let paper = f
        .offset(0.16, 0.016, 1.02)
        .turn(Quat::from_rotation_y(-0.19));
    paper.board(b, Vec3::ZERO, v(1.05, 0.022, 0.79), PAPER);
    paper.candy(b, v(0., 0.022, 0.), v(0.21, 0.021, 0.25), LIME);
    for x in [-0.16, 0.16] {
        paper.candy(b, v(x, 0.021, -0.16), v(0.078, 0.023, 0.14), LIME);
    }
    paper.rod(b, v(-0.8, 0.034, 0.14), v(-0.53, 0.034, 0.44), 0.045, LIME);
    crate_seat(b, f.offset(-3.12, 0., 0.).turn(Quat::from_rotation_y(0.34)));
    barrel(b, f.offset(3.21, 0., 0.14), OAK);
}

fn book(b: &mut Batch, light: &mut Batch) {
    let f = at(13., 0.18, 1.);
    f.board(b, v(0., 1.11, 0.), v(4.67, 0.19, 2.96), CRUST);
    for i in 0..7 {
        f.board(
            b,
            v(0., 1.218, i as f32 * 0.414 - 1.24),
            v(4.64, 0.047, 0.40),
            [OAK, 0x97594e, WHEAT][i % 3],
        );
    }
    for d in [-1., 1.] {
        f.board(b, v(d * 1.98, 0.55, 0.), v(0.25, 1.14, 2.22), OAK);
        f.board(b, v(d * 2.04, 2.12, -1.4), v(0.15, 4.25, 0.15), IRON);
    }
    f.board(b, v(0., 4.21, -1.39), v(4.62, 0.18, 0.24), BRASS);
    f.board(b, v(0., 2.46, -1.49), v(3.99, 2.19, 0.098), 0x4f4b60);
    for i in 0..5 {
        let sheet = f
            .offset(i as f32 * 0.66 - 1.3, 2.67, -1.40)
            .turn(Quat::from_rotation_z((i as f32 * 1.3).cos() * 0.11));
        sheet.board(
            b,
            Vec3::ZERO,
            v(0.55, 0.89, 0.026),
            [PINK, ICE, HONEY][i % 3],
        );
        sheet.face(b, v(0., 0.36, 0.02), 0.038, 0.031, BRASS);
        for j in 0..4 {
            sheet.board(
                b,
                v(0., 0.17 - j as f32 * 0.125, 0.02),
                v(0.39, 0.021, 0.01),
                CRUST,
            );
        }
    }
    // The pages open towards the camera. A folded strip is missing
    // from the right column, directly below a faint yellow swatch.
    let ledger = f
        .offset(-0.15, 1.29, 0.12)
        .turn(Quat::from_rotation_y(0.09));
    ledger.board(b, Vec3::ZERO, v(2.22, 0.094, 1.72), 0x7b344f);
    for d in [-1., 1.] {
        let page = ledger
            .offset(d * 0.525, 0.099, 0.)
            .turn(Quat::from_rotation_z(d * 0.081));
        page.board(b, Vec3::ZERO, v(1.023, 0.139, 1.60), 0xc39171);
        page.board(b, v(0., 0.074, 0.), v(1.028, 0.012, 1.604), PAPER);
        for row in 0..9 {
            let z = row as f32 * 0.148 - 0.56;
            page.board(b, v(0., 0.084, z + 0.064), v(0.96, 0.005, 0.011), PINK);
            if d > 0. && row == 6 {
                page.board(b, v(0., 0.087, z), v(0.95, 0.006, 0.11), 0xd4a98a);
                continue;
            }
            let ink = if row == 5 { 0xd49d65 } else { 0x964d59 };
            let strokes = 4 + ((row * 3 + usize::from(d > 0.)) % 5);
            let mut nib = v(-0.418, 0.092, z + 0.031);
            for j in 0..strokes {
                let x = -0.395 + j as f32 * 0.057;
                let arch = if (row + j) % 3 == 0 { 0.04 } else { 0.013 };
                let apex = v(x + 0.025, 0.092, z - arch);
                let end = v(x + 0.015, 0.092, z + 0.017);
                page.rod(b, nib, apex, 0.008, ink);
                page.rod(b, apex, end, 0.008, ink);
                nib = end;
            }
            page.rod(b, nib, nib + v(0.065, 0., -0.018), 0.007, ink);
            let col = [BLUE, LIME, RED, PINK, BLUE, HONEY, PINK, ICE, LIME][row];
            page.candy(b, v(0.28, 0.091, z), v(0.106, 0.009, 0.046), col);
        }
        page.board(b, v(0.114, 0.085, 0.), v(0.012, 0.004, 1.46), RED);
    }
    ledger.rod(b, v(0., 0.138, -0.8), v(0., 0.138, 0.8), 0.027, CRUST);
    ledger.board(b, v(0.12, 0.103, 0.91), v(0.088, 0.01, 0.38), RED);
    let weight = ledger.offset(-0.78, 0.217, -0.56);
    weight.tin(b, 0.176, 0.14, 0.168, PINK);
    weight.candy(b, v(0., 0.161, 0.), v(0.144, 0.124, 0.144), PINK);
    weight.candy(light, v(-0.066, 0.24, 0.077), v(0.031, 0.024, 0.015), PAPER);
    let corner = f.offset(1.66, 1.25, -0.56);
    corner.tin(b, 0.33, 0.26, 0.16, BRASS);
    lantern(b, light, corner.point(v(0., 0.50, 0.)), 0.26, GLASS);
    corner.offset(0., 0.82, 0.).tin(b, 0.21, 0.123, 0.12, BRASS);
    for x in [-0.21, 0.21] {
        corner.rod(b, v(x, 0.1, 0.), v(x, 0.89, 0.), 0.022, IRON);
    }
    let sheet = f.offset(1.53, 1.26, 0.65).turn(Quat::from_rotation_y(0.28));
    sheet.board(b, Vec3::ZERO, v(0.99, 0.026, 0.85), ICE);
    sheet.board(b, v(0., 0.019, 0.), v(0.98, 0.018, 0.84), PAPER);
    for (i, col) in [LIME, BLUE, HONEY].into_iter().enumerate() {
        let x = 0.22 * i as f32 - 0.23;
        let pencil =
            sheet
                .offset(x, 0.066, -0.23 + i as f32 * 0.027)
                .turn(Quat::from_rotation_arc(
                    Vec3::Y,
                    v(-0.13, 0., 0.48).normalize(),
                ));
        pencil.tin(b, 0.043, 0.043, 0.5, col);
        pencil
            .offset(0., 0.5, 0.)
            .tin(b, 0.043, 0.012, 0.087, WHEAT);
        pencil
            .offset(0., 0.587, 0.)
            .tin(b, 0.012, 0.004, 0.025, col);
        pencil
            .offset(0., 0.027, 0.)
            .tin(b, 0.045, 0.045, 0.022, PAPER);
    }
    // The burn branch brings the matchbox at the back of the desk into focus.
    let matches = f
        .offset(0.96, 1.296, -1.02)
        .turn(Quat::from_rotation_y(-0.23));
    matches.board(b, Vec3::ZERO, v(0.47, 0.105, 0.29), RED);
    matches.board(b, v(-0.233, 0., 0.), v(0.034, 0.093, 0.255), PAPER);
    matches.board(b, v(0., 0., 0.145), v(0.39, 0.077, 0.01), CRUST);
    matches.board(b, v(0., 0.055, 0.), v(0.36, 0.008, 0.19), PAPER);
    for d in [-1., 1.] {
        let stick = matches
            .offset(d * 0.051, -0.029, 0.242 + d * 0.05)
            .turn(Quat::from_rotation_y(d * 0.10));
        stick.board(b, Vec3::ZERO, v(0.35, 0.029, 0.029), WHEAT);
        stick.candy(b, v(-0.17, 0., 0.), v(0.043, 0.028, 0.032), RED);
    }
    let scarf = f
        .offset(-1.82, 1.27, 0.38)
        .turn(Quat::from_rotation_y(-0.16));
    scarf.board(b, v(0., 0.034, 0.), v(0.61, 0.107, 1.66), RIBBON);
    for i in 0..6 {
        scarf.board(
            b,
            v(0., 0.099, i as f32 * 0.25 - 0.62),
            v(0.62, 0.024, 0.054),
            0xa2c9c2,
        );
    }
    let slip = f
        .offset(1.28, 1.29, -0.18)
        .turn(Quat::from_rotation_y(-0.47));
    slip.board(b, Vec3::ZERO, v(0.55, 0.041, 0.131), PAPER);
    slip.board(b, v(0., 0.024, 0.), v(0.43, 0.008, 0.024), PINK);
}

// Each wrapper has a pinned fold, a crayon portrait and a distinct expression.
fn wrapper(b: &mut Batch, f: Frame, i: usize) {
    let hue = [
        BLUE, LIME, 0xdeb26d, 0x82bd7c, PINK, 0x7bac86, RED, BLUE, 0xcc86a5, LIME,
    ][i];
    f.board(
        b,
        Vec3::ZERO,
        v(1.18, 1.30, 0.052),
        if i % 3 == 0 { ICE } else { PAPER },
    );
    f.board(b, v(0., -0.54, 0.031), v(1.09, 0.04, 0.015), hue);
    f.face(b, v(0., 0.57, 0.04), 0.055, 0.05, BRASS);
    f.candy(b, v(0., -0.28, 0.042), v(0.30, 0.206, 0.031), hue);
    f.candy(b, v(0., 0.079, 0.048), v(0.372, 0.33, 0.033), hue);
    for side in [-1., 1.] {
        f.candy(b, v(side * 0.227, 0.297, 0.05), v(0.112, 0.145, 0.028), hue);
        f.candy(
            b,
            v(side * 0.136, 0.089, 0.085),
            v(0.028, 0.051, 0.013),
            INK,
        );
        f.rod(
            b,
            v(side * 0.22, -0.17, 0.066),
            v(side * 0.413, -0.32, 0.066),
            0.031,
            hue,
        );
        if i == 1 || i == 6 {
            f.rod(
                b,
                v(side * 0.083, 0.167, 0.099),
                v(side * 0.21, 0.223, 0.087),
                0.023,
                INK,
            );
        }
    }
    f.rod(
        b,
        v(-0.065, -0.04, 0.086),
        v(0.069, -0.04, 0.085),
        0.017,
        INK,
    );
    if i == 0 {
        f.board(b, v(0.032, -0.063, 0.093), v(0.049, 0.059, 0.011), 0xfffcdb);
    }
    if i == 5 {
        f.candy(b, v(0., 0.329, 0.093), v(0.423, 0.056, 0.022), RIBBON);
        f.candy(b, v(-0.078, 0.397, 0.098), v(0.259, 0.079, 0.023), RIBBON);
    }
    if i == 4 {
        let clip = f
            .offset(0.16, -0.268, 0.105)
            .turn(Quat::from_rotation_z(-0.19));
        clip.board(b, Vec3::ZERO, v(0.32, 0.41, 0.031), OAK);
        clip.board(b, v(0., 0., 0.021), v(0.25, 0.31, 0.016), ICE);
        clip.board(b, v(0., -0.17, 0.042), v(0.11, 0.059, 0.017), IRON);
    }
}

fn gate(b: &mut Batch, light: &mut Batch) {
    // The closed shed hides the portraits until the morning reveal.
    let f = at(-16., 0.19, -13.);
    f.board(b, v(0., 2.62, 0.), v(7.7, 5.24, 0.68), CRUST);
    for i in 0..14 {
        f.board(
            b,
            v(i as f32 * 0.53 - 3.445, 2.55, 0.36),
            v(0.503, 5.10, 0.12),
            if i % 2 == 0 { OAK } else { 0x945555 },
        );
    }
    for side in [-1., 1.] {
        let col = f.offset(4.12 * side, 0., 0.);
        col.board(b, v(0., 2.95, 0.), v(0.73, 5.9, 0.94), BRASS);
        for h in [0.47, 1.51, 4.95, 5.71] {
            col.board(b, v(0., h, 0.), v(0.95, 0.20, 1.13), IRON);
        }
        col.candy(b, v(0., 6.09, 0.), Vec3::splat(0.43), HONEY);
        col.rod(b, v(0., 4.74, 0.3), v(0., 4.74, 1.23), 0.059, INK);
        col.rod(b, v(0., 4.73, 1.22), v(0., 4.35, 1.22), 0.035, INK);
        lantern(b, light, col.point(v(0., 3.94, 1.22)), 0.34, GLASS);
        col.board(b, v(side * 4.6, 1.65, -0.36), v(8.7, 3.29, 0.45), IRON);
        for i in 0..14 {
            let x = side * (0.52 + i as f32 * 0.61);
            col.board(b, v(x, 1.71, -0.11), v(0.37, 3.41, 0.20), 0x83606b);
        }
        garland(
            b,
            light,
            col.point(v(0., 5.9, 0.)),
            col.point(v(side * 8.88, 5.06, -1.)),
            0.82,
            5,
        );
    }
    for row in 0..2 {
        for i in 0..5 {
            let f = f
                .offset(
                    (i as f32 - 2.) * 1.31,
                    2.69 + row as f32 * 1.36,
                    0.455 + i as f32 * 0.006,
                )
                .turn(Quat::from_rotation_z(
                    (i as f32 * 2.35 + row as f32).sin() * 0.082,
                ));
            wrapper(b, f, row * 5 + i);
        }
    }
    let vote = f.offset(0., 1.63, 0.52).turn(Quat::from_rotation_z(-0.027));
    vote.board(b, Vec3::ZERO, v(4.59, 0.65, 0.057), PAPER);
    paint(
        b,
        vote.offset(0., 0., 0.043),
        "VOTE TONIGHT",
        0.385,
        0x345379,
    );
    // The board above the drawings still sorts colours into separate rows.
    let board = f.offset(0., 5.57, 0.17);
    board.board(b, Vec3::ZERO, v(7.54, 1.29, 1.14), BRASS);
    board.board(b, v(0., 0., 0.59), v(7.25, 1.08, 0.14), INK);
    for (i, hue) in [PINK, BLUE, LIME].into_iter().enumerate() {
        let ticker = board.offset(i as f32 * 2.34 - 2.34, 0., 0.69);
        ticker.face(light, v(-0.77, 0., 0.), 0.23, 0.067, hue);
        let trend = if i == 0 { -1. } else { 1. };
        for j in 0..6 {
            let dx = j as f32 * 0.23;
            let height = 0.39 + trend * (dx - 0.61) * 0.45;
            ticker.board(
                light,
                v(dx - 0.34, height * 0.5 - 0.33, 0.),
                v(0.123, height, 0.085),
                hue,
            );
        }
    }
    f.rod(b, v(2.8, 5.63, 0.), v(2.8, 6.42, 0.), 0.092, INK);
    horn(
        b,
        f.offset(2.8, 6.42, 0.).turn(Quat::from_rotation_y(-0.35)),
    );
}

// Open-sided packing shed. A patched wafer roof overlooks six benches of
// four workers. The empty belt continues past the meeting to the right.
fn meeting(b: &mut Batch, light: &mut Batch) {
    let f = at(22., 0.18, -12.);
    f.board(b, v(0., 2.75, -3.88), v(12.3, 5.48, 0.41), 0x624553);
    for x in -9..=9 {
        f.board(
            b,
            v(x as f32 * 0.63, 2.77, -3.62),
            v(0.56, 5.40, 0.12),
            0x80535b,
        );
    }
    f.board(b, v(0., 5.65, -0.32), v(12.66, 0.45, 8.66), IRON);
    for row in 0..3 {
        for i in 0..4 {
            let wafer = f.offset(i as f32 * 3.1 - 4.65, 5.98, row as f32 * 2.76 - 3.1);
            wafer.board(
                b,
                Vec3::ZERO,
                v(3.03, 0.24, 2.66),
                if (row + i) % 2 == 0 { WHEAT } else { 0x985951 },
            );
            for k in -2..=2 {
                let d = k as f32 * 0.51;
                wafer.board(b, v(0., 0.13, d), v(3.03, 0.043, 0.09), HONEY);
                wafer.board(b, v(d, 0.13, 0.), v(0.09, 0.044, 2.66), HONEY);
            }
        }
    }
    for side in [-1., 1.] {
        for z in [-3.42, 3.36] {
            f.board(b, v(side * 5.83, 2.68, z), v(0.36, 5.4, 0.36), OAK);
            f.rod(
                b,
                v(side * 5.83, 3.74, z),
                v(side * 4.30, 5.36, z),
                0.13,
                HONEY,
            );
        }
        let window = f.offset(side * 3.91, 3.64, -3.49);
        window.board(b, Vec3::ZERO, v(2.74, 2.62, 0.12), INK);
        for x in -1..=1 {
            for y in [-1., 1.] {
                window.board(
                    light,
                    v(x as f32 * 0.75, y * 0.57, 0.082),
                    v(0.64, 1.02, 0.082),
                    0xeea477,
                );
            }
        }
    }
    let vote = f
        .offset(-0.13, 3.75, -3.43)
        .turn(Quat::from_rotation_z(0.038));
    vote.board(light, Vec3::ZERO, v(3.47, 1.42, 0.12), PAPER);
    paint(b, vote.offset(0., 0., 0.085), "VOTE", 0.96, RIBBON);
    for side in [-1., 1.] {
        vote.offset(side * 1.57, 0.61, 0.09)
            .turn(Quat::from_rotation_z(-side * 0.53))
            .board(b, Vec3::ZERO, v(0.24, 0.49, 0.065), WHEAT);
    }
    // Leave an opening between the swags to read the vote sign.
    for side in [-1., 1.] {
        garland(
            b,
            light,
            f.point(v(side * 5.74, 5.43, 1.12)),
            f.point(v(side * 1.63, 5.43, 1.12)),
            0.85,
            3,
        );
    }
    for row in 0..3 {
        let rise = (2 - row) as f32 * 0.38;
        let z = row as f32 * 1.83 - 2.31;
        if row < 2 {
            f.board(b, v(0., rise / 2., z), v(11.4, rise, 1.82), OAK);
            f.board(b, v(0., rise - 0.062, z), v(11.5, 0.12, 1.82), WHEAT);
        }
        for col in 0..8 {
            let x = (col as f32 - 3.5) * 1.25 + [0.07, 0.48, -0.15][row];
            let p = f.offset(x, rise, z).turn(Quat::from_rotation_y(-x * 0.14));
            let seat = if (col + row) % 3 == 0 {
                barrel(b, p, 0x896274);
                0.979
            } else {
                crate_seat(b, p);
                0.78
            };
            let color = [
                BLUE, LIME, 0xe49965, PINK, 0xb0b084, RED, 0xa585ad, 0xe0ae74,
            ][(col + row * 3) % 8];
            sitter(
                b,
                p.offset(0., seat, 0.25),
                color,
                0.82 + 0.075 * ((col + 2 * row) % 4) as f32,
            );
        }
    }
    let belt = f.offset(-5.03, 0., 4.93);
    belt.board(b, v(0., 0.66, 0.), v(9.77, 0.38, 1.72), IRON);
    for i in 0..22 {
        let x = i as f32 * 0.438 - 4.61;
        belt.board(b, v(x, 0.92, 0.), v(0.37, 0.155, 1.79), RIBBON);
        belt.face(b, v(x, 0.69, 0.82), 0.137, 0.113, BRASS);
    }
    for x in [-4., -2., 0., 2., 4.] {
        belt.board(b, v(x, 0.32, 0.), v(0.20, 0.64, 1.29), CRUST);
    }
    for side in [-1., 1.] {
        let p = f.offset(4.87 * side, 0., -0.02);
        p.rod(b, Vec3::ZERO, v(0., 3.74, 0.), 0.061, INK);
        lantern(b, light, p.point(v(0., 3.80, 0.)), 0.243, GLASS);
    }
}

pub(super) fn build(chapter: u8, set: &mut Batch, light: &mut Batch) {
    let mut rng = Dice(0x413b_9b01 + u64::from(chapter));
    district(set, light, &mut rng);
    for side in [-1., 1.] {
        wreck(set, side, &mut rng);
    }
    sorter(set, light);
    bench(set, light);
    book(set, light);
    gate(set, light);
    meeting(set, light);
}

// The approach eases to a stop so that a player lingering on a line
// doesn't miss the subject. The low aim leaves the lower third for text.
pub(super) fn shot(chapter: u8, scene: &str, t: f32) -> (Vec3, Vec3, f32) {
    debug_assert_eq!(chapter, 4);
    let (a, b, look, fov) = match scene {
        "ch4_rubble" => (
            v(-1.6, 5.5, 13.0),
            v(0.5, 4.75, 12.2),
            v(0., 1.39, 1.3),
            47.,
        ),
        "ch4_kids" => (
            v(-16.68, 2.15, 6.75),
            v(-15.88, 1.98, 5.9),
            v(-16., 1.30, 1.05),
            38.,
        ),
        "ch4_ledger" => (
            v(11.85, 4.73, 4.28),
            v(13.17, 4.29, 3.75),
            v(12.94, 1.46, 1.45),
            38.,
        ),
        "ch4_ledger_burn" => (
            v(12.09, 3.16, 3.42),
            v(12.64, 2.86, 2.93),
            v(13.84, 1.55, 0.67),
            33.,
        ),
        "ch4_ledger_keep" => (
            v(13.63, 3.33, 3.87),
            v(13.12, 3.19, 3.55),
            v(12.17, 1.48, 1.56),
            39.,
        ),
        "ch4_ledger_lemmy" => (
            v(15.43, 4.12, 3.77),
            v(15.03, 3.87, 3.52),
            v(13.99, 1.5, 1.84),
            36.,
        ),
        "ch4_gate" => (
            v(-15.15, 3.16, -3.88),
            v(-16.4, 3.45, -4.03),
            v(-16., 3.18, -12.64),
            59.,
        ),
        "strike_vote" => (
            v(20.97, 4.2, -1.7),
            v(22.31, 3.83, -2.72),
            v(22., 1.78, -10.6),
            43.,
        ),
        "strike_now" => (
            v(17.83, 2.99, -0.62),
            v(19.03, 2.49, -1.29),
            v(16.9, 0.57, -6.84),
            38.,
        ),
        "strike_wait" => (
            v(24.55, 12.4, -1.75),
            v(22.78, 10.96, -2.7),
            v(22., 4.64, -10.2),
            49.,
        ),
        "strike_market" => (
            v(-14.6, 5.73, -5.84),
            v(-15.54, 5.5, -6.4),
            v(-16., 5.29, -12.6),
            38.,
        ),
        "hint_ch4" => (v(11., 11.5, 19.9), v(8.6, 9.4, 18.3), v(4., 1.7, -4.1), 49.),
        _ => (v(2.2, 9., 18.9), v(-1.4, 8.1, 17.2), v(0., 0.20, 1.37), 47.),
    };
    let u = (t / 15.).clamp(0., 1.);
    let eye = a.lerp(b, 0.5 - 0.5 * (PI * u).cos());
    let drift = v(0.011 * (0.135 * t).sin(), 0.004 * (0.11 * t).sin(), 0.);
    (eye + drift * eye.distance(look), look, fov)
}
