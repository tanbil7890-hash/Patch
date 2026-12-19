//! Locally modelled swept-wing turboprop, nose along -Z. Dimensions are in
//! the same space as the camera boom, rotor mounts and pursuit effects.
use crate::geometry::{pigment, Batch};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use Vec3 as V;

const AL: u32 = 0xc2ccd3;
const LIGHT: u32 = 0xe0e5e6;
const PANEL: u32 = 0xabb7c1;
const STEEL: u32 = 0x687788;
const JOINT: u32 = 0x485363;
const RUBBER: u32 = 0x242a32;
const GLASS: u32 = 0x162936;
const AMBER: u32 = 0xd9ac54;

// Midpoints of paired barrel tips in the mesh's local frame.
pub(super) const DORSAL_MUZZLE: V = V::new(0., 0.511, 1.260);
pub(super) const VENTRAL_MUZZLE: V = V::new(0., -0.457, 1.827);
pub(super) const TAIL_MUZZLE: V = V::new(0., 0.145, 3.365);
pub(super) const HUBS: [V; 4] = [
    V::new(-2.12, -0.095, -0.307),
    V::new(-0.985, -0.088, -1.086),
    V::new(0.985, -0.088, -1.086),
    V::new(2.12, -0.095, -0.307),
];

fn oval(b: &mut Batch, c: V, r: V, col: u32) {
    b.sweet(c, r, Quat::IDENTITY, pigment(col), 16)
}

// Bulkhead station, half-width, centre height and skin to the next joint.
// Interpolating tangents across stations gives a smooth rolled skin while
// keeping genuinely separate panel colours at the joins.
type Section = (f32, f32, f32, u32);
fn shell(b: &mut Batch, center: V, body: &[Section], aspect: f32, steps: u32) {
    for (i, pair) in body.windows(2).enumerate() {
        let (z, r, y, col) = pair[0];
        let (end, radius, height, _) = pair[1];
        let tangent = |k: usize| {
            let a = body[k.saturating_sub(1)];
            let d = body[(k + 1).min(body.len() - 1)];
            Vec2::new(d.1 - a.1, d.2 - a.2) / (d.0 - a.0)
        };
        let (near, far) = (tangent(i), tangent(i + 1));
        let paint = pigment(col);
        b.patch(steps, 1, |u, v| {
            let (s, c) = (-TAU * u).sin_cos();
            let rad = r + v * (radius - r);
            let p = V::new(
                rad * c,
                y + (height - y) * v + rad * s * aspect,
                z + (end - z) * v,
            );
            let slope = near.lerp(far, v);
            let n = V::new(c, s / aspect, -slope.x - s * slope.y / aspect).normalize();
            let sky = 0.16 * (1. - (s - 0.51).abs() * 5.0).max(0.);
            let ground = 0.19 * (-s).max(0.);
            (center + p, n, paint * (0.95 + sky - ground))
        });
    }
}

// Swept, tapered airfoil with dark recessed hinges. Chordwise and spanwise
// seams are part of the skin so they don't flicker at chase-camera distance.
struct Foil {
    root: V,
    span: V,
    chord: f32,
    tip: f32,
    up: V,
    thickness: f32,
}

impl Foil {
    fn point(&self, u: f32, v: f32, side: f32) -> V {
        let chord = self.chord + u * (self.tip - self.chord);
        let camber = 2.60 * (1. - v) * v.sqrt();
        self.root
            + self.span * u
            + V::Z * (chord * v)
            + self.up * (self.thickness * (1. - 0.71 * u) * side * camber)
    }

