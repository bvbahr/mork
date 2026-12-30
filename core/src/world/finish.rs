//! The finish of blocks that state one (`block::MorkFinish`): each face's share of a panel's tone
//! and dirt, and how far each of its corners slides. All of it follows from place, so that no
//! block has to know its panel's other blocks, a broken block changes no face that does not touch
//! it, and every face at a corner gives it one place.

use super::block::{AIR, MAX_SLIDE_MM, MorkBlockTable, MorkFinish};
use super::coords::EDGE;
use super::light::{CENTRE, Heap, LightVolume, Store, volume_index};
use super::mesh::{AXES, Quad, Slopes};
use crate::actors::arena::Full;
use crate::movement::facets::{ChunkGround, Mark};

/// A corner's slide along the world's axes, in steps of a third of the farthest a corner slides.
type Slide = [i8; 3];

/// The corners of a chunk's voxels, along one axis.
const NODES: usize = EDGE + 1;

/// How many blocks lie between the places a row's border is set; it runs straight between them.
const ROW_SPAN: i32 = 4;

/// The range a hash is spread over, either way, before it is scaled to a kind's slide.
const UNIT: i32 = 1000;

/// The tone and dirt of every finished face seen from afar: the middle one of the seven tones, and none.
const FAR_FINISH: (u8, u8) = (4, 0);

