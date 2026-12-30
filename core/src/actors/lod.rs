//! Actor meshes at a distance: each level a kind's mesh is drawn at is derived when its content loads, from the mesh
//! the kind already has, by vertex clustering one bone's part at a time (D-R37EWRSJYI4E3JIJ).
//!
//! A part is welded by position, and a cubic grid of `grid` cells along its longest side is laid over it. Each cell
//! is stood for by the one vertex of its own with the least quadric error, and a triangle survives when its corners
//! fall in three cells whose representatives still span an area. Because how many triangles survive is not monotonic
//! in the grid's resolution (the models' vertices lie on a lattice, and the grid's phase decides what merges), every
//! resolution up to `MAX_GRID` is tried and the best result at or under the part's target is kept; a part no
//! resolution can bring to its target is kept as the level before has it, and at the first as the mesh does, so that no
//! level has more of a part than the one before.
//!
//! The result is a pure function of the mesh and the share kept: cells are keyed by integers, sums run in source
//! order in f64, nothing iterates a hash map and ties go to the lowest index. The derivation runs twice, to measure
//! the content block and to fill it, so the two must place the same slices.

use std::collections::{BTreeMap, HashMap};

use super::arena::Arena;
use super::glb::{Mesh, MorkActorVertex};
use super::math::Vec3;
use super::rig::LoadError;

/// The finest grid tried, in cells along a part's longest side: past the lattice the pinned meshes' vertices lie on,
/// on their largest part.
const MAX_GRID: u32 = 64;

/// The levels one kind's mesh is derived at.
#[derive(Clone, Copy)]
pub struct Lods<'a> {
    /// A mesh for each share asked for, in its order. All the same mesh as the kind's own when it has a face that
    /// belongs to no bone's part.
    pub levels: &'a [Mesh<'a>],
    /// Whether a face has corners on more than one bone: such a face is no part's, so the kind is drawn at full
    /// detail at every level.
    pub mixed_bone_faces: bool,
}

/// Derives `mesh` at each share of `keeps`, which fall, in `arena`. A share is of each bone's triangles.
///
/// Fails as a broken file does when a vertex of `mesh` has a position or normal that is not finite.
pub fn derive<'a>(arena: &Arena<'a>, mesh: &Mesh<'a>, keeps: &[f64]) -> Result<Lods<'a>, LoadError> {
    if let Some(at) = mesh.vertices.iter().position(|v| !v.position.iter().chain(&v.normal).all(|c| c.is_finite())) {
        return Err(LoadError::Broken(format!("vertex {at} has a position or normal that is not finite")));
    }
    let Some(parts) = Part::split(mesh) else {
        return Ok(Lods { levels: arena.slice(keeps.len(), *mesh)?, mixed_bone_faces: true });
    };
    if keeps.is_empty() {
        return Ok(Lods { levels: &[], mixed_bone_faces: false });
    }
    // Each part is clustered for all the shares together: the grids' results do not depend on the share asked for.
    let pieces: Vec<Vec<Piece>> = parts
        .iter()
        .map(|part| match Welded::of(mesh, part) {
            Some(welded) => welded.simplified(keeps),
            None => keeps.iter().map(|_| None).collect(),
        })
        .zip(&parts)
        .map(|(simplified, part)| {
            let mut pieces: Vec<Piece> = Vec::with_capacity(keeps.len());
            for piece in simplified {
                let piece = piece.or_else(|| pieces.last().cloned()).unwrap_or_else(|| part.whole(mesh));
                pieces.push(piece);
            }
            pieces
        })
        .collect();
    let levels = arena.collect(0..keeps.len(), |level| {
        let parts_at_level = pieces.iter().map(|part_pieces| &part_pieces[level]);
        level_of(arena, mesh, parts_at_level)
    })?;
    Ok(Lods { levels, mixed_bone_faces: false })
}

/// `mesh` with each of its parts as `pieces` gives it, in bone order, placed in `arena`.
fn level_of<'a, 'p>(
    arena: &Arena<'a>,
    mesh: &Mesh<'a>,
    pieces: impl Iterator<Item = &'p Piece>,
) -> Result<Mesh<'a>, LoadError> {
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for piece in pieces {
        let first = u32::try_from(vertices.len()).expect("the pieces before were counted");
        vertices.extend_from_slice(&piece.vertices);
        if u32::try_from(vertices.len()).is_err() {
            return Err(LoadError::Broken("a derived mesh has more vertices than a u32 counts".into()));
        }
        indices.extend(piece.triangles.iter().flatten().map(|index| first + index));
    }
    Ok(Mesh {
        vertices: arena.collect(vertices.into_iter(), Ok::<_, LoadError>)?,
        indices: arena.collect(indices.into_iter(), Ok::<_, LoadError>)?,
        bones: mesh.bones,
    })
}

/// What one bone draws: the source triangles whose three corners are all on it.
struct Part {
    bone: u32,
    /// Vertex indices into the mesh.
    triangles: Vec<[u32; 3]>,
}

/// Some triangles of a part, indexed into a vertex list of their own.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    vertices: Vec<MorkActorVertex>,
    triangles: Vec<[u32; 3]>,
}

