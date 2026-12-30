//! The near mesh's solids that fill no cube (`SolidShape`): a slant's slope, its cut sides and its whole faces, and
//! the thin box of a post or a panel.
//!
//! What is left out goes by how much of a shared side each voxel covers (`shape::Cover`). A face is left out where the
//! voxel across covers its side whole, or where both cover the same half.
//!
//! Against unmarked natural ground a cut side is drawn whole, and the ground's own cut (`Ctx::shows_a_cut`) whole
//! against it: the two lie in one plane and look opposite ways, so each is seen where the other is not and nothing is
//! open between them. A slant's edges on the voxel lattice are split where the ground's facets put a corner on them,
//! as a cube's are.

use super::super::{AXES, Corner, Quad, STEP, brighter, corners};
use super::joined::{Lights, SQUARE};
use super::{Ctx, FACE_DIR, Vert, corner_depth, corner_vert, cross_int, face_quad_pts, mark_at};
use crate::movement::facets::{CELL_VOXELS, Mark};
use crate::world::block::{AIR, Facing, MorkBlockId};
use crate::world::coords::VoxelPos;
use crate::world::ground::HeldSides;
use crate::world::light::{Gather, LightVolume, Store};
use crate::world::shape::{Cover, PARTS, SolidShape};
use crate::world::slope::RISE_ONE;

/// The volume's step toward `face`.
const fn toward(face: usize) -> isize {
    if face % 2 == 1 { STEP[face / 2] } else { -STEP[face / 2] }
}

/// How much of its side `face` the voxel at `v` covers.
pub(super) fn cover<S: Store>(volume: &LightVolume<S>, v: usize, face: usize) -> Cover {
    Cover::of(volume.opaque(v), volume.shape(v), face)
}

/// Whether the voxel at `front` covers the whole side it shares with the voxel that has it across `face`.
pub(super) fn covers_whole<S: Store>(volume: &LightVolume<S>, front: usize, face: usize) -> bool {
    cover(volume, front, face ^ 1).is_whole()
}

/// Whether the face of the cube at `voxel` toward `front`, across `face`, is seen (`mesh::shows`, among shapes).
pub(super) fn shows_whole<S: Store>(volume: &LightVolume<S>, voxel: usize, front: usize, face: usize) -> bool {
    let block = volume.id(voxel);
    let same_cube = volume.id(front) == block && volume.shape(voxel).is_none() && volume.shape(front).is_none();
    block != AIR && volume.ladder(voxel).is_none() && !same_cube && !covers_whole(volume, front, face)
}

/// The light of the voxel at `v`; none for a shut one.
fn open_light<S: Store>(volume: &LightVolume<S>, v: usize) -> Option<u8> {
    (!volume.opaque(v)).then(|| volume.light(v))
}

fn both(a: Option<u8>, b: Option<u8>) -> Option<u8> {
    match (a, b) {
        (Some(a), Some(b)) => Some(brighter(a, b)),
        (one, other) => one.or(other),
    }
}

/// The light a slope at `v` that rises toward `uphill` is seen in: the brighter of the open voxels over and before it.
fn slope_light<S: Store>(volume: &LightVolume<S>, v: usize, uphill: Facing) -> Option<u8> {
    let over = v.wrapping_add_signed(STEP[1]);
    let before = v.wrapping_sub_signed(toward(uphill.face()));
    both(open_light(volume, over), open_light(volume, before))
}

/// What a corner sees of the voxel at `v`: its own light if it is open, and if it is a slant that rises as the slope
/// beside it does, the light of its slope.
fn seen_light<S: Store>(volume: &LightVolume<S>, v: usize, uphill: Facing) -> Option<u8> {
    if volume.shape(v) == Some(SolidShape::Slant(uphill)) {
        slope_light(volume, v, uphill)
    } else {
        open_light(volume, v)
    }
}

