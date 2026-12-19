//! Destructible gingerbread houses (demo moment #2: "Gingerbread collapse").
//!
//! A house is a root entity ([`GingerbreadHouse`], [`HouseState`],
//! [`HouseBounds`], `Transform`, `Visibility`) with ~60 child [`Piece`]s:
//! running-bond gingerbread bricks, stepped gables, two tiled roof slabs,
//! piped icing trims, glowing windows, a chocolate door, a chimney, gumdrops
//! on the ridge and peppermint posts by the door.
//!
//! How it breaks:
//! * [`shared_core::DestroyAt`] (guns, lasers, glaze bombs) damages pieces in
//!   a sphere with [`blast_damage`] falloff. Broken pieces become free
//!   [`Debris`] flung away from the blast with a seeded spin.
//! * After any break the house runs a support search ([`compute_supported`]):
//!   a piece stands only if it is grounded or rests (directly or through a
//!   chain) on a grounded piece. Everything that lost support is marked
//!   falling and turns into debris after a short delay staggered by height
//!   (0.05 to 0.25 s, [`fall_delay`]), so the collapse reads as a chain
//!   reaction. Timers run on virtual time, so slow-mo slows the cascade too.
//! * [`CollapseHouse`] knocks out every ground-floor piece at once: the
//!   guaranteed dramatic collapse the demo uses.
//! * The first time a house's integrity drops below [`COLLAPSE_INTEGRITY`] it
//!   sends one [`GingerbreadDestroyedEvent`] and one
//!   [`NarrativeCue::GingerbreadCollapsed`].
//!
//! Ordering: [`HouseAssets`] is filled in `Startup` inside
//! [`HouseAssetsSet`]. Spawn houses in `PostStartup`/`Update`, or in `Startup`
//! `.after(HouseAssetsSet)`. Spawning earlier is still fine: pieces spawned
//! without meshes get them attached as soon as the assets exist.
//!
//! Houses are expected to be root entities (no parent). If one is parented
//! (e.g. to a world chunk) its `GlobalTransform` is used instead.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use shared_core::{DestroyAt, GingerbreadDestroyedEvent, NarrativeCue};

use crate::debris::{BurstKind, Debris, DebrisBurst};

/// Integrity below which a house counts as collapsed (events fire once).
pub const COLLAPSE_INTEGRITY: f32 = 0.5;
/// Largest dt used by the destruction timers (frame hitches don't skip the cascade).
pub const MAX_DT: f32 = 1.0 / 30.0;
/// Gap left between neighbouring pieces so they read as separate chunks.
const GAP: f32 = 0.012;
/// Gingerbread density, kg per cubic metre (only ratios matter).
const DENSITY: f32 = 600.0;

// ---------------------------------------------------------------------------
// Seeded RNG (shared with debris.rs)
// ---------------------------------------------------------------------------

/// Tiny deterministic RNG (SplitMix64). No global or time-based state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SweetRng(u64);

impl SweetRng {
    pub fn new(seed: u64) -> Self {
        let mut r = SweetRng(seed ^ 0x6A09_E667_F3BC_C908);
        r.next_u64();
        r
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    /// Uniform in [-1, 1).
    pub fn signed(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }

    /// Uniform integer in 0..n (0 if n == 0).
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as u32
        }
    }

    /// Uniform direction on the unit sphere.
    pub fn unit_vec(&mut self) -> Vec3 {
        let z = self.signed();
        let phi = self.range(0.0, std::f32::consts::TAU);
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * phi.cos(), z, r * phi.sin())
    }
}

// ---------------------------------------------------------------------------
// Public components, resources and messages
// ---------------------------------------------------------------------------

/// A gingerbread house root entity. Its pieces are children.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct GingerbreadHouse {
    /// Number of pieces it was built with.
    pub pieces_total: u32,
    /// Pieces still standing.
    pub pieces_standing: u32,
    /// Set once the house has collapsed (event already sent).
    pub collapsed: bool,
}

impl GingerbreadHouse {
    /// 1.0 = untouched, 0.0 = rubble.
    pub fn integrity(&self) -> f32 {
        if self.pieces_total == 0 {
            0.0
        } else {
            self.pieces_standing as f32 / self.pieces_total as f32
        }
    }
}

/// Knock out every ground-floor piece of a house: guaranteed dramatic
/// collapse. Send it with `MessageWriter<CollapseHouse>`; unknown entities are
/// ignored.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollapseHouse(pub Entity);

/// Local-space axis-aligned bounds of a house (relative to its root
/// `Transform`). Use [`house_world_aabb`] to get world bounds, e.g. for
/// targeting or keeping the player out of standing houses.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct HouseBounds {
    pub min: Vec3,
    pub max: Vec3,
}

/// One breakable chunk of a house (a child of the house root while standing).
#[derive(Component, Debug, Clone)]
pub struct Piece {
    pub house: Entity,
    pub local_index: u16,
    /// Indices of pieces this one rests on.
    pub supports: Vec<u16>,
    pub grounded: bool,
    pub hp: f32,
    pub mass: f32,
    /// Collision box half extents in the piece's local frame.
    pub half_extents: Vec3,
}

/// What a piece (or debris) looks like; used to attach meshes late.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceLook {
    pub kind: PieceKind,
    pub mat: PaletteMat,
}

/// A piece that lost its support and is about to fall.
#[derive(Component, Debug, Clone, Copy)]
pub struct PendingFall {
    pub delay: f32,
    pub velocity: Vec3,
    pub angular_velocity: Vec3,
}

/// Per-piece life state, indexed by `local_index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceStatus {
    Standing,
    /// Lost support, waiting for its fall delay.
    Falling,
    /// Debris now.
    Broken,
}

/// Bookkeeping on the house root: piece lookup and support graph.
#[derive(Component, Debug, Clone)]
pub struct HouseState {
    pub seed: u64,
    pub entities: Vec<Entity>,
    pub status: Vec<PieceStatus>,
    pub supports: Vec<Vec<u16>>,
    pub grounded: Vec<bool>,
    pub kinds: Vec<PieceKind>,
    pub local_centers: Vec<Vec3>,
    /// Highest point of the house (local y), for fall staggering.
    pub height: f32,
    pub rng: SweetRng,
    /// Something broke: rerun the support search.
    pub dirty: bool,
}

/// Ordering of this module and `debris` inside `PhysicsSet::Destruction`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum DestructionSystems {
    /// Damage, support search, fall timers, collapse events.
    Break,
    /// Debris and particle simulation (debris.rs).
    Simulate,
}

/// `Startup` set that fills [`HouseAssets`].
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HouseAssetsSet;

/// What a piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceKind {
    WallBrick,
    GableBlock,
    RoofTile,
    Trim,
    WindowFrame,
    WindowPane,
    Door,
    Chimney,
    Gumdrop,
    CandyCane,
}

/// Which part of the house a piece belongs to (layout queries, tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceGroup {
    FrontWall,
    BackWall,
    LeftWall,
    RightWall,
    Roof,
    Decor,
}

/// The house material palette (index into `HouseAssets::materials`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteMat {
    Ginger0,
    Ginger1,
    Ginger2,
    GingerDark,
    Icing,
    GumdropRed,
    GumdropGreen,
    GumdropYellow,
    GumdropBlue,
    GumdropPurple,
    PeppermintRed,
    PeppermintWhite,
    WindowGlow,
    Chocolate,
}

impl PaletteMat {
    pub const ALL: [PaletteMat; 14] = [
        PaletteMat::Ginger0,
        PaletteMat::Ginger1,
        PaletteMat::Ginger2,
        PaletteMat::GingerDark,
        PaletteMat::Icing,
        PaletteMat::GumdropRed,
        PaletteMat::GumdropGreen,
        PaletteMat::GumdropYellow,
        PaletteMat::GumdropBlue,
        PaletteMat::GumdropPurple,
        PaletteMat::PeppermintRed,
        PaletteMat::PeppermintWhite,
        PaletteMat::WindowGlow,
        PaletteMat::Chocolate,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0)
    }

    /// The hand-picked material for this palette slot.
    pub fn material(self) -> StandardMaterial {
        let lit = |r: f32, g: f32, b: f32, rough: f32| StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: rough,
            reflectance: 0.35,
            ..default()
        };
        match self {
            // Baked gingerbread: three slightly different bakes plus a dark
            // over-baked one, matte and crumbly.
            PaletteMat::Ginger0 => lit(0.62, 0.36, 0.17, 0.86),
            PaletteMat::Ginger1 => lit(0.55, 0.30, 0.13, 0.9),
            PaletteMat::Ginger2 => lit(0.69, 0.43, 0.21, 0.84),
            PaletteMat::GingerDark => lit(0.40, 0.21, 0.10, 0.88),
            // Royal icing: off-white, a little glossy on top.
            PaletteMat::Icing => StandardMaterial {
                base_color: Color::srgb(0.98, 0.95, 0.90),
                perceptual_roughness: 0.62,
                clearcoat: 0.45,
                clearcoat_perceptual_roughness: 0.4,
                ..default()
            },
            // Sugar-coated gumdrops: every color (our heroes are every color).
            PaletteMat::GumdropRed => lit(0.86, 0.13, 0.17, 0.92),
            PaletteMat::GumdropGreen => lit(0.22, 0.68, 0.27, 0.92),
            PaletteMat::GumdropYellow => lit(0.98, 0.79, 0.16, 0.92),
            PaletteMat::GumdropBlue => lit(0.20, 0.44, 0.90, 0.92),
            PaletteMat::GumdropPurple => lit(0.56, 0.27, 0.74, 0.92),
            // Peppermint: hard candy, glossy.
            PaletteMat::PeppermintRed => StandardMaterial {
                base_color: Color::srgb(0.84, 0.08, 0.12),
                perceptual_roughness: 0.3,
                clearcoat: 0.8,
                clearcoat_perceptual_roughness: 0.15,
                ..default()
            },
            PaletteMat::PeppermintWhite => StandardMaterial {
                base_color: Color::srgb(0.97, 0.95, 0.94),
                perceptual_roughness: 0.3,
                clearcoat: 0.8,
                clearcoat_perceptual_roughness: 0.15,
                ..default()
            },
            // Warm candle-lit boiled-sugar windows.
            PaletteMat::WindowGlow => StandardMaterial {
                base_color: Color::srgb(1.0, 0.78, 0.36),
                emissive: LinearRgba::rgb(2.4, 1.35, 0.45),
                perceptual_roughness: 0.25,
                ..default()
            },
            PaletteMat::Chocolate => lit(0.30, 0.16, 0.08, 0.5),
        }
    }
}