    fn draw(&self, b: &mut Batch, panels: &[f32]) {
        let strips: [(f32, f32, u32, u32); 8] = [
            (0., 0.035, STEEL, 3),
            (0.035, 0.115, LIGHT, 2),
            (0.115, 0.33, AL, 2),
            (0.33, 0.63, 0xb8c3cf, 2),
            (0.63, 0.706, AL, 1),
            (0.706, 0.726, JOINT, 1),
            (0.726, 0.96, PANEL, 2),
            (0.96, 1., STEEL, 1),
        ];
        for side in [1., -1.] {
            let sign = self.span.cross(V::Z).dot(self.up) * side;
            for (j, bounds) in panels.windows(2).enumerate() {
                let (start, end) = (bounds[0], bounds[1]);
                let seam = (end - start).min(0.008 / self.span.length());
                for (a, d, col, steps) in strips {
                    let reflect = [1.05_f32, 0.93, 1., 0.88, 1.08, 0.96][j % 6];
                    let patch = if a < 0.115 || a == 0.706 { 1. } else { reflect };
                    let skin = pigment(col) * patch;
                    for (lo, hi, paint) in [
                        (start, end - seam, skin),
                        (
                            end - seam,
                            end,
                            pigment(if a > 0.70 { JOINT } else { STEEL }),
                        ),
                    ] {
                        b.patch(1, steps, |x, y| {
                            let u = if sign < 0. {
                                lo + (hi - lo) * x
                            } else {
                                hi - (hi - lo) * x
                            };
                            let v = a + (d - a) * y;
                            let p = self.point(u, v, side);
                            let along = self.point(1., v, side) - self.point(0., v, side);
                            let across = self.point(u, (v + 0.0001).min(1.), side)
                                - self.point(u, (v - 0.0001).max(0.), side);
                            let n = (along.cross(across) * sign.signum()).normalize();
                            (p, n, paint)
                        });
                    }
                }
            }
        }
        let n = V::new(self.span.x, self.span.y, 0.).normalize();
        b.patch(12, 1, |u, v| {
            let t = if self.up.cross(V::Z).dot(n) > 0. {
                u
            } else {
                1. - u
            };
            (self.point(1., t, v * 2. - 1.), n, pigment(STEEL))
        });
    }
}

fn wings(b: &mut Batch, s: f32) {
    let wing = Foil {
        root: V::new(0.105 * s, 0.042, -1.135),
        span: V::new(3.595 * s, 0.018, 2.39),
        chord: 1.195,
        tip: 0.216,
        up: V::Y,
        thickness: 0.086,
    };
    wing.draw(
        b,
        &[
            0., 0.12, 0.244, 0.35, 0.457, 0.56, 0.65, 0.722, 0.81, 0.897, 0.971, 1.,
        ],
    );
    // Port and starboard lights in streamlined end caps.
    let tip = wing.point(1., 0.46, 0.);
    oval(b, tip, V::new(0.028, 0.03, 0.133), PANEL);
    oval(
        b,
        tip - V::Z * 0.087,
        V::new(0.028, 0.029, 0.067),
        if s > 0. { 0x23866b } else { 0xb63737 },
    );
    for u in [0.125, 0.35, 0.46, 0.655, 0.82] {
        let p = wing.point(u, 0.865, -1.);
        oval(b, p, V::new(0.024, 0.028, 0.136 * (1. - 0.4 * u)), STEEL);
    }
    for u in [0.78, 0.88, 0.966] {
        let p = wing.point(u, 0.99, 0.);
        b.rod(p, p + V::Z * 0.083, 0.004, JOINT);
    }
    Foil {
        root: V::new(s * 0.035, 0.211, 2.038),
        span: V::new(s * 1.035, 0.041, 0.729),
        chord: 0.715,
        tip: 0.243,
        up: V::Y,
        thickness: 0.048,
    }
    .draw(b, &[0., 0.19, 0.41, 0.61, 0.84, 0.975, 1.]);
}

// A pane is defined by its two sills, ordered from centreline outwards.
// Bright top edges catch the sky, dark lower edges suggest the cabin inside.
fn pane(b: &mut Batch, lower: [V; 2], upper: [V; 2], outside: V) {
    let norm = (upper[0] - lower[0]).cross(lower[1] - lower[0]).normalize();
    let face = norm.dot(outside).signum();
    b.patch(1, 1, |u, v| {
        let s = if face > 0. { u } else { 1. - u };
        let p = lower[0]
            .lerp(lower[1], s)
            .lerp(upper[0].lerp(upper[1], s), v);
        (p, norm * face, pigment(GLASS).lerp(pigment(0x526d84), v))
    });
    b.rod(lower[0], lower[1], 0.005, JOINT);
    b.rod(upper[0], upper[1], 0.005, LIGHT);
    b.rod(lower[0], upper[0], 0.006, PANEL);
    b.rod(lower[1], upper[1], 0.006, PANEL);
}

