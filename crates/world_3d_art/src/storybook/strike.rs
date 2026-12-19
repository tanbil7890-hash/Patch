//! Strike Night. The last shift, the handoff of the keys and the empty hook.
use super::StoryShot;
use crate::geometry::*;
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use Vec3 as V;

const JAM: u32 = 0x9d405a;
const CREAM: u32 = 0xf9e3bf;
const COCOA: u32 = 0x482940;
const WAFER: u32 = 0xc58466;
const BRASS: u32 = 0xe4ac69;
const MINT: u32 = 0x649c9a;
const INK: u32 = 0x211d39;
const ROOF: V = V::new(0., 4., 4.8);
const RING: V = V::new(-4., 8.5, -10.);
const MOON: V = V::new(-3., 16.8, -53.);
const LINE: V = V::new(18., 0., 8.);
const WATCH: V = V::new(-18., 0., 6.);
fn block(s: &mut Batch, center: V, size: V, col: u32) {
    s.box_at(center, size, Quat::IDENTITY, col);
}
fn ember(l: &mut Batch, p: V, size: V, gain: f32) {
    l.sweet(p, size, Quat::IDENTITY, V::new(3.7, 1.8, 0.64) * gain, 10);
}
fn hoop(s: &mut Batch, c: V, r: f32, width: f32, color: u32, vertical: bool) {
    let at = |i: f32| {
        let (y, x) = (TAU * i / 36.).sin_cos();
        c + if vertical {
            V::new(x, y, 0.)
        } else {
            V::new(x, 0., y)
        } * r
    };
    for i in 0..36 {
        s.rod(at(i as f32), at(i as f32 + 1.), width, color);
    }
}
fn flask(s: &mut Batch, l: &mut Batch, p: V) {
    let y = V::Y;
    s.rod(p, p + y * 1.21, 0.25, MINT);
    for h in [0.07, 0.98, 1.14] {
        s.rod(p + y * h, p + y * (h + 0.065), 0.265, BRASS);
    }
    s.rod(p + y * 1.2, p + y * 1.38, 0.20, COCOA);
    s.candy(p + y * 1.38, V::new(0.2, 0.024, 0.2), COCOA);
    for i in 0..9 {
        let a = PI * (i as f32 / 8. - 0.5);
        s.candy(
            p + V::new(0.21 + 0.19 * a.cos(), 0.61 + 0.32 * a.sin(), -0.05),
            V::new(0.06, 0.095, 0.05),
            BRASS,
        );
    }
    s.candy(
        p + V::new(-0.04, 0.53, 0.24),
        V::new(0.099, 0.136, 0.018),
        0x396276,
    );
    for side in [-1., 1.] {
        let a = p + V::new(side * 0.64, 0., 0.24);
        s.rod(a, a + y * 0.29, 0.21, CREAM);
        s.candy(a + y * 0.278, V::new(0.202, 0.021, 0.202), COCOA);
        for i in 0..3 {
            let v = a + V::new((i as f32 - 1.) * 0.050, 0.30, 0.042 * (i as f32 * 4.).sin());
            s.candy(v, V::new(0.037, 0.016, 0.032), CREAM);
        }
        for i in 0..11 {
            let angle = TAU * i as f32 / 11.;
            s.candy(
                a + V::new(angle.sin() * 0.207, 0.095, angle.cos() * 0.207),
                V::splat(0.021),
                if i % 2 == 0 { JAM } else { BRASS },
            );
        }
        hoop(
            s,
            a + y * 0.17 + V::X * side * 0.22,
            0.095,
            0.03,
            CREAM,
            true,
        );
        hoop(s, a + y * 0.30, 0.21, 0.012, BRASS, false);
        ember(
            l,
            a + V::new(-0.08, 0.31, 0.08),
            V::new(0.06, 0.008, 0.014),
            0.57,
        );
    }
}
fn worker(s: &mut Batch, p: V, col: u32) {
    s.sweet(
        p + V::Y * 0.62,
        V::new(0.38, 0.47, 0.32),
        Quat::IDENTITY,
        pigment(col),
        18,
    );
    s.sweet(
        p + V::Y * 1.17,
        V::new(0.42, 0.40, 0.36),
        Quat::IDENTITY,
        pigment(col),
        18,
    );
    for side in [-1., 1.] {
        s.candy(
            p + V::new(0.145 * side, 1.18, 0.34),
            V::new(0.035, 0.057, 0.028),
            INK,
        );
        s.candy(
            p + V::new(0.23 * side, 1.10, 0.29),
            V::new(0.067, 0.023, 0.032),
            0xe98a8e,
        );
        s.candy(p + V::new(0.22 * side, 1.49, 0.), V::splat(0.15), col);
        s.rod(
            p + V::new(0.29 * side, 0.74, 0.),
            p + V::new(0.38 * side, 0.40, 0.20),
            0.098,
            col,
        );
        s.candy(
            p + V::new(0.16 * side, 0.19, 0.1),
            V::new(0.13, 0.22, 0.17),
            col,
        );
    }
    block(
        s,
        p + V::new(0., 0.57, 0.298),
        V::new(0.44, 0.45, 0.07),
        CREAM,
    );
    // Each apron has a pocket, two brass buttons and a tiny stitched star.
    block(
        s,
        p + V::new(0., 0.5, 0.342),
        V::new(0.30, 0.16, 0.022),
        0xe6b690,
    );
    for side in [-1., 1.] {
        s.candy(p + V::new(0.16 * side, 0.733, 0.34), V::splat(0.031), BRASS);
        let v = V::new(0.031, 0.034 * side, 0.);
        let at = p + V::new(0.05, 0.51, 0.356);
        s.rod(at - v, at + v, 0.009, JAM);
    }
    s.rod(p + V::Y * 0.81, p + V::Y * 0.9, 0.35, JAM);
}

