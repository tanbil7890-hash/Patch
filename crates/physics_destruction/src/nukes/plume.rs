use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use std::f32::consts::{PI, TAU};

/// A single translucent skin for the curling caramel, so overlapping lobes
/// never add up to a solid globe. The parent flattens Y in grow_clouds.
pub(super) fn cap() -> Mesh {
    const W: usize = 88;
    const H: usize = 40;
    let mut lobes = vec![(Vec3::new(-0.06, 0.38, 0.02), 0.58)];
    // A softly scalloped underside, a broad rolling lip and an uneven crown.
    for (count, radius, y, puff, phase) in [
        (9, 0.48, -0.32, 0.35, 0.22),
        (13, 0.66, -0.02, 0.32, 0.00),
        (8, 0.45, 0.44, 0.38, 0.39),
    ] {
        for i in 0..count {
            let a = (i as f32 + phase) * TAU / count as f32;
            let (s, c) = a.sin_cos();
            let center = Vec3::new(c * radius, y + 0.079 * (a * 3. + phase).sin(), s * radius);
            lobes.push((center, puff + 0.037 * (a * 5. + phase).cos()));
        }
    }
    // Project the outer edge of each puff onto a common radial grid.
    // Round their joins slightly to keep the small scallops in silhouette.
    let mut points = Vec::with_capacity(W * (H + 1));
    for j in 0..=H {
        let (y, r) = (PI * (j as f32 / H as f32 - 0.5)).sin_cos();
        for i in 0..W {
            let (s, c) = (TAU * i as f32 / W as f32).sin_cos();
            let dir = if j == 0 {
                Vec3::NEG_Y
            } else if j == H {
                Vec3::Y
            } else {
                Vec3::new(c * r, y, s * r)
            };
            let mut reach = 0.74_f32;
            for &(p, radius) in &lobes {
                let along = dir.dot(p);
                let chord = radius * radius - p.length_squared() + along * along;
                if chord > 0. {
                    let outer = along + chord.sqrt();
                    let overlap = (0.082 - (reach - outer).abs()).max(0.);
                    reach = reach.max(outer) + overlap * overlap / (4. * 0.082);
                }
            }
            let ripple = (dir.x * 19. - dir.y * 9.).cos() * (dir.z * 22. + dir.y * 7.).sin();
            points.push(dir * (reach + 0.014 * ripple));
        }
    }
    let mut normals = Vec::with_capacity(points.len());
    let mut colors = Vec::with_capacity(points.len());
    let mut indices = Vec::with_capacity(W * (H - 1) * 6);
    let sunset = Vec3::new(-0.54, 0.77, 0.34).normalize();
    for j in 0..=H {
        for i in 0..W {
            let k = j * W + i;
            let next = j * W + (i + 1) % W;
            let p = points[k];
            let normal = if j == 0 {
                Vec3::NEG_Y
            } else if j == H {
                Vec3::Y
            } else {
                let across = points[next] - points[j * W + (i + W - 1) % W];
                let up = points[k + W] - points[k - W];
                up.cross(across).normalize_or(p.normalize())
            };
            normals.push(normal.to_array());

            // Brown sugar underneath, the blush of spun candy on the folds,
            // and warm cream where the curled surface catches the sun.
            let lit = normal.dot(sunset) * 0.5 + 0.5;
            let lift = (0.49 + 0.49 * p.y).clamp(0., 1.);
            let blush = Vec3::new(0.42, 0.11, 0.105).lerp(Vec3::new(0.97, 0.37, 0.32), lift);
            let honey = Vec3::new(1.08, 0.52, 0.20);
            let cream = Vec3::new(1.36, 0.94, 0.62);
            let fold = (0.5 + 0.5 * (p.x * 7. + p.z * 5. - p.y * 3.).cos()) * 0.4;
            let color = blush
                .lerp(honey, fold + 0.21 * lit)
                .lerp(cream, lit.powi(3) * 0.82 + lift * 0.13);
            let density = 0.43 + 0.17 * lit + 0.14 * (1. - p.y.abs());
            colors.push(color.extend(density).to_array());

            if j < H {
                let (a, b, c, d) = (k as u32, (k + W) as u32, next as u32, (next + W) as u32);
                if j > 0 {
                    indices.extend([a, b, c]);
                }
                if j < H - 1 {
                    indices.extend([c, b, d]);
                }
            }
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        points.into_iter().map(|p| p.to_array()).collect::<Vec<_>>(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