fn nose(b: &mut Batch) {
    // The raised flight deck sits above the glazed navigator's station.
    shell(
        b,
        V::ZERO,
        &[
            (-2.951, 0.042, 0.077, STEEL),
            (-2.833, 0.135, 0.112, AL),
            (-2.713, 0.177, 0.136, AL),
            (-2.504, 0.178, 0.136, LIGHT),
            (-2.28, 0.16, 0.122, AL),
            (-2.053, 0.086, 0.117, AL),
            (-1.934, 0.02, 0.121, AL),
        ],
        0.72,
        28,
    );
    for s in [-1., 1.] {
        let v = |x: f32, y: f32, z: f32| V::new(s * x, y, z);
        let deck = [
            (v(0., 0.123, -2.962), v(0., 0.244, -2.794)),
            (v(0.105, 0.124, -2.914), v(0.082, 0.234, -2.772)),
            (v(0.161, 0.13, -2.825), v(0.142, 0.224, -2.724)),
            (v(0.186, 0.127, -2.693), v(0.163, 0.218, -2.658)),
            (v(0.185, 0.115, -2.569), v(0.166, 0.21, -2.548)),
        ];
        for pair in deck.windows(2) {
            pane(
                b,
                [pair[0].0, pair[1].0],
                [pair[0].1, pair[1].1],
                v(1., 0.5, -1.),
            );
        }
        for (x, z) in [(0.199, -2.358), (0.206, -2.151), (0.21, -1.784)] {
            oval(b, v(x, 0.052, z), V::new(0.015, 0.04, 0.041), PANEL);
            oval(
                b,
                v(x + 0.008, 0.052, z),
                V::new(0.012, 0.031, 0.031),
                GLASS,
            );
        }
        for y in [-0.125, -0.043, 0.03] {
            b.rod(v(0., y, -3.23), v(0.128, y, -3.037), 0.005, LIGHT);
        }
        // Side panes and a pitot mast ahead of the crew windows.
        pane(
            b,
            [v(0.123, -0.065, -3.077), v(0.162, -0.064, -2.949)],
            [v(0.113, 0.021, -3.077), v(0.15, 0.037, -2.951)],
            v(1., 0., -0.2),
        );
        b.rod(
            v(0.173, 0.013, -2.804),
            v(0.222, 0.018, -3.005),
            0.006,
            STEEL,
        );
    }
    oval(
        b,
        V::new(0., -0.172, -2.665),
        V::new(0.158, 0.092, 0.342),
        JOINT,
    );
    // Refuelling probe on the top of the long nose.
    b.rod(
        V::new(0., 0.097, -2.964),
        V::new(0., 0.127, -3.353),
        0.017,
        AL,
    );
    b.rod(
        V::new(0., 0.127, -3.353),
        V::new(0., 0.129, -3.424),
        0.024,
        JOINT,
    );
    oval(b, V::new(0., 0.129, -3.424), V::splat(0.022), STEEL);
}