/// The light a face toward the voxel at `front` is seen in from there: its own, or where a slant fills it, whose slope
/// leaves the face open, its slope's.
pub(super) fn front_light<S: Store>(volume: &LightVolume<S>, front: usize) -> Option<u8> {
    match volume.shape(front) {
        Some(SolidShape::Slant(uphill)) => slope_light(volume, front, uphill),
        _ => open_light(volume, front),
    }
}

fn occlusion(side_a: bool, side_b: bool, diagonal: bool) -> u8 {
    if side_a && side_b { 0 } else { 3 - u8::from(side_a) - u8::from(side_b) - u8::from(diagonal) }
}

/// The corners of a whole or half face toward the voxel at `front` (`mesh::corners`). Where that is a slant, shut to
/// light, the face is seen over its slope, in the light its slope is seen in.
pub(super) fn face_corners<S: Store>(volume: &LightVolume<S>, front: usize, (du, dv): (isize, isize)) -> [Corner; 4] {
    let Some(SolidShape::Slant(uphill)) = volume.shape(front) else {
        return corners(volume, front, (du, dv));
    };
    let own = slope_light(volume, front, uphill).unwrap_or(0);
    let coplanar = Some(SolidShape::Slant(uphill));
    [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(cu, cv): (isize, isize)| {
        let side_u = front.wrapping_add_signed(cu * du);
        let side_v = front.wrapping_add_signed(cv * dv);
        let diagonal = side_u.wrapping_add_signed(cv * dv);
        let [u, v, d] = [side_u, side_v, diagonal].map(|at| seen_light(volume, at, uphill));
        let d = if u.is_some() || v.is_some() { d } else { None };
        let shut = |at| volume.opaque(at) && volume.shape(at) != coplanar;
        Corner {
            light: [u, v, d].into_iter().flatten().fold(own, brighter),
            ao: occlusion(shut(side_u), shut(side_v), shut(diagonal)),
        }
    })
}

/// The corners of the slope at `v` that rises toward `uphill`, in the order of a face up.
///
/// An upper corner lies on the edge between this slope and the next one up, if one goes on in its plane, and a lower
/// one on the edge to the next one down. Both slopes ask the same of the voxels along that edge, so a course's upper
/// corners are lit as the next one's lower ones and no line shows between two. Before the lower slope, over it and
/// over the upper one lie three open voxels in a row, those a cube's corner would see of a wall's; the row beside
/// them gives the light past the slope's side.
fn slope_corners<S: Store>(volume: &LightVolume<S>, v: usize, uphill: Facing) -> [Corner; 4] {
    let (axis, positive) = uphill.direction();
    let up = toward(uphill.face());
    let slant = |at: usize| volume.shape(at) == Some(SolidShape::Slant(uphill));
    let shut = |at: usize| volume.opaque(at) && !slant(at);
    let own = slope_light(volume, v, uphill).unwrap_or(0);
    let corner = |far_z: bool, far_x: bool| {
        let (along, across, side) = if axis == 0 { (far_x, far_z, STEP[2]) } else { (far_z, far_x, STEP[0]) };
        let side = if across { side } else { -side };
        let beside = |at: usize| at.wrapping_add_signed(side);
        let high = along == positive;
        let step = up + STEP[1];
        let (lower, upper) = if high { (v, v.wrapping_add_signed(step)) } else { (v.wrapping_sub_signed(step), v) };
        let over = lower.wrapping_add_signed(STEP[1]);
        // Where no slope goes on, the voxel past the edge stands for what lies before or over it.
        let before = if slant(lower) { lower.wrapping_sub_signed(up) } else { lower };
        let above = if slant(upper) { upper.wrapping_add_signed(STEP[1]) } else { upper };
        let row = [before, over, above];
        // What lies past the edge is seen round the voxel between only.
        let between = !volume.opaque(over);
        let seen = [high || between, true, !high || between];
        let lit = |k: usize| if seen[k] { open_light(volume, row[k]) } else { None };
        let row_light = [lit(0), lit(1), lit(2)];
        // Beside the row, seen from it, or along a slope that goes on past its side: asked of the slope each voxel of
        // the row lies before or over, so that both slopes ask it alike.
        let goes_on = |at: usize| slant(at) && slant(beside(at));
        let lit_past = |k: usize, of: usize| {
            if row_light[k].is_some() || seen[k] && goes_on(of) { open_light(volume, beside(row[k])) } else { None }
        };
        let past = [lit_past(0, lower), lit_past(1, v), lit_past(2, upper)];
        // And the voxels beside the two slopes themselves, where they are open.
        let beside_lower = if past[0].or(past[1]).is_some() { open_light(volume, beside(lower)) } else { None };
        let beside_upper = if past[1].or(past[2]).is_some() { open_light(volume, beside(upper)) } else { None };
        let mut light = own;
        for lit in [row_light, past, [beside_lower, beside_upper, None]].as_flattened() {
            light = lit.map_or(light, |lit| brighter(light, lit));
        }
        // A voxel past the lower edge that is no slope lies under the slope's plane, and shades nothing.
        let end = shut(upper) || slant(lower) && shut(beside(lower)) || shut(beside(upper));
        Corner { light, ao: occlusion(volume.opaque(over), volume.opaque(beside(over)), end) }
    };
    // A face up spans z, then x.
    [corner(false, false), corner(true, false), corner(true, true), corner(false, true)]
}