/// Which shared mesh a piece kind uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshKind {
    Cube,
    Gumdrop,
    Cane,
    Trim,
}

impl PieceKind {
    pub fn mesh_kind(self) -> MeshKind {
        match self {
            PieceKind::Gumdrop => MeshKind::Gumdrop,
            PieceKind::CandyCane => MeshKind::Cane,
            PieceKind::Trim => MeshKind::Trim,
            _ => MeshKind::Cube,
        }
    }
}

impl MeshKind {
    /// Size of the shared mesh's bounding box; visual scale = 2 * half_extents / size.
    /// All shared meshes are built to fit a 1 x 1 x 1 box.
    pub fn unit_size(self) -> Vec3 {
        Vec3::ONE
    }
}

/// Shared mesh handles, one per piece shape.
#[derive(Debug, Clone)]
pub struct HouseMeshes {
    pub wall_panel: Handle<Mesh>,
    pub roof_panel: Handle<Mesh>,
    pub gumdrop: Handle<Mesh>,
    pub cane_post: Handle<Mesh>,
    pub trim: Handle<Mesh>,
    pub window_frame: Handle<Mesh>,
    pub chimney: Handle<Mesh>,
    pub door: Handle<Mesh>,
}

/// Shared meshes/materials for houses (created once at startup).
/// Empty (headless / before `Startup`) means pieces spawn without meshes.
#[derive(Resource, Debug, Default, Clone)]
pub struct HouseAssets {
    pub meshes: Option<HouseMeshes>,
    /// Indexed in `PaletteMat::ALL` order.
    pub materials: Vec<Handle<StandardMaterial>>,
}

impl HouseAssets {
    pub fn is_ready(&self) -> bool {
        self.meshes.is_some() && self.materials.len() == PaletteMat::ALL.len()
    }

    pub fn mesh_for(&self, kind: PieceKind) -> Option<Handle<Mesh>> {
        let m = self.meshes.as_ref()?;
        Some(
            match kind {
                PieceKind::WallBrick | PieceKind::GableBlock => &m.wall_panel,
                PieceKind::RoofTile => &m.roof_panel,
                PieceKind::Gumdrop => &m.gumdrop,
                PieceKind::CandyCane => &m.cane_post,
                PieceKind::Trim => &m.trim,
                PieceKind::WindowFrame | PieceKind::WindowPane => &m.window_frame,
                PieceKind::Chimney => &m.chimney,
                PieceKind::Door => &m.door,
            }
            .clone(),
        )
    }

    pub fn material_for(&self, mat: PaletteMat) -> Option<Handle<StandardMaterial>> {
        self.materials.get(mat.index()).cloned()
    }

    pub fn look(&self, look: PieceLook) -> Option<(Handle<Mesh>, Handle<StandardMaterial>)> {
        Some((self.mesh_for(look.kind)?, self.material_for(look.mat)?))
    }
}

// ---------------------------------------------------------------------------
// Pure layout
// ---------------------------------------------------------------------------

/// One piece of a house blueprint (house-local space, y up, origin at the
/// centre of the footprint on the ground, front door facing +z).
#[derive(Debug, Clone, PartialEq)]
pub struct PieceSpec {
    pub kind: PieceKind,
    pub group: PieceGroup,
    /// Course (row) for wall bricks, slope row for roof tiles, else 0.
    pub row: u8,
    pub mat: PaletteMat,
    pub center: Vec3,
    pub rotation: Quat,
    pub half_extents: Vec3,
    pub supports: Vec<u16>,
    pub grounded: bool,
    pub hp: f32,
    pub mass: f32,
}

impl PieceSpec {
    /// Visual scale for the shared unit mesh of this kind.
    pub fn visual_scale(&self) -> Vec3 {
        2.0 * self.half_extents / self.kind.mesh_kind().unit_size()
    }

    /// Half size of the axis-aligned box around this (rotated) piece.
    pub fn aabb_half(&self) -> Vec3 {
        let m = Mat3::from_quat(self.rotation);
        let he = self.half_extents;
        Vec3::new(
            m.x_axis.x.abs() * he.x + m.y_axis.x.abs() * he.y + m.z_axis.x.abs() * he.z,
            m.x_axis.y.abs() * he.x + m.y_axis.y.abs() * he.y + m.z_axis.y.abs() * he.z,
            m.x_axis.z.abs() * he.x + m.y_axis.z.abs() * he.y + m.z_axis.z.abs() * he.z,
        )
    }
}

/// A full house blueprint.
#[derive(Debug, Clone, PartialEq)]
pub struct HouseLayout {
    pub pieces: Vec<PieceSpec>,
    pub width: f32,
    pub depth: f32,
    pub wall_height: f32,
    pub ridge_height: f32,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
}

fn overlap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    a1.min(b1) - a0.max(b0)
}

fn box_mass(he: Vec3, density: f32) -> f32 {
    (8.0 * he.x * he.y * he.z * density).max(0.05)
}

struct Builder {
    pieces: Vec<PieceSpec>,
}

impl Builder {
    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        kind: PieceKind,
        group: PieceGroup,
        row: u8,
        mat: PaletteMat,
        center: Vec3,
        rotation: Quat,
        half_extents: Vec3,
        supports: Vec<u16>,
        grounded: bool,
        hp: f32,
    ) -> u16 {
        let density = match kind {
            PieceKind::Gumdrop => 900.0,
            PieceKind::CandyCane => 1200.0,
            PieceKind::WindowPane => 1400.0,
            PieceKind::Trim => 700.0,
            _ => DENSITY,
        };
        let idx = self.pieces.len() as u16;
        self.pieces.push(PieceSpec {
            kind,
            group,
            row,
            mat,
            center,
            rotation,
            half_extents,
            supports,
            grounded,
            hp,
            mass: box_mass(half_extents, density),
        });
        idx
    }
}

/// Small hand-made wobble for bricks: shrink only (never overlap), tilt a
/// hair about the wall's normal (z for long walls, x for side walls).
fn wobble(rng: &mut SweetRng, he: Vec3, side_wall: bool) -> (Vec3, Quat) {
    let shrink_a = 1.0 - rng.f32() * 0.025;
    let shrink_y = 1.0 - rng.f32() * 0.02;
    let tilt = rng.signed() * 0.012;
    let yaw = rng.signed() * 0.008;
    if side_wall {
        (
            Vec3::new(he.x, he.y * shrink_y, he.z * shrink_a),
            Quat::from_rotation_x(tilt) * Quat::from_rotation_y(yaw),
        )
    } else {
        (
            Vec3::new(he.x * shrink_a, he.y * shrink_y, he.z),
            Quat::from_rotation_z(tilt) * Quat::from_rotation_y(yaw),
        )
    }
}

fn ginger(rng: &mut SweetRng) -> PaletteMat {
    [
        PaletteMat::Ginger0,
        PaletteMat::Ginger1,
        PaletteMat::Ginger2,
    ][rng.below(3) as usize]
}