fn fuselage(b: &mut Batch) {
    shell(
        b,
        V::ZERO,
        &[
            (-3.245, 0., -0.063, STEEL),
            (-3.218, 0.054, -0.066, GLASS),
            (-3.157, 0.091, -0.059, GLASS),
            (-3.067, 0.126, -0.042, PANEL),
            (-3.053, 0.132, -0.041, AL),
            (-2.906, 0.168, -0.021, AL),
            (-2.669, 0.194, -0.006, PANEL),
            (-2.486, 0.202, 0., AL),
            (-2.29, 0.208, 0., STEEL),
            (-2.277, 0.208, 0., LIGHT),
            (-2.141, 0.211, 0., AL),
            (-1.742, 0.213, 0., PANEL),
            (-1.53, 0.214, 0., AL),
            (-0.987, 0.215, 0., LIGHT),
            (-0.773, 0.215, 0., AL),
            (-0.116, 0.215, 0., PANEL),
            (0.06, 0.214, 0., AL),
            (0.464, 0.214, 0., 0xb7c2cd),
            (0.829, 0.211, 0.003, STEEL),
            (0.841, 0.211, 0.003, AL),
            (1.258, 0.207, 0.009, LIGHT),
            (1.476, 0.202, 0.016, AL),
            (1.857, 0.185, 0.032, PANEL),
            (2.098, 0.166, 0.052, AL),
            (2.585, 0.122, 0.092, LIGHT),
            (2.731, 0.113, 0.103, AL),
            (2.941, 0.11, 0.111, STEEL),
            (2.956, 0.11, 0.111, PANEL),
            (3.065, 0.096, 0.12, JOINT),
            (3.108, 0.085, 0.129, STEEL),
            (3.179, 0.035, 0.137, RUBBER),
            (3.188, 0., 0.137, RUBBER),
        ],
        1.07,
        40,
    );
    nose(b);
    oval(
        b,
        V::new(0., -0.191, -0.154),
        V::new(0.161, 0.07, 0.794),
        PANEL,
    );
    // The upper mount occupies the original aft aerial station.
    turret(b, V::new(0., 0.211, 0.736), DORSAL_MUZZLE);
    turret(b, V::new(0., -0.185, 1.303), VENTRAL_MUZZLE);
    for (z, h) in [(-1.72, 0.137), (-0.41, 0.071), (1.29, 0.06)] {
        b.box_at(
            V::new(0., 0.218 + h * 0.5, z),
            V::new(0.013, h, 0.043),
            Quat::from_rotation_x(0.31),
            STEEL,
        );
    }
    b.rod(
        V::new(0., 0.344, -1.698),
        V::new(0., 0.285, -0.40),
        0.0025,
        JOINT,
    );
    oval(
        b,
        V::new(0., 0.231, 0.236),
        V::new(0.044, 0.027, 0.081),
        STEEL,
    );
    oval(
        b,
        V::new(0., 0.252, 0.236),
        V::new(0.027, 0.02, 0.044),
        0xa83133,
    );
    for s in [-1., 1.] {
        for (z, x, y) in [
            (-1.376, 0.195, 0.096),
            (0.548, 0.197, 0.092),
            (1.251, 0.193, 0.09),
        ] {
            oval(b, V::new(x * s, y, z), V::new(0.017, 0.031, 0.029), GLASS);
        }
    }
}

// Shallow spun-metal cupolas. The broad dark bearing and the bright bevel
// keep their outlines readable against the silver skin in the chase view.
fn turret(b: &mut Batch, base: V, muzzle: V) {
    let sign = base.y.signum();
    let up = V::Y * sign;
    let rim: [(f32, f32, u32); 9] = [
        (-0.068, 0.162, PANEL),
        (0.007, 0.155, LIGHT),
        (0.024, 0.152, RUBBER),
        (0.046, 0.148, STEEL),
        (0.055, 0.158, AL),
        (0.103, 0.144, PANEL),
        (0.149, 0.109, LIGHT),
        (0.167, 0.064, STEEL),
        (0.171, 0., STEEL),
    ];
    for edge in rim.windows(2) {
        let (y, radius, color) = edge[0];
        let dy = edge[1].0 - y;
        let dr = edge[1].1 - radius;
        b.patch(24, 1, |u, v| {
            let (s, c) = (sign * TAU * u).sin_cos();
            let radial = V::new(c, 0., s);
            let p = base + radial * (radius + dr * v) + up * (y + dy * v);
            let n = (radial * dy - up * dr).normalize();
            (p, n, pigment(color))
        });
    }
    let cradle = base + up * 0.096 + V::Z * 0.109;
    oval(b, cradle, V::new(0.104, 0.072, 0.063), JOINT);
    for side in [-1., 1.] {
        let cheek = cradle + V::X * (side * 0.097);
        oval(b, cheek, V::new(0.028, 0.068, 0.078), AL);
        oval(
            b,
            cheek + V::X * (side * 0.023),
            V::new(0.009, 0.029, 0.029),
            STEEL,
        );
        let offset = V::X * (side * 0.042);
        let start = cradle + offset;
        let end = muzzle + offset;
        let collar = start.lerp(end, 0.34);
        let lip = start.lerp(end, 0.89);
        b.rod(start, collar, 0.029, STEEL);
        b.rod(start.lerp(end, 0.28), collar, 0.030, LIGHT);
        b.rod(collar, lip, 0.017, RUBBER);
        b.rod(lip, end, 0.022, JOINT);
        oval(b, end, V::splat(0.018), GLASS);
    }
}