/// Which of the twelve voxels round the slope at `v` a carried light in them reaches it from, a bit each: the shader,
/// which knows a light's levels and nothing of what stands between, asks no other (`slant_level`, client/src/terrain.c).
///
/// They lie in three rows, `v`'s own and the one on either side of it, `v`'s in the middle and the one toward the lower
/// coordinate first. In each, four along the slope: the voxel before the slope one course down, the one over that,
/// which lies before `v`'s own, the one over `v`, and the one over the slope one course up. The rule is
/// `slope_corners`'s, but for the voxels beside the slopes themselves.
fn slope_reach<S: Store>(volume: &LightVolume<S>, v: usize, uphill: Facing) -> u32 {
    let (axis, _) = uphill.direction();
    let up = toward(uphill.face());
    let step = up + STEP[1];
    let side = STEP[2 - axis];
    let slant = |at: usize| volume.shape(at) == Some(SolidShape::Slant(uphill));
    let open = |at: usize| !volume.opaque(at);
    let [lower, upper] = [v.wrapping_sub_signed(step), v.wrapping_add_signed(step)];
    let over = v.wrapping_add_signed(STEP[1]);
    let row = [lower.wrapping_sub_signed(up), v.wrapping_sub_signed(up), over, over.wrapping_add_signed(step)];
    // The slope each lies before or over.
    let of = [lower, v, v, upper];
    // Past the ends of `v`'s own slope only where the plane goes on and nothing stands over the edge.
    let seen = [slant(lower) && open(row[1]), true, true, slant(upper) && open(row[2])];
    (0..4).fold(0, |reached, k| {
        let past = |side: isize| seen[k] && (open(row[k]) || slant(of[k].wrapping_add_signed(side)));
        reached | u32::from(past(-side)) << k | u32::from(seen[k]) << (4 + k) | u32::from(past(side)) << (8 + k)
    })
}

/// For the light check, by the volume it floods itself: the brightest light a corner of the slope at `v` is drawn in,
/// and which carried light reaches it (`slope_reach`).
pub(crate) fn slope_seen<S: Store>(volume: &LightVolume<S>, v: usize, uphill: Facing) -> (u8, u32) {
    let light = slope_corners(volume, v, uphill).iter().fold(0, |light, corner| brighter(light, corner.light));
    (light, slope_reach(volume, v, uphill))
}

/// And the brightest a corner of the face across `axis` from the slant at `front` is drawn in.
pub(crate) fn face_seen<S: Store>(volume: &LightVolume<S>, front: usize, axis: usize) -> u8 {
    let across = (STEP[(axis + 1) % 3], STEP[(axis + 2) % 3]);
    face_corners(volume, front, across).iter().fold(0, |light, corner| brighter(light, corner.light))
}