impl Part {
    /// The parts of `mesh` in bone order; `None` when a triangle has corners on more than one bone.
    fn split(mesh: &Mesh<'_>) -> Option<Vec<Self>> {
        let mut by_bone: BTreeMap<u32, Vec<[u32; 3]>> = BTreeMap::new();
        for &triangle in mesh.indices.as_chunks::<3>().0 {
            let bone = mesh.vertices[triangle[0] as usize].bone;
            if triangle.iter().any(|&corner| mesh.vertices[corner as usize].bone != bone) {
                return None;
            }
            by_bone.entry(bone).or_default().push(triangle);
        }
        Some(by_bone.into_iter().map(|(bone, triangles)| Self { bone, triangles }).collect())
    }

    /// The part as the mesh has it, its vertices in the order its triangles first name them.
    fn whole(&self, mesh: &Mesh<'_>) -> Piece {
        let mut vertices = Vec::new();
        // Only queried by entry, never iterated, so vertex order stays deterministic.
        let mut placed: HashMap<u32, u32> = HashMap::with_capacity(self.triangles.len());
        let triangles = self
            .triangles
            .iter()
            .map(|triangle| {
                triangle.map(|source| {
                    *placed.entry(source).or_insert_with(|| {
                        vertices.push(mesh.vertices[source as usize]);
                        index_of_last(&vertices)
                    })
                })
            })
            .collect();
        Piece { vertices, triangles }
    }
}

/// The index of the last of `vertices`, which a piece's own triangles name: a piece has no more than a mesh's u32
/// indices could name.
fn index_of_last(vertices: &[MorkActorVertex]) -> u32 {
    u32::try_from(vertices.len() - 1).expect("a piece has no more vertices than its triangles' u32 corners")
}

/// A part with its vertices welded by position, which clustering sees, and what it measures of each triangle.
struct Welded<'m> {
    mesh: &'m Mesh<'m>,
    part: &'m Part,
    /// Each welded vertex's position, in the order the part's triangles first meet them.
    positions: Vec<Vec3>,
    /// The least mesh vertex index each welded vertex stands for: what ties between equal errors are broken by.
    sources: Vec<u32>,
    /// Each triangle's corners, as welded vertices.
    corners: Vec<[usize; 3]>,
    /// Each triangle's plane, weighted by its area; none for a triangle of no area.
    planes: Vec<Option<Quadric>>,
    /// Whether each triangle spans a non-zero finite area before clustering (`planes[i].is_some()`).
    has_area: Vec<bool>,
    /// Each triangle's area, 0 for a triangle of none.
    areas: Vec<f64>,
    /// The bounding box's least corner, and the length of its longest side, above 0.
    origin: Vec3,
    side: f64,
}

/// The cells a grid puts a part's welded vertices in, and what stands for each.
struct Candidate {
    /// Each welded vertex's cell, numbered in the order the vertices first fill them.
    cells: Vec<usize>,
    /// Each cell's representative, a welded vertex.
    representatives: Vec<usize>,
    /// The source triangles that survive, in source order.
    survivors: Vec<usize>,
}

/// Bits per cell index when packing a survivor triangle's three cells into a `u64` for counting.
const CELL_BITS: u32 = 21;
const _: () = assert!((MAX_GRID as u64) * (MAX_GRID as u64) * (MAX_GRID as u64) <= (1 << CELL_BITS));

/// Reusable buffers for clustering one part across every grid up to `MAX_GRID`, without allocating per grid.
/// The cell map uses open addressing with a per-grid stamp so clearing between grids is O(1); cells are numbered
/// in vertex order as they are first seen, never iterated from the table.
struct GridScratch {
    slots: Vec<(u32, u32, usize)>,
    tri_slots: Vec<(u32, u64)>,
    stamp: u32,
    cells: Vec<usize>,
    cell_counts: Vec<u32>,
    representatives: Vec<usize>,
    quadrics: Vec<Quadric>,
    best_error: Vec<f64>,
    seen_stamp: Vec<u32>,
}

impl GridScratch {
    fn new(vertices: usize, triangles: usize) -> Self {
        let capacity = vertices.saturating_mul(2).next_power_of_two().max(8);
        let tri_capacity = triangles.saturating_mul(2).next_power_of_two().max(8);
        Self {
            slots: vec![(0, 0, 0); capacity],
            tri_slots: vec![(0, 0); tri_capacity],
            stamp: 0,
            cells: vec![0; vertices],
            cell_counts: vec![0; vertices],
            representatives: vec![0; vertices],
            quadrics: vec![Quadric::default(); vertices],
            best_error: vec![0.0; vertices],
            seen_stamp: vec![0; vertices],
        }
    }

    fn next_stamp(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.slots.fill((0, 0, 0));
            self.tri_slots.fill((0, 0));
            self.seen_stamp.fill(0);
            self.stamp = 1;
        }
        self.stamp
    }
}