/// Build the blueprint for house `seed`. Deterministic: same seed, same house.
pub fn house_layout(seed: u64) -> HouseLayout {
    let mut rng = SweetRng::new(seed);
    let w = rng.range(4.2, 5.4);
    let d = rng.range(3.6, 4.6);
    let h = rng.range(2.5, 3.2);
    let pitch = rng.range(0.56, 0.72);
    let t = 0.28;
    let rows = 3usize;
    let row_h = h / rows as f32;
    let mut b = Builder {
        pieces: Vec::with_capacity(72),
    };

    // --- Front and back walls: running bond, 3 bricks / 4 with half bricks.
    // rows_by_wall[i][row] = list of (index, x0, x1)
    let mut long_walls: Vec<Vec<Vec<(u16, f32, f32)>>> = Vec::new();
    for (group, zc) in [
        (PieceGroup::FrontWall, d / 2.0 - t / 2.0),
        (PieceGroup::BackWall, -(d / 2.0 - t / 2.0)),
    ] {
        let mut wall_rows: Vec<Vec<(u16, f32, f32)>> = Vec::new();
        for r in 0..rows {
            let yc = (r as f32 + 0.5) * row_h;
            let segs: Vec<(f32, f32)> = if r % 2 == 0 {
                vec![
                    (-w / 2.0, -w / 6.0),
                    (-w / 6.0, w / 6.0),
                    (w / 6.0, w / 2.0),
                ]
            } else {
                vec![
                    (-w / 2.0, -w / 3.0),
                    (-w / 3.0, 0.0),
                    (0.0, w / 3.0),
                    (w / 3.0, w / 2.0),
                ]
            };
            let mut this_row = Vec::new();
            for (x0, x1) in segs {
                let supports: Vec<u16> = if r == 0 {
                    Vec::new()
                } else {
                    wall_rows[r - 1]
                        .iter()
                        .filter(|(_, a, bb)| overlap(x0, x1, *a, *bb) > 0.02)
                        .map(|(i, _, _)| *i)
                        .collect()
                };
                let (he, rot) = wobble(
                    &mut rng,
                    Vec3::new((x1 - x0) / 2.0 - GAP, row_h / 2.0 - GAP, t / 2.0),
                    false,
                );
                let mat = ginger(&mut rng);
                let idx = b.add(
                    PieceKind::WallBrick,
                    group,
                    r as u8,
                    mat,
                    Vec3::new((x0 + x1) / 2.0, yc, zc),
                    rot,
                    he,
                    supports,
                    r == 0,
                    1.0,
                );
                this_row.push((idx, x0, x1));
            }
            wall_rows.push(this_row);
        }
        long_walls.push(wall_rows);
    }

    // --- Side walls: two columns between the long walls.
    let zs = d / 2.0 - t;
    let mut side_tops: Vec<Vec<u16>> = Vec::new();
    for (group, xc) in [
        (PieceGroup::LeftWall, -(w / 2.0 - t / 2.0)),
        (PieceGroup::RightWall, w / 2.0 - t / 2.0),
    ] {
        let mut prev: Vec<u16> = Vec::new();
        for r in 0..rows {
            let yc = (r as f32 + 0.5) * row_h;
            let mut this_row = Vec::new();
            for (c, (z0, z1)) in [(-zs, 0.0), (0.0, zs)].into_iter().enumerate() {
                let (he, rot) = wobble(
                    &mut rng,
                    Vec3::new(t / 2.0, row_h / 2.0 - GAP, (z1 - z0) / 2.0 - GAP),
                    true,
                );
                let supports = if r == 0 { Vec::new() } else { vec![prev[c]] };
                let mat = ginger(&mut rng);
                let idx = b.add(
                    PieceKind::WallBrick,
                    group,
                    r as u8,
                    mat,
                    Vec3::new(xc, yc, (z0 + z1) / 2.0),
                    rot,
                    he,
                    supports,
                    r == 0,
                    1.0,
                );
                this_row.push(idx);
            }
            prev = this_row;
        }
        side_tops.push(prev);
    }

    // --- Roof geometry.
    let rise = (d / 2.0) * pitch.tan();
    let ridge_y = h + rise;
    let overhang = 0.35;
    let overhang_x = 0.3;
    let slab_len = (d / 2.0 + overhang) / pitch.cos();
    let tile_t = 0.16;
    let roof_w = w + 2.0 * overhang_x;
    let cols = 3usize;
    let tile_w = roof_w / cols as f32;

    // --- Stepped gables on the side walls (fill the triangle under the roof).
    let mut gables: Vec<[u16; 2]> = Vec::new();
    for (s, xc) in [(0usize, -(w / 2.0 - t / 2.0)), (1usize, w / 2.0 - t / 2.0)] {
        let group = if s == 0 {
            PieceGroup::LeftWall
        } else {
            PieceGroup::RightWall
        };
        let lower_he = Vec3::new(t / 2.0 - 0.01, 0.24 * rise - GAP, 0.5 * zs);
        let lower = b.add(
            PieceKind::GableBlock,
            group,
            rows as u8,
            PaletteMat::GingerDark,
            Vec3::new(xc, h + 0.24 * rise, 0.0),
            Quat::IDENTITY,
            lower_he,
            side_tops[s].clone(),
            false,
            1.0,
        );
        let upper_he = Vec3::new(t / 2.0 - 0.01, 0.15 * rise - GAP, 0.22 * zs);
        let upper = b.add(
            PieceKind::GableBlock,
            group,
            rows as u8 + 1,
            ginger(&mut rng),
            Vec3::new(xc, h + 0.48 * rise + 0.15 * rise, 0.0),
            Quat::IDENTITY,
            upper_he,
            vec![lower],
            false,
            1.0,
        );
        gables.push([lower, upper]);
    }

    // --- Roof slabs: 3 tiles across, 2 down the slope (row 0 = eave).
    let ridge = Vec3::new(0.0, ridge_y, 0.0);
    let slabs = [
        Quat::from_rotation_x(pitch),
        Quat::from_rotation_y(PI) * Quat::from_rotation_x(pitch),
    ];
    let mut tiles: Vec<[[u16; 3]; 2]> = Vec::new(); // [slab][row][col]
    let mut tile_centers: Vec<[[Vec3; 3]; 2]> = Vec::new();
    let roof_mats = [PaletteMat::Ginger1, PaletteMat::GingerDark];
    for (si, q) in slabs.iter().enumerate() {
        let down = *q * Vec3::Z;
        let nrm = *q * Vec3::Y;
        let wall_top = &long_walls[si][rows - 1];
        let mut idx = [[0u16; 3]; 2];
        let mut centers = [[Vec3::ZERO; 3]; 2];
        for r in 0..2usize {
            let s = slab_len * (0.75 - 0.5 * r as f32);
            let base = ridge + down * s + nrm * (tile_t / 2.0);
            for c in 0..cols {
                let x0 = -roof_w / 2.0 + c as f32 * tile_w;
                let x1 = x0 + tile_w;
                let mut supports: Vec<u16> = Vec::new();
                if r == 0 {
                    supports.extend(
                        wall_top
                            .iter()
                            .filter(|(_, a, bb)| overlap(x0, x1, *a, *bb) > 0.02)
                            .map(|(i, _, _)| *i),
                    );
                    if c == 0 {
                        supports.extend_from_slice(&gables[0]);
                    }
                    if c == cols - 1 {
                        supports.extend_from_slice(&gables[1]);
                    }
                } else {
                    supports.push(idx[0][c]);
                    if c == 0 {
                        supports.push(gables[0][1]);
                    }
                    if c == cols - 1 {
                        supports.push(gables[1][1]);
                    }
                }
                let center = base + Vec3::X * ((x0 + x1) / 2.0);
                let he = Vec3::new(
                    tile_w / 2.0 - GAP * (1.0 + rng.f32()),
                    tile_t / 2.0,
                    slab_len / 4.0 - GAP,
                );
                let tilt = Quat::from_axis_angle(down, rng.signed() * 0.01);
                let mat = roof_mats[(r + c + si) % 2];
                idx[r][c] = b.add(
                    PieceKind::RoofTile,
                    PieceGroup::Roof,
                    r as u8,
                    mat,
                    center,
                    tilt * *q,
                    he,
                    supports,
                    false,
                    0.8,
                );
                centers[r][c] = center;
            }
        }
        tiles.push(idx);
        tile_centers.push(centers);
    }

    // --- Piped icing: eaves and ridge (capsules lying along x).
    let along_x = Quat::from_rotation_z(FRAC_PI_2);
    for (si, q) in slabs.iter().enumerate() {
        let down = *q * Vec3::Z;
        let nrm = *q * Vec3::Y;
        let pos = ridge + down * (slab_len - 0.04) + nrm * (tile_t + 0.02);
        b.add(
            PieceKind::Trim,
            PieceGroup::Roof,
            0,
            PaletteMat::Icing,
            pos,
            along_x,
            Vec3::new(0.075, roof_w / 2.0 + 0.02, 0.075),
            tiles[si][0].to_vec(),
            false,
            0.5,
        );
    }
    let ridge_trim_y = ridge_y + tile_t * pitch.cos() + 0.04;
    let mut ridge_supports = tiles[0][1].to_vec();
    ridge_supports.extend_from_slice(&tiles[1][1]);
    let ridge_trim = b.add(
        PieceKind::Trim,
        PieceGroup::Roof,
        1,
        PaletteMat::Icing,
        Vec3::new(0.0, ridge_trim_y, 0.0),
        along_x,
        Vec3::new(0.1, roof_w / 2.0 + 0.04, 0.1),
        ridge_supports,
        false,
        0.5,
    );

    // --- Gumdrops along the ridge, every color.
    let gum_colors = [
        PaletteMat::GumdropRed,
        PaletteMat::GumdropGreen,
        PaletteMat::GumdropYellow,
        PaletteMat::GumdropBlue,
        PaletteMat::GumdropPurple,
    ];
    let n_gum = 3 + rng.below(3) as usize;
    let gum_start = rng.below(5) as usize;
    let span = roof_w * 0.78;
    for i in 0..n_gum {
        let x = -span / 2.0 + span * i as f32 / (n_gum - 1) as f32;
        let he = Vec3::new(0.17, 0.13, 0.17) * rng.range(0.92, 1.08);
        b.add(
            PieceKind::Gumdrop,
            PieceGroup::Decor,
            0,
            gum_colors[(gum_start + i) % gum_colors.len()],
            Vec3::new(x, ridge_trim_y + 0.1 + he.y * 0.8, 0.0),
            Quat::from_rotation_y(rng.signed()),
            he,
            vec![ridge_trim],
            false,
            0.5,
        );
    }

    // --- Chimney on the back slab's ridge row.
    if rng.f32() < 0.85 {
        let c = if rng.f32() < 0.5 { 0 } else { cols - 1 };
        let tc = tile_centers[1][1][c];
        b.add(
            PieceKind::Chimney,
            PieceGroup::Roof,
            2,
            PaletteMat::GingerDark,
            tc + Vec3::Y * 0.5,
            Quat::from_rotation_y(rng.signed() * 0.05),
            Vec3::new(0.26, 0.55, 0.26),
            vec![tiles[1][1][c]],
            false,
            1.0,
        );
    }

    // --- Front windows (icing frame + glowing pane) on the middle course.
    let front_mid = &long_walls[0][1];
    let wy = 1.5 * row_h;
    let wx = w / 4.0 + 0.1;
    for sx in [-1.0f32, 1.0] {
        let x = sx * wx;
        let fhe = Vec3::new(0.34, (0.38f32).min(row_h / 2.0 - 0.04), 0.03);
        let supports: Vec<u16> = front_mid
            .iter()
            .filter(|(_, a, bb)| overlap(x - fhe.x, x + fhe.x, *a, *bb) > 0.02)
            .map(|(i, _, _)| *i)
            .collect();
        let frame = b.add(
            PieceKind::WindowFrame,
            PieceGroup::Decor,
            1,
            PaletteMat::Icing,
            Vec3::new(x, wy, d / 2.0 + 0.03),
            Quat::IDENTITY,
            fhe,
            supports,
            false,
            0.5,
        );
        b.add(
            PieceKind::WindowPane,
            PieceGroup::Decor,
            1,
            PaletteMat::WindowGlow,
            Vec3::new(x, wy, d / 2.0 + 0.075),
            Quat::IDENTITY,
            Vec3::new(fhe.x - 0.08, fhe.y - 0.08, 0.02),
            vec![frame],
            false,
            0.4,
        );
    }

    // --- Chocolate door.
    let door_h = (row_h * 1.35).min(1.3);
    b.add(
        PieceKind::Door,
        PieceGroup::Decor,
        0,
        PaletteMat::Chocolate,
        Vec3::new(0.0, door_h / 2.0, d / 2.0 + 0.045),
        Quat::IDENTITY,
        Vec3::new(0.36, door_h / 2.0, 0.05),
        Vec::new(),
        true,
        1.2,
    );

    // --- Peppermint posts by the door (two striped segments each).
    let first_red = rng.f32() < 0.5;
    for sx in [-1.0f32, 1.0] {
        let x = sx * (0.62 + rng.range(0.0, 0.08));
        let z = d / 2.0 + 0.45;
        let he = Vec3::new(0.065, 0.32, 0.065);
        let (m0, m1) = if first_red {
            (PaletteMat::PeppermintRed, PaletteMat::PeppermintWhite)
        } else {
            (PaletteMat::PeppermintWhite, PaletteMat::PeppermintRed)
        };
        let s0 = b.add(
            PieceKind::CandyCane,
            PieceGroup::Decor,
            0,
            m0,
            Vec3::new(x, he.y, z),
            Quat::IDENTITY,
            he,
            Vec::new(),
            true,
            0.6,
        );
        b.add(
            PieceKind::CandyCane,
            PieceGroup::Decor,
            1,
            m1,
            Vec3::new(x, 3.0 * he.y + 0.004, z),
            Quat::IDENTITY,
            he,
            vec![s0],
            false,
            0.6,
        );
    }

    let mut bounds_min = Vec3::splat(f32::MAX);
    let mut bounds_max = Vec3::splat(f32::MIN);
    for p in &b.pieces {
        let a = p.aabb_half();
        bounds_min = bounds_min.min(p.center - a);
        bounds_max = bounds_max.max(p.center + a);
    }
    if b.pieces.is_empty() {
        bounds_min = Vec3::ZERO;
        bounds_max = Vec3::ZERO;
    }

    HouseLayout {
        pieces: b.pieces,
        width: w,
        depth: d,
        wall_height: h,
        ridge_height: ridge_y,
        bounds_min,
        bounds_max,
    }
}

