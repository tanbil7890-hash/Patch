//! Ice wakes are laid down in world space. Each old sample retains the actual
//! position of every nacelle, including the aircraft's bank when it passed.
use crate::{bear::HUBS, flight::Presentation, Bomber, Flight, Page, WorldUpdate};
use bevy::{
    asset::RenderAssetUsages, camera::visibility::NoFrustumCulling, light::NotShadowCaster,
    mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use std::collections::VecDeque;

const LIFETIME: f32 = 5.2;
const SPACING: f32 = 1. / 28.;
const FEATHER: [(f32, f32); 7] = [
    (-1., 0.),
    (-0.59, 0.18),
    (-0.26, 0.71),
    (0., 1.),
    (0.26, 0.71),
    (0.59, 0.18),
    (1., 0.),
];

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, trace.after(WorldUpdate));
}

struct Sample {
    time: f32,
    outlets: [Vec3; 4],
}

impl Sample {
    fn new(time: f32, pose: &Transform) -> Self {
        let outlets = HUBS.map(|hub| {
            let end = if hub.x.abs() < 1.5 {
                Vec3::new(0., 0.091, 2.581)
            } else {
                Vec3::new(0., 0.131, 1.699)
            };
            pose.transform_point(hub + end)
        });
        Self { time, outlets }
    }

    // Let older ice crystals spread, drift sideways and gradually settle.
    fn center(&self, engine: usize, now: f32) -> Vec3 {
        let age = now - self.time;
        let phase = self.time * 4.6 + engine as f32 * 1.73;
        self.outlets[engine]
            + age
                * Vec3::new(
                    0.13 + 0.038 * phase.sin(),
                    -0.078 + 0.03 * (phase * 1.41).cos(),
                    0.,
                )
    }
}

#[derive(Default)]
struct Wake {
    path: VecDeque<Sample>,
    drawing: Option<(Entity, Handle<Mesh>)>,
}

fn smooth(u: f32) -> f32 {
    let t = u.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Wake {
    fn clear(&mut self, commands: &mut Commands) {
        self.path.clear();
        if let Some((entity, _)) = self.drawing.take() {
            commands.entity(entity).try_despawn();
        }
    }

    fn sample(&mut self, time: f32, view: &Presentation) -> Option<Mesh> {
        if self.path.back().is_some_and(|p| time < p.time) {
            self.path.clear();
        }
        while self.path.front().is_some_and(|p| time - p.time > LIFETIME) {
            self.path.pop_front();
        }
        // Follow the nozzles every frame, but bound the history independently
        // of display frame rate. The newest point is temporary between ticks.
        let temporary = self.path.back().is_some_and(|p| time - p.time < SPACING);
        self.path.push_back(Sample::new(time, &view.plane));
        let mesh = (self.path.len() > 1).then(|| self.ribbons(time, view.camera.translation));
        if temporary {
            self.path.pop_back();
        }
        mesh
    }

    fn ribbons(&self, now: f32, eye: Vec3) -> Mesh {
        let rows = self.path.len();
        let count = 4 * rows * FEATHER.len();
        let mut positions = Vec::with_capacity(count);
        let mut normals = Vec::with_capacity(count);
        let mut colors = Vec::with_capacity(count);
        let mut indices = Vec::with_capacity(count * 6);
        for engine in 0..4 {
            let mut side = Vec3::X;
            for (i, sample) in self.path.iter().enumerate() {
                let center = sample.center(engine, now);
                let prev = self.path[i.saturating_sub(1)].center(engine, now);
                let next = self.path[(i + 1).min(rows - 1)].center(engine, now);
                let normal = (eye - center).normalize_or(Vec3::Y);
                let cross = (next - prev).cross(normal).normalize_or(side);
                // Prevent a ribbon flip when looking straight along a wake.
                side = if cross.dot(side) < 0. { -cross } else { cross };
                let age = now - sample.time;
                let t = age / LIFETIME;
                let swirl = (sample.time * 8.9 + engine as f32 * 2.7).sin();
                let spread = 1. - (-age * 1.9).exp();
                let radius = (0.042 + 0.235 * spread + 0.51 * t) * (1. + 0.11 * swirl);
                let opacity = (0.71 + 0.075 * swirl)
                    * smooth(age / 0.12)
                    * (1. - smooth(t))
                    * smooth((eye.distance(center) - 0.45) / 1.8);
                let first = positions.len() as u32;
                for (offset, density) in FEATHER {
                    positions.push((center + side * (offset * radius)).to_array());
                    normals.push(normal.to_array());
                    colors.push([
                        0.80 + 0.16 * density,
                        0.9 + 0.08 * density,
                        1.,
                        opacity * density,
                    ]);
                }
                if i > 0 {
                    for j in 0..FEATHER.len() as u32 - 1 {
                        let a = first + j;
                        let b = a - FEATHER.len() as u32;
                        indices.extend([b, a, b + 1, b + 1, a, a + 1]);
                    }
                }
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
    }
}

fn trace(
    mut commands: Commands,
    mut b: ResMut<Bomber>,
    f: Res<Flight>,
    view: Res<Presentation>,
    mut wake: Local<Wake>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let altitude = if b.wide { 120. } else { 55. };
    let active = b.visible
        && b.selected
        && !view.demo
        && view.plane_visible
        && matches!(f.page, Page::Flying | Page::Paused)
        && f.air.pos.y > altitude;
    if b.contrails != active {
        b.contrails = active;
    }
    if !active {
        wake.clear(&mut commands);
        return;
    }
    if f.page == Page::Paused {
        return;
    }
    let Some(mesh) = wake.sample(f.course_time, &view) else {
        return;
    };
    if let Some((_, handle)) = &wake.drawing {
        if let Some(mut current) = meshes.get_mut(handle) {
            *current = mesh;
        }
        return;
    }
    let handle = meshes.add(mesh);
    let entity = commands
        .spawn((
            Name::new("Tu-95 ice wakes"),
            Mesh3d(handle.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })),
            NoFrustumCulling,
            NotShadowCaster,
        ))
        .id();
    wake.drawing = Some((entity, handle));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_keeps_the_old_bank_and_bounds_its_history() {
        let mut view = Presentation::default();
        let mut wake = Wake::default();
        assert!(wake.sample(0., &view).is_none());
        let first = wake.path[0].outlets;
        view.plane = Transform::from_xyz(0., 121., -2.).with_rotation(Quat::from_rotation_z(0.8));
        assert!(wake.sample(0.1, &view).is_some());
        assert_eq!(wake.path[0].outlets, first);
        let last = wake.path[1].outlets;
        assert!(last[3].y > last[0].y + 2.);
        assert!(wake.sample(LIFETIME + 1., &view).is_none());
        assert!(wake.sample(0., &view).is_none());
        assert_eq!(wake.path.len(), 1);
    }
}