impl<'m> Welded<'m> {
    /// `part` welded; `None` for a part with no extent, which no grid can be laid over.
    fn of(mesh: &'m Mesh<'m>, part: &'m Part) -> Option<Self> {
        let mut positions: Vec<Vec3> = Vec::new();
        let mut sources: Vec<u32> = Vec::new();
        // Only queried by entry, never iterated, so welded indices stay in source order.
        let mut welded: HashMap<[u32; 3], usize> = HashMap::with_capacity(part.triangles.len());
        let corners: Vec<[usize; 3]> = part
            .triangles
            .iter()
            .map(|triangle| {
                triangle.map(|source| {
                    let position = mesh.vertices[source as usize].position;
                    // Adding 0.0 turns -0.0 into 0.0, so that the two weld.
                    let at = *welded.entry(position.map(|c| (c + 0.0).to_bits())).or_insert_with(|| {
                        positions.push(position.map(f64::from));
                        sources.push(source);
                        positions.len() - 1
                    });
                    sources[at] = sources[at].min(source);
                    at
                })
            })
            .collect();
        let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
        for position in &positions {
            for axis in 0..3 {
                low[axis] = low[axis].min(position[axis]);
                high[axis] = high[axis].max(position[axis]);
            }
        }
        let side = (0..3).map(|axis| high[axis] - low[axis]).fold(0.0, f64::max);
        if side <= 0.0 {
            return None;
        }
        let (planes, areas): (Vec<_>, Vec<_>) = corners
            .iter()
            .map(|corner| {
                let [a, b, c] = corner.map(|at| positions[at]);
                let normal = cross(sub(b, a), sub(c, a));
                let length = norm(normal);
                if length > 0.0 && length.is_finite() {
                    let unit = normal.map(|c| c / length);
                    (Some(Quadric::of_plane(unit, -dot(unit, a), length / 2.0)), length / 2.0)
                } else {
                    (None, 0.0)
                }
            })
            .unzip();
        let has_area: Vec<bool> = planes.iter().map(Option::is_some).collect();
        Some(Self { mesh, part, positions, sources, corners, planes, has_area, areas, origin: low, side })
    }

    /// The part at each of `keeps`, in its order: the most triangles up to that share of its own, as the best grid
    /// gives them, where the least grid wins a tie; `None` when no grid leaves any, or all leave more. The 64 grids are
    /// evaluated once for all the shares; then one candidate is rebuilt for each share that has a best grid.
    fn simplified(&self, keeps: &[f64]) -> Vec<Option<Piece>> {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // a share of a triangle count, floored
        let target = |keep: &f64| (keep * self.part.triangles.len() as f64).floor() as usize;
        let targets: Vec<usize> = keeps.iter().map(target).collect();
        // Each share's best so far: the grid and the triangles it leaves.
        let mut best: Vec<Option<(u32, usize)>> = vec![None; targets.len()];
        if targets.iter().all(|&t| t == 0) {
            return (0..targets.len()).map(|_| None).collect();
        }
        let mut scratch = GridScratch::new(self.positions.len(), self.corners.len());
        // When every vertex lands in its own cell, cells and representatives are the identity, so every such grid
        // yields the same survivor count.
        let mut unmerged_count: Option<usize> = None;
        // Grid 1 puts every vertex in a single cell, so no triangle can span three cells.
        for grid in 2..=MAX_GRID {
            let (count, stamp) = self.assign_cells(&mut scratch, grid);
            if count < 3 {
                continue;
            }
            let kept = if count == self.positions.len() {
                *unmerged_count.get_or_insert_with(|| self.count_survivors(&mut scratch, stamp, true))
            } else {
                self.choose_representatives(&mut scratch, count, stamp);
                self.count_survivors(&mut scratch, stamp, false)
            };
            let mut all_exact = true;
            for (&target, best) in targets.iter().zip(&mut best) {
                if (1..=target).contains(&kept) && best.is_none_or(|(_, most)| kept > most) {
                    *best = Some((grid, kept));
                }
                if target > 0 && best.is_none_or(|(_, most)| most < target) {
                    all_exact = false;
                }
            }
            if all_exact {
                break;
            }
        }
        best.into_iter()
            .map(|best| best.map(|(grid, _)| self.piece(&self.candidate_with(&mut scratch, grid))))
            .collect()
    }

    /// Assigns each welded vertex its cell on `grid`, recording each cell's vertex count and first vertex in `scratch`.
    fn assign_cells(&self, scratch: &mut GridScratch, grid: u32) -> (usize, u32) {
        let stamp = scratch.next_stamp();
        let scale = f64::from(grid) / self.side;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // from 0 to the grid's cells
        let along =
            |position: &Vec3, axis: usize| (((position[axis] - self.origin[axis]) * scale) as u32).min(grid - 1);
        let mask = scratch.slots.len() - 1;
        let mut count = 0;
        for (vertex, position) in self.positions.iter().enumerate() {
            let [x, y, z] = [0, 1, 2].map(|axis| along(position, axis));
            let key = (x * grid + y) * grid + z;
            let mut at = (key.wrapping_mul(0x9E37_79B1)) as usize & mask;
            let cell = loop {
                let slot = &mut scratch.slots[at];
                if slot.0 != stamp {
                    let id = count;
                    *slot = (stamp, key, id);
                    scratch.cell_counts[id] = 1;
                    scratch.representatives[id] = vertex;
                    count += 1;
                    break id;
                }
                if slot.1 == key {
                    let id = slot.2;
                    scratch.cell_counts[id] += 1;
                    break id;
                }
                at = (at + 1) & mask;
            };
            scratch.cells[vertex] = cell;
        }
        (count, stamp)
    }

