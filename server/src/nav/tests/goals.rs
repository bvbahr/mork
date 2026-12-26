//! A pursuer's goal is looked up once and kept: how many lookups that costs, and that the kept answer is the one
//! a fresh lookup gives, whatever changed under it.

use std::collections::BTreeMap;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{Ladders, Solids};
use mork_core::world::ChunkPos;
use mork_core::world::block::Facing;
use mork_core::world::coords::VOXEL_METRES;

use super::{GROUND, habitus_of, zombie, zombie_class};
use crate::actors::ActorHandle;
use crate::nav::{BodyClass, CellRef, Held, Places, Plan, Routes, Want};

/// Voxel solidity over a `Land`'s grid: a dense bitset inside the unshifted box and a map outside it.
pub(super) struct Edits {
    dims: [i32; 3],
    bits: Vec<u8>,
    extra: BTreeMap<[i32; 3], bool>,
}

impl Edits {
    fn of(extent: [i32; 3]) -> Self {
        let dims = extent.map(|n| n * 16);
        let voxels = usize::try_from(dims[0] * dims[1] * dims[2]).expect("a test grid");
        let mut bits = vec![0u8; voxels.div_ceil(8)];
        let solid_layers = GROUND.clamp(0, dims[1]);
        let solid_voxels = usize::try_from(solid_layers * dims[2] * dims[0]).expect("a test grid");
        bits[..solid_voxels / 8].fill(0xFF);
        Self { dims, bits, extra: BTreeMap::new() }
    }

    fn index(&self, voxel: [i32; 3]) -> Option<usize> {
        let [dx, dy, dz] = self.dims;
        if (0..dx).contains(&voxel[0]) && (0..dy).contains(&voxel[1]) && (0..dz).contains(&voxel[2]) {
            usize::try_from((voxel[1] * dz + voxel[2]) * dx + voxel[0]).ok()
        } else {
            None
        }
    }

    pub(super) fn insert(&mut self, voxel: [i32; 3], solid: bool) {
        if let Some(index) = self.index(voxel) {
            let mask = 1u8 << (index & 7);
            if solid {
                self.bits[index >> 3] |= mask;
            } else {
                self.bits[index >> 3] &= !mask;
            }
        } else {
            self.extra.insert(voxel, solid);
        }
    }

    fn solid(&self, voxel: [i32; 3]) -> bool {
        if let Some(index) = self.index(voxel) {
            (self.bits[index >> 3] >> (index & 7)) & 1 != 0
        } else {
            self.extra.get(&voxel).copied().unwrap_or(voxel[1] < GROUND)
        }
    }
}

/// Ground solid below `GROUND` with voxels changed by edits, over the chunks held: what is not held is solid, as
/// residency has it.
pub(super) struct Land {
    extent: [i32; 3],
    origin_x: i32,
    pub(super) places: Vec<Option<ChunkPos>>,
    pub(super) edits: Edits,
}

impl Land {
    /// The chunks of `extent` from the origin, all held.
    pub(super) fn of(extent: [i32; 3]) -> Self {
        let mut places = Vec::new();
        for y in 0..extent[1] {
            for z in 0..extent[2] {
                for x in 0..extent[0] {
                    places.push(Some(ChunkPos::new(x, y, z)));
                }
            }
        }
        Self { extent, origin_x: 0, places, edits: Edits::of(extent) }
    }

    /// Shifts every held chunk along `x` by `delta`.
    pub(super) fn shift_x(&mut self, delta: i32) {
        self.origin_x += delta;
        for chunk in self.places.iter_mut().flatten() {
            chunk.x += delta;
        }
    }

    /// Gives up `chunk`, and returns the place it held.
    pub(super) fn leave(&mut self, chunk: ChunkPos) -> usize {
        let at = self.slot(chunk).expect("held");
        self.places[at] = None;
        at
    }
}

