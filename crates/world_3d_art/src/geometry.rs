//! Small mesh batches keep hundreds of handmade decorations out of the ECS hot path.
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use std::f32::consts::TAU;

pub fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn pigment(hex: u32) -> Vec3 {
    let c = rgb(hex).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

pub struct Dice(pub u64);
impl Dice {
    pub fn unit(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / 16777216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    pub fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[(self.unit() * values.len() as f32) as usize % values.len()]
    }
}

#[derive(Default)]
pub struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Batch {
    fn vertex(&mut self, p: Vec3, normal: Vec3, color: Vec3) {
        self.positions.push(p.to_array());
        self.normals.push(normal.to_array());
        self.colors.push(color.extend(1.).to_array());
    }
    fn indices(&mut self, start: u32, w: u32, h: u32) {
        for j in 0..h {
            for i in 0..w {
                let a = start + j * (w + 1) + i;
                let b = a + w + 1;
                self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    /// Winding is dv cross du. Normal vectors are supplied analytically.
    pub fn patch(
        &mut self,
        w: u32,
        h: u32,
        mut sample: impl FnMut(f32, f32) -> (Vec3, Vec3, Vec3),
    ) {
        let first = self.positions.len() as u32;
        for j in 0..=h {
            for i in 0..=w {
                let (p, n, c) = sample(i as f32 / w as f32, j as f32 / h as f32);
                self.vertex(p, n, c);
            }
        }
        self.indices(first, w, h);
    }
    pub fn sweet(&mut self, center: Vec3, radii: Vec3, rot: Quat, col: Vec3, sides: u32) {
        self.patch(sides, (sides / 2).max(3), |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (y, r) = ((v - 0.5) * 3.1414).sin_cos();
            let local = Vec3::new(c * r, y, s * r);
            (
                center + rot * (radii * local),
                rot * (local / radii).normalize(),
                col * (0.89 + 0.11 * y),
            )
        });
    }
    pub fn candy(&mut self, center: Vec3, radii: Vec3, hex: u32) {
        self.sweet(center, radii, Quat::IDENTITY, pigment(hex), 10);
    }
    pub fn box_at(&mut self, p: Vec3, size: Vec3, rot: Quat, hex: u32) {
        for (axis, dx, dy) in [
            (Vec3::X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::Y, Vec3::X),
        ] {
            for sign in [-1., 1.] {
                self.patch(1, 1, |u, v| {
                    let q = (axis * sign * 0.5 + dx * ((u - 0.5) * sign) + dy * (v - 0.5)) * size;
                    (p + rot * q, rot * axis * sign, pigment(hex))
                });
            }
        }
    }
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, hex: u32) {
        let dir = (b - a).normalize_or(Vec3::Y);
        let basis = Quat::from_rotation_arc(Vec3::Y, dir);
        self.patch(9, 1, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let normal = basis * Vec3::new(c, 0., s);
            (a.lerp(b, v) + r * normal, normal, pigment(hex))
        });
    }
    pub fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_decorations_have_valid_faces() {
        let mut b = Batch::default();
        b.box_at(Vec3::ZERO, Vec3::ONE, Quat::IDENTITY, 0xcccccc);
        b.candy(Vec3::X, Vec3::ONE, 0xff0000);
        b.rod(Vec3::Y, Vec3::X, 0.2, 0x444444);
        assert_eq!(b.positions.len(), b.colors.len());
        for face in b.indices.chunks_exact(3) {
            let p = |i: usize| Vec3::from_array(b.positions[face[i] as usize]);
            let front = (p(1) - p(0)).cross(p(2) - p(0));
            assert!(front.dot(Vec3::from_array(b.normals[face[0] as usize])) >= -1e-6);
        }
    }
}