fn tail(b: &mut Batch) {
    // Dorsal fillet, swept fin and the dielectric fairing above the rudder.
    oval(b, V::new(0., 0.219, 2.014), V::new(0.087, 0.109, 0.611), AL);
    Foil {
        root: V::new(0., 0.167, 1.74),
        span: V::new(0., 0.994, 1.051),
        chord: 1.192,
        tip: 0.388,
        up: V::X,
        thickness: 0.066,
    }
    .draw(b, &[0., 0.169, 0.29, 0.416, 0.54, 0.695, 0.882, 0.977, 1.]);
    oval(
        b,
        V::new(0., 1.157, 2.99),
        V::new(0.035, 0.042, 0.219),
        JOINT,
    );
    oval(
        b,
        V::new(0., 1.193, 2.97),
        V::new(0.019, 0.018, 0.032),
        0x9b3841,
    );
    // Observation blister with exposed framing and recessed twin tail mounts.
    oval(b, V::new(0., 0.225, 2.966), V::new(0.104, 0.096, 0.161), AL);
    oval(
        b,
        V::new(0., 0.228, 3.013),
        V::new(0.098, 0.081, 0.136),
        GLASS,
    );
    oval(
        b,
        V::new(0., 0.139, 3.136),
        V::new(0.088, 0.065, 0.084),
        JOINT,
    );
    b.rod(
        V::new(0., 0.311, 3.018),
        V::new(0., 0.199, 3.15),
        0.005,
        PANEL,
    );
    for s in [-1., 1.] {
        let top = V::new(0.057 * s, 0.292, 3.056);
        b.rod(top, V::new(0.076 * s, 0.198, 3.102), 0.007, LIGHT);
        b.rod(top, V::new(0., 0.311, 3.018), 0.006, LIGHT);
        let end = TAIL_MUZZLE + V::X * (0.031 * s);
        b.rod(end - V::Z * 0.19, end - V::Z * 0.114, 0.02, STEEL);
        b.rod(end - V::Z * 0.115, end, 0.012, RUBBER);
        oval(b, end, V::new(0.012, 0.012, 0.004), GLASS);
        oval(
            b,
            V::new(0.107 * s, 0.132, 2.849),
            V::new(0.019, 0.033, 0.043),
            GLASS,
        );
    }
}