    /// Chooses each multi-vertex cell's representative in `scratch` by least quadric error; singleton cells already
    /// hold their sole vertex from `assign_cells`.
    fn choose_representatives(&self, scratch: &mut GridScratch, count: usize, stamp: u32) {
        for cell in 0..count {
            if scratch.cell_counts[cell] > 1 {
                scratch.quadrics[cell] = Quadric::default();
            }
        }
        for (triangle, corner) in self.corners.iter().enumerate() {
            let [a, b, c] = corner.map(|at| scratch.cells[at]);
            let [ma, mb, mc] = [scratch.cell_counts[a] > 1, scratch.cell_counts[b] > 1, scratch.cell_counts[c] > 1];
            if !(ma || mb || mc) {
                continue;
            }
            let Some(plane) = &self.planes[triangle] else { continue };
            // A triangle adds its plane once to each multi-vertex cell it touches.
            if ma {
                scratch.quadrics[a].add(plane);
            }
            if mb && b != a {
                scratch.quadrics[b].add(plane);
            }
            if mc && c != a && c != b {
                scratch.quadrics[c].add(plane);
            }
        }
        for (vertex, (position, &cell)) in self.positions.iter().zip(&scratch.cells).enumerate() {
            if scratch.cell_counts[cell] <= 1 {
                continue;
            }
            let error = scratch.quadrics[cell].error(*position);
            let wins = scratch.seen_stamp[cell] != stamp
                || error
                    .total_cmp(&scratch.best_error[cell])
                    .then(self.sources[vertex].cmp(&self.sources[scratch.representatives[cell]]))
                    .is_lt();
            if wins {
                scratch.seen_stamp[cell] = stamp;
                scratch.best_error[cell] = error;
                scratch.representatives[cell] = vertex;
            }
        }
    }

    /// How many distinct cell triples span a non-zero finite area, without keeping the winning triangle indices.
    fn count_survivors(&self, scratch: &mut GridScratch, stamp: u32, all_singletons: bool) -> usize {
        let mask = scratch.tri_slots.len() - 1;
        let mut unique = 0;
        for (triangle, corner) in self.corners.iter().enumerate() {
            let [a, b, c] = corner.map(|at| scratch.cells[at]);
            if all_singletons
                || (scratch.cell_counts[a] == 1 && scratch.cell_counts[b] == 1 && scratch.cell_counts[c] == 1)
            {
                if !self.has_area[triangle] {
                    continue;
                }
            } else {
                if a == b || b == c || a == c {
                    continue;
                }
                let [p, q, r] = [a, b, c].map(|cell| self.positions[scratch.representatives[cell]]);
                let area_normal = cross(sub(q, p), sub(r, p));
                let squared = dot(area_normal, area_normal);
                if !(squared > 0.0 && squared.is_finite()) {
                    continue;
                }
            }
            let [r0, r1, r2] = rotated_to_least([a, b, c]);
            let key = ((r0 as u64) << (2 * CELL_BITS)) | ((r1 as u64) << CELL_BITS) | (r2 as u64);
            let hash = key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            #[allow(clippy::cast_possible_truncation)] // index masked into the table
            let mut at = ((hash ^ (hash >> 32)) as usize) & mask;
            loop {
                let slot = &mut scratch.tri_slots[at];
                if slot.0 != stamp {
                    *slot = (stamp, key);
                    unique += 1;
                    break;
                }
                if slot.1 == key {
                    break;
                }
                at = (at + 1) & mask;
            }
        }
        unique
    }

    /// The part clustered on a grid of `grid` cells along its longest side, reusing `scratch`.
    fn candidate_with(&self, scratch: &mut GridScratch, grid: u32) -> Candidate {
        let (count, stamp) = self.assign_cells(scratch, grid);
        if count < self.positions.len() {
            self.choose_representatives(scratch, count, stamp);
        }
        let cells = scratch.cells.clone();
        let representatives = scratch.representatives[..count].to_vec();
        let survivors = self.survivors(&cells, &representatives);
        Candidate { cells, representatives, survivors }
    }

    /// The part clustered on a grid of `grid` cells along its longest side.
    #[cfg(test)]
    fn candidate(&self, grid: u32) -> Candidate {
        let mut scratch = GridScratch::new(self.positions.len(), self.corners.len());
        self.candidate_with(&mut scratch, grid)
    }

    /// The source triangles whose corners fall in three cells and whose representatives span an area, of those that
    /// repeat the same cells in the same winding only the largest, or the first of equals.
    fn survivors(&self, cells: &[usize], representatives: &[usize]) -> Vec<usize> {
        let mut spanning: Vec<([usize; 3], usize)> = Vec::new();
        for (triangle, corner) in self.corners.iter().enumerate() {
            let triangle_cells = corner.map(|at| cells[at]);
            let [a, b, c] = triangle_cells;
            if a == b || b == c || a == c {
                continue;
            }
            let [p, q, r] = triangle_cells.map(|cell| self.positions[representatives[cell]]);
            let area_normal = cross(sub(q, p), sub(r, p));
            let squared = dot(area_normal, area_normal);
            if squared > 0.0 && squared.is_finite() {
                spanning.push((rotated_to_least(triangle_cells), triangle));
            }
        }
        // Triangles of the same cells are then together, in source order.
        spanning.sort_unstable();
        let mut survivors = Vec::new();
        for same_cells in spanning.chunk_by(|(one, _), (other, _)| one == other) {
            let largest = same_cells[1..].iter().fold(same_cells[0].1, |largest, &(_, triangle)| {
                if self.areas[triangle] > self.areas[largest] { triangle } else { largest }
            });
            survivors.push(largest);
        }
        survivors.sort_unstable();
        survivors
    }