impl Solids for Land {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        let chunk = ChunkPos::new(voxel[0] >> 4, voxel[1] >> 4, voxel[2] >> 4);
        self.slot(chunk).is_none() || self.edits.solid(voxel)
    }
}

impl Ladders for Land {
    fn ladder(&self, _voxel: [i32; 3]) -> Option<Facing> {
        None
    }
}

impl Places for Land {
    fn slot(&self, chunk: ChunkPos) -> Option<usize> {
        let [ex, ey, ez] = self.extent;
        let x = chunk.x.checked_sub(self.origin_x)?;
        if (0..ex).contains(&x) && (0..ey).contains(&chunk.y) && (0..ez).contains(&chunk.z) {
            let at = usize::try_from((chunk.y * ez + chunk.z) * ex + x).ok()?;
            (self.places[at] == Some(chunk)).then_some(at)
        } else {
            None
        }
    }
}

impl Held for Land {
    fn places(&self) -> usize {
        self.places.len()
    }

    fn chunk_at(&self, place: usize) -> Option<ChunkPos> {
        self.places[place]
    }
}

/// The voxel layer a body on the ground has its feet at.
#[allow(clippy::cast_precision_loss, reason = "a small layer")]
pub(super) const FEET: f32 = GROUND as f32;

/// The position at (`x`, `y`, `z`) in voxels.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a few chunks from the origin")]
pub(super) fn at(x: f32, y: f32, z: f32) -> MorkPosition {
    let chunk = [x, y, z].map(|voxels| (voxels / 16.0).floor() as i32);
    let offset = std::array::from_fn(|axis| ([x, y, z][axis] - (chunk[axis] * 16) as f32) * VOXEL_METRES);
    MorkPosition { chunk, offset }
}

/// Routing over `land` for pursuers that remember the places in `wants`, by actor id.
struct Hunt {
    land: Land,
    routes: Routes,
    wants: Vec<Option<MorkPosition>>,
    tick: u64,
}

impl Hunt {
    fn new(land: Land, wants: Vec<Option<MorkPosition>>) -> Self {
        let plan = Plan::of_bodies(&[zombie_class()], land.places.len());
        let routes = Routes::new(&plan, wants.len());
        Self { land, routes, wants, tick: 0 }
    }

    /// A tick's routing; the lookups it cost.
    fn tick(&mut self) -> u64 {
        let before = self.routes.stats().goal_lookups;
        self.tick += 1;
        let wants = &self.wants;
        self.routes.find_goals(&self.land, self.tick, |id| {
            wants[id].map(|place| Want { kind: 0, target: ActorHandle::NONE, place, at: place })
        });
        self.routes.build(&self.land);
        self.routes.stats().goal_lookups - before
    }

    fn set(&mut self, voxel: [i32; 3], solid: bool) {
        self.land.edits.insert(voxel, solid);
        self.routes.edited(&self.land, voxel);
    }

    fn goal(&self, id: usize) -> Option<CellRef> {
        self.routes.goal_of(id)
    }

    fn fresh(&self, id: usize) -> Option<CellRef> {
        self.wants[id].and_then(|place| self.routes.fresh_goal(&self.land, 0, &place))
    }
}

#[test]
fn pursuers_of_one_place_cost_one_lookup_until_the_ground_there_changes() {
    let place = at(8.5, FEET, 8.5);
    let mut hunt = Hunt::new(Land::of([3, 2, 3]), vec![Some(place); 60]);
    assert_eq!(hunt.tick(), 1);
    assert!((0..60).all(|id| hunt.goal(id).is_some() && hunt.goal(id) == hunt.fresh(id)));
    assert_eq!(hunt.tick(), 0);
    hunt.set([8, GROUND + 6, 8], true);
    assert_eq!(hunt.tick(), 1);
    // Several old places of one player: one lookup each.
    let old = [at(20.5, FEET, 8.5), at(24.5, FEET, 8.5), at(28.5, FEET, 8.5)];
    for (id, want) in hunt.wants.iter_mut().enumerate() {
        *want = Some(old[id % old.len()]);
    }
    assert_eq!(hunt.tick(), 3);
    assert!((0..60).all(|id| hunt.goal(id) == hunt.fresh(id)));
}

