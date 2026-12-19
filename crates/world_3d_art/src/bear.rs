//! Silver swept-wing turboprop. All stations are in the aircraft's local
//! frame, with the glazed nose at -Z and the dorsal fin pointing up.
use crate::geometry::{pigment, Batch};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use Vec3 as V;

const AL: u32 = 0xc6cfd6;
const LIGHT: u32 = 0xe9edf0;
const PANEL: u32 = 0xa1acb3;
const STEEL: u32 = 0x667482;
const BLACK: u32 = 0x242938;
const GLASS: u32 = 0x25445b;
const STRIPE: u32 = 0xe4a753;

pub(super) const HUBS: [V; 4] = [
    V::new(-2.12, -0.095, -0.307),
    V::new(-0.985, -0.088, -1.086),
    V::new(0.985, -0.088, -1.086),
    V::new(2.12, -0.095, -0.307),
];

fn oval(b: &mut Batch, c: V, r: V, col: u32) {
    b.sweet(c, r, Quat::IDENTITY, pigment(col), 24)
}

// Each station is z, radius, vertical centre, skin colour up to the next bulkhead.
fn lathe(b: &mut Batch, c: V, stations: &[(f32, f32, f32, u32)], flatten: f32) {
    for pair in stations.windows(2) {
        let (z0, r0, h0, col) = pair[0];
        let (z1, r1, h1, _) = pair[1];
        b.patch(36, 1, |u, v| {
            let (s, t) = (TAU * u).sin_cos();
            let r = r0 + v * (r1 - r0);
            let pt = c + V::new(
                r * t,
                h0 + (h1 - h0) * v + r * s * flatten,
                z0 + (z1 - z0) * v,
            );
            let n = V::new(
                t,
                s / flatten,
                -((r1 - r0) + s * (h1 - h0) / flatten) / (z1 - z0),
            )
            .normalize();
            let shade = if s < -0.66 { 0.86 } else { 1. };
            (pt, n, pigment(col) * shade)
        });
    }
}

fn foil(b: &mut Batch, base: V, span: V, root: f32, tip: f32, axis: V, thick: f32) {
    let chord = |s: f32| root + (tip - root) * s;
    let pt = |s: f32, t: f32, y: f32| {
        base + span * s + V::Z * (t * chord(s)) + axis * (y * (1. - 0.69 * s) * thick)
    };
    for side in [-1., 1.] {
        for (p, q, col) in [
            (0., 0.04, STEEL),
            (0.04, 0.12, LIGHT),
            (0.12, 0.69, AL),
            (0.69, 0.704, STEEL),
            (0.704, 0.96, PANEL),
            (0.96, 1., STEEL),
        ] {
            b.patch(14, 10, |u, v| {
                let t = p + (q - p) * v;
                let h = 4. * (1. - t) * t.sqrt() * 0.65;
                let slope = 1.30 * (1. - 3. * t) / t.max(0.001).sqrt();
                let n = axis * side - V::Z * (slope * thick * (1. - 0.69 * u) / chord(u));
                let n = (n - span.normalize() * n.dot(span.normalize())).normalize();
                (pt(u, t, h * side), n, pigment(col))
            });
        }
        for i in 1..10 {
            let t = i as f32 * 0.10;
            let mut last = pt(t, 0., 0.);
            for k in 1..=12 {
                let m = k as f32 / 12.;
                let v = pt(t, m, 2.60 * (1. - m) * m.sqrt() * side);
                b.rod(last, v, 0.0019, 0x838e9b);
                last = v;
            }
        }
    }
    b.rod(pt(1., 0., 0.), pt(1., 1., 0.), 0.023, STEEL);
}