    /// The survivors of `candidate` with their normals recomputed flat from their representatives. A corner is shared
    /// only by triangles of one cell, one normal and one colour, and takes the colour of the source corner it stands
    /// for.
    fn piece(&self, candidate: &Candidate) -> Piece {
        let mut vertices = Vec::new();
        // Only queried by entry, never iterated, so vertex order stays deterministic.
        let mut placed: HashMap<(usize, [u32; 3], [u32; 4]), u32> =
            HashMap::with_capacity(candidate.survivors.len() * 3);
        let mut triangles = Vec::with_capacity(candidate.survivors.len());
        for &survivor in &candidate.survivors {
            let cells = self.corners[survivor].map(|at| candidate.cells[at]);
            let points = cells.map(|cell| self.positions[candidate.representatives[cell]]);
            let normal = cross(sub(points[1], points[0]), sub(points[2], points[0]));
            let length = norm(normal);
            let normal = normal.map(|c| narrow(c / length));
            let sources = self.part.triangles[survivor];
            triangles.push([0, 1, 2].map(|corner| {
                let color = self.mesh.vertices[sources[corner] as usize].color;
                let key = (cells[corner], normal.map(f32::to_bits), color.map(f32::to_bits));
                *placed.entry(key).or_insert_with(|| {
                    vertices.push(MorkActorVertex {
                        position: points[corner].map(narrow),
                        normal,
                        color,
                        bone: self.part.bone,
                    });
                    index_of_last(&vertices)
                })
            }));
        }
        Piece { vertices, triangles }
    }
}

/// A plane's squared distance, summed over planes: the error of standing a vertex somewhere.
#[derive(Clone, Copy, Default)]
struct Quadric {
    /// a², ab, ac, ad, b², bc, bd, c², cd, d² of the planes ax + by + cz + d = 0, each times its weight.
    terms: [f64; 10],
}

impl Quadric {
    /// The plane through a point with unit `normal` and offset `d`, counted `weight` times.
    fn of_plane(normal: Vec3, d: f64, weight: f64) -> Self {
        let [a, b, c] = normal;
        Self { terms: [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|term| term * weight) }
    }

    fn add(&mut self, other: &Self) {
        for (term, extra) in self.terms.iter_mut().zip(other.terms) {
            *term += extra;
        }
    }

    /// The summed squared distance from the planes to `p`.
    fn error(&self, p: Vec3) -> f64 {
        let [aa, ab, ac, ad, bb, bc, bd, cc, cd, dd] = self.terms;
        let [x, y, z] = p;
        aa * x * x
            + bb * y * y
            + cc * z * z
            + 2.0 * (ab * x * y + ac * x * z + bc * y * z + ad * x + bd * y + cd * z)
            + dd
    }
}