/// And the light over the slant at `front` or before it, the least any corner of such a face is drawn in; none where
/// both are shut.
pub(crate) fn slant_light<S: Store>(volume: &LightVolume<S>, front: usize) -> Option<u8> {
    front_light(volume, front)
}

/// One corner of a slope or a cut side, before it is known whether the ground splits its edges.
#[derive(Clone, Copy)]
struct Rim {
    at: [i32; 3],
    light: u8,
}

impl<S: Store, F: Fn(VoxelPos, &HeldSides<'_>) -> MorkBlockId> Ctx<'_, S, F> {
    /// Whether voxel `p`, by the chunk's corner, is or may be unmarked natural ground, whose facets can put a corner
    /// on an edge it touches.
    fn may_split(&self, p: [i32; 3]) -> bool {
        let outside = (0..3).filter(|&k| !(0..16).contains(&p[k])).count();
        outside > 1 || matches!(mark_at(self.ground, &self.adj, p), (true, None))
    }

    /// Where natural ground splits the edge from `a` to `b` of voxel `v`'s cell, the edge touching the voxels `around`.
    fn split_edge(&self, cell_d: &[i16; 8], a: [i32; 3], b: [i32; 3], around: [[i32; 3]; 3]) -> Option<Vert> {
        let (da, db) = (corner_depth(cell_d, a), corner_depth(cell_d, b));
        if (da > 0) == (db > 0) || !around.into_iter().any(|p| self.may_split(p)) {
            return None;
        }
        let split = cross_int(a, da, b, db);
        (split.q != corner_vert(a).q && split.q != corner_vert(b).q).then_some(split)
    }

    /// Draws the polygon `rim`, seen counter-clockwise, as facets if natural ground splits any of its edges; whether it
    /// did. `around` gives the three other voxels an edge touches, none for one off the voxel lattice, and `piece` packs
    /// a triangle with its corners' light.
    fn emit_split(
        &self,
        cell_d: &[i16; 8],
        rim: &[Rim],
        around: impl Fn(usize) -> Option<[[i32; 3]; 3]>,
        piece: impl Fn([[u16; 3]; 3], [u8; 3]) -> Quad,
        out: &mut impl Gather<Quad>,
    ) -> bool {
        // Four corners at most, and a split an edge.
        let mut ring = [([0u16; 3], 0u8); 8];
        let mut len = 0;
        let mut pivot = None;
        for (i, from) in rim.iter().enumerate() {
            let to = rim[(i + 1) % rim.len()];
            ring[len] = (corner_vert(from.at).q, from.light);
            len += 1;
            if let Some(split) = around(i).and_then(|around| self.split_edge(cell_d, from.at, to.at, around)) {
                ring[len] = (split.q, brighter(from.light, to.light));
                pivot = pivot.or(Some(len));
                len += 1;
            }
        }
        // From a split, so that no triangle has all its corners on one edge.
        let Some(pivot) = pivot else { return false };
        let at = |k: usize| ring[(pivot + k) % len];
        for k in 1..len - 1 {
            let [a, b, c] = [at(0), at(k), at(k + 1)];
            out.push(piece([a.0, b.0, c.0], [a.1, b.1, c.1]));
        }
        true
    }

    /// Draws the solid `shape` of the voxel `v`, at `vol_v` in the volume.
    pub(super) fn emit_shape(
        &self,
        cell: [usize; 3],
        cell_d: &[i16; 8],
        (v, vol_v): ([usize; 3], usize),
        shape: SolidShape,
        out: &mut impl Gather<Quad>,
    ) {
        match shape {
            SolidShape::Slant(uphill) => {
                let back = uphill.face();
                self.emit_whole(cell, cell_d, (v, vol_v), 2, out);
                self.emit_whole(cell, cell_d, (v, vol_v), back, out);
                self.emit_slope(cell, cell_d, (v, vol_v), uphill, out);
                let across = 2 * (2 - back / 2);
                for face in [across, across + 1] {
                    self.emit_cut_side(cell, cell_d, (v, vol_v), uphill, face, out);
                }
            }
            // The leaf of a door: too thin to be seen from afar, and nothing behind it is left out for it.
            SolidShape::Panel(_) if self.far => {}
            SolidShape::Post | SolidShape::Panel(_) => self.emit_thin(cell, cell_d, (v, vol_v), shape, out),
        }
    }

    fn emit_slope(
        &self,
        cell: [usize; 3],
        cell_d: &[i16; 8],
        (v, vol_v): ([usize; 3], usize),
        uphill: Facing,
        out: &mut impl Gather<Quad>,
    ) {
        let (axis, positive) = uphill.direction();
        let back = FACE_DIR[uphill.face()];
        let block = self.volume.id(vol_v);
        let lit = slope_corners(self.volume, vol_v, uphill);
        let reached = slope_reach(self.volume, vol_v, uphill);
        let voxel = v.map(|c| c as i32);
        let far = (v[axis] % 4) as i32 + 1;
        // The top's own order goes round it from (0, 0) by z first, which is counter-clockwise from above.
        let base = [0, 1, 2].map(|k| (v[k] % 4) as i32);
        let place = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(z, x)| {
            let mut at = [base[0] + x, base[1], base[2] + z];
            at[1] += i32::from((at[axis] == far) == positive);
            at
        });
        let rim: [Rim; 4] = std::array::from_fn(|k| Rim { at: place[k], light: lit[k].light });
        let around = |i: usize| {
            let (a, b) = (place[i], place[(i + 1) % 4]);
            (a[1] == b[1]).then(|| {
                // The upper edge lies against the voxel uphill and the two above, the lower one mirrored.
                let sign = if a[1] > base[1] { 1 } else { -1 };
                let along = [0, 1, 2].map(|k| voxel[k] + sign * back[k]);
                let level = [voxel[0], voxel[1] + sign, voxel[2]];
                [along, level, [along[0], level[1], along[2]]]
            })
        };
        let piece = |verts, lights| Quad::slope_piece(cell, verts, block, (uphill, reached), lights);
        if !self.emit_split(cell_d, &rim, around, piece, out) {
            out.push(Quad::slope(v, block, uphill, reached, lit));
        }
    }

    /// The half of a slant's side `face` under its slope.
    fn emit_cut_side(
        &self,
        cell: [usize; 3],
        cell_d: &[i16; 8],
        (v, vol_v): ([usize; 3], usize),
        uphill: Facing,
        face: usize,
        out: &mut impl Gather<Quad>,
    ) {
        let front = vol_v.wrapping_add_signed(toward(face));
        if [Cover::Whole, Cover::Half(uphill)].contains(&self.across(cell_d, v, front, face)) {
            return;
        }
        let (axis, ua, va) = AXES[face / 2];
        let block = self.volume.id(vol_v);
        let mut lit = face_corners(self.volume, front, (STEP[ua], STEP[va]));
        let (_, positive) = uphill.direction();
        let rises = if positive { [0, RISE_ONE as u8] } else { [RISE_ONE as u8, 0] };
        // The corners of the side in its own order: its level axis, and whether it is an upper one.
        let level = 3 - axis - 1;
        let place = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(u, w)| {
            let mut at = [0; 3];
            at[ua] = u;
            at[va] = w;
            at
        });
        let high = |k: usize| (place[k][level] == 1) == positive;
        let base = [0, 1, 2].map(|k| (v[k] % 4) as i32);
        let mut rim = [Rim { at: [0; 3], light: 0 }; 3];
        let mut len = 0;
        for k in 0..4 {
            if place[k][1] == 1 && !high(k) {
                // Lies on the lower corner under it, whose light it takes.
                let under = (0..4).find(|&j| place[j][level] == place[k][level] && place[j][1] == 0);
                lit[k] = lit[under.expect("each upper corner has one under it")];
                continue;
            }
            let mut at = [0, 1, 2].map(|c| base[c] + place[k][c]);
            at[axis] = base[axis] + (face % 2) as i32;
            rim[len] = Rim { at, light: lit[k].light };
            len += 1;
        }
        if face.is_multiple_of(2) {
            rim.swap(1, 2);
        }
        let voxel = v.map(|c| c as i32);
        let out_of = FACE_DIR[face];
        let back = FACE_DIR[uphill.face()];
        let around = |i: usize| {
            let (a, b) = (rim[i].at, rim[(i + 1) % 3].at);
            let beyond = if a[1] == b[1] {
                [0, -1, 0]
            } else if a[level] == b[level] {
                back
            } else {
                return None;
            };
            let to = |by: [i32; 3]| [0, 1, 2].map(|k| voxel[k] + by[k]);
            Some([to(out_of), to(beyond), to([0, 1, 2].map(|k| out_of[k] + beyond[k]))])
        };
        let piece = |verts, lights| Quad::facet(cell, verts, block, face, lights, true);
        if !self.emit_split(cell_d, &rim, around, piece, out) {
            out.push(Quad::riser(v, face, block, rises, lit).of_slant());
        }
    }

    /// How much of the side `face` of `v` the voxel across it, at `front`, covers. Unmarked natural ground, whose block
    /// is opaque however little of the voxel it fills, covers it where it lies against all of it.
    fn across(&self, cell_d: &[i16; 8], v: [usize; 3], front: usize, face: usize) -> Cover {
        let beside = [0, 1, 2].map(|k| v[k] as i32 + FACE_DIR[face][k]);
        if !matches!(mark_at(self.ground, &self.adj, beside), (true, None)) {
            cover(self.volume, front, face ^ 1)
        } else if face_quad_pts(v, face).iter().all(|&p| corner_depth(cell_d, p) > 0) {
            Cover::Whole
        } else {
            Cover::Open
        }
    }

    /// The lights of the side `face` of the post at `v`, at `vol_v` in the volume, which is seen in its own voxel.
    fn post_lights(&self, vol_v: usize, face: usize) -> u32 {
        let (_, ua, va) = AXES[face / 2];
        u32::from_le_bytes(corners(self.volume, vol_v, (STEP[ua], STEP[va])).map(|corner| corner.light))
    }

    /// How many posts, from the one at `v` up, a far mesh draws as one: those of one block in one cell, as a facet spans
    /// no more, where the lights of all four sides go on straight, so that a corner is on both sides of an edge or on
    /// neither. None if a post below has this one's sides drawn.
    fn post_run(&self, v: [usize; 3], vol_v: usize) -> Option<usize> {
        const SIDES: [usize; 4] = [0, 1, 4, 5];
        let own = v[1] % CELL_VOXELS;
        let at = |k: usize| vol_v.wrapping_add_signed((k as isize - own as isize) * STEP[1]);
        let is_alike = |k: usize| {
            let voxel = [v[0], v[1] - own + k, v[2]];
            matches!(self.ground.mark(voxel), Some(Mark::Shaped(SolidShape::Post)))
                && self.volume.id(at(k)) == self.volume.id(vol_v)
        };
        let mut first = 0;
        loop {
            let planes = SIDES.map(|face| is_alike(first).then(|| Lights::of(self.post_lights(at(first), face)))?);
            let goes_on = |len: usize| {
                is_alike(first + len)
                    && SIDES.into_iter().zip(planes).all(|(face, planes)| {
                        let above = if AXES[face / 2].2 == 1 { [0, len] } else { [len, 0] };
                        planes.is_some_and(|planes| planes.go_on(above, self.post_lights(at(first + len), face)))
                    })
            };
            let len = 1 + (1..CELL_VOXELS - first).take_while(|&len| goes_on(len)).count();
            if first == own {
                return Some(len);
            }
            first += len;
            if first > own {
                return None;
            }
        }
    }

    /// The box of a post or a panel. A side on its voxel's own is left out where what is across covers it.
    fn emit_thin(
        &self,
        cell: [usize; 3],
        cell_d: &[i16; 8],
        (v, vol_v): ([usize; 3], usize),
        shape: SolidShape,
        out: &mut impl Gather<Quad>,
    ) {
        let Some([low, high]) = shape.thin() else { return };
        let block = self.volume.id(vol_v);
        let is_joined = self.far && matches!(shape, SolidShape::Post);
        let run = if is_joined { self.post_run(v, vol_v) } else { Some(1) };
        for face in 0..6 {
            let (axis, ua, va) = AXES[face / 2];
            let positive = face % 2 == 1;
            let plane = if positive { high[axis] } else { low[axis] };
            let mut seen_from = vol_v;
            if plane == 0 || plane == PARTS {
                let front = vol_v.wrapping_add_signed(toward(face));
                // Posts go on into each other, and panels against one plane or back to back.
                let goes_on = match shape {
                    SolidShape::Panel(backing) if backing.face() == face => {
                        self.volume.shape(front) == Some(SolidShape::Panel(backing.opposite()))
                    }
                    _ => self.volume.shape(front) == Some(shape),
                };
                if goes_on || self.across(cell_d, v, front, face) == Cover::Whole {
                    continue;
                }
                if !self.volume.opaque(front) {
                    seen_from = front;
                }
            }
            let mut lit = corners(self.volume, seen_from, (STEP[ua], STEP[va])).map(|corner| corner.light);
            let mut high = high;
            if is_joined && axis != 1 {
                let Some(posts) = run else { continue };
                if let Some(lights) = Lights::of(u32::from_le_bytes(lit)) {
                    let up = [ua, va].map(|k| if k == 1 { posts } else { 1 });
                    lit = SQUARE.map(|[u, w]| lights.at([u * up[0], w * up[1]]));
                }
                high[1] += PARTS * (posts as i32 - 1);
            }
            let at = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(u, w)| {
                let mut part = [0; 3];
                part[axis] = plane;
                part[ua] = if u == 1 { high[ua] } else { low[ua] };
                part[va] = if w == 1 { high[va] } else { low[va] };
                [0, 1, 2].map(|k| ((v[k] % 4) * 64 + (part[k] * 64 / PARTS) as usize) as u16)
            });
            for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
                let [b, c] = if positive { [b, c] } else { [c, b] };
                out.push(Quad::facet(cell, [at[a], at[b], at[c]], block, face, [lit[a], lit[b], lit[c]], false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::MORK_SHAPE_SLANT;
    use crate::world::coords::EDGE;
    use crate::world::light::volume_index;
    use crate::world::shape::PackedShape;
    use crate::world::voxel::{RampMode, Voxel};

    /// A slant at the middle of the volume, and the voxels that say what light reaches the two corners on one side of
    /// its slope.
    struct Side {
        volume: LightVolume,
        uphill: Facing,
        v: usize,
        /// The twelve's of `slope_reach` in the slope's own row and in the one past this side.
        lit: [usize; 8],
        /// Those a slope that goes on is asked for: a course down and up, and past the side a course down, beside and up.
        slants: [usize; 5],
        /// The two corners, lower and upper, in `slope_corners`'s order.
        corners: [usize; 2],
        /// The first of `slope_reach`'s bits past this side.
        past: usize,
    }

    impl Side {
        fn new(uphill: Facing, high_side: bool) -> Self {
            let (axis, positive) = uphill.direction();
            let v = volume_index(EDGE + 8, EDGE + 8, EDGE + 8);
            let up = toward(uphill.face());
            let step = up + STEP[1];
            let side = if high_side { STEP[2 - axis] } else { -STEP[2 - axis] };
            let at = |by: isize| v.wrapping_add_signed(by);
            let row = [-step - up, -up, STEP[1], STEP[1] + step];
            let corner = |high: bool| {
                let far_along = high == positive;
                let (far_z, far_x) = if axis == 0 { (high_side, far_along) } else { (far_along, high_side) };
                [(false, false), (true, false), (true, true), (false, true)]
                    .iter()
                    .position(|&corner| corner == (far_z, far_x))
                    .expect("one of the four")
            };
            Self {
                volume: LightVolume::new(),
                uphill,
                v,
                lit: std::array::from_fn(|k| at(row[k % 4] + if k < 4 { 0 } else { side })),
                slants: [-step, step, side - step, side, side + step].map(at),
                corners: [corner(false), corner(true)],
                past: if high_side { 8 } else { 0 },
            }
        }

        fn slant(&self) -> PackedShape {
            let any = 1;
            PackedShape::new(MORK_SHAPE_SLANT, Voxel::new(any, RampMode::Faced(self.uphill)).expect("a word").bits())
        }

        /// Lays the `n`th arrangement: each of `lit` open or shut, each of `slants` open, shut or a slant that rises as
        /// this one does.
        fn lay(&mut self, mut n: usize) {
            let slant = self.slant();
            self.volume.set(self.v, slant, true, 0);
            for at in self.lit {
                self.volume.set(at, PackedShape::CUBE, n % 2 == 1, 0);
                n /= 2;
            }
            for at in self.slants {
                self.volume.set(at, if n % 3 == 2 { slant } else { PackedShape::CUBE }, !n.is_multiple_of(3), 0);
                n /= 3;
            }
        }

        /// Which of `lit` light the lower and the upper corner, a bit each, when a light stands there, and when one is
        /// carried there: what the shader takes for each of the two (`slant_level`, client/src/terrain.c).
        fn lights(&mut self) -> [[u32; 2]; 2] {
            let mut stands = [0; 2];
            for (k, at) in self.lit.into_iter().enumerate() {
                if self.volume.opaque(at) {
                    continue;
                }
                self.volume.set(at, PackedShape::CUBE, false, 9);
                let corners = slope_corners(&self.volume, self.v, self.uphill);
                self.volume.set(at, PackedShape::CUBE, false, 0);
                for (seen, corner) in stands.iter_mut().zip(self.corners) {
                    *seen |= u32::from(corners[corner].light > 0) << k;
                }
            }
            // No light is in a shut voxel, whatever its bit says.
            let open = (0..8).fold(0, |open, k| open | u32::from(!self.volume.opaque(self.lit[k])) << k);
            let reached = slope_reach(&self.volume, self.v, self.uphill);
            let reached = (reached >> 4 & 15 | (reached >> self.past & 15) << 4) & open;
            [stands, [reached & 0x77, reached & 0xee]]
        }
    }

    /// A corner of a slope takes a carried light's level from just the voxels it would take a standing light's from,
    /// each corner for itself, however the voxels that say so are filled: 2^8 * 3^5 arrangements a side of the slope, for
    /// both sides and the four ways it rises. A corner asks nothing of the other side's voxels, nor does its share of
    /// the twelve bits.
    #[test]
    fn a_carried_light_reaches_each_corner_of_a_slope_as_a_standing_one_does() {
        const ARRANGEMENTS: usize = (1 << 8) * 243;
        for (turns, high_side) in (0..4).flat_map(|turns| [false, true].map(|high| (turns, high))) {
            let mut side = Side::new(Facing::of_turns(turns).expect("a quarter"), high_side);
            let mut reached = [0, 0xff];
            for n in 0..ARRANGEMENTS {
                side.lay(n);
                let [stands, carried] = side.lights();
                assert_eq!(stands, carried, "arrangement {n}, turns {turns}, side {high_side}: lower and upper corner");
                reached = [reached[0] | stands[0] | stands[1], reached[1] & (stands[0] | stands[1])];
            }
            assert_eq!(reached, [0xff, 0], "each voxel lights the slope in some arrangement and in some does not");
        }
    }

    /// The voxel before a slope and the one beside that shut, and the one over the slope open: a light past the side of
    /// that one, round which it sees the slope, lights the lower corner on its side as well, standing or carried.
    #[test]
    fn a_light_past_the_voxel_over_a_slope_lights_its_lower_corner_too() {
        let mut side = Side::new(Facing::of_turns(1).expect("+x"), true);
        // Shut: `lit`'s before the slope, and that past the side.
        side.lay(1 << 1 | 1 << 5);
        let past_over = 1 << 6;
        for lights in side.lights() {
            assert!(lights[0] & lights[1] & past_over != 0, "{lights:?}");
        }
    }
}