pub(super) fn hull() -> Mesh {
    let mut b = Batch::default();
    lathe(
        &mut b,
        V::ZERO,
        &[
            (-3.30, 0.006, -0.07, BLACK),
            (-3.18, 0.084, -0.057, GLASS),
            (-3.02, 0.148, -0.034, PANEL),
            (-2.75, 0.186, 0., AL),
            (-2.33, 0.208, 0., PANEL),
            (-2.302, 0.208, 0., LIGHT),
            (-1.83, 0.212, 0., AL),
            (-0.94, 0.214, 0., LIGHT),
            (-0.65, 0.214, 0., AL),
            (0.78, 0.213, 0., PANEL),
            (0.806, 0.213, 0., AL),
            (1.38, 0.204, 0.014, LIGHT),
            (1.86, 0.186, 0.032, AL),
            (2.76, 0.108, 0.114, PANEL),
            (3.03, 0.094, 0.134, STEEL),
            (3.16, 0.078, 0.138, GLASS),
            (3.22, 0.02, 0.14, STEEL),
        ],
        1.10,
    );
    // Faceted cockpit with individually framed panes.
    oval(
        &mut b,
        V::new(0., 0.137, -2.49),
        V::new(0.19, 0.134, 0.495),
        AL,
    );
    for side in [-1., 1.] {
        for j in 0..4 {
            let station = |k: f32, v: f32| {
                let a = (k * 0.26).min(1.);
                let x = (a * PI * 0.72).sin();
                V::new(
                    x * side * (0.188 - 0.038 * v),
                    0.122 + 0.094 * v,
                    -2.955 + 0.41 * a * a + 0.156 * v,
                )
            };
            b.patch(4, 2, |u, v| {
                let k = j as f32 + u;
                (
                    station(k, v),
                    V::new(k * side * 0.30, 0.7, -1. + k * 0.15).normalize(),
                    pigment(GLASS),
                )
            });
            b.rod(station(j as f32, 0.), station(j as f32, 1.), 0.009, LIGHT);
        }
        for j in 0..4 {
            oval(
                &mut b,
                V::new(side * 0.205, 0.055, -2.21 + j as f32 * 0.193),
                V::new(0.015, 0.036, 0.03),
                BLACK,
            );
        }
        // Swept wing, separate flaps and navigation lamp.
        let start = V::new(0.11 * side, 0.034, -1.147);
        let end = V::new(side * 3.59, 0.064, 2.34);
        foil(&mut b, start, end, 1.18, 0.25, V::Y, 0.088);
        oval(
            &mut b,
            start + end + V::Z * 0.13,
            V::new(0.036, 0.038, 0.16),
            if side > 0. { 0x1fcd8e } else { 0xc33738 },
        );
        for u in [0.30, 0.56, 0.72, 0.81] {
            let c = start + u * end + V::Z * (1.12 - 0.93 * u) - V::Y * 0.037;
            oval(&mut b, c, V::new(0.026, 0.032, 0.151), STEEL);
        }
        foil(
            &mut b,
            V::new(side * 0.033, 0.205, 2.05),
            V::new(side * 1.015, 0.05, 0.728),
            0.72,
            0.27,
            V::Y,
            0.052,
        );
        b.rod(
            V::new(side * 0.031, 0.164, 3.13),
            V::new(side * 0.031, 0.164, 3.365),
            0.013,
            STEEL,
        );
    }
    // Rudder cap, spine and the lower observation blister.
    foil(
        &mut b,
        V::new(0., 0.168, 1.76),
        V::new(0., 0.984, 1.04),
        1.18,
        0.37,
        V::X,
        0.068,
    );
    oval(
        &mut b,
        V::new(0., 1.15, 2.995),
        V::new(0.041, 0.048, 0.221),
        BLACK,
    );
    oval(
        &mut b,
        V::new(0., 1.194, 2.975),
        V::new(0.023, 0.025, 0.041),
        0xa92e3c,
    );
    oval(
        &mut b,
        V::new(0., 0.214, 1.98),
        V::new(0.106, 0.119, 0.582),
        AL,
    );
    oval(
        &mut b,
        V::new(0., -0.187, -2.636),
        V::new(0.142, 0.093, 0.295),
        STEEL,
    );
    oval(
        &mut b,
        V::new(0., -0.212, -0.14),
        V::new(0.169, 0.073, 0.78),
        PANEL,
    );
    b.rod(
        V::new(0., 0.223, -1.69),
        V::new(0., 0.40, -1.61),
        0.017,
        STEEL,
    );
    b.rod(
        V::new(0., 0.38, -1.62),
        V::new(0., 0.32, 1.92),
        0.003,
        STEEL,
    );
    for hub in HUBS {
        let inner = hub.x.abs() < 1.5;
        let aft = if inner { 2.595 } else { 1.45 };
        lathe(
            &mut b,
            hub,
            &[
                (-0.335, 0.002, 0., AL),
                (-0.246, 0.074, 0., PANEL),
                (-0.17, 0.086, 0., BLACK),
                (-0.09, 0.086, 0., LIGHT),
                (-0.026, 0.096, 0., STEEL),
                (0.044, 0.096, 0., BLACK),
                (0.117, 0.133, 0., AL),
                (0.23, 0.151, 0., PANEL),
                (0.27, 0.151, 0., LIGHT),
                (0.87, 0.151, 0.05, AL),
                (1.16, 0.142, 0.086, PANEL),
                (aft - 0.23, 0.116, 0.086, STEEL),
                (aft, 0.025, 0.106, BLACK),
                (aft + 0.016, 0., 0.106, BLACK),
            ],
            1.07,
        );
        oval(
            &mut b,
            hub + V::new(0., -0.125, 0.39),
            V::new(0.094, 0.069, 0.253),
            STEEL,
        );
        oval(
            &mut b,
            hub + V::new(0., -0.134, 0.163),
            V::new(0.075, 0.052, 0.024),
            BLACK,
        );
        for s in [-1., 1.] {
            let start = hub + V::new(s * 0.11, -0.075, 0.74);
            b.rod(start, start + V::new(s * 0.073, 0., 0.22), 0.043, STEEL);
            oval(
                &mut b,
                start + V::new(s * 0.073, 0., 0.22),
                V::new(0.043, 0.043, 0.019),
                BLACK,
            );
        }
    }
    b.mesh()
}

pub(super) fn rotor() -> Mesh {
    let mut b = Batch::default();
    for j in 0..4 {
        let spin = Quat::from_rotation_z(j as f32 * PI * 0.5);
        b.patch(28, 8, |u, v| {
            let a = TAU * v;
            let r = 0.044 + u * 0.478;
            let chord = 0.011 + 0.043 * (PI * u).sin().max(0.).sqrt();
            let pitch = Quat::from_rotation_y(0.74 - u * 0.55);
            let offset = V::new(chord * a.cos(), 0., 0.009 * a.sin());
            let pos = V::new(0.032 * u * u, r, 0.) + pitch * offset;
            let norm = V::new(0.23 * a.cos(), 0., a.sin()).normalize();
            let color = if u > 0.91 {
                STRIPE
            } else if u > 0.855 {
                LIGHT
            } else {
                BLACK
            };
            (spin * pos, spin * pitch * norm, pigment(color))
        });
    }
    b.mesh()
}