// ---------------------------------------------------------------------------
// Pure rules
// ---------------------------------------------------------------------------

/// Which pieces stand: grounded alive pieces, plus alive pieces resting on a
/// standing piece (breadth-first from the ground). Indices out of range are
/// ignored.
pub fn compute_supported(grounded: &[bool], supports: &[Vec<u16>], alive: &[bool]) -> Vec<bool> {
    let n = grounded.len().min(supports.len()).min(alive.len());
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, sup) in supports.iter().enumerate().take(n) {
        for &s in sup {
            let s = s as usize;
            if s < n && s != i {
                dependents[s].push(i);
            }
        }
    }
    let mut standing = vec![false; n];
    let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    for i in 0..n {
        if alive[i] && grounded[i] {
            standing[i] = true;
            queue.push_back(i);
        }
    }
    while let Some(p) = queue.pop_front() {
        for &dep in &dependents[p] {
            if alive[dep] && !standing[dep] {
                standing[dep] = true;
                queue.push_back(dep);
            }
        }
    }
    standing
}

/// Damage a blast deals at `dist` from its centre: quadratic falloff to zero
/// at `radius`, scaled up a little with `force`.
pub fn blast_damage(dist: f32, radius: f32, force: f32) -> f32 {
    if radius.is_nan() || radius <= 0.0 || !dist.is_finite() || dist >= radius {
        return 0.0;
    }
    let x = (dist.max(0.0) / radius).clamp(0.0, 1.0);
    let force = if force.is_finite() {
        force.clamp(0.0, 200.0)
    } else {
        0.0
    };
    (1.0 - x * x) * (1.2 + force * 0.04)
}