/// What kind of ground was meshed into the chunk, so the finisher pins corners that touch a slope
/// or unmarked natural ground without altering `Mesher` or `Gather`.
pub enum FinishGround<'a, S: Store = Heap> {
    Slopes(&'a Slopes<S>),
    Faceted(&'a ChunkGround),
}

impl<S: Store> Clone for FinishGround<'_, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S: Store> Copy for FinishGround<'_, S> {}

/// Scratch kept between chunk jobs so finishing allocates nothing: which lattice corners of the
/// chunk are held still by an unevenly lit face or an emitted cut facet.
pub struct Finisher<S: Store = Heap> {
    pinned: S::Buf<bool>,
}

impl Finisher {
    pub fn new() -> Self {
        Self::made_in(&Heap).expect("the heap makes any buffer")
    }
}

impl Default for Finisher {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Store> Finisher<S> {
    pub fn made_in(store: &S) -> Result<Self, Full> {
        Ok(Self { pinned: store.buf(NODES * NODES * NODES, false)? })
    }

    /// Applies tone, dirt and (at `level == 0`) corner slides to finished quads in place. Chunks
    /// with no eligible finished quad return before touching `pinned`. From afar faceted ground's faces are joined over
    /// many panels, so all have the middle tone and no dirt (`FAR_FINISH`).
    pub fn finish(
        &mut self,
        volume: &LightVolume<S>,
        ground: FinishGround<'_, S>,
        table: &MorkBlockTable,
        level: usize,
        quads: &mut [Quad],
    ) {
        let any_finished = quads.iter().any(|&q| {
            let eligible = if q.is_facet() { q.facet_cut() } else { q.is_built() };
            eligible && table.finish(q.block()).is_stated()
        });
        if !any_finished {
            return;
        }
        if level == 0 {
            self.pin_corners(quads);
        } else if let FinishGround::Faceted(chunk_ground) = ground {
            return finish_far(chunk_ground, table, quads);
        }
        for quad in quads {
            if quad.is_facet() {
                paint_cut_facet(volume, ground, table, quad);
            } else if quad.is_built() {
                self.finish_ordinary(volume, ground, table, level, quad);
            }
        }
    }

    /// Marks every lattice corner touched by an unevenly lit ordinary face (to keep interpolated
    /// light from sliding darker than the sim) or by an emitted cut facet (so adjoining ordinary
    /// wall faces cannot slide shared corners away from a ground-cut wall face).
    fn pin_corners(&mut self, quads: &[Quad]) {
        self.pinned.fill(false);
        for &quad in quads {
            if quad.is_facet() {
                if quad.facet_cut() {
                    let cell = quad.facet_cell();
                    for v in quad.facet_verts() {
                        if v[0].is_multiple_of(64) && v[1].is_multiple_of(64) && v[2].is_multiple_of(64) {
                            let at = [
                                cell[0] * 4 + usize::from(v[0] / 64),
                                cell[1] * 4 + usize::from(v[1] / 64),
                                cell[2] * 4 + usize::from(v[2] / 64),
                            ];
                            self.pinned[node(at)] = true;
                        }
                    }
                }
            } else if quad.is_built() {
                let light = quad.corner(0).light;
                if (1..4).any(|k| quad.corner(k).light != light) {
                    for at in corners(quad) {
                        self.pinned[node(at)] = true;
                    }
                }
            }
        }
    }

    fn finish_ordinary(
        &self,
        volume: &LightVolume<S>,
        ground: FinishGround<'_, S>,
        table: &MorkBlockTable,
        level: usize,
        quad: &mut Quad,
    ) {
        let finish = table.finish(quad.block());
        if !finish.is_stated() {
            return;
        }
        // The block on the exposed plane: a face pointing up an axis lies on its block's far side.
        // Subtracting 1 keeps coarse outer planes on the same panel plane as the fine blocks they
        // replace.
        let axis = quad.face() / 2;
        let mut block = world(volume, quad.origin());
        // A slant's slope counts from its own voxel's floor.
        if quad.face() % 2 == 1 && !(quad.is_slant() && axis == 1) {
            block[axis] -= 1;
        }
        let (tone, dirt) = face_tone_dirt(finish, quad.face(), block);
        if level == 0 && !quad.is_slant() {
            let (_, ua, va) = AXES[axis];
            let slides = corners(*quad).map(|at| {
                let slide = if self.pinned[node(at)] { [0; 3] } else { slide_at(volume, ground, table, at) };
                [slide[ua], slide[va]]
            });
            let any_slide = slides.iter().any(|&s| s != [0, 0]);
            quad.with_finish(tone, dirt, any_slide.then_some(slides));
        } else {
            quad.with_finish(tone, dirt, None);
        }
    }
}

/// Gives every finished face of faceted ground's far mesh one look, joined or not, so that none stands out as a patch.
fn finish_far(ground: &ChunkGround, table: &MorkBlockTable, quads: &mut [Quad]) {
    let (tone, dirt) = FAR_FINISH;
    for quad in quads.iter_mut().filter(|quad| table.finish(quad.block()).is_stated()) {
        if quad.is_built() {
            quad.with_finish(tone, dirt, None);
        } else if quad.is_facet() && built_facet_owner(ground, *quad).is_some() {
            quad.with_facet_finish(tone, dirt);
        }
    }
}

/// Paints tone and dirt onto a cut built facet so wall faces clipped by faceted ground keep the
/// same panel look as adjoining ordinary faces; natural facets stay unfinished.
fn paint_cut_facet<S: Store>(
    volume: &LightVolume<S>,
    ground: FinishGround<'_, S>,
    table: &MorkBlockTable,
    quad: &mut Quad,
) {
    let FinishGround::Faceted(chunk_ground) = ground else {
        return;
    };
    let finish = table.finish(quad.block());
    if !finish.is_stated() {
        return;
    }
    let Some(owner) = built_facet_owner(chunk_ground, *quad) else {
        return;
    };
    let (tone, dirt) = face_tone_dirt(finish, quad.face(), world(volume, owner));
    quad.with_facet_finish(tone, dirt);
}

/// The voxel a cut facet is of, if something built stands there.
fn built_facet_owner(ground: &ChunkGround, quad: Quad) -> Option<[usize; 3]> {
    let owner = if quad.facet_cut() { cut_facet_owner(quad) } else { None };
    owner.filter(|&owner| ground.mark(owner).is_some())
}

/// Recovers the chunk-local owner voxel `[x, y, z]` of a cut facet (`Quad::facet_cut`): all three
/// vertices lie on the owner's face plane, and the triangle's centroid lies strictly inside the
/// owner's unit span on both tangent axes. A piece of a slant's slope lies in no such plane, and its
/// centroid within its owner.
fn cut_facet_owner(quad: Quad) -> Option<[usize; 3]> {
    let cell = quad.facet_cell();
    let verts = quad.facet_verts();
    let face = quad.face();
    let axis = face / 2;
    let positive = face % 2 == 1;
    let middle =
        |a: usize| cell[a] * 4 + (usize::from(verts[0][a]) + usize::from(verts[1][a]) + usize::from(verts[2][a])) / 192;
    if verts.iter().any(|v| v[axis] != verts[0][axis]) {
        return Some([0, 1, 2].map(middle));
    }
    if !verts[0][axis].is_multiple_of(64) {
        return None;
    }
    let plane = cell[axis] * 4 + usize::from(verts[0][axis] / 64);
    let normal_coord = if positive { plane.checked_sub(1)? } else { plane };
    let owner: [usize; 3] = std::array::from_fn(|a| if a == axis { normal_coord } else { middle(a) });
    owner.iter().all(|&c| c < EDGE).then_some(owner)
}

/// The `(tone, dirt)` pair of a block's face from its panel (`tone` in `1..=7`, `dirt` in `0..=3`).
fn face_tone_dirt(finish: MorkFinish, face: usize, block: [i32; 3]) -> (u8, u8) {
    let panel = panel(finish, face, block);
    let tone = 1 + hash(&[panel, 1]) % 7;
    let soiled = hash(&[panel, 2]) % 100 < u32::from(finish.dirt_percent);
    let dirt = if soiled { 1 + hash(&[panel, 3]) % 3 } else { 0 };
    (tone as u8, dirt as u8)
}

/// The panel of a block's face, as a number of its place: rows by world height, the same all
/// round, and joints along each row that follow from the row, the side, the plane and the finish's seed.
fn panel(finish: MorkFinish, face: usize, block: [i32; 3]) -> i32 {
    let seed = finish.seed.cast_signed();
    let [x, y, z] = block;
    let axis = face / 2;
    let (mut along, mut up) = match axis {
        0 => (z, y),
        1 => (x, z),
        _ => (x, y),
    };
    if finish.upright != 0 && axis != 1 {
        (along, up) = (up, along);
    }
    let row = run(up, finish.rows, &[seed, 4]);
    let plane = block[axis];
    let offset = hash(&[seed, face as i32, plane, row, 5]) % u32::from(finish.panel[0] + finish.panel[1]);
    let joint = run(along + offset as i32, finish.panel, &[seed, face as i32, plane, row, 6]);
    hash(&[seed, face as i32, plane, row, joint]) as i32
}

/// Which run of `lengths` cells, from a shortest to a longest, `at` lies in: the line is cut in
/// pairs of runs that hold the shortest and longest together, each pair split where `key` and the
/// pair say.
fn run(at: i32, [short, long]: [u8; 2], key: &[i32]) -> i32 {
    let (short, long) = (i32::from(short), i32::from(long));
    let pair = at.div_euclid(short + long);
    let split = short + (hash(&[hash(key) as i32, pair]) % (long - short + 1) as u32) as i32;
    2 * pair + i32::from(at.rem_euclid(short + long) >= split)
}

/// Which world axes a corner surrounded by the 8 cell occupancies `full` may slide along without
/// leaving the true surface: every pair of cells across the axis must agree, and the corner must
/// lie on a surface (not all empty or all full).
fn free_axes(full: [bool; 8]) -> [bool; 3] {
    if full == [false; 8] || full == [true; 8] {
        return [false; 3];
    }
    std::array::from_fn(|axis| (0..8).all(|c| full[c] == full[c ^ (1 << axis)]))
}

/// The slide of the chunk's corner at local `at`: none on the chunk's border or where it touches a
/// slope, unmarked natural ground, or a block without a finish; along an axis only where the
/// surface goes on flat both ways, rounded once downward in world axes.
fn slide_at<S: Store>(
    volume: &LightVolume<S>,
    ground: FinishGround<'_, S>,
    table: &MorkBlockTable,
    at: [usize; 3],
) -> Slide {
    if at.iter().any(|&c| c == 0 || c == EDGE) {
        return [0; 3];
    }
    let mut full = [false; 8];
    let mut amplitude = u8::MAX;
    for (c, occupied) in full.iter_mut().enumerate() {
        let local: [usize; 3] = std::array::from_fn(|i| at[i] + ((c >> i) & 1) - 1);
        match ground {
            FinishGround::Slopes(slopes) => {
                if slopes.has_slope(local) {
                    return [0; 3];
                }
            }
            FinishGround::Faceted(chunk_ground) => {
                match chunk_ground.mark(local) {
                    // A shape's corners stay where it is stood on.
                    Some(Mark::Shaped(_)) => return [0; 3],
                    None if chunk_ground.holds_ground(local) => return [0; 3],
                    _ => {}
                }
            }
        }
        let id = volume.id(volume_index(CENTRE + local[0], CENTRE + local[1], CENTRE + local[2]));
        if id == AIR {
            continue;
        }
        let finish = table.finish(id);
        if !finish.is_stated() {
            return [0; 3];
        }
        *occupied = true;
        amplitude = amplitude.min(finish.slide_mm);
    }
    let free = free_axes(full);
    if !free.iter().any(|&ok| ok) {
        return [0; 3];
    }
    let [x, y, z] = world(volume, at);
    std::array::from_fn(|axis| {
        if !free[axis] {
            return 0;
        }
        let spread = if axis == 1 { row_border(x, y, z) } else { spread(&[x, y, z, axis as i32]) };
        step(spread, amplitude)
    })
}

/// How far a row's border stands off its place at corner `x`, `y`, `z`: set every `ROW_SPAN`
/// blocks along the ground and straight between, so that a course's edge is a long slant.
fn row_border(x: i32, y: i32, z: i32) -> i32 {
    let (cx, fx) = (x.div_euclid(ROW_SPAN), x.rem_euclid(ROW_SPAN));
    let (cz, fz) = (z.div_euclid(ROW_SPAN), z.rem_euclid(ROW_SPAN));
    let set = |dx: i32, dz: i32| spread(&[cx + dx, y, cz + dz, 1]);
    let near = set(0, 0) * (ROW_SPAN - fx) + set(1, 0) * fx;
    let far = set(0, 1) * (ROW_SPAN - fx) + set(1, 1) * fx;
    (near * (ROW_SPAN - fz) + far * fz) / (ROW_SPAN * ROW_SPAN)
}

/// A number within `UNIT` either way.
fn spread(key: &[i32]) -> i32 {
    (hash(key) % (2 * UNIT as u32 + 1)) as i32 - UNIT
}

/// `spread` of a kind's slide of `amplitude_mm`, rounded to the face's steps and capped downward so
/// a slide never passes what the block states: once, in the world's axes, so every face at the
/// corner reads the same.
fn step(spread: i32, amplitude_mm: u8) -> i8 {
    let micrometres = spread.abs() * i32::from(amplitude_mm);
    let step = i32::from(MAX_SLIDE_MM) * UNIT;
    let within = i32::from(amplitude_mm) * 3 / i32::from(MAX_SLIDE_MM);
    let steps = ((micrometres * 3 + step / 2) / step).min(within);
    (steps * spread.signum()) as i8
}

fn hash(key: &[i32]) -> u32 {
    let mixed = key.iter().fold(0x9e37_79b9_7f4a_7c15_u64, |h, &k| {
        let h = (h ^ u64::from(k.cast_unsigned())).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^ (h >> 29)
    });
    let mixed = mixed.wrapping_mul(0x94d0_49bb_1331_11eb);
    (mixed >> 32) as u32
}

/// The chunk's local `at` in the world's voxels.
fn world<S: Store>(volume: &LightVolume<S>, at: [usize; 3]) -> [i32; 3] {
    let centre = volume.centre();
    let base = [centre.x, centre.y, centre.z];
    std::array::from_fn(|i| base[i] * EDGE as i32 + at[i] as i32)
}

/// The quad's corners in the chunk, in its order.
fn corners(quad: Quad) -> [[usize; 3]; 4] {
    let (_, ua, va) = AXES[quad.face() / 2];
    let (w, h) = quad.size();
    [(0, 0), (w, 0), (w, h), (0, h)].map(|(u, v)| {
        let mut at = quad.origin();
        at[ua] += u;
        at[va] += v;
        at
    })
}

fn node([x, y, z]: [usize; 3]) -> usize {
    x + NODES * (z + NODES * y)
}

#[cfg(test)]
mod tests;