#[test]
fn pursuers_of_one_place_in_two_classes_get_their_own_answers() {
    let of_height = |height| {
        let habitus = zombie();
        BodyClass { habitus: habitus_of(habitus.radius, height, habitus.step_height), ..zombie_class() }
    };
    let mut land = Land::of([3, 2, 3]);
    // A ceiling a metre over the ground about the place: room for the short body alone.
    for z in 6..=10 {
        for x in 6..=10 {
            land.edits.insert([x, GROUND + 2, z], true);
        }
    }
    let plan = Plan::of_bodies(&[of_height(0.9), of_height(1.7)], land.places.len());
    let mut routes = Routes::new(&plan, 2);
    let place = at(8.5, FEET, 8.5);
    routes.find_goals(&land, 1, |id| {
        let kind = u8::try_from(id).expect("two pursuers");
        Some(Want { kind, target: ActorHandle::NONE, place, at: place })
    });
    assert_eq!(routes.stats().goal_lookups, 2);
    let (short, tall) = (routes.fresh_goal(&land, 0, &place), routes.fresh_goal(&land, 1, &place));
    assert!(short.is_some() && short != tall, "short {short:?}, tall {tall:?}");
    assert_eq!((routes.goal_of(0), routes.goal_of(1)), (short, tall));
}

#[test]
fn a_change_far_off_costs_no_lookup() {
    let far = ChunkPos::new(4, 0, 4);
    let mut hunt = Hunt::new(Land::of([6, 2, 6]), vec![Some(at(8.5, FEET, 8.5))]);
    assert_eq!(hunt.tick(), 1);
    hunt.set([72, GROUND, 72], true);
    assert_eq!(hunt.tick(), 0);
    let place = hunt.land.leave(far);
    assert_eq!(hunt.tick(), 0);
    hunt.land.places[place] = Some(far);
    assert_eq!(hunt.tick(), 0);
}

#[test]
fn no_cell_is_an_answer_until_its_chunk_arrives_and_again_when_it_leaves() {
    let chunk = ChunkPos::new(0, 0, 0);
    let mut land = Land::of([3, 2, 3]);
    let place = land.leave(chunk);
    let mut hunt = Hunt::new(land, vec![Some(at(8.5, FEET, 8.5))]);
    assert_eq!(hunt.tick(), 1);
    assert_eq!(hunt.goal(0), None);
    assert_eq!(hunt.tick(), 0, "no cell is kept as any answer is");
    hunt.land.places[place] = Some(chunk);
    assert_eq!(hunt.tick(), 1);
    assert!(hunt.goal(0).is_some());
    hunt.land.leave(chunk);
    assert_eq!(hunt.tick(), 1);
    assert_eq!(hunt.goal(0), None);
}

#[test]
fn a_nearer_column_that_gains_a_cell_is_taken() {
    let mut hunt = Hunt::new(Land::of([3, 2, 3]), vec![Some(at(8.2, FEET, 8.2))]);
    // A post under the nearest corner's box.
    hunt.set([7, GROUND, 7], true);
    hunt.tick();
    let beside = hunt.goal(0).expect("another corner has a cell");
    hunt.set([7, GROUND, 7], false);
    assert_eq!(hunt.tick(), 1);
    assert_ne!(hunt.goal(0), Some(beside));
    assert_eq!(hunt.goal(0), hunt.fresh(0));
}