/// Launch velocity and spin for a piece broken by a blast.
pub fn blast_launch(
    piece_center: Vec3,
    blast: Vec3,
    radius: f32,
    force: f32,
    rng: &mut SweetRng,
) -> (Vec3, Vec3) {
    let force = if force.is_finite() {
        force.clamp(0.0, 60.0)
    } else {
        0.0
    };
    let offset = piece_center - blast;
    let dist = offset.length();
    let dir = offset.try_normalize().unwrap_or(Vec3::Y);
    let x = if radius > 0.0 {
        (dist / radius).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let speed = force * (1.0 - x).max(0.25);
    let jitter = rng.unit_vec() * speed * 0.15;
    let v = dir * speed + Vec3::Y * (speed * 0.35 + 1.0) + jitter;
    let w = rng.unit_vec() * (1.5 + speed * 0.4).min(18.0);
    (v, w)
}

/// Delay before an unsupported piece falls: 0.05 s at the ground up to
/// 0.25 s at the top, with a little seeded jitter, so collapses cascade.
pub fn fall_delay(height_frac: f32, rng: &mut SweetRng) -> f32 {
    let h = if height_frac.is_finite() {
        height_frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (0.05 + 0.17 * h + 0.03 * rng.f32()).clamp(0.05, 0.25)
}

/// World-space AABB of a house from its root transform and [`HouseBounds`].
pub fn house_world_aabb(transform: &Transform, bounds: &HouseBounds) -> (Vec3, Vec3) {
    let c = (bounds.min + bounds.max) * 0.5;
    let he = (bounds.max - bounds.min) * 0.5 * transform.scale.abs();
    let m = Mat3::from_quat(transform.rotation);
    let ext = Vec3::new(
        m.x_axis.x.abs() * he.x + m.y_axis.x.abs() * he.y + m.z_axis.x.abs() * he.z,
        m.x_axis.y.abs() * he.x + m.y_axis.y.abs() * he.y + m.z_axis.y.abs() * he.z,
        m.x_axis.z.abs() * he.x + m.y_axis.z.abs() * he.y + m.z_axis.z.abs() * he.z,
    );
    let wc = transform.transform_point(c);
    (wc - ext, wc + ext)
}

/// World AABBs of every house that has not collapsed. Uses root
/// `Transform`s (houses are root entities).
pub fn house_aabbs<'a>(
    houses: impl IntoIterator<Item = (&'a Transform, &'a HouseBounds, &'a GingerbreadHouse)>,
) -> Vec<(Vec3, Vec3)> {
    houses
        .into_iter()
        .filter(|(_, _, h)| !h.collapsed)
        .map(|(t, b, _)| house_world_aabb(t, b))
        .collect()
}

// ---------------------------------------------------------------------------
// Spawning
// ---------------------------------------------------------------------------

/// Spawn one gingerbread house at `transform`, varied by `seed`.
/// Works headless: if `assets` holds no handles, pieces get no mesh (they get
/// one later automatically once [`HouseAssets`] is filled).
pub fn spawn_house(
    commands: &mut Commands,
    assets: &HouseAssets,
    transform: Transform,
    seed: u64,
) -> Entity {
    let layout = house_layout(seed);
    let n = layout.pieces.len() as u32;
    let root = commands
        .spawn((
            transform,
            Visibility::default(),
            world_3d_art::Landscape,
            GingerbreadHouse {
                pieces_total: n,
                pieces_standing: n,
                collapsed: false,
            },
            HouseBounds {
                min: layout.bounds_min,
                max: layout.bounds_max,
            },
            Name::new("Gingerbread house"),
        ))
        .id();

    let mut entities = Vec::with_capacity(layout.pieces.len());
    for (i, p) in layout.pieces.iter().enumerate() {
        let local = Transform {
            translation: p.center,
            rotation: p.rotation,
            scale: p.visual_scale(),
        };
        let look = PieceLook {
            kind: p.kind,
            mat: p.mat,
        };
        let mut ec = commands.spawn((
            local,
            Visibility::default(),
            ChildOf(root),
            Piece {
                house: root,
                local_index: i as u16,
                supports: p.supports.clone(),
                grounded: p.grounded,
                hp: p.hp,
                mass: p.mass,
                half_extents: p.half_extents,
            },
            look,
        ));
        if let Some((mesh, mat)) = assets.look(look) {
            ec.insert((Mesh3d(mesh), MeshMaterial3d(mat)));
        }
        entities.push(ec.id());
    }

    commands.entity(root).insert(HouseState {
        seed,
        status: vec![PieceStatus::Standing; entities.len()],
        entities,
        supports: layout.pieces.iter().map(|p| p.supports.clone()).collect(),
        grounded: layout.pieces.iter().map(|p| p.grounded).collect(),
        kinds: layout.pieces.iter().map(|p| p.kind).collect(),
        local_centers: layout.pieces.iter().map(|p| p.center).collect(),
        height: layout.bounds_max.y.max(0.1),
        rng: SweetRng::new(seed ^ 0xC0FF_EE00_5EED),
        dirty: false,
    });
    root
}

// ---------------------------------------------------------------------------
// Systems
// ---------------------------------------------------------------------------

fn house_world(
    tf: &Transform,
    global: Option<&GlobalTransform>,
    parent: Option<&ChildOf>,
) -> Transform {
    match (parent, global) {
        (Some(_), Some(g)) => g.compute_transform(),
        _ => *tf,
    }
}

/// Turn a piece into free debris in world space.
fn detach_as_debris(
    commands: &mut Commands,
    entity: Entity,
    house_world: &Transform,
    local: &Transform,
    piece: &Piece,
    velocity: Vec3,
    angular_velocity: Vec3,
) {
    let world = house_world.mul_transform(*local);
    let he = piece.half_extents * house_world.scale.abs();
    if let Ok(mut ec) = commands.get_entity(entity) {
        ec.try_remove::<(ChildOf, Piece, PendingFall)>();
        ec.try_insert((
            world,
            Debris::new(velocity, angular_velocity, he, piece.mass, world.scale),
        ));
    }
}

fn build_house_assets(
    mut assets: ResMut<HouseAssets>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    if assets.is_ready() {
        return;
    }
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let gumdrop = meshes.add(Sphere::new(0.5).mesh().uv(20, 12));
    let cane = meshes.add(Cylinder::new(0.5, 1.0));
    // Piped icing: a smooth unit cylinder (stretched along its length only).
    let trim = meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(16));
    assets.meshes = Some(HouseMeshes {
        wall_panel: cube.clone(),
        roof_panel: cube.clone(),
        gumdrop,
        cane_post: cane,
        trim,
        window_frame: cube.clone(),
        chimney: cube.clone(),
        door: cube,
    });
    assets.materials = PaletteMat::ALL
        .iter()
        .map(|m| materials.add(m.material()))
        .collect();
}

fn attach_missing_meshes(
    mut commands: Commands,
    assets: Res<HouseAssets>,
    q: Query<(Entity, &PieceLook), Without<Mesh3d>>,
) {
    if !assets.is_ready() {
        return;
    }
    for (e, look) in &q {
        if let Some((mesh, mat)) = assets.look(*look) {
            commands
                .entity(e)
                .try_insert((Mesh3d(mesh), MeshMaterial3d(mat)));
        }
    }
}

type HouseQueryData<'a> = (
    Entity,
    &'a Transform,
    Option<&'a GlobalTransform>,
    Option<&'a ChildOf>,
    &'a HouseBounds,
    &'a mut HouseState,
    &'a mut GingerbreadHouse,
);

#[allow(clippy::too_many_arguments)]
fn apply_damage(
    mut commands: Commands,
    mut blasts: MessageReader<DestroyAt>,
    mut collapses: MessageReader<CollapseHouse>,
    mut houses: Query<HouseQueryData, Without<Piece>>,
    mut pieces: Query<(&mut Piece, &Transform), Without<GingerbreadHouse>>,
    mut bursts: MessageWriter<DebrisBurst>,
) {
    // Guaranteed collapses: kick out the ground floor.
    for CollapseHouse(target) in collapses.read() {
        let Ok((_, tf, gt, parent, _, mut state, mut house)) = houses.get_mut(*target) else {
            continue;
        };
        let hw = house_world(tf, gt, parent);
        let state = &mut *state;
        for i in 0..state.entities.len() {
            if state.status[i] != PieceStatus::Standing || !state.grounded[i] {
                continue;
            }
            let e = state.entities[i];
            let Ok((piece, local)) = pieces.get(e) else {
                continue;
            };
            let c = state.local_centers[i];
            let out = Vec3::new(c.x, 0.0, c.z).try_normalize().unwrap_or(Vec3::X);
            let out = hw.rotation * out;
            let v = out * state.rng.range(1.6, 3.2) + Vec3::Y * state.rng.range(0.4, 1.4);
            let w = state.rng.unit_vec() * state.rng.range(1.0, 3.0);
            detach_as_debris(&mut commands, e, &hw, local, piece, v, w);
            state.status[i] = PieceStatus::Broken;
            house.pieces_standing = house.pieces_standing.saturating_sub(1);
            bursts.write(DebrisBurst {
                position: hw.transform_point(c),
                direction: out,
                strength: 0.7,
                kind: BurstKind::Collapse,
            });
        }
        state.dirty = true;
    }

    // Weapon blasts.
    for blast in blasts.read() {
        if blast.radius.is_nan() || blast.radius <= 0.0 || !blast.position.is_finite() {
            continue;
        }
        for (_, tf, gt, parent, bounds, mut state, mut house) in &mut houses {
            let hw = house_world(tf, gt, parent);
            let (bmin, bmax) = house_world_aabb(&hw, bounds);
            let closest = blast.position.clamp(bmin, bmax);
            if closest.distance(blast.position) > blast.radius {
                continue;
            }
            let state = &mut *state;
            let mut broke_any = false;
            for i in 0..state.entities.len() {
                if state.status[i] == PieceStatus::Broken {
                    continue;
                }
                let e = state.entities[i];
                let Ok((mut piece, local)) = pieces.get_mut(e) else {
                    continue;
                };
                let world = hw.mul_transform(*local);
                let he = piece.half_extents * hw.scale.abs();
                let rel = world.rotation.inverse() * (blast.position - world.translation);
                let dist = (rel - rel.clamp(-he, he)).length();
                let dmg = blast_damage(dist, blast.radius, blast.force);
                if dmg <= 0.0 {
                    continue;
                }
                piece.hp -= dmg;
                if piece.hp > 0.0 {
                    continue;
                }
                let (v, w) = blast_launch(
                    world.translation,
                    blast.position,
                    blast.radius,
                    blast.force,
                    &mut state.rng,
                );
                detach_as_debris(&mut commands, e, &hw, local, &piece, v, w);
                if state.status[i] == PieceStatus::Standing {
                    house.pieces_standing = house.pieces_standing.saturating_sub(1);
                }
                state.status[i] = PieceStatus::Broken;
                broke_any = true;
                let strength = (v.length() / 15.0).clamp(0.3, 1.5);
                bursts.write(DebrisBurst {
                    position: world.translation,
                    direction: v.try_normalize().unwrap_or(Vec3::Y),
                    strength,
                    kind: BurstKind::Break,
                });
            }
            if broke_any {
                state.dirty = true;
            }
        }
    }
}