fn nacelle(b: &mut Batch, h: V) {
    // Spinner, two collars, gearbox, and the long hot section of the engine.
    shell(
        b,
        h,
        &[
            (-0.311, 0., 0., LIGHT),
            (-0.286, 0.038, 0., AL),
            (-0.223, 0.07, 0., PANEL),
            (-0.177, 0.077, 0., JOINT),
            (-0.158, 0.083, 0., STEEL),
            (-0.084, 0.084, 0., RUBBER),
            (-0.062, 0.085, 0., AL),
            (-0.043, 0.089, 0., STEEL),
            (0.042, 0.09, 0., JOINT),
            (0.067, 0.102, 0., RUBBER),
            (0.119, 0.129, 0., LIGHT),
            (0.172, 0.144, 0.004, AL),
            (0.29, 0.147, 0.009, JOINT),
            (0.305, 0.147, 0.009, PANEL),
            (0.476, 0.148, 0.021, AL),
            (0.723, 0.147, 0.043, STEEL),
            (0.739, 0.147, 0.045, LIGHT),
            (0.897, 0.151, 0.073, AL),
            (1.067, 0.147, 0.093, PANEL),
            (1.23, 0.112, 0.107, STEEL),
            (1.39, 0., 0.109, STEEL),
        ],
        1.067,
        24,
    );
    // Inner nacelles carry much longer streamlined landing gear fairings.
    let inner = h.x.abs() < 1.5;
    let aft = if inner { 2.581 } else { 1.699 };
    let radius = if inner { 0.146 } else { 0.115 };
    let rise = if inner { 0.091 } else { 0.131 };
    shell(
        b,
        h,
        &[
            (0.907, 0.094, 0.078, PANEL),
            (1.131, radius, 0.105, AL),
            (1.267, radius, 0.108, LIGHT),
            (1.349, radius, 0.108, AL),
            (1.353 + (aft - 1.41) * 0.43, radius * 0.964, rise, PANEL),
            (aft - 0.188, radius * 0.8, rise, STEEL),
            (aft - 0.17, radius * 0.762, rise, AL),
            (aft - 0.083, radius * 0.536, rise, PANEL),
            (aft - 0.032, radius * 0.32, rise, JOINT),
            (aft, 0., rise, JOINT),
        ],
        1.04,
        24,
    );
    // Lower intake with a recessed dark aperture and central splitter.
    oval(
        b,
        h + V::new(0., -0.121, 0.401),
        V::new(0.102, 0.072, 0.268),
        PANEL,
    );
    oval(
        b,
        h + V::new(0., -0.135, 0.172),
        V::new(0.085, 0.054, 0.033),
        RUBBER,
    );
    b.rod(
        h + V::new(0., -0.18, 0.138),
        h + V::new(0., -0.089, 0.138),
        0.006,
        STEEL,
    );
    for s in [-1., 1.] {
        let start = h + V::new(0.102 * s, -0.041, 0.617);
        let outlet = h + V::new(0.181 * s, -0.039, 0.886);
        b.rod(start, outlet, 0.048, 0x736c64);
        b.rod(outlet - V::Z * 0.031, outlet + V::Z * 0.014, 0.048, JOINT);
        oval(
            b,
            outlet + V::Z * 0.015,
            V::new(0.041, 0.041, 0.006),
            0x161e25,
        );
        for i in 0..4 {
            let z = 0.458 + i as f32 * 0.043;
            let vent = h + V::new(0.122 * s, 0.111 + i as f32 * 0.004, z);
            b.rod(vent, vent + V::new(-0.033 * s, 0.033, 0.), 0.006, JOINT);
        }
    }
}

pub(super) fn hull() -> Mesh {
    let mut b = Batch::default();
    fuselage(&mut b);
    for s in [-1., 1.] {
        wings(&mut b, s);
    }
    tail(&mut b);
    for h in HUBS {
        nacelle(&mut b, h);
    }
    b.mesh()
}

// The aft and forward groups share this mesh. The front group is mirrored
// at the hub to reverse blade pitch as well as its direction of rotation.
pub(super) fn rotor() -> Mesh {
    let mut b = Batch::default();
    for j in 0..4 {
        let spin = Quat::from_rotation_z(j as f32 * FRAC_PI_2);
        b.rod(spin * (V::Y * 0.074), spin * (V::Y * 0.129), 0.028, STEEL);
        for (lo, hi, col, steps) in [
            (0., 0.14, JOINT, 3),
            (0.14, 0.887, RUBBER, 12),
            (0.887, 0.914, LIGHT, 1),
            (0.914, 0.972, AMBER, 2),
            (0.972, 1., RUBBER, 3),
        ] {
            b.patch(10, steps, |u, v| {
                let f: f32 = lo + (hi - lo) * v;
                let (s, c) = (TAU * u).sin_cos();
                let sweep = 0.029 * f * f - 0.014 * f;
                let shape = (PI * f).sin().max(0.).sqrt();
                let chord = (0.019 + 0.038 * shape) * (1. - 0.58 * ((f - 0.972) / 0.028).max(0.));
                let depth = 0.014 - 0.009 * f;
                let pitch = Quat::from_rotation_y(0.805 - f * 0.57);
                let p =
                    V::new(sweep, 0.098 + 0.402 * f, 0.) + pitch * V::new(chord * c, 0., depth * s);
                let n = pitch * V::new(depth * c, 0., chord * s).normalize();
                (spin * p, spin * n, pigment(col))
            });
        }
    }
    b.mesh()
}