pub(super) fn build(s: &mut Batch, l: &mut Batch) {
    // Rows of wafer factories behind the landing. Irregular lights leave
    // most of the long windows dark after the walkout.
    let mut d = Dice(0x27501b);
    for i in 0..19 {
        let w = d.range(4.8, 7.);
        let h = d.range(3.5, 8.);
        let pos = V::new(i as f32 * 5.4 - 48.6, 0., d.range(-33., -26.));
        block(
            s,
            pos + V::Y * h * 0.5,
            V::new(w, h, 6.),
            d.pick(&[0x513454, 0x69516b, 0x785267]),
        );
        block(s, pos + V::Y * h, V::new(w + 0.3, 0.32, 6.25), 0xc7a7b0);
        for j in 0..5 {
            let p = pos + V::new((j as f32 - 2.) * 0.86, h - 1.76, 3.);
            block(s, p, V::new(0.65, 1.67, 0.12), INK);
            if d.unit() > 0.71 {
                ember(l, p + V::Z * 0.08, V::new(0.29, 0.78, 0.025), 0.57);
            }
            block(s, p + V::Z * 0.12, V::new(0.72, 0.11, 0.09), COCOA);
        }
    }
    for (x, z, h) in [
        (-12., -17., 12.),
        (-15., -19., 8.),
        (7., -14., 13.),
        (10., -16., 9.3),
        (13., -16., 8.),
    ] {
        let a = V::new(x, 0., z);
        s.rod(a, a + V::Y * h, 1.05, COCOA);
        for k in 0..6 {
            let b = a + V::Y * k as f32 * h / 6.;
            s.rod(
                b,
                b + V::Y * h / 12.,
                1.08,
                if k >= 4 { JAM } else { WAFER },
            );
            hoop(s, b, 1.06, 0.047, BRASS, false);
        }
        for k in 0..13 {
            let (v, u) = (k as f32 * TAU / 13.).sin_cos();
            s.candy(
                a + V::new(u * 1.02, h - 0.32, v * 1.02),
                V::new(0.34, d.range(0.4, 1.1), 0.33),
                CREAM,
            );
        }
        hoop(s, a + V::Y * h, 1.05, 0.18, CREAM, false);
    }
    // Tower, empty hook and a ladder. The actual bell is a moving prop.
    for side in [-1., 1.] {
        for z in [-1., 1.] {
            let foot = RING + V::new(1.64 * side, -8.5, z);
            let head = RING + V::new(1.16 * side, 0.13, z);
            s.rod(foot, head, 0.158, WAFER);
            for h in 0..6 {
                let a = foot.lerp(head, h as f32 * 0.128);
                s.rod(a, a + V::Y * 0.14, 0.18, BRASS);
            }
            s.rod(
                RING + V::new(1.5 * side, 0.25, 1.55 * z),
                RING + V::Y * 2.,
                0.14,
                CREAM,
            );
        }
        s.rod(
            RING + V::new(1.49 * side, -7.9, 1.),
            RING + V::new(-1.21 * side, -3., 1.),
            0.123,
            WAFER,
        );
    }
    for (h, c) in [(0.27, JAM), (0.52, CREAM), (-2.86, BRASS)] {
        block(s, RING + V::Y * h, V::new(3.4, 0.26, 3.3), c);
    }
    s.candy(RING + V::Y * 2., V::splat(0.34), BRASS);
    hoop(s, RING, 0.235, 0.072, BRASS, true);
    for side in [-0.43, 0.43] {
        s.rod(
            RING + V::new(side, -8.43, 3.3),
            RING + V::new(side, -2.64, 1.55),
            0.052,
            MINT,
        );
    }
    for i in 0..16 {
        let a = RING + V::new(0., -8.29 + 0.365 * i as f32, 3.25 - 0.11 * i as f32);
        s.rod(a - V::X * 0.43, a + V::X * 0.43, 0.047, BRASS);
    }
    // The roof, copper ribs, and the last two cups of cocoa.
    block(s, ROOF - V::Y * 2.1, V::new(12., 4.1, 9.5), 0x76485b);
    for k in 0..23 {
        let at = ROOF + V::X * (k as f32 - 11.) * 0.52;
        block(
            s,
            at,
            V::new(0.511, 0.13, 9.5),
            if k % 2 == 0 { 0x50516b } else { 0x5f6079 },
        );
        block(s, at + V::X * 0.25, V::new(0.023, 0.18, 9.49), 0x9a7782);
    }
    for k in 0..9 {
        let b = ROOF + V::new(k as f32 * 1.4 - 5.6, 0., -4.52);
        s.rod(b, b + V::Y * 0.96, 0.054, BRASS);
        ember(l, b + V::Y * 1.04, V::splat(0.117), 0.72);
    }
    s.rod(
        ROOF + V::new(-6., 0.95, -4.52),
        ROOF + V::new(6., 0.95, -4.52),
        0.048,
        BRASS,
    );
    block(
        s,
        ROOF + V::new(0., 0.09, 0.1),
        V::new(2.75, 0.042, 1.25),
        JAM,
    );
    for x in [-1.15, -1.04, 1.04, 1.15] {
        block(
            s,
            ROOF + V::new(x, 0.118, 0.1),
            V::new(0.053, 0.01, 1.25),
            CREAM,
        );
    }
    flask(s, l, ROOF + V::Y * 0.12);
    // Silent line and the crank at worn Station Eleven.
    for k in -4..=4 {
        let at = LINE + V::new(k as f32 * 2.1, 0., -4.);
        block(
            s,
            at + V::Y * 3.5,
            V::new(1.96, 7., 0.46),
            if k % 2 == 0 { 0x604059 } else { 0x724357 },
        );
        block(s, at + V::Y * 3.7, V::new(1.51, 3.85, 0.59), INK);
        for row in 0..4 {
            let p = at + V::new(0., 2.3 + row as f32 * 0.90, 0.37);
            s.rod(p - V::X * 0.86, p + V::X * 0.86, 0.07, BRASS);
            if (k + row) % 4 == 0 {
                ember(
                    l,
                    p + V::new(0., 0.45, -0.08),
                    V::new(0.64, 0.33, 0.026),
                    0.48,
                );
            }
        }
        s.rod(at + V::Y * 5.56, at + V::Y * 6.85, 0.12, BRASS);
        s.rod(at + V::Y * 5.57, at + V::new(0., 5.57, 3.8), 0.08, BRASS);
        ember(
            l,
            at + V::new(0., 5.38, 3.8),
            V::new(0.31, 0.28, 0.31),
            0.85,
        );
    }
    block(s, LINE + V::Y * 0.56, V::new(16., 1.08, 1.6), COCOA);
    for k in -21..=21 {
        let a = LINE + V::new(0.36 * k as f32, 1.13, 0.);
        s.rod(a - V::Z * 0.85, a + V::Z * 0.85, 0.162, 0x7e849f);
    }
    for side in [-1., 1.] {
        let a = LINE + V::new(0., 1.18, side * 0.86);
        s.rod(a - V::X * 8., a + V::X * 8., 0.074, BRASS);
    }
    for (k, col) in [MINT, 0xd48283, 0x6596b9, 0xd48da3, 0xf2b275, 0xa67bb8]
        .into_iter()
        .enumerate()
    {
        worker(s, LINE + V::new(-1.18 + k as f32 * 1.17, 1.28, 0.34), col);
    }
    let crank = LINE + V::new(-4.9, 0.72, 1.01);
    hoop(s, crank, 0.54, 0.07, JAM, true);
    for i in 0..6 {
        let (y, x) = (TAU * i as f32 / 6.).sin_cos();
        s.rod(crank, crank + V::new(x, y, 0.) * 0.51, 0.04, BRASS);
    }
    s.rod(crank, crank + V::new(-0.23, 0.38, 0.28), 0.066, BRASS);
    s.rod(
        crank + V::new(-0.23, 0.38, 0.28),
        crank + V::new(-0.23, 0.38, 0.64),
        0.09,
        WAFER,
    );
    block(
        s,
        crank + V::new(1.02, 0., 0.),
        V::new(0.79, 0.67, 0.13),
        INK,
    );
    for x in [0.9, 1.14] {
        block(
            s,
            crank + V::new(x, 0., 0.09),
            V::new(0.085, 0.43, 0.07),
            CREAM,
        );
    }
    flask(s, l, LINE + V::new(-3.57, 1.3, 0.16));
    // The watch gate and the foreman's ring of iron keys.
    for k in -13..=13 {
        let base = WATCH + V::new(k as f32 * 0.56, 0., -2.4);
        let h = 5.8 - 0.17 * (k as f32).abs();
        s.rod(base, base + V::Y * h, 0.064, 0x766384);
        s.candy(base + V::Y * h, V::new(0.13, 0.24, 0.13), BRASS);
    }
    for i in [0.8, 2.87] {
        block(
            s,
            WATCH + V::new(0., i, -2.4),
            V::new(15.6, 0.13, 0.22),
            WAFER,
        );
    }
    for side in [-1., 1.] {
        worker(
            s,
            WATCH + V::X * side * 1.7,
            if side > 0. { MINT } else { 0xe0819a },
        );
        let post = WATCH + V::new(side * 3.5, 0., -1.6);
        s.rod(post, post + V::Y * 4.3, 0.49, COCOA);
        s.rod(post + V::Y * 4.1, post + V::Y * 4.33, 0.63, BRASS);
        ember(l, post + V::Y * 4.65, V::splat(0.4), 1.05);
    }

    block(
        s,
        WATCH + V::new(0., 0.35, 1.),
        V::new(1.74, 0.70, 1.24),
        WAFER,
    );
    for y in [0.1, 0.61] {
        block(s, WATCH + V::new(0., y, 1.), V::new(1.8, 0.05, 1.28), BRASS);
    }
    // Sugar crystals and the gate's lanterns lead back into the quiet yard.
    for _ in 0..220 {
        let a = WATCH + V::new(d.range(-7., 7.), 0., d.range(-2.2, 3.2));
        s.candy(
            a,
            V::new(0.05, 0.027, 0.045) * d.range(0.4, 1.7),
            d.pick(&[0xa88ea5, 0x4a344e, 0x705b72]),
        );
    }
    for k in 0..11 {
        let x = k as f32 * 0.56 - 2.8;
        let b = WATCH + V::new(x, 2.66 + x * x * 0.037, -2.29);
        s.rod(b, b + V::Y * 0.56, 0.014, BRASS);
        ember(l, b, V::splat(0.068), 0.79);
    }
}