/// `cells` turned so that its least cell comes first: the same triangle however its corners are listed.
fn rotated_to_least(cells: [usize; 3]) -> [usize; 3] {
    let first = (0..3).min_by_key(|&at| cells[at]).unwrap_or(0);
    [cells[first], cells[(first + 1) % 3], cells[(first + 2) % 3]]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [0, 1, 2].map(|axis| a[axis] - b[axis])
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

#[allow(clippy::cast_possible_truncation)] // a vertex's metres, to the GPU's f32
fn narrow(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
// The fixtures' counts are small, and the positions they compare were copied, not computed.
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
mod tests {
    use super::super::arena::{Full, OwnedBlock};
    use super::*;

    const WHITE: [f32; 4] = [1.0; 4];

    fn vertex(position: [f32; 3], color: [f32; 4], bone: u32) -> MorkActorVertex {
        MorkActorVertex { position, normal: [0.0, 0.0, 1.0], color, bone }
    }

    /// A flat sheet of `n` by `n` quads on bone 0, two triangles each, corners shared, the corner `(i, j)` at `at`.
    fn sheet(n: u32, at: impl Fn(u32, u32) -> [f32; 3]) -> (Vec<MorkActorVertex>, Vec<u32>) {
        let vertices = (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j))).map(|(i, j)| vertex(at(i, j), WHITE, 0));
        let corner = |i: u32, j: u32| j * (n + 1) + i;
        let indices = (0..n)
            .flat_map(|j| (0..n).map(move |i| (i, j)))
            .flat_map(|(i, j)| {
                let (a, b, c, d) = (corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1));
                [a, b, c, a, c, d]
            })
            .collect();
        (vertices.collect(), indices)
    }

    /// A sheet whose corners are off a lattice by amounts that repeat out of step, so that where a grid's cells fall
    /// among them decides what merges.
    fn crooked_sheet(n: u32) -> (Vec<MorkActorVertex>, Vec<u32>) {
        let jitter = |i: u32, j: u32, k: u32| ((i * 7 + j * 13 + k * 5 + i * j) % 5) as f32 * 0.17;
        sheet(n, |i, j| [i as f32 + jitter(i, j, 0), j as f32 + jitter(i, j, 1), 0.0])
    }

    fn in_block<T>(
        vertices: &[MorkActorVertex],
        indices: &[u32],
        check: impl for<'a> FnOnce(&Arena<'a>, Mesh<'a>) -> T,
    ) -> T {
        let mut block = OwnedBlock::new(1 << 22);
        let arena = block.arena();
        let mesh = Mesh {
            vertices: arena.collect(vertices.iter().copied(), Ok::<_, Full>).expect("room"),
            indices: arena.collect(indices.iter().copied(), Ok::<_, Full>).expect("room"),
            bones: &[],
        };
        check(&arena, mesh)
    }

    /// What `derive` made of a mesh, its levels' vertices and indices, and whether it held the kind whole.
    #[derive(Debug, PartialEq)]
    struct Derived {
        levels: Vec<(Vec<MorkActorVertex>, Vec<u32>)>,
        mixed_bone_faces: bool,
    }

    fn derived(vertices: &[MorkActorVertex], indices: &[u32], keeps: &[f64]) -> Result<Derived, LoadError> {
        in_block(vertices, indices, |arena, mesh| {
            let lods = derive(arena, &mesh, keeps)?;
            Ok(Derived {
                levels: lods.levels.iter().map(|level| (level.vertices.to_vec(), level.indices.to_vec())).collect(),
                mixed_bone_faces: lods.mixed_bone_faces,
            })
        })
    }

    /// `check` of the one bone's part of the mesh, welded.
    fn welded<T>(vertices: &[MorkActorVertex], indices: &[u32], check: impl FnOnce(&Welded<'_>) -> T) -> T {
        in_block(vertices, indices, |_, mesh| {
            let part = Part::split(&mesh).expect("one bone").remove(0);
            check(&Welded::of(&mesh, &part).expect("a part with an extent"))
        })
    }

    /// A level's triangles as the positions of their corners.
    fn triangles_of(vertices: &[MorkActorVertex], indices: &[u32]) -> Vec<[[f32; 3]; 3]> {
        indices.as_chunks::<3>().0.iter().map(|triangle| triangle.map(|i| vertices[i as usize].position)).collect()
    }

    #[test]
    fn a_sheet_keeps_up_to_its_share_with_every_corner_on_its_bone_and_a_flat_unit_normal() {
        let (vertices, indices) = crooked_sheet(12);
        let derived = derived(&vertices, &indices, &[0.5, 0.25]).expect("derived");
        assert!(!derived.mixed_bone_faces);
        let kept: Vec<usize> = derived.levels.iter().map(|(_, indices)| indices.len() / 3).collect();
        assert!(kept[0] <= 144 && kept[1] <= 72 && kept[1] >= 1 && kept[0] > kept[1], "{kept:?}");
        for (level, indices) in derived.levels.iter().map(|(vertices, indices)| (vertices, indices)) {
            assert!(indices.iter().all(|&i| (i as usize) < level.len()));
            for vertex in level {
                assert_eq!(vertex.bone, 0);
                let length = vertex.normal.iter().map(|c| f64::from(*c).powi(2)).sum::<f64>().sqrt();
                assert!((length - 1.0).abs() < 1e-6, "{vertex:?}");
            }
            // The sheet faces +z, and clustering keeps each triangle's winding.
            assert!(level.iter().all(|vertex| vertex.normal[2] > 0.99), "{level:?}");
        }
    }

    #[test]
    fn the_search_takes_the_best_grid_where_the_survivors_are_not_monotonic_in_it() {
        let (vertices, indices) = crooked_sheet(12);
        welded(&vertices, &indices, |welded| {
            let counts: Vec<usize> = (1..=MAX_GRID).map(|grid| welded.candidate(grid).survivors.len()).collect();
            assert!(
                counts.windows(2).any(|pair| pair[1] < pair[0]),
                "the sheet must make the count fall as the grid refines somewhere: {counts:?}"
            );
            // Fifteen sixteenths of its 288 triangles: the count passes it at grid 13 and comes back under it later.
            let target = 270;
            let best = counts.iter().copied().filter(|count| (1..=target).contains(count)).max().expect("one fits");
            let first = counts.iter().position(|&count| count == best).expect("the best's grid");
            let before_the_first_pass = counts.iter().copied().take_while(|&count| count <= target).last();
            assert!(
                best > before_the_first_pass.expect("some grid fits"),
                "stopping at the first grid past the target loses: {counts:?}"
            );
            let grid = u32::try_from(first).expect("a small index") + 1;
            let chosen = welded.simplified(&[0.9375]).remove(0).expect("a part this large reaches its share");
            assert_eq!(chosen.triangles.len(), best, "{counts:?}");
            assert_eq!(chosen, welded.piece(&welded.candidate(grid)), "the smallest grid of the best count");
        });
    }

    #[test]
    fn a_tiny_part_and_a_part_no_grid_reaches_its_share_with_are_kept_whole() {
        // One triangle: half of it rounds down to none. Two triangles and a share of a half leave one to keep, which
        // a quad's two triangles never come to: a grid of one cell empties it, any finer keeps both.
        let (vertices, indices) = sheet(1, |i, j| [i as f32, j as f32, 0.0]);
        for (indices, corners) in [(&indices[..3], 3), (&indices[..], 4)] {
            let derived = derived(&vertices, indices, &[0.5]).expect("derived");
            let (level, kept) = &derived.levels[0];
            assert_eq!(triangles_of(level, kept), triangles_of(&vertices, indices));
            assert_eq!(level.len(), corners);
        }
    }

    #[test]
    fn a_part_no_grid_brings_to_a_level_s_share_stays_as_the_level_before_has_it() {
        // A box's twelve triangles come to four on a grid of two, and no grid leaves one or two of them.
        let vertices: Vec<_> = (0..8)
            .map(|n| vertex([(n & 1) as f32, (n >> 1 & 1) as f32 * 0.6, (n >> 2) as f32 * 0.3], WHITE, 0))
            .collect();
        let sides = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        let indices: Vec<u32> = sides.iter().flat_map(|&[a, b, c, d]| [a, b, c, a, c, d]).collect();
        let derived = derived(&vertices, &indices, &[0.5, 0.2]).expect("derived");
        let [first, second] = &derived.levels[..] else { panic!("two levels") };
        assert!((1..=6).contains(&(first.1.len() / 3)), "{} triangles at the first", first.1.len() / 3);
        assert_eq!(second, first);
    }

    #[test]
    fn a_part_every_grid_empties_is_kept_whole() {
        // Vertices 0 and 1 stand at one position, and every triangle has both, so none has an area once welded and
        // none survives a grid.
        let at = [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 1.0, 0.0]];
        let vertices: Vec<_> = at.iter().map(|&position| vertex(position, WHITE, 0)).collect();
        let indices = [0, 1, 2, 0, 1, 3, 1, 0, 2, 1, 0, 3];
        welded(&vertices, &indices, |welded| {
            assert!((1..=MAX_GRID).all(|grid| welded.candidate(grid).survivors.is_empty()));
        });
        let derived = derived(&vertices, &indices, &[0.5]).expect("derived");
        assert_eq!(derived.levels, vec![(vertices, indices.to_vec())]);
    }

    #[test]
    fn a_triangle_of_no_area_adds_no_plane_and_every_quadric_stays_finite() {
        let mut vertices: Vec<_> = (0..4).map(|n| vertex([n as f32, (n % 2) as f32, 0.0], WHITE, 0)).collect();
        vertices.extend([vertex([0.0, 0.0, 0.0], WHITE, 0), vertex([2.0, 2.0, 0.0], WHITE, 0)]);
        // The first two triangles have an area; the others repeat a corner, or a position once welded.
        let indices = [0, 1, 2, 1, 2, 3, 0, 1, 1, 4, 4, 5, 0, 4, 5];
        welded(&vertices, &indices, |welded| {
            assert_eq!(
                welded.planes.iter().map(Option::is_some).collect::<Vec<_>>(),
                [true, true, false, false, false]
            );
            assert_eq!(welded.areas[2..], [0.0, 0.0, 0.0]);
            let mut scratch = GridScratch::new(welded.positions.len(), welded.corners.len());
            let mut merged_grids = 0;
            for grid in 1..=MAX_GRID {
                let candidate = welded.candidate_with(&mut scratch, grid);
                let count = candidate.representatives.len();
                if count < welded.positions.len() {
                    merged_grids += 1;
                    for (cell, quadric) in scratch.quadrics[..count].iter().enumerate() {
                        if scratch.cell_counts[cell] > 1 {
                            assert!(
                                quadric.terms.iter().all(|term| term.is_finite()),
                                "grid {grid} cell {cell}: {:?}",
                                quadric.terms
                            );
                        }
                    }
                }
                for &representative in &candidate.representatives {
                    assert!(representative < welded.positions.len());
                }
                assert!(
                    candidate.survivors.iter().all(|&triangle| welded.planes[triangle].is_some()),
                    "a triangle of no area survives nothing: grid {grid}"
                );
            }
            assert!(merged_grids > 1, "expected multi-vertex cells on more than one grid, got {merged_grids}");
        });
    }

    #[test]
    fn equal_errors_go_to_the_least_source_vertex_not_the_first_a_triangle_meets() {
        // A coplanar square, all errors 0, in one cell on a grid of one. The first triangle meets vertex 3 first, so
        // it is welded first; vertex 0 is the least of the source.
        let at = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
        let vertices: Vec<_> = at.iter().map(|&position| vertex(position, WHITE, 0)).collect();
        let indices = [3, 2, 1, 0, 1, 2];
        welded(&vertices, &indices, |welded| {
            assert_eq!(welded.sources[0], 3, "the fixture meets the highest vertex first");
            let candidate = welded.candidate(1);
            assert_eq!(candidate.representatives.iter().map(|&at| welded.sources[at]).collect::<Vec<_>>(), [0]);
        });
    }

    #[test]
    fn a_part_with_no_extent_is_kept_whole_at_every_level() {
        // Bone 1's part is one point drawn as triangles; bone 0's is a sheet that is simplified.
        let (mut vertices, mut indices) = crooked_sheet(8);
        let first = u32::try_from(vertices.len()).expect("a small count");
        vertices.extend((0..3).map(|_| vertex([5.0, 5.0, 5.0], WHITE, 1)));
        indices.extend([first, first + 1, first + 2]);
        let derived = derived(&vertices, &indices, &[0.5, 0.25]).expect("derived");
        for (level, kept) in &derived.levels {
            let point: Vec<_> = level.iter().filter(|vertex| vertex.bone == 1).collect();
            assert_eq!(point.len(), 3);
            assert!(point.iter().all(|vertex| vertex.position == [5.0; 3]));
            assert!(kept.len() < indices.len(), "the sheet was simplified");
            assert_eq!(kept.len() % 3, 0);
            let at = kept.len() - 3;
            assert!(kept[at..].iter().all(|&i| level[i as usize].bone == 1), "bones come in order: {kept:?}");
        }
    }

    #[test]
    fn a_face_across_bones_keeps_its_kind_whole_at_every_level() {
        let (mut vertices, indices) = crooked_sheet(6);
        vertices[3].bone = 1;
        let derived = derived(&vertices, &indices, &[0.5, 0.25]).expect("derived");
        assert!(derived.mixed_bone_faces);
        assert_eq!(derived.levels, vec![(vertices.clone(), indices.clone()); 2]);
    }

    #[test]
    fn a_face_whose_corners_differ_in_colour_keeps_each_corners_own_colour_and_shares_none_across_colours() {
        let (red, green, blue) = ([1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]);
        // A triangle of three colours, and a second whose corner stands where the first's red one does, in blue: both
        // corners are the same cell's, and so the same representative.
        let corners =
            [([0.0, 0.0, 0.0], red), ([4.0, 0.0, 0.0], green), ([0.0, 4.0, 0.0], blue), ([0.0, 0.0, 0.0], blue)];
        let vertices: Vec<_> = corners.iter().map(|&(position, color)| vertex(position, color, 0)).collect();
        let more = vertex([-4.0, 0.0, 0.0], red, 0);
        let vertices = [vertices, vec![more, vertex([0.0, -4.0, 0.0], green, 0)]].concat();
        let indices = [0, 1, 2, 3, 2, 4, 3, 4, 5];
        welded(&vertices, &indices, |welded| {
            let piece = welded.piece(&welded.candidate(MAX_GRID));
            let at = |position: [f32; 3]| -> Vec<[f32; 4]> {
                piece.vertices.iter().filter(|vertex| vertex.position == position).map(|vertex| vertex.color).collect()
            };
            let origin = at([0.0, 0.0, 0.0]);
            assert!(origin.contains(&red) && origin.contains(&blue), "{origin:?}");
            assert_eq!(at([4.0, 0.0, 0.0]), [green]);
            for (triangle, source) in piece.triangles.iter().zip(indices.as_chunks::<3>().0) {
                for (&corner, &from) in triangle.iter().zip(source) {
                    let (made, was) = (piece.vertices[corner as usize], vertices[from as usize]);
                    assert_eq!((made.position, made.color), (was.position, was.color));
                }
            }
            let mut keys: Vec<_> = piece
                .vertices
                .iter()
                .map(|v| (v.position.map(f32::to_bits), v.normal.map(f32::to_bits), v.color.map(f32::to_bits)))
                .collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), piece.vertices.len(), "a corner is one position, normal and colour");
        });
    }

    #[test]
    fn representatives_on_a_line_span_no_triangle_and_a_repeat_of_the_same_cells_keeps_the_larger() {
        // Three triangles over six corners, welded in the order 1, 2, 5, 0, 3, 4 as the welded vertices 0 to 5. All
        // three meet cells 0, 1 and 2, the third in the other winding.
        let sheet_at = |far: f32| {
            let at =
                [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, far, 0.0], [2.0, 1.0, 0.0]];
            at.map(|position| vertex(position, WHITE, 0))
        };
        let (indices, cells) = ([1, 2, 5, 0, 3, 4, 1, 5, 2], [0, 1, 2, 0, 1, 2]);
        // Welded vertices 3, 1 and 5 stand at (0, 0), (1, 0) and (2, 0): the cells' representatives on a line.
        welded(&sheet_at(0.0), &indices, |welded| {
            assert_eq!(welded.survivors(&cells, &[3, 1, 5]), Vec::<usize>::new());
            assert_eq!(
                welded.survivors(&cells, &[0, 1, 2]),
                [0, 2],
                "the first of two of the same area; the other winding stays"
            );
        });
        welded(&sheet_at(-1.0), &indices, |welded| {
            assert_eq!(welded.survivors(&cells, &[0, 1, 2]), [1, 2], "the larger of two of one winding");
        });
    }

    #[test]
    fn a_vertex_that_is_not_finite_refuses_the_mesh_as_broken() {
        let (vertices, indices) = crooked_sheet(2);
        for spoil in [
            |v: &mut MorkActorVertex| v.position[1] = f32::NAN,
            |v: &mut MorkActorVertex| v.position[0] = f32::INFINITY,
            |v: &mut MorkActorVertex| v.normal[2] = f32::NEG_INFINITY,
        ] {
            let mut spoiled = vertices.clone();
            spoil(&mut spoiled[4]);
            match derived(&spoiled, &indices, &[0.5]) {
                Err(LoadError::Broken(why)) => assert!(why.contains("vertex 4"), "{why}"),
                other => panic!("a broken mesh is refused: {other:?}"),
            }
        }
        assert_eq!(derived(&vertices, &indices, &[]).expect("no levels asked").levels, vec![]);
    }

    #[test]
    fn no_levels_asked_for_derive_none_and_still_report_a_face_across_bones() {
        let (vertices, indices) = crooked_sheet(12);
        let none = derived(&vertices, &indices, &[]).expect("derived");
        assert_eq!(none, Derived { levels: vec![], mixed_bone_faces: false });
        let mut across = vertices.clone();
        across[0].bone = 1;
        let across = derived(&across, &indices, &[]).expect("derived");
        assert_eq!(across, Derived { levels: vec![], mixed_bone_faces: true });
    }

    #[test]
    fn deriving_twice_gives_the_same_values() {
        let (vertices, indices) = crooked_sheet(12);
        let keeps = [0.5, 0.25];
        let derive_once = || derived(&vertices, &indices, &keeps).expect("derived");
        assert_eq!(derive_once(), derive_once());
    }
}