fn update_supports(
    mut commands: Commands,
    mut houses: Query<(&mut HouseState, &mut GingerbreadHouse)>,
) {
    for (mut state, mut house) in &mut houses {
        if !state.dirty {
            continue;
        }
        let state = &mut *state;
        state.dirty = false;
        let alive: Vec<bool> = state
            .status
            .iter()
            .map(|s| *s == PieceStatus::Standing)
            .collect();
        let supported = compute_supported(&state.grounded, &state.supports, &alive);
        let height = state.height.max(0.1);
        for i in 0..alive.len() {
            if !alive[i] || supported[i] {
                continue;
            }
            state.status[i] = PieceStatus::Falling;
            house.pieces_standing = house.pieces_standing.saturating_sub(1);
            let c = state.local_centers[i];
            let delay = fall_delay(c.y / height, &mut state.rng);
            let mut out = Vec3::new(c.x, 0.0, c.z).try_normalize().unwrap_or(Vec3::Z);
            if state.kinds[i] == PieceKind::RoofTile {
                // Roofs cave in and down rather than splay outward.
                out = -out * 0.4;
            }
            let velocity = out * state.rng.range(0.3, 1.2) + Vec3::Y * state.rng.range(-0.2, 0.3);
            let angular_velocity = state.rng.unit_vec() * state.rng.range(0.4, 2.2);
            if let Ok(mut ec) = commands.get_entity(state.entities[i]) {
                ec.try_insert(PendingFall {
                    delay,
                    velocity,
                    angular_velocity,
                });
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn tick_pending_falls(
    time: Res<Time>,
    mut commands: Commands,
    mut falling: Query<(Entity, &Piece, &Transform, &mut PendingFall)>,
    mut houses: Query<
        (
            &Transform,
            Option<&GlobalTransform>,
            Option<&ChildOf>,
            &mut HouseState,
        ),
        Without<Piece>,
    >,
) {
    let dt = time.delta_secs().clamp(0.0, MAX_DT);
    for (e, piece, local, mut pf) in &mut falling {
        pf.delay -= dt;
        if pf.delay > 0.0 {
            continue;
        }
        let Ok((tf, gt, parent, mut state)) = houses.get_mut(piece.house) else {
            // House is gone (despawned with its children); nothing to do.
            continue;
        };
        let hw = house_world(tf, gt, parent);
        // The fall impulse was computed in house space; rotate it into the world.
        let v = hw.rotation * pf.velocity;
        let w = hw.rotation * pf.angular_velocity;
        detach_as_debris(&mut commands, e, &hw, local, piece, v, w);
        if let Some(s) = state.status.get_mut(piece.local_index as usize) {
            *s = PieceStatus::Broken;
        }
    }
}

fn check_collapse(
    mut houses: Query<(
        &Transform,
        Option<&GlobalTransform>,
        Option<&ChildOf>,
        &mut GingerbreadHouse,
    )>,
    mut destroyed: MessageWriter<GingerbreadDestroyedEvent>,
    mut cues: MessageWriter<NarrativeCue>,
) {
    for (tf, gt, parent, mut house) in &mut houses {
        if house.collapsed || house.pieces_total == 0 || house.integrity() >= COLLAPSE_INTEGRITY {
            continue;
        }
        house.collapsed = true;
        let position = house_world(tf, gt, parent).translation;
        destroyed.write(GingerbreadDestroyedEvent { position });
        cues.write(NarrativeCue::GingerbreadCollapsed);
    }
}

pub struct DestructionPlugin;

impl Plugin for DestructionPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(shared_core::SharedCorePlugin)
            .init_resource::<HouseAssets>()
            .add_message::<CollapseHouse>()
            .add_message::<DebrisBurst>()
            .configure_sets(
                Update,
                (DestructionSystems::Break, DestructionSystems::Simulate)
                    .chain()
                    .in_set(crate::PhysicsSet::Destruction),
            )
            .add_systems(Startup, build_house_assets.in_set(HouseAssetsSet))
            .add_systems(
                Update,
                (
                    apply_damage,
                    update_supports,
                    tick_pending_falls,
                    check_collapse,
                    attach_missing_meshes,
                )
                    .chain()
                    .in_set(DestructionSystems::Break),
            );
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debris::{box_corners, DebrisPlugin, MAX_DEBRIS};
    use crate::GroundHeight;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    // ---- pure ----

    #[test]
    fn rng_is_deterministic_and_in_range() {
        let mut a = SweetRng::new(7);
        let mut b = SweetRng::new(7);
        for _ in 0..1000 {
            let x = a.f32();
            assert_eq!(x, b.f32());
            assert!((0.0..1.0).contains(&x));
            let v = a.unit_vec();
            b.unit_vec();
            assert!((v.length() - 1.0).abs() < 1e-3);
            assert!(a.below(5) < 5);
            b.below(5);
        }
        assert_ne!(SweetRng::new(1).next_u64(), SweetRng::new(2).next_u64());
        assert_eq!(SweetRng::new(3).below(0), 0);
    }

    #[test]
    fn layout_is_deterministic() {
        for seed in [0u64, 1, 42, shared_core::config::DEMO_SEED] {
            assert_eq!(house_layout(seed), house_layout(seed));
        }
        let a = house_layout(1);
        let b = house_layout(2);
        assert!((a.width - b.width).abs() > 1e-4 || (a.depth - b.depth).abs() > 1e-4);
    }

    #[test]
    fn layout_counts_and_graph_are_sane() {
        for seed in 0..300u64 {
            let l = house_layout(seed);
            let n = l.pieces.len();
            assert!((30..=72).contains(&n), "seed {seed}: {n} pieces");
            for (i, p) in l.pieces.iter().enumerate() {
                assert!(
                    p.grounded || !p.supports.is_empty(),
                    "seed {seed}: piece {i} floats"
                );
                for s in &p.supports {
                    assert!((*s as usize) < n && *s as usize != i);
                }
                assert!(p.half_extents.min_element() > 0.0);
                assert!(p.mass > 0.0 && p.hp > 0.0);
                assert!(p.center.is_finite());
                // Nothing pokes below the ground.
                assert!(
                    p.center.y - p.aabb_half().y > -0.05,
                    "seed {seed}: piece {i} below ground"
                );
            }
            assert!(l.bounds_min.y > -0.05 && l.bounds_max.y > l.wall_height);
            assert!(l.ridge_height > l.wall_height);
        }
    }

    #[test]
    fn every_piece_initially_supported() {
        for seed in 0..300u64 {
            let l = house_layout(seed);
            let g: Vec<bool> = l.pieces.iter().map(|p| p.grounded).collect();
            let s: Vec<Vec<u16>> = l.pieces.iter().map(|p| p.supports.clone()).collect();
            let alive = vec![true; g.len()];
            assert!(
                compute_supported(&g, &s, &alive).iter().all(|x| *x),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn layout_has_all_the_parts() {
        let l = house_layout(shared_core::config::DEMO_SEED);
        let count = |k: PieceKind| l.pieces.iter().filter(|p| p.kind == k).count();
        assert!(count(PieceKind::WallBrick) >= 24);
        assert_eq!(count(PieceKind::RoofTile), 12);
        assert!(count(PieceKind::Gumdrop) >= 3);
        assert_eq!(count(PieceKind::Door), 1);
        assert_eq!(count(PieceKind::WindowPane), 2);
        assert_eq!(count(PieceKind::CandyCane), 4);
        assert!(count(PieceKind::Trim) >= 3);
        assert_eq!(count(PieceKind::GableBlock), 4);
    }

    #[test]
    fn support_bfs_tower() {
        let g = vec![true, false, false, false];
        let s = vec![vec![], vec![0], vec![1], vec![0, 2]];
        assert_eq!(compute_supported(&g, &s, &[true; 4]), vec![true; 4]);
        // Remove the ground piece: everything above loses support.
        assert_eq!(
            compute_supported(&g, &s, &[false, true, true, true]),
            vec![false; 4]
        );
        // Remove the middle: 2 falls, 3 still rests on 0.
        assert_eq!(
            compute_supported(&g, &s, &[true, false, true, true]),
            vec![true, false, false, true]
        );
        // Garbage indices are ignored, never panic.
        let s2 = vec![vec![99], vec![1]];
        assert_eq!(
            compute_supported(&[true, false], &s2, &[true, true]),
            vec![true, false]
        );
        assert!(compute_supported(&[], &[], &[]).is_empty());
    }

    fn alive_without(l: &HouseLayout, removed: impl Fn(&PieceSpec) -> bool) -> Vec<bool> {
        let g: Vec<bool> = l.pieces.iter().map(|p| p.grounded).collect();
        let s: Vec<Vec<u16>> = l.pieces.iter().map(|p| p.supports.clone()).collect();
        let alive: Vec<bool> = l.pieces.iter().map(|p| !removed(p)).collect();
        compute_supported(&g, &s, &alive)
    }

    #[test]
    fn removing_front_ground_course_drops_the_front_wall() {
        let l = house_layout(5);
        let st = alive_without(&l, |p| p.group == PieceGroup::FrontWall && p.row == 0);
        for (i, p) in l.pieces.iter().enumerate() {
            match p.group {
                PieceGroup::FrontWall => assert!(!st[i], "front brick {i} should fall"),
                PieceGroup::BackWall | PieceGroup::LeftWall | PieceGroup::RightWall => {
                    assert!(st[i], "brick {i} should stand")
                }
                _ => {}
            }
            if p.kind == PieceKind::WindowPane {
                assert!(!st[i], "front windows fall with the wall");
            }
        }
        // The back half of the roof still has the back wall.
        let back_tiles_standing = l
            .pieces
            .iter()
            .enumerate()
            .filter(|(i, p)| p.kind == PieceKind::RoofTile && p.center.z < 0.0 && st[*i])
            .count();
        assert_eq!(back_tiles_standing, 6);
    }

    #[test]
    fn roof_falls_when_walls_gone() {
        let l = house_layout(9);
        let st = alive_without(&l, |p| p.kind == PieceKind::WallBrick && p.row == 0);
        for (i, p) in l.pieces.iter().enumerate() {
            if matches!(
                p.kind,
                PieceKind::RoofTile
                    | PieceKind::Chimney
                    | PieceKind::Gumdrop
                    | PieceKind::GableBlock
            ) || p.kind == PieceKind::WallBrick
            {
                assert!(!st[i], "piece {i} ({:?}) should fall", p.kind);
            }
        }
        // Door and the bottom peppermint segments are grounded on their own.
        assert!(l
            .pieces
            .iter()
            .enumerate()
            .any(|(i, p)| p.kind == PieceKind::Door && st[i]));
    }

    #[test]
    fn blast_damage_falls_off() {
        let r = 3.0;
        let mut last = f32::MAX;
        for k in 0..=30 {
            let d = k as f32 * 0.1;
            let v = blast_damage(d, r, 10.0);
            assert!(v <= last + 1e-6);
            assert!(v >= 0.0);
            last = v;
        }
        assert!(blast_damage(0.0, r, 10.0) > 1.0, "centre breaks a brick");
        assert_eq!(blast_damage(r, r, 10.0), 0.0);
        assert_eq!(blast_damage(r + 1.0, r, 10.0), 0.0);
        assert_eq!(blast_damage(0.0, 0.0, 10.0), 0.0);
        assert_eq!(blast_damage(f32::NAN, r, 10.0), 0.0);
        assert_eq!(blast_damage(1.0, f32::NAN, 10.0), 0.0);
        assert!(blast_damage(0.0, r, f32::INFINITY).is_finite());
        assert!(blast_damage(0.0, r, 40.0) > blast_damage(0.0, r, 5.0));
    }

    #[test]
    fn blast_launch_pushes_outward_and_up() {
        let mut rng = SweetRng::new(3);
        let (v, w) = blast_launch(
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            3.0,
            20.0,
            &mut rng,
        );
        assert!(v.x > 0.0 && v.y > 0.0);
        assert!(w.length() > 0.5 && w.length() <= 18.01);
        let (v2, _) = blast_launch(Vec3::ZERO, Vec3::ZERO, 3.0, f32::NAN, &mut rng);
        assert!(v2.is_finite());
    }

    #[test]
    fn fall_delay_is_staggered_by_height() {
        let mut rng = SweetRng::new(1);
        let low: f32 = (0..50).map(|_| fall_delay(0.0, &mut rng)).sum::<f32>() / 50.0;
        let high: f32 = (0..50).map(|_| fall_delay(1.0, &mut rng)).sum::<f32>() / 50.0;
        assert!(high > low + 0.1);
        for x in [-5.0, 0.0, 0.5, 1.0, 9.0, f32::NAN] {
            let d = fall_delay(x, &mut rng);
            assert!((0.05..=0.25).contains(&d));
        }
    }

    #[test]
    fn world_aabb_moves_with_house() {
        let b = HouseBounds {
            min: Vec3::new(-2.0, 0.0, -1.0),
            max: Vec3::new(2.0, 3.0, 1.0),
        };
        let (mn, mx) = house_world_aabb(&Transform::from_xyz(10.0, 0.0, 0.0), &b);
        assert!((mn - Vec3::new(8.0, 0.0, -1.0)).length() < 1e-4);
        assert!((mx - Vec3::new(12.0, 3.0, 1.0)).length() < 1e-4);
        let rot = Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2));
        let (mn, mx) = house_world_aabb(&rot, &b);
        assert!(
            (mx.x - 1.0).abs() < 1e-3 && (mx.z - 2.0).abs() < 1e-3 && (mn.z + 2.0).abs() < 1e-3
        );
        let h = GingerbreadHouse {
            pieces_total: 10,
            pieces_standing: 10,
            collapsed: false,
        };
        let t = Transform::IDENTITY;
        assert_eq!(house_aabbs([(&t, &b, &h)]).len(), 1);
        let hc = GingerbreadHouse {
            collapsed: true,
            ..h
        };
        assert!(house_aabbs([(&t, &b, &hc)]).is_empty());
    }

    #[test]
    fn integrity_of_empty_house_is_zero_but_never_collapses() {
        assert_eq!(GingerbreadHouse::default().integrity(), 0.0);
    }

    // ---- app ----

    #[derive(Resource, Default)]
    struct Counters {
        destroyed: u32,
        cues: u32,
    }

    fn count_messages(
        mut c: ResMut<Counters>,
        mut d: MessageReader<GingerbreadDestroyedEvent>,
        mut n: MessageReader<NarrativeCue>,
    ) {
        c.destroyed += d.read().count() as u32;
        c.cues += n
            .read()
            .filter(|m| **m == NarrativeCue::GingerbreadCollapsed)
            .count() as u32;
    }

    fn test_app(ground: fn(f32, f32) -> f32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(shared_core::SharedCorePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(GroundHeight(ground))
            .add_plugins((DestructionPlugin, DebrisPlugin))
            .init_resource::<Counters>()
            .add_systems(PostUpdate, count_messages);
        app.update();
        app
    }

    fn spawn_test_house(app: &mut App, tf: Transform, seed: u64) -> Entity {
        app.world_mut()
            .run_system_once(move |mut commands: Commands, assets: Res<HouseAssets>| {
                spawn_house(&mut commands, &assets, tf, seed)
            })
            .expect("spawn house")
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    fn house(app: &App, e: Entity) -> GingerbreadHouse {
        *app.world().get::<GingerbreadHouse>(e).expect("house")
    }

    fn standing_in_state(app: &App, e: Entity) -> u32 {
        let s = app.world().get::<HouseState>(e).expect("state");
        s.status
            .iter()
            .filter(|s| **s == PieceStatus::Standing)
            .count() as u32
    }

    #[test]
    fn spawn_house_headless_builds_children() {
        let mut app = test_app(|_, _| 0.0);
        let e = spawn_test_house(&mut app, Transform::from_xyz(3.0, 0.0, 0.0), 11);
        app.update();
        let h = house(&app, e);
        let n = house_layout(11).pieces.len() as u32;
        assert_eq!(h.pieces_total, n);
        assert_eq!(h.pieces_standing, n);
        assert!(!h.collapsed);
        assert_eq!(h.integrity(), 1.0);
        assert_eq!(count::<Piece>(&mut app) as u32, n);
        assert_eq!(count::<Mesh3d>(&mut app), 0, "headless: no meshes");
        let kids = app.world().get::<Children>(e).expect("children").len() as u32;
        assert_eq!(kids, n);
        // Standing untouched houses stay put.
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(house(&app, e).pieces_standing, n);
        assert_eq!(count::<Debris>(&mut app), 0);
    }

    #[test]
    fn small_blast_breaks_a_hole_without_collapse() {
        let mut app = test_app(|_, _| 0.0);
        let e = spawn_test_house(&mut app, Transform::from_xyz(0.0, 0.0, -10.0), 4);
        app.update();
        let l = house_layout(4);
        // Hit the front wall's upper corner area.
        let target = Vec3::new(
            l.width / 2.0 - 0.3,
            l.wall_height * 0.8,
            -10.0 + l.depth / 2.0,
        );
        app.world_mut().write_message(DestroyAt {
            position: target,
            radius: 0.9,
            force: 12.0,
        });
        for _ in 0..10 {
            app.update();
        }
        let h = house(&app, e);
        let n = h.pieces_total;
        assert!(h.pieces_standing < n, "something broke");
        assert!(
            h.pieces_standing > n / 2,
            "but the house stands: {}/{}",
            h.pieces_standing,
            n
        );
        assert!(!h.collapsed);
        assert_eq!(h.pieces_standing, standing_in_state(&app, e));
        assert!(count::<Debris>(&mut app) > 0);
        // Debris got flung away from the blast.
        let mut q = app.world_mut().query::<(&Transform, &Debris)>();
        for (tf, d) in q.iter(app.world()) {
            assert!(tf.translation.is_finite() && d.velocity.is_finite());
        }
        assert_eq!(app.world().resource::<Counters>().destroyed, 0);
        // A blast far away does nothing.
        let before = house(&app, e).pieces_standing;
        app.world_mut().write_message(DestroyAt {
            position: Vec3::new(100.0, 0.0, 100.0),
            radius: 5.0,
            force: 30.0,
        });
        app.update();
        assert_eq!(house(&app, e).pieces_standing, before);
    }

    #[test]
    fn collapse_sends_exactly_one_event_and_cue() {
        let mut app = test_app(|_, _| 0.0);
        let e = spawn_test_house(
            &mut app,
            Transform::from_xyz(5.0, 0.0, 5.0),
            shared_core::config::DEMO_SEED,
        );
        app.update();
        app.world_mut().write_message(CollapseHouse(e));
        app.update();
        // Ground floor is out, the rest is waiting to fall (cascade).
        assert!(count::<PendingFall>(&mut app) > 10, "cascade scheduled");
        assert!(house(&app, e).collapsed);
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(
            count::<PendingFall>(&mut app),
            0,
            "everything fell within 0.5 s"
        );
        // Keep hitting it: still only one event.
        for k in 0..5 {
            app.world_mut().write_message(DestroyAt {
                position: Vec3::new(5.0, 1.0, 5.0),
                radius: 4.0,
                force: 20.0 + k as f32,
            });
            app.world_mut().write_message(CollapseHouse(e));
            for _ in 0..20 {
                app.update();
            }
        }
        let c = app.world().resource::<Counters>();
        assert_eq!(c.destroyed, 1);
        assert_eq!(c.cues, 1);
        let h = house(&app, e);
        assert_eq!(h.pieces_standing, standing_in_state(&app, e));
        // Grounded-only pieces could survive; nothing that needs support does.
        assert!(h.integrity() < 0.2, "integrity {}", h.integrity());
        // Unknown entity: ignored.
        app.world_mut()
            .write_message(CollapseHouse(Entity::PLACEHOLDER));
        app.update();
    }

    #[test]
    fn cascade_is_staggered_bottom_first() {
        let mut app = test_app(|_, _| 0.0);
        let e = spawn_test_house(&mut app, Transform::IDENTITY, 21);
        app.update();
        app.world_mut().write_message(CollapseHouse(e));
        app.update();
        // After ~0.1 s some low pieces fell, high ones still wait.
        for _ in 0..6 {
            app.update();
        }
        let mut q = app
            .world_mut()
            .query::<(&Piece, &Transform, &PendingFall)>();
        let waiting: Vec<f32> = q
            .iter(app.world())
            .map(|(_, t, _)| t.translation.y)
            .collect();
        assert!(!waiting.is_empty(), "high pieces still waiting");
        let l = house_layout(21);
        let avg_wait = waiting.iter().sum::<f32>() / waiting.len() as f32;
        assert!(
            avg_wait > l.wall_height * 0.5,
            "waiting pieces are the high ones ({avg_wait})"
        );
    }

    #[test]
    fn spawn_before_assets_gets_meshes_later() {
        let mut app = test_app(|_, _| 0.0);
        let e = spawn_test_house(&mut app, Transform::IDENTITY, 2);
        app.update();
        assert_eq!(count::<Mesh3d>(&mut app), 0);
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        app.world_mut()
            .run_system_once(build_house_assets)
            .expect("build assets");
        assert!(app.world().resource::<HouseAssets>().is_ready());
        app.update();
        let n = house(&app, e).pieces_total as usize;
        assert_eq!(count::<Mesh3d>(&mut app), n);
        // New houses get meshes right away.
        let e2 = spawn_test_house(&mut app, Transform::from_xyz(20.0, 0.0, 0.0), 3);
        let first = app.world().get::<HouseState>(e2).expect("state").entities[0];
        assert!(app.world().get::<Mesh3d>(first).is_some());
    }

    fn debris_snapshot(app: &mut App) -> Vec<Vec3> {
        let mut q = app.world_mut().query::<(&Transform, &Debris)>();
        let mut v: Vec<Vec3> = q.iter(app.world()).map(|(t, _)| t.translation).collect();
        v.sort_by(|a, b| {
            a.x.total_cmp(&b.x)
                .then(a.y.total_cmp(&b.y))
                .then(a.z.total_cmp(&b.z))
        });
        v
    }

    #[test]
    fn same_seed_same_destruction() {
        let run = || {
            let mut app = test_app(|x, z| 0.2 * (x * 0.5).sin() + 0.1 * z);
            let e = spawn_test_house(&mut app, Transform::from_xyz(0.0, 0.5, 0.0), 77);
            app.update();
            app.world_mut().write_message(DestroyAt {
                position: Vec3::new(1.0, 1.5, 2.0),
                radius: 2.0,
                force: 25.0,
            });
            for _ in 0..30 {
                app.update();
            }
            app.world_mut().write_message(CollapseHouse(e));
            for _ in 0..120 {
                app.update();
            }
            debris_snapshot(&mut app)
        };
        let a = run();
        let b = run();
        assert!(!a.is_empty());
        assert_eq!(a.len(), b.len());
        for (p, q) in a.iter().zip(&b) {
            assert!(p.distance(*q) < 1e-3, "{p} vs {q}");
        }
    }

    fn hills(x: f32, z: f32) -> f32 {
        0.3 * (x * 0.6).sin() + 0.2 * (z * 0.4).cos()
    }

    #[test]
    fn collapsed_house_settles_on_hills_without_tunnelling() {
        for seed in [shared_core::config::DEMO_SEED, 31, 3, 8, 1234] {
            let mut app = test_app(hills);
            let e = spawn_test_house(
                &mut app,
                Transform::from_xyz(0.0, hills(0.0, 0.0), 0.0),
                seed,
            );
            app.update();
            app.world_mut().write_message(CollapseHouse(e));
            let n = house(&app, e).pieces_total as usize;
            for frame in 0..(60 * 14) {
                app.update();
                let mut q = app.world_mut().query::<(&Transform, &Debris)>();
                for (t, d) in q.iter(app.world()) {
                    for c in box_corners(t.translation, t.rotation, d.half_extents) {
                        assert!(
                            c.y >= hills(c.x, c.z) - 1e-3,
                            "seed {seed} frame {frame}: corner {c} below ground"
                        );
                    }
                }
            }
            let mut q = app.world_mut().query::<(&Transform, &Debris)>();
            let all: Vec<_> = q.iter(app.world()).collect();
            assert_eq!(all.len(), n, "seed {seed}: every piece became debris");
            let awake = all.iter().filter(|(_, d)| !d.sleeping).count();
            assert_eq!(awake, 0, "seed {seed}: all rubble asleep after 14 s");
            // The rubble stays near the house (no explosions).
            for (t, _) in &all {
                assert!(
                    t.translation.xz().length() < 15.0,
                    "seed {seed}: debris flew to {}",
                    t.translation
                );
            }
        }
    }

    #[test]
    fn full_crate_plugin_boots_and_collapses() {
        // Loose on purpose: the nukes and laborers modules live in the same
        // plugin and add their own entities.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .add_plugins(crate::PhysicsDestructionPlugin);
        app.update();
        let e = spawn_test_house(
            &mut app,
            Transform::from_xyz(40.0, 0.0, 40.0),
            shared_core::config::DEMO_SEED,
        );
        app.update();
        app.world_mut().write_message(CollapseHouse(e));
        for _ in 0..120 {
            app.update();
            assert!(count::<Debris>(&mut app) <= MAX_DEBRIS);
            assert!(count::<crate::debris::Particle>(&mut app) <= crate::debris::MAX_PARTICLES);
        }
        assert!(app
            .world()
            .get::<GingerbreadHouse>(e)
            .is_some_and(|h| h.collapsed));
    }

    #[test]
    fn headless_smoke_many_houses() {
        let mut app = test_app(|x, z| 0.4 * (x * 0.3).sin() * (z * 0.25).cos());
        let mut houses = Vec::new();
        for i in 0..6 {
            let x = (i % 3) as f32 * 14.0;
            let z = (i / 3) as f32 * 14.0;
            houses.push(spawn_test_house(
                &mut app,
                Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(i as f32)),
                i as u64,
            ));
        }
        let mut rng = SweetRng::new(99);
        for frame in 0..300 {
            if frame % 20 == 5 {
                let h = houses[rng.below(houses.len() as u32) as usize];
                let p = app
                    .world()
                    .get::<Transform>(h)
                    .map(|t| t.translation)
                    .unwrap_or_default();
                app.world_mut().write_message(DestroyAt {
                    position: p + Vec3::new(
                        rng.signed() * 2.0,
                        rng.range(0.5, 3.0),
                        rng.signed() * 2.0,
                    ),
                    radius: rng.range(0.5, 3.0),
                    force: rng.range(5.0, 40.0),
                });
            }
            if frame == 100 {
                app.world_mut().write_message(CollapseHouse(houses[0]));
            }
            if frame == 150 {
                // A chunk unloads mid-cascade: the house despawns with its children.
                app.world_mut().write_message(CollapseHouse(houses[4]));
            }
            if frame == 153 {
                app.world_mut().entity_mut(houses[4]).despawn();
            }
            app.update();
            assert!(count::<Debris>(&mut app) <= MAX_DEBRIS);
            assert!(count::<crate::debris::Particle>(&mut app) <= crate::debris::MAX_PARTICLES);
        }
        for &h in &houses[..4] {
            let hh = house(&app, h);
            assert_eq!(hh.pieces_standing, standing_in_state(&app, h));
        }
        assert!(house(&app, houses[0]).collapsed);
        assert!(app.world().resource::<Counters>().destroyed >= 1);
    }
}