fn key_ring(s: &mut Batch) {
    let keys = WATCH + V::new(0., 1.73, 1.);
    hoop(s, keys, 0.38, 0.035, BRASS, true);
    for i in -1..=1 {
        let p = keys + V::new(i as f32 * 0.25, -0.34 + 0.094 * (i as f32).abs(), 0.035);
        let a = p + V::new(0.09 * i as f32, -0.5, 0.);
        hoop(s, p, 0.104, 0.036, BRASS, true);
        s.rod(p, a, 0.04, BRASS);
        block(s, a + V::X * 0.065, V::new(0.185, 0.148, 0.08), BRASS);
    }
}

#[derive(Component)]
pub(super) enum Moving {
    Moon,
    Blanket,
    Keys,
    Bell,
    Cable,
    Steam(f32),
}

pub(super) fn props(
    p: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    scenic: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
) {
    // During the watch a checked blanket covers the gumball cart.
    // Cut to the keys only once Brittle holds them up.
    let mut blanket = Batch::default();
    blanket.patch(68, 44, |u, v| {
        let x = (u - 0.5) * 2.04;
        let z = (v - 0.5) * 1.48;
        let fold = 0.028 * (x * 22.).sin() + 0.024 * (z * 11.).cos();
        let drop = (0.82 * x.powi(6) + 0.83 * (z / 0.74).powi(6)).min(1.21);
        let pos = WATCH + V::new(x + fold, 1.38 - drop + fold, 1. + z);
        let n = V::new(4.92 * x.powi(5), 1., 6.73 * (z / 0.74).powi(5)).normalize();
        let check = ((u * 8.).floor() as u32 + (v * 6.).floor() as u32) % 2;
        (
            pos,
            n,
            pigment(if check == 0 { 0x675884 } else { 0x9c7293 }),
        )
    });
    let mut keys = Batch::default();
    key_ring(&mut keys);
    for (cue, batch) in [(Moving::Blanket, blanket), (Moving::Keys, keys)] {
        p.spawn((
            cue,
            Mesh3d(meshes.add(batch.mesh())),
            MeshMaterial3d(scenic.clone()),
            Visibility::Hidden,
        ));
    }
    // The Sugar Moon is an upside-down porcelain bowl, complete with
    // glowing stitches along its rim. A hollow shell darkens the underside.
    let mut bowl = Batch::default();
    bowl.patch(128, 26, |u, v| {
        let a = u * TAU;
        let b = v * PI * 0.5;
        let (h, r) = b.sin_cos();
        let n = V::new(a.cos() * r, h, a.sin() * r);
        let light = 0.65 + 0.29 * h + 0.14 * (n.x + 0.6 * n.z) + 0.048 * (a * 28.).cos();
        let tone = V::new(1.51, 1.03, 0.89) * light;
        (n * V::new(12.5, 9.8, 12.5), n, tone)
    });
    bowl.sweet(
        V::ZERO,
        V::new(12.51, 0.95, 12.51),
        Quat::IDENTITY,
        pigment(0x422d55),
        90,
    );
    hoop(&mut bowl, V::ZERO, 12.55, 0.19, CREAM, false);
    hoop(&mut bowl, V::Y * 1.53, 12.36, 0.15, JAM, false);
    for k in 0..56 {
        let a = TAU * k as f32 / 56.;
        let n = V::new(a.cos(), 0., a.sin());
        ember(
            &mut bowl,
            n * 12.5 + V::Y * 0.82,
            V::new(0.25, 0.44, 0.25),
            1.32,
        );
        if k % 4 == 0 {
            for j in 0..13 {
                let b = j as f32 * 0.083 + 0.21;
                let pos = n * 12.52 * b.cos() + V::Y * 9.81 * b.sin();
                bowl.candy(pos, V::splat(0.113), JAM);
            }
        }
    }
    p.spawn((
        Moving::Moon,
        Mesh3d(meshes.add(bowl.mesh())),
        MeshMaterial3d(glow.clone()),
        Transform::from_translation(MOON),
        NotShadowCaster,
    ));
    let mut bell = Batch::default();
    bell.patch(32, 14, |u, v| {
        let a = u * TAU;
        let n = V::new(a.cos(), 0., a.sin());
        let r = 0.47 + 0.42 * (1. - v).powi(4) - 0.24 * v.powi(5);
        (
            n * r - V::Y * (2.05 - 1.78 * v),
            (n + V::Y * 0.34).normalize(),
            pigment(BRASS),
        )
    });
    hoop(&mut bell, -V::Y * 2.02, 0.88, 0.075, CREAM, false);
    hoop(&mut bell, -V::Y * 1.78, 0.71, 0.057, COCOA, false);
    bell.rod(-V::Y * 0.28, -V::Y * 2.22, 0.103, WAFER);
    bell.candy(-V::Y * 2.21, V::splat(0.229), JAM);
    p.spawn((
        Moving::Bell,
        Mesh3d(meshes.add(bell.mesh())),
        MeshMaterial3d(scenic),
        Transform::from_translation(RING),
    ));
    let mut cable = Batch::default();
    for k in 0..46 {
        let at = k as f32 / 46.;
        let tint = if k % 2 == 0 { 0xffc784 } else { 0xffefd6 };
        cable.rod(V::Y * at, V::Y * (at + 1. / 46.), 0.117, tint);
    }
    p.spawn((
        Moving::Cable,
        Mesh3d(meshes.add(cable.mesh())),
        MeshMaterial3d(glow.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
    ));
    let mut vapour = Batch::default();
    vapour.candy(V::ZERO, V::new(0.019, 0.048, 0.013), CREAM);
    let curls = meshes.add(vapour.mesh());
    for i in 0..18 {
        p.spawn((
            Moving::Steam(i as f32 / 18.),
            Mesh3d(curls.clone()),
            MeshMaterial3d(glow.clone()),
            Transform::default(),
            NotShadowCaster,
        ));
    }
}

pub(super) fn animate(
    book: Res<StoryShot>,
    time: Res<Time>,
    mut pulled: Local<f32>,
    mut actors: Query<(&Moving, &mut Transform, &mut Visibility)>,
) {
    let scene = book.scene.as_str();
    if book.chapter != 5 {
        *pulled = 0.;
        return;
    }
    let after = matches!(scene, "ch5_bell" | "ch5_last" | "world1_end" | "hint_end");
    if scene == "ch5_cable" && book.line >= 6 {
        *pulled = (*pulled + time.delta_secs() * 0.27).min(1.);
    } else {
        *pulled = if after { 1. } else { 0. };
    }
    let rise = *pulled * *pulled;
    let t = time.elapsed_secs();
    let moon = MOON + V::Y * (0.33 * (0.19 * t).sin());
    let hanging =
        scene == "ch5_cable" || scene == "hint_ch5" || (scene == "sugar_moon" && book.line >= 11);
    let end = RING.lerp(moon, rise) + V::X * (0.55 * t).sin() * (1. - rise);
    for (kind, mut tf, mut vis) in &mut actors {
        match *kind {
            Moving::Blanket | Moving::Keys => {
                let reveal = scene == "ch5_keys" && (3..=10).contains(&book.line);
                *vis = if matches!(kind, Moving::Keys) == reveal {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            Moving::Moon => {
                tf.translation = moon;
                tf.rotation = Quat::from_rotation_y(t * 0.017);
            }
            Moving::Bell => {
                *vis = if rise >= 0.98 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                tf.translation = RING.lerp(end, (*pulled * 12.).min(1.));
                tf.rotation = Quat::from_rotation_z((0.06 + 0.63 * rise) * (t * 2.1).sin());
            }
            Moving::Cable => {
                let drop = if scene == "sugar_moon" {
                    ((book.line as f32 - 10.) / 5.).clamp(0.08, 1.)
                } else {
                    1.
                };
                let delta = (end - moon) * drop;
                *vis = if hanging && delta.length() > 0.02 {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                tf.translation = moon;
                tf.rotation = Quat::from_rotation_arc(V::Y, delta.normalize_or(V::Y));
                tf.scale.y = delta.length();
            }
            Moving::Steam(phase) => {
                let h = (0.46 * t + phase).fract();
                let x = if phase < 0.5 { -0.64 } else { 0.64 };
                tf.translation = ROOF
                    + V::new(
                        x + 0.053 * (h * 9. + t).sin() + h * h * 0.09,
                        0.46 + h * 0.62,
                        0.24,
                    );
                tf.scale = V::splat((PI * h).sin() * 0.77);
            }
        }
    }
}

pub(super) fn shot(id: &str, t: f32, line: usize) -> (V, V, f32) {
    let glide = (t * 0.103).sin();
    let breathe = (t * 0.22).cos();
    match id {
        "ch5_start" | "ch5_silent" => (
            LINE + V::new(2.1 + glide, 3.18, 7.1),
            LINE + V::new(1., 1.5, 0.),
            42.,
        ),
        "ch5_old_tart" => (
            LINE + V::new(-5.7 + glide * 0.4, 2.53, 5.45),
            LINE + V::new(-4.58, 1.16, 0.97),
            42.,
        ),
        "ch5_watch" | "ch5_keys" if id == "ch5_watch" || line < 3 || line > 10 => (
            WATCH + V::new(1.2 + glide, 2.76, 7.4),
            WATCH + V::new(0., 1., 0.),
            45.,
        ),
        "ch5_keys" => (
            WATCH + V::new(0.62 * glide, 2.16, 4.77),
            WATCH + V::new(0., 1.14, 1.),
            40.,
        ),
        "sugar_moon" | "hint_ch5" => (V::new(1.5 * glide, 6.31, 8.8), V::new(-2., 6.55, -9.), 43.),
        "ch5_cable" if line < 9 => (
            V::new(-9.75 + 0.45 * glide, 6.53, 3.3),
            V::new(-4.25, 9.36, -18.),
            40.,
        ),
        "ch5_cable" | "ch5_bell" => (
            RING + V::new(-2. + 0.54 * glide, -1.71, 8.45),
            RING - V::Y * 1.22,
            42.,
        ),
        "ch5_roof_cup" => (
            ROOF + V::new(1. + 0.3 * glide, 1.45, 2.94),
            ROOF + V::new(0., 0.56, 0.),
            44.,
        ),
        "ch5_last" | "world1_end" | "hint_end" => (
            ROOF + V::new(-0.66 + 0.58 * glide, 1.31 + 0.093 * breathe, 4.1),
            ROOF + V::new(-0.34, 0.96, -0.47),
            47.,
        ),
        _ => (
            ROOF + V::new(0.83 + glide * 0.64, 1.56 + 0.08 * breathe, 5.49),
            ROOF + V::new(-0.2, 0.98, -0.4),
            49.,
        ),
    }
}