/// The floor the answer rests on is in the chunk layer under the place's, and the changes are too far up to
/// reach it: the columns are watched, not the answer's chunk.
#[test]
fn a_floor_between_the_place_and_its_answer_is_taken() {
    let mut hunt = Hunt::new(Land::of([3, 2, 3]), vec![Some(at(8.5, 28.0, 8.5))]);
    hunt.tick();
    let ground = hunt.goal(0).expect("the ground, a chunk layer down");
    assert_eq!(ground.chunk.y, 0);
    for z in 7..=9 {
        for x in 7..=9 {
            hunt.set([x, 25, z], true);
        }
    }
    hunt.tick();
    assert_eq!(hunt.goal(0).map(|cell| cell.chunk.y), Some(1));
    assert_eq!(hunt.goal(0), hunt.fresh(0));
}

/// Numbers from a seed, the same every run (xorshift).
pub(super) struct Draws(pub(super) u64);

impl Draws {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }

    pub(super) fn within(&mut self, low: i32, high: i32) -> i32 {
        low + i32::try_from(self.below(u64::try_from(high - low + 1).expect("a range"))).expect("small")
    }
}

/// A place about the chunk borders, so that its columns lie in several chunks, at heights about them.
#[allow(clippy::cast_precision_loss, reason = "a few chunks from the origin")]
fn somewhere(draws: &mut Draws) -> MorkPosition {
    let across = |draws: &mut Draws| 16.0 * draws.within(1, 2) as f32 + draws.within(-12, 12) as f32 / 8.0;
    let (x, z) = (across(draws), across(draws));
    let y = [GROUND, 15, 16, 18, 30, 33][usize::try_from(draws.below(6)).expect("small")];
    at(x, y as f32, z)
}

#[test]
fn the_kept_answer_is_the_one_a_fresh_lookup_finds() {
    let extent = [3, 3, 3];
    let mut draws = Draws(0x9E37_79B9_7F4A_7C15);
    let wants = (0..8).map(|_| Some(somewhere(&mut draws))).collect();
    let mut hunt = Hunt::new(Land::of(extent), wants);
    let held = hunt.land.places.clone();
    let (mut found, mut none, mut changed) = (0, 0, 0);
    for step in 0..600 {
        let before: Vec<_> = (0..hunt.wants.len()).map(|id| (hunt.wants[id], hunt.goal(id))).collect();
        let one = usize::try_from(draws.below(hunt.wants.len() as u64)).expect("small");
        match draws.below(10) {
            // A small floor put or taken about a remembered place, some way under its feet.
            0..=5 => {
                if let Some(place) = hunt.wants[one] {
                    let [x, y, z] = place.voxel();
                    let (x, z) = (x + draws.within(-2, 1), z + draws.within(-2, 1));
                    let y = y + draws.within(-18, 2);
                    let (wide, solid) = (draws.within(0, 2), draws.below(2) == 0);
                    for (dx, dz) in (0..=wide).flat_map(|dx| (0..=wide).map(move |dz| (dx, dz))) {
                        hunt.set([x + dx, y, z + dz], solid);
                    }
                }
            }
            // A chunk goes, or one that went comes back.
            6 | 7 => {
                let chunk = usize::try_from(draws.below(held.len() as u64)).expect("small");
                hunt.land.places[chunk] = match hunt.land.places[chunk] {
                    Some(_) => None,
                    None => held[chunk],
                };
            }
            8 => hunt.wants[one] = Some(somewhere(&mut draws)),
            // A pursuit ends, or starts again.
            _ => hunt.wants[one] = hunt.wants[one].is_none().then(|| somewhere(&mut draws)),
        }
        hunt.tick();
        for (id, (place, kept)) in before.into_iter().enumerate() {
            if hunt.wants[id].is_none() {
                continue;
            }
            let fresh = hunt.fresh(id);
            assert_eq!(hunt.goal(id), fresh, "pursuer {id} after change {step}, at {:?}", hunt.wants[id]);
            found += usize::from(fresh.is_some());
            none += usize::from(fresh.is_none());
            changed += usize::from(place == hunt.wants[id] && kept != fresh);
        }
    }
    // The changes did reach the answers, both ways.
    assert!(found > 100 && none > 100 && changed > 30, "found {found}, none {none}, changed {changed}");
}
