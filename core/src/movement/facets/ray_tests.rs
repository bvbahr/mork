//! The ray against slants, posts and panels: each case of its table by hand, in the walk of the aim and in the
//! ladder's, and many rays against an exact reference.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "made-up rays a few voxels long"
)]

use std::cell::RefCell;
use std::cmp::Ordering;

use super::climb::first_panel;
use super::patches::Store;
use super::ray::{Cast, Hit, HitKind, Walk, cast_with_marks};
use super::tests::{Rng, open_air, scale, seed};
use super::walk_tests::{LIMIT, position};
use super::*;
use crate::movement::Ladders;
use crate::world::block::Facing;
use crate::world::coords::VOXEL_METRES;
use crate::world::shape::{PARTS, SolidShape};

/// Parts of a voxel that the rays here begin at: a power of two, so that no place is rounded.
const GRID: i32 = 1024;
/// Parts of a voxel that a walk rounds its eyes to.
const FINE: i64 = 1 << 28;
/// Of those to a part of `GRID`.
const FINER: i64 = FINE / GRID as i64;
/// Room for the voxels that most rays here go through.
const AWAY: usize = 32;
/// Voxels along a chunk's edge.
const CHUNK: i32 = 16;

const POS_X: Facing = Facing::of_turns(1).expect("a quarter");
const POS_Z: Facing = Facing::of_turns(0).expect("a quarter");
const NEG_Z: Facing = Facing::of_turns(2).expect("a quarter");

thread_local! {
    /// A body's cells with nothing gathered, which no walk here changes; to make them takes longer than a walk.
    static NO_CELLS: Cells = Cells::new(LIMIT);
}

/// Ground with one ladder or none, which keeps the voxels it is asked about.
struct Rungs<'a> {
    ground: &'a Store,
    ladder: Option<([i32; 3], Facing)>,
    asked: RefCell<Vec<[i32; 3]>>,
}

impl Ground for Rungs<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.ground.chunk(at)
    }
}

impl Ladders for Rungs<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.asked.borrow_mut().push(voxel);
        self.ladder.filter(|&(at, _)| at == voxel).map(|(_, facing)| facing)
    }
}

/// A ray from `from`, in voxels, along `toward`, `reach` voxels long.
#[derive(Clone, Copy, Debug)]
struct Shot {
    from: [f64; 3],
    toward: [i16; 3],
    reach: f64,
}

impl Shot {
    /// What the aim's walk meets, and the voxels it goes through.
    fn aim(&self, ground: &Store) -> (Option<Hit>, Vec<[i32; 3]>) {
        let went = RefCell::new(Vec::with_capacity(AWAY));
        let from = position(self.from.map(|c| (c * f64::from(VOXEL_METRES)) as f32));
        let reach = (self.reach * f64::from(VOXEL_METRES)) as f32;
        let met = cast_with_marks(&from, self.toward, reach, ground, |at| {
            went.borrow_mut().push([at.x, at.y, at.z]);
            let edge = CHUNK;
            let chunk =
                ground.chunk(ChunkPos::new(at.x.div_euclid(edge), at.y.div_euclid(edge), at.z.div_euclid(edge)));
            chunk.map(|chunk| chunk.mark([at.x, at.y, at.z].map(|c| c.rem_euclid(CHUNK) as usize)))
        });
        let hit = match met {
            Cast::Hit(hit) => Some(hit),
            Cast::Miss => None,
            Cast::Unheld(at) => panic!("{self:?} leaves the ground at {at:?}"),
        };
        (hit, went.into_inner())
    }

    /// The ladder that the ladder's walk sees, and the voxels it goes through.
    fn climb(&self, ground: &Store, ladder: Option<([i32; 3], Facing)>) -> (Option<[i32; 3]>, Vec<[i32; 3]>) {
        let world = Rungs { ground, ladder, asked: RefCell::new(Vec::with_capacity(AWAY)) };
        let bounds = Aabb { low: [-1000 * VOXEL; 3], high: [1000 * VOXEL; 3] };
        let toward = self.toward.map(f64::from);
        let length = toward.iter().map(|part| part * part).sum::<f64>().sqrt();
        // As the aim's: from the low corner of the eyes' chunk.
        let chunk = self.from.map(|c| (c / f64::from(CHUNK)).floor() as i32);
        let eyes = std::array::from_fn(|i| self.from[i] - f64::from(chunk[i] * CHUNK));
        let walk = Walk::new(
            eyes,
            toward,
            f64::from((self.reach * f64::from(VOXEL_METRES)) as f32) / f64::from(VOXEL_METRES) / length,
        );
        let seen = NO_CELLS.with(|cells| {
            let seen = first_panel(cells, chunk, walk, &bounds, &world);
            assert_eq!(cells.outside(), 0);
            seen
        });
        let origin = chunk.map(|c| c * CHUNK);
        let seen = seen.map(|(_, at)| std::array::from_fn(|i| origin[i] + at[i]));
        (seen, world.asked.into_inner())
    }

    /// What the ray meets, after asking whether both walks go the same way.
    fn meets(&self, ground: &Store) -> Option<Hit> {
        let (hit, went) = self.aim(ground);
        let (_, climbed) = self.climb(ground, None);
        assert_eq!(went, climbed, "{self:?}: the ladder's ray goes as the aim's does");
        if let Some(hit) = hit {
            assert_eq!(went.last(), Some(&[hit.voxel.x, hit.voxel.y, hit.voxel.z]), "{self:?}");
        }
        hit
    }

    /// As this one, back from where it ends.
    fn back(&self) -> Self {
        let length = self.toward.map(|part| f64::from(part).powi(2)).iter().sum::<f64>().sqrt();
        let from = std::array::from_fn(|i| self.from[i] + f64::from(self.toward[i]) / length * self.reach);
        Self { from, toward: self.toward.map(|part| -part), reach: self.reach }
    }
}

/// How a case's ray meets a slant, told in the slant's own directions.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Meets {
    Nothing,
    Inside,
    Slope,
    Bottom,
    Back,
    /// A triangle, the one the ray along the slant's level comes in by.
    Side,
}

/// Where the shape under test stands.
const AT: [i32; 3] = [4, 4, 4];

/// A place told as `[uphill, up, across]` from the low corner of the shape's voxel, in the world where the shape
/// rises toward `uphill`; `[u, y, w]` of a direction if `is_way`.
fn turned(uphill: Facing, [u, y, w]: [f64; 3], is_way: bool) -> [f64; 3] {
    let (axis, positive) = uphill.direction();
    let low = AT.map(f64::from);
    let mut out = [0.0; 3];
    out[1] = y;
    out[2 - axis] = w;
    out[axis] = match (positive, is_way) {
        (true, _) => u,
        (false, true) => -u,
        (false, false) => 1.0 - u,
    };
    if is_way { out } else { std::array::from_fn(|i| low[i] + out[i]) }
}

fn normal(uphill: Facing, side: Meets) -> [i32; 3] {
    let along = |way: [f64; 3]| turned(uphill, way, true).map(|c| c as i32);
    match side {
        Meets::Bottom => along([0.0, -1.0, 0.0]),
        Meets::Back => along([1.0, 0.0, 0.0]),
        Meets::Side => along([0.0, 0.0, -1.0]),
        Meets::Nothing | Meets::Inside | Meets::Slope => unreachable!("no face"),
    }
}

/// Every way a ray can meet a slant, however it is turned. A case is where the ray begins, `[uphill, up, across]`, its
/// way, how it meets the slant and where.
#[test]
fn a_ray_meets_a_slant_as_the_table_says_in_both_walks() {
    use Meets::{Back, Bottom, Inside, Nothing, Side, Slope};
    type Place = [f64; 3];
    let cases: [(&str, Place, Place, Meets, Place); 24] = [
        ("begins in it", [0.75, 0.25, 0.5], [0.0, 1.0, 0.0], Inside, [0.75, 0.25, 0.5]),
        ("begins over it, down", [0.25, 0.75, 0.5], [0.0, -1.0, 0.0], Slope, [0.25, 0.25, 0.5]),
        ("begins over it, up", [0.25, 0.75, 0.5], [0.0, 1.0, 0.0], Nothing, [0.0; 3]),
        ("begins on the slope, down", [0.5, 0.5, 0.5], [0.0, -1.0, 0.0], Slope, [0.5, 0.5, 0.5]),
        ("begins on the slope, up", [0.5, 0.5, 0.5], [0.0, 1.0, 0.0], Nothing, [0.0; 3]),
        ("by the bottom", [0.5, -0.5, 0.5], [0.0, 1.0, 0.0], Bottom, [0.5, 0.0, 0.5]),
        ("by the back", [1.5, 0.25, 0.5], [-1.0, 0.0, 0.0], Back, [1.0, 0.25, 0.5]),
        ("by the back, over its top", [1.5, 1.25, 0.5], [-1.0, 0.0, 0.0], Nothing, [0.0; 3]),
        ("by a side, in the solid", [0.75, 0.25, -0.5], [0.0, 0.0, 1.0], Side, [0.75, 0.25, 0.0]),
        ("by a side, over the slope", [0.25, 0.75, -0.5], [0.0, 0.0, 1.0], Nothing, [0.0; 3]),
        ("by a side, along the slope", [0.5, 0.5, -0.5], [0.0, 0.0, 1.0], Nothing, [0.0; 3]),
        ("by a side, down to the slope", [0.25, 0.75, -0.25], [0.0, -1.0, 1.0], Slope, [0.25, 0.25, 0.25]),
        ("from over it", [0.25, 1.5, 0.5], [0.0, -1.0, 0.0], Slope, [0.25, 0.25, 0.5]),
        ("from its low side", [-0.5, 0.5, 0.5], [1.0, 0.0, 0.0], Slope, [0.5, 0.5, 0.5]),
        ("square to the slope", [0.0, 1.0, 0.5], [1.0, -1.0, 0.0], Slope, [0.5, 0.5, 0.5]),
        ("up along the slope", [0.25, 0.25, 0.5], [1.0, 1.0, 0.0], Slope, [1.0, 1.0, 0.5]),
        ("down along the slope", [0.75, 0.75, 0.5], [-1.0, -1.0, 0.0], Slope, [0.0, 0.0, 0.5]),
        ("over the slope, along it", [0.25, 0.5, 0.5], [1.0, 1.0, 0.0], Nothing, [0.0; 3]),
        ("over the top edge from behind", [1.5, 0.5, 0.5], [-1.0, 1.0, 0.0], Back, [1.0, 1.0, 0.5]),
        ("over the top edge from before", [0.5, 1.5, 0.5], [1.0, -1.0, 0.0], Slope, [1.0, 1.0, 0.5]),
        ("past the low edge from below", [0.5, -0.5, 0.5], [-1.0, 1.0, 0.0], Nothing, [0.0; 3]),
        ("past the low edge from over", [-0.5, 0.5, 0.5], [1.0, -1.0, 0.0], Nothing, [0.0; 3]),
        ("by the low edge into it", [-0.5, -0.5, 0.5], [2.0, 1.0, 0.0], Bottom, [0.5, 0.0, 0.5]),
        ("up through the low edge", [-0.5, -0.5, 0.5], [1.0, 1.0, 0.0], Bottom, [0.0, 0.0, 0.5]),
    ];
    for uphill in Facing::all() {
        let mut ground = open_air();
        ground.set_mark(AT, Some(Mark::Shaped(SolidShape::Slant(uphill))));
        for (name, from, way, meets, place) in cases {
            let shot = Shot {
                from: turned(uphill, from, false),
                toward: turned(uphill, way, true).map(|part| part as i16),
                reach: 4.0,
            };
            let hit = shot.meets(&ground);
            let kind = match meets {
                Nothing => {
                    assert_eq!(hit, None, "{name}, {uphill:?}");
                    continue;
                }
                Inside => HitKind::Inside,
                Slope => HitKind::Facet(super::shapes::slope(uphill)),
                side => HitKind::Face(normal(uphill, side)),
            };
            let hit = hit.unwrap_or_else(|| panic!("{name}, {uphill:?}: nothing met"));
            assert_eq!([hit.voxel.x, hit.voxel.y, hit.voxel.z], AT, "{name}, {uphill:?}");
            assert_eq!(hit.kind, kind, "{name}, {uphill:?}");
            let far = (0..3).map(|i| (place[i] - from[i]).powi(2)).sum::<f64>().sqrt() * f64::from(VOXEL_METRES);
            assert!((f64::from(hit.distance) - far).abs() < 1e-6, "{name}, {uphill:?}: {} not {far}", hit.distance);
            // The way out of a hit slope is up and downhill, whatever slates lie on it.
            if meets == Slope {
                assert_eq!(super::ray::face_of_gradient(super::shapes::slope(uphill)), [0, 1, 0]);
            }
            assert_eq!(hit.before.is_none(), shot.from.map(|c| c.floor() as i32) == AT, "{name}, {uphill:?}");
        }
    }
}

/// The panel is at the far side of its voxel, and a slope that stands in that voxel before it hides it: met by
/// the slope itself, or by its back where the ray comes in. Content's own ladders leave no solid ground in their
/// voxel, so this holds what the function says it does, not a case that play can bring about.
#[test]
fn ground_before_a_panel_in_its_own_voxel_hides_it() {
    let cases = [("the slope", [4.5, 4.25, 3.5], [0, 0, 1], POS_Z), ("the back", [4.5, 4.75, 5.5], [0, 0, -1], NEG_Z)];
    for (name, from, toward, facing) in cases {
        let shot = Shot { from, toward, reach: 4.0 };
        let mut ground = open_air();
        assert_eq!(shot.climb(&ground, Some((AT, facing))).0, Some(AT), "{name}: nothing before the panel");
        ground.set_mark(AT, Some(Mark::Shaped(SolidShape::Slant(POS_Z))));
        assert_eq!(shot.climb(&ground, Some((AT, facing))).0, None, "{name} before the panel");
    }
}

/// A ray that begins on a face or an edge is in the voxel that rounding down gives, on whichever side that is.
#[test]
fn a_ray_that_begins_on_a_face_or_an_edge_is_in_the_voxel_over_it() {
    let facet = |uphill| HitKind::Facet(super::shapes::slope(uphill));
    let cases = [
        ("on the back, in", POS_Z, [4.5, 4.25, 5.0], [0, 0, -1], Some((HitKind::Face([0, 0, 1]), 0.0))),
        ("on the back, in the solid's own voxel", NEG_Z, [4.5, 4.25, 4.0], [0, 0, 1], Some((HitKind::Inside, 0.0))),
        ("on the back, away", NEG_Z, [4.5, 4.25, 4.0], [0, 0, -1], Some((HitKind::Inside, 0.0))),
        ("on the back, away over the edge", POS_Z, [4.5, 4.25, 5.0], [0, 0, 1], None),
        ("on the low edge, down", POS_Z, [4.5, 4.0, 4.0], [0, -1, 0], Some((facet(POS_Z), 0.0))),
        ("on the low edge, away", POS_Z, [4.5, 4.0, 4.0], [0, 0, -1], None),
        ("on the low edge, up", POS_Z, [4.5, 4.0, 4.0], [0, 1, 0], None),
        ("on the top edge, down behind it", POS_Z, [4.5, 5.0, 5.0], [0, -1, 0], None),
        ("on the top edge, over it", POS_Z, [4.5, 5.0, 5.0], [0, 0, -1], None),
        ("on the low edge, into it", POS_Z, [4.5, 4.0, 4.0], [0, 0, 1], Some((facet(POS_Z), 0.0))),
    ];
    for (name, uphill, from, toward, meets) in cases {
        let mut ground = open_air();
        ground.set_mark(AT, Some(Mark::Shaped(SolidShape::Slant(uphill))));
        let hit = Shot { from, toward, reach: 4.0 }.meets(&ground);
        assert_eq!(hit.map(|hit| (hit.kind, hit.distance)), meets, "{name}");
    }
}

/// A slope, its back and a post at exactly the reach are met, and nothing past it.
#[test]
fn what_lies_at_exactly_the_reach_is_met_and_nothing_past_it() {
    let shapes = [
        ("slope", SolidShape::Slant(POS_Z), [4.5, 5.5, 4.25], [0, -1, 0], 1.25),
        ("back", SolidShape::Slant(POS_Z), [4.5, 4.25, 5.5], [0, 0, -1], 0.5),
        ("bottom", SolidShape::Slant(POS_Z), [4.5, 3.5, 4.5], [0, 1, 0], 0.5),
        ("side", SolidShape::Slant(POS_Z), [3.5, 4.25, 4.75], [1, 0, 0], 0.5),
        ("post", SolidShape::Post, [3.5, 4.5, 4.5], [1, 0, 0], 0.5 + 5.0 / 16.0),
        ("panel", SolidShape::Panel(POS_X), [3.5, 4.5, 4.5], [1, 0, 0], 0.5 + 14.0 / 16.0),
        ("panel's back", SolidShape::Panel(POS_X), [5.5, 4.5, 4.5], [-1, 0, 0], 0.5),
    ];
    for (name, shape, from, toward, far) in shapes {
        let mut ground = open_air();
        ground.set_mark(AT, Some(Mark::Shaped(shape)));
        let shot = |reach| Shot { from, toward, reach }.meets(&ground);
        assert_eq!(shot(far - 1e-3), None, "{name}: short of it");
        for reach in [far, far + 1e-3] {
            let hit = shot(reach).unwrap_or_else(|| panic!("{name}: not met by a ray of {reach}"));
            assert_eq!(f64::from(hit.distance), far * f64::from(VOXEL_METRES), "{name}");
        }
    }
}

/// A ray that comes to a slope just where it goes out by the slant's side passes at any reach, also one that ends
/// there; one that comes to it inside the voxel meets it at exactly its reach.
#[test]
fn a_slope_met_where_a_ray_goes_out_by_the_side_is_met_at_no_reach() {
    let mut ground = open_air();
    ground.set_mark(AT, Some(Mark::Shaped(SolidShape::Slant(POS_X))));
    let shot = |z: f64, reach: f64| Shot { from: [4.25, 4.625, z], toward: [3, 0, 4], reach }.meets(&ground);
    for reach in [0.624, 0.625, 0.626, 1.0] {
        assert_eq!(shot(4.5, reach), None, "out by the side, a reach of {reach}");
    }
    assert_eq!(shot(4.25, 0.624), None, "short of the slope");
    for reach in [0.625, 0.626, 1.0] {
        let hit = shot(4.25, reach).unwrap_or_else(|| panic!("not met by a ray of {reach}"));
        assert_eq!(f64::from(hit.distance), 0.625 * f64::from(VOXEL_METRES));
    }
}

/// Two courses of a roof share an edge at `(1, 1)` of the lower one, uphill and up, and no wall.
#[test]
fn nothing_passes_the_edge_two_courses_share() {
    for uphill in Facing::all() {
        let mut ground = open_air();
        let slant = Some(Mark::Shaped(SolidShape::Slant(uphill)));
        ground.set_mark(AT, slant);
        let next = turned(uphill, [1.5, 1.5, 0.5], false).map(|c| c.floor() as i32);
        ground.set_mark(next, slant);
        let ways = [
            ("square to the roof, out", [1.5, 0.5, 0.5], [-1.0, 1.0, 0.0]),
            ("square to the roof, in", [0.5, 1.5, 0.5], [1.0, -1.0, 0.0]),
            ("askew, out", [1.5, 0.5, 0.0], [-1.0, 1.0, 1.0]),
            ("askew, in", [0.5, 1.5, 1.0], [1.0, -1.0, -1.0]),
            ("flat, out", [2.0, 0.5, 0.5], [-2.0, 1.0, 0.0]),
            ("flat, in", [0.0, 1.5, 0.5], [2.0, -1.0, 0.0]),
            ("steep, out", [1.5, 0.0, 0.5], [-1.0, 2.0, 0.0]),
            ("steep, in", [0.5, 2.0, 0.5], [1.0, -2.0, 0.0]),
        ];
        for (name, from, way) in ways {
            let shot = Shot {
                from: turned(uphill, from, false),
                toward: turned(uphill, way, true).map(|part| part as i16),
                reach: 3.0,
            };
            let hit = shot.meets(&ground).unwrap_or_else(|| panic!("{name}, {uphill:?}: it passes"));
            let far = [1.0, 1.0, 0.5].iter().zip(from).map(|(to, at)| (to - at) * (to - at)).sum::<f64>().sqrt();
            let far = far * f64::from(VOXEL_METRES);
            assert!((f64::from(hit.distance) - far).abs() < 1e-6, "{name}, {uphill:?}: met at {}", hit.distance);
        }
    }
}

/// Where a ray goes through a corner of eight voxels it steps down first, then toward -z, -x, +x, +z and up last, and
/// the ray turned round goes through the same voxels.
#[test]
fn a_ray_through_a_corner_takes_its_axes_in_one_order_and_turned_round_the_same_way_back() {
    let ground = open_air();
    let cases = [
        ([-1, -1, -1], [1, 2, 0]),
        ([1, -1, -1], [1, 2, 0]),
        ([-1, -1, 1], [1, 0, 2]),
        ([1, -1, 1], [1, 0, 2]),
        ([-1, 1, -1], [2, 0, 1]),
        ([1, 1, -1], [2, 0, 1]),
        ([-1, 1, 1], [0, 2, 1]),
        ([1, 1, 1], [0, 2, 1]),
    ];
    for (toward, order) in cases {
        let shot =
            Shot { from: toward.map(|part: i16| 4.0 - 0.25 * f64::from(part)), toward, reach: 0.5 * 3.0_f64.sqrt() };
        let mut expected = vec![shot.from.map(|c| c.floor() as i32)];
        for axis in order {
            let mut next = *expected.last().expect("a voxel");
            next[axis] += i32::from(toward[axis]);
            expected.push(next);
        }
        assert_eq!(shot.aim(&ground).1, expected, "{toward:?}");
        assert_eq!(shot.climb(&ground, None).1, expected, "{toward:?}, the ladder's");
        expected.reverse();
        let back = Shot { from: toward.map(|part| 4.0 + 0.25 * f64::from(part)), ..shot.back() };
        assert_eq!(back.aim(&ground).1, expected, "{toward:?}, back");
        assert_eq!(back.climb(&ground, None).1, expected, "{toward:?}, back, the ladder's");
    }
}

/// The rows of slants on each side of the house's roof.
const ROWS: i32 = 3;
/// The voxels along its ridge.
const LONG: i32 = 3;

/// A house of slants: its floor under y = 0, its eaves along x at z = 0 and z = `2 * ROWS`, cubes at both ends.
fn house() -> Vec<([i32; 3], Mark)> {
    let mut voxels = Vec::new();
    for z in 0..2 * ROWS {
        let (row, uphill) = if z < ROWS { (z, POS_Z) } else { (2 * ROWS - 1 - z, NEG_Z) };
        for x in 0..LONG {
            voxels.push(([x, -1, z], Mark::Whole));
            voxels.push(([x, row, z], Mark::Shaped(SolidShape::Slant(uphill))));
        }
        for y in 0..=row {
            voxels.extend([-1, LONG].map(|x| ([x, y, z], Mark::Whole)));
        }
    }
    voxels
}

fn ground_with(voxels: &[([i32; 3], Mark)]) -> Store {
    let mut ground = open_air();
    for &(at, mark) in voxels {
        ground.set_mark(at, Some(mark));
    }
    ground
}

#[test]
fn a_ray_over_the_ridge_passes_and_one_through_it_does_not() {
    let ground = ground_with(&house());
    let (ridge, middle) = (f64::from(ROWS), 1.5);
    let far = 2.0 * f64::from(ROWS);
    let level = |y| Shot { from: [middle, y, -2.0], toward: [0, 0, 1], reach: 12.0 };
    for shot in [level(ridge + 0.25), level(ridge)] {
        assert_eq!(shot.meets(&ground), None, "{shot:?}");
        assert_eq!(shot.back().meets(&ground), None, "{shot:?}, back");
    }
    for shot in [level(ridge - 0.25), Shot { from: [middle, ridge - 0.25, far + 2.0], ..level(0.0).back() }] {
        let hit = shot.meets(&ground).expect("the slope under the ridge");
        assert!(matches!(hit.kind, HitKind::Facet(_)), "{hit:?}");
        assert_eq!(f64::from(hit.distance), (2.0 + ridge - 0.25) * f64::from(VOXEL_METRES));
    }
    // Down to the ridge's edge and on along the far side; and up along that side, where the first joint of two courses
    // is met.
    for (from, toward, far) in [([middle, ridge + 2.0, 1.0], [0, -1, 1], 2.0), ([middle, 1.0, 5.0], [0, 1, -1], 1.0)] {
        let hit = Shot { from, toward, reach: 6.0 }.meets(&ground).expect("an edge of the roof");
        let far = far * 2.0_f64.sqrt() * f64::from(VOXEL_METRES);
        assert!((f64::from(hit.distance) - far).abs() < 1e-6, "{hit:?}");
    }
}

/// A post and a panel are met where their boxes are, and a shot 1 cm beside a post passes.
#[test]
fn a_post_and_a_panel_are_met_as_thin_as_they_are() {
    let half_post = f64::from(PARTS - 2 * 5) / f64::from(2 * PARTS);
    let centimetre = 0.01 / f64::from(VOXEL_METRES);
    let post = |from: [f64; 3], toward| (SolidShape::Post, from, toward);
    let panel = |from: [f64; 3], toward| (SolidShape::Panel(POS_X), from, toward);
    let face = |normal| Some(HitKind::Face(normal));
    let beside = 4.5 + half_post + centimetre;
    let cases = [
        ("a post square on", post([2.5, 4.5, 4.5], [1, 0, 0]), face([-1, 0, 0]), 1.5 + 5.0 / 16.0),
        ("a post from behind", post([4.5, 4.5, 6.5], [0, 0, -1]), face([0, 0, 1]), 1.5 + 5.0 / 16.0),
        ("1 cm beside a post", post([2.5, 4.5, beside], [1, 0, 0]), None, 0.0),
        ("1 cm into a post", post([2.5, 4.5, beside - 2.0 * centimetre], [1, 0, 0]), face([-1, 0, 0]), 1.8125),
        ("along a post's side", post([2.5, 4.5, 4.0 + 11.0 / 16.0], [1, 0, 0]), None, 0.0),
        ("over a post's edge", post([3.8125, 4.5, 4.8125], [1, 0, 1]), None, 0.0),
        ("touching a post's edge", post([4.0, 4.5, 4.625], [1, 0, 1]), None, 0.0),
        ("in a post", post([4.5, 4.5, 4.5], [1, 0, 0]), Some(HitKind::Inside), 0.0),
        ("in a post's voxel, toward it", post([4.125, 4.5, 4.5], [1, 0, 0]), face([-1, 0, 0]), 0.1875),
        ("in a post's voxel, away from it", post([4.125, 4.5, 4.5], [-1, 0, 0]), None, 0.0),
        ("on a post's side, in", post([4.3125, 4.5, 4.5], [1, 0, 0]), face([-1, 0, 0]), 0.0),
        ("on a post's side, away", post([4.3125, 4.5, 4.5], [-1, 0, 0]), None, 0.0),
        ("a post's top", post([4.5, 6.0, 4.5], [0, -1, 0]), face([0, 1, 0]), 1.0),
        ("a post's bottom", post([4.5, 3.0, 4.5], [0, 1, 0]), face([0, -1, 0]), 1.0),
        ("down beside a post", post([4.125, 6.0, 4.5], [0, -1, 0]), None, 0.0),
        ("a panel's front", panel([2.5, 4.5, 4.5], [1, 0, 0]), face([-1, 0, 0]), 1.5 + 14.0 / 16.0),
        ("a panel's back", panel([6.5, 4.5, 4.5], [-1, 0, 0]), face([1, 0, 0]), 1.5),
        ("a panel's edge", panel([4.9375, 4.5, 2.5], [0, 0, 1]), face([0, 0, -1]), 1.5),
        ("beside a panel", panel([4.75, 4.5, 2.5], [0, 0, 1]), None, 0.0),
        ("along a panel's front", panel([4.875, 4.5, 2.5], [0, 0, 1]), None, 0.0),
        ("a panel's top", panel([4.9375, 6.0, 4.5], [0, -1, 0]), face([0, 1, 0]), 1.0),
        ("over a panel", panel([2.5, 5.0, 4.5], [1, 0, 0]), None, 0.0),
    ];
    for (name, (shape, from, toward), kind, far) in cases {
        let ground = ground_with(&[(AT, Mark::Shaped(shape))]);
        let hit = Shot { from, toward, reach: 4.0 }.meets(&ground);
        assert_eq!(hit.map(|hit| hit.kind), kind, "{name}");
        if let Some(hit) = hit {
            assert!((f64::from(hit.distance) - far * f64::from(VOXEL_METRES)).abs() < 1e-6, "{name}: {hit:?}");
        }
    }
}

/// Where two posts or two panels stand on each other, or two panels side by side, a ray along the seam is met by one.
#[test]
fn nothing_passes_the_seam_of_two_posts_or_panels() {
    let shaped = |shape| Mark::Shaped(shape);
    let cases = [
        ("posts", SolidShape::Post, [4, 5, 4], [2.5, 5.0, 4.5]),
        ("panels, one on the other", SolidShape::Panel(POS_X), [4, 5, 4], [2.5, 5.0, 4.5]),
        ("panels, side by side", SolidShape::Panel(POS_X), [4, 4, 5], [2.5, 4.5, 5.0]),
    ];
    for (name, shape, second, from) in cases {
        let ground = ground_with(&[(AT, shaped(shape)), (second, shaped(shape))]);
        let shot = Shot { from, toward: [1, 0, 0], reach: 4.0 };
        assert!(shot.meets(&ground).is_some(), "{name}");
        assert!(shot.back().meets(&ground).is_some(), "{name}, back");
    }
}

/// Two planes met at once are so however the ray leans, here on the way to `(4, 4)` along x and z, there and back.
#[test]
fn planes_met_at_once_are_so_along_a_way_of_thirds() {
    let block = ground_with(&[([4, 4, 3], Mark::Whole)]);
    let there = Shot { from: [3.25, 4.5, 3.75], toward: [3, 0, 1], reach: 3.0 };
    let hit = there.meets(&block).expect("the voxel past x = 4, which comes first");
    assert_eq!(([hit.voxel.x, hit.voxel.y, hit.voxel.z], hit.kind), ([4, 4, 3], HitKind::Face([-1, 0, 0])));
    let back = Shot { from: [4.75, 4.5, 4.25], toward: [-3, 0, -1], reach: 3.0 };
    let hit = back.meets(&block).expect("the same voxel, by z = 4 first");
    assert_eq!(([hit.voxel.x, hit.voxel.y, hit.voxel.z], hit.kind), ([4, 4, 3], HitKind::Face([0, 0, 1])));
}

/// A ray that only touches the corner of a post passes, there and back.
#[test]
fn the_corner_of_a_post_touched_along_a_way_of_thirds_is_not_met() {
    // At (4 5/16, 4 11/16).
    let post = ground_with(&[(AT, Mark::Shaped(SolidShape::Post))]);
    let there = Shot { from: [4.25, 4.5, 4.5], toward: [1, 0, 3], reach: 3.0 };
    let back = Shot { from: [4.375, 4.5, 4.875], toward: [-1, 0, -3], reach: 3.0 };
    for shot in [there, back] {
        assert_eq!(shot.meets(&post), None, "{shot:?}: a touch");
    }
}

/// A ladder is seen past what a shape leaves open of its voxel, and not through the shape.
#[test]
fn a_ladder_is_seen_beside_a_slant_and_a_post_and_not_through_them() {
    let ladder = Some(([6, 4, 4], POS_X));
    let cases = [
        ("over the slope", SolidShape::Slant(POS_Z), [2.5, 4.75, 4.25], true),
        ("along the slope", SolidShape::Slant(POS_Z), [2.5, 4.5, 4.5], true),
        ("through the slant", SolidShape::Slant(POS_Z), [2.5, 4.25, 4.75], false),
        ("beside a post", SolidShape::Post, [2.5, 4.5, 4.125], true),
        ("through a post", SolidShape::Post, [2.5, 4.5, 4.5], false),
        ("beside a panel", SolidShape::Panel(POS_Z), [2.5, 4.5, 4.5], true),
        ("along a panel", SolidShape::Panel(POS_Z), [2.5, 4.5, 4.9375], false),
        ("through a panel", SolidShape::Panel(POS_X), [2.5, 4.5, 4.5], false),
    ];
    for (name, shape, from, seen) in cases {
        let ground = ground_with(&[(AT, Mark::Shaped(shape))]);
        let shot = Shot { from, toward: [1, 0, 0], reach: 4.5 };
        assert_eq!(shot.climb(&ground, ladder).0, seen.then_some([6, 4, 4]), "{name}");
        // Its panel is on the voxel's far side, at 4.5 voxels.
        let nearer = Shot { reach: 4.4, ..shot };
        assert_eq!(nearer.climb(&ground, ladder).0, None, "{name}: out of reach");
    }
}

/// A solid as the half spaces it lies in: a place `p`, in parts of `GRID`, is in one where `way * p <= most`.
struct Solid {
    voxel: [i32; 3],
    /// The voxel's, in parts of `GRID`.
    middle: [f64; 3],
    spaces: Vec<([i64; 3], i64)>,
}

/// The way of a ray through a solid, from and to these multiples of its direction, as fractions. `inside` where it runs
/// through more than the solid's skin.
struct Span {
    from: Fraction,
    to: Fraction,
    inside: bool,
}

/// A fraction over a denominator above 0.
#[derive(Clone, Copy)]
struct Fraction(i64, i64);

impl Fraction {
    fn order(self, other: Self) -> Ordering {
        (i128::from(self.0) * i128::from(other.1)).cmp(&(i128::from(other.0) * i128::from(self.1)))
    }

    fn under(self, other: Self) -> bool {
        self.order(other).is_lt()
    }

    fn value(self) -> f64 {
        self.0 as f64 / self.1 as f64
    }
}

impl Solid {
    fn of(&(voxel, mark): &([i32; 3], Mark)) -> Self {
        let grid = i64::from(GRID);
        let corner = voxel.map(|c| i64::from(c) * grid);
        let [low, high] = match mark {
            Mark::Shaped(shape) => shape.thin().unwrap_or([[0; 3], [PARTS; 3]]),
            _ => [[0; 3], [PARTS; 3]],
        };
        let mut spaces = Vec::new();
        for axis in 0..3 {
            let place = |part: i32| corner[axis] + i64::from(part) * grid / i64::from(PARTS);
            let mut way = [0; 3];
            way[axis] = 1;
            spaces.push((way, place(high[axis])));
            way[axis] = -1;
            spaces.push((way, -place(low[axis])));
        }
        if let Mark::Shaped(SolidShape::Slant(uphill)) = mark {
            // Under the slope: `y <= u`, with `u` from the low side.
            let (axis, positive) = uphill.direction();
            let mut way = [0, 1, 0];
            way[axis] = if positive { -1 } else { 1 };
            let low_side = corner[axis] + if positive { 0 } else { grid };
            spaces.push((way, corner[1] + way[axis] * low_side));
        }
        Self { voxel, middle: corner.map(|c| (c + grid / 2) as f64), spaces }
    }

    /// Whether the line along `toward` through `from` comes within a voxel of the middle of this one: no farther out
    /// does it cross the solid, whose corners are 0.87 voxels from there. All of it whole numbers under 2^53, so `f64`
    /// rounds none.
    fn is_near(&self, from: [f64; 3], way: [f64; 3]) -> bool {
        let to = [self.middle[0] - from[0], self.middle[1] - from[1], self.middle[2] - from[2]];
        let square = |[x, y, z]: [f64; 3]| x * x + y * y + z * z;
        let across =
            [to[1] * way[2] - to[2] * way[1], to[2] * way[0] - to[0] * way[2], to[0] * way[1] - to[1] * way[0]];
        square(across) <= f64::from(GRID * GRID) * square(way)
    }

    fn crossed(&self, from: [i64; 3], toward: [i16; 3]) -> Option<Span> {
        let (mut enters, mut leaves, mut inside) = (Fraction(0, 1), Fraction(i64::MAX >> 20, 1), true);
        for &(way, most) in &self.spaces {
            let room = most - (0..3).map(|i| way[i] * from[i]).sum::<i64>();
            let nears: i64 = (0..3).map(|i| way[i] * i64::from(toward[i])).sum();
            match nears.signum() {
                0 if room < 0 => return None,
                0 => inside &= room > 0,
                1 if Fraction(room, nears).under(leaves) => leaves = Fraction(room, nears),
                -1 if enters.under(Fraction(-room, -nears)) => enters = Fraction(-room, -nears),
                _ => {}
            }
        }
        (!leaves.under(enters)).then(|| Span { from: enters, to: leaves, inside: inside && enters.under(leaves) })
    }

    /// How far outside the solid `place` is, at most.
    fn off(&self, place: [f64; 3]) -> f64 {
        self.spaces
            .iter()
            .map(|&(way, most)| (0..3).map(|i| way[i] as f64 * place[i]).sum::<f64>() - most as f64)
            .fold(f64::MIN, f64::max)
    }
}

/// Whether crossing the plane across `axis` in the way `goes` comes before another crossed at once: the lower first.
fn rank(axis: usize, goes: i64) -> usize {
    [(1, -1), (2, -1), (0, -1), (0, 1), (2, 1), (1, 1)].iter().position(|&way| way == (axis, goes)).expect("a way")
}

/// The marks of the voxels about the origin's chunk, by place: a tree of them takes longer to search than the rest of a
/// voxel's table takes.
struct Marks(Vec<Option<Mark>>);

impl Marks {
    fn of(voxels: &[([i32; 3], Mark)]) -> Self {
        let mut marks = Self(vec![None; (CHUNK * CHUNK * CHUNK) as usize]);
        for &(voxel, mark) in voxels {
            marks.0[Self::place(voxel).expect("near the origin")] = Some(mark);
        }
        marks
    }

    fn place(voxel: [i32; 3]) -> Option<usize> {
        let [x, y, z] = voxel.map(|c| c + CHUNK / 2);
        [x, y, z].iter().all(|c| (0..CHUNK).contains(c)).then_some((x + CHUNK * (y + CHUNK * z)) as usize)
    }

    fn at(&self, voxel: [i32; 3]) -> Option<Mark> {
        self.0[Self::place(voxel)?]
    }
}

/// What the ray's table says of a ray, by whole numbers alone: the voxels it goes through and what it meets there, how,
/// and at which multiple of its direction. Places and `reach` are in parts of `FINE`.
fn by_the_table(
    marks: &Marks,
    from: [i64; 3],
    toward: [i16; 3],
    reach: i64,
) -> (Vec<[i32; 3]>, Option<(HitKind, Fraction)>) {
    let grid = FINE;
    let toward = toward.map(i64::from);
    let square: i128 = toward.iter().map(|part| i128::from(part * part)).sum();
    // By the squares, since the direction's length is no fraction.
    let against_reach =
        |at: Fraction| (i128::from(at.0).pow(2) * square).cmp(&(i128::from(reach) * i128::from(at.1)).pow(2));
    let past = |at: Fraction| against_reach(at).is_gt();
    let meets_plane = |axis: usize, plane: i64| {
        let along = toward[axis];
        Fraction((plane - from[axis]) * along.signum(), along.abs())
    };
    let face = |axis: usize| {
        let mut side = [0; 3];
        side[axis] = -toward[axis].signum() as i32;
        HitKind::Face(side)
    };
    let mut voxel = from.map(|c| c.div_euclid(grid));
    let (mut enters, mut by) = (Fraction(0, 1), None);
    let mut went = Vec::with_capacity(AWAY);
    loop {
        let at = voxel.map(|c| c as i32);
        went.push(at);
        // The first plane of the way out.
        let (leaves, out) = (0..3)
            .filter(|&axis| toward[axis] != 0)
            .map(|axis| (meets_plane(axis, (voxel[axis] + i64::from(toward[axis] > 0)) * grid), axis))
            .min_by(|&(one, a), &(other, b)| {
                one.order(other).then(rank(a, toward[a].signum()).cmp(&rank(b, toward[b].signum())))
            })
            .expect("a direction");
        let entry = (by.map_or(HitKind::Inside, face), enters);
        let met = match marks.at(at) {
            None | Some(Mark::Nothing) => None,
            Some(Mark::Whole) => Some(entry),
            Some(Mark::Shaped(SolidShape::Slant(uphill))) => {
                let (rises_on, positive) = uphill.direction();
                let sign = if positive { 1 } else { -1 };
                let foot = (voxel[rises_on] + i64::from(!positive)) * grid;
                // How far under the slope the ray is at a multiple of its direction, times the fraction's lower part.
                let begins = sign * (from[rises_on] - foot) - (from[1] - voxel[1] * grid);
                let gains = sign * toward[rises_on] - toward[1];
                let crosses = Fraction(-begins, gains);
                let under = |at: Fraction| begins * at.1 + gains * at.0;
                let slope = |at| Some((HitKind::Facet(super::shapes::slope(uphill)), at));
                let is_wall = |axis: usize, goes: i64| (axis, goes) == (1, 1) || (axis, goes) == (rises_on, -sign);
                if under(enters) > 0 || by.is_some_and(|axis| is_wall(axis, toward[axis].signum())) {
                    Some(entry)
                } else if gains > 0 && !past(crosses) && crosses.under(leaves) {
                    slope(crosses)
                } else if !past(leaves) && under(leaves) == 0 && is_wall(out, -toward[out].signum()) {
                    slope(leaves)
                } else {
                    None
                }
            }
            Some(Mark::Shaped(shape)) => {
                let [low, high] = shape.thin().expect("a post or a panel");
                let (mut nears, mut fars, mut first) = (Fraction(-1 << 40, 1), Fraction(1 << 40, 1), None);
                let mut passes = false;
                let mut axes = [0, 1, 2];
                axes.sort_by_key(|&axis| rank(axis, if toward[axis] < 0 { -1 } else { 1 }));
                for axis in axes {
                    let place = |part: i32| voxel[axis] * grid + i64::from(part) * grid / i64::from(PARTS);
                    let [low, high] = [place(low[axis]), place(high[axis])];
                    if toward[axis] == 0 {
                        passes |= high - low < grid && !(low < from[axis] && from[axis] < high);
                        continue;
                    }
                    let (near, far) = if toward[axis] > 0 { (low, high) } else { (high, low) };
                    let (near, far) = (meets_plane(axis, near), meets_plane(axis, far));
                    if !near.under(nears) {
                        (nears, first) = (near, Some(axis));
                    }
                    fars = if far.under(fars) { far } else { fars };
                }
                if passes || !nears.under(fars) || fars.0 <= 0 || (nears.0 > 0 && past(nears)) {
                    None
                } else if nears.0 < 0 {
                    Some((HitKind::Inside, Fraction(0, 1)))
                } else {
                    Some((face(first.expect("a side")), nears))
                }
            }
        };
        if met.is_some() || past(leaves) {
            return (went, met);
        }
        voxel[out] += toward[out].signum();
        (enters, by) = (leaves, Some(out));
    }
}

/// Holds both walks of `shot`, whose eyes are rounded to `from`, to `by_the_table`: the same voxels, the same hit, and as
/// far off as `f32` can tell. Returns the hit and the voxels.
fn goes_by_the_table(shot: &Shot, from: [i64; 3], ground: &Store, marks: &Marks) -> (Option<Hit>, Vec<[i32; 3]>) {
    let toward = shot.toward;
    let (went, met) = by_the_table(marks, from, toward, (shot.reach * FINE as f64) as i64);
    let (hit, aimed) = shot.aim(ground);
    assert_eq!(aimed, went, "{shot:?}: the voxels");
    assert_eq!(hit.map(|hit| hit.kind), met.map(|(kind, _)| kind), "{shot:?}: how it meets {:?}", went.last());
    if let (Some(hit), Some((_, at))) = (hit, met) {
        let length = toward.map(|part| f64::from(part).powi(2)).iter().sum::<f64>().sqrt();
        let far = at.value() * length / FINE as f64 * f64::from(VOXEL_METRES);
        assert!((f64::from(hit.distance) - far).abs() < 1e-6, "{shot:?}: {hit:?} at {}, not {far}", hit.distance);
        let before = went.len().checked_sub(2).map(|last| went[last]);
        assert_eq!(hit.before.map(|at| [at.x, at.y, at.z]), before, "{shot:?}: the voxel it came from");
    }
    assert_eq!(shot.climb(ground, None).1, went, "{shot:?}: the voxels of the ladder's");
    (hit, went)
}

/// What a ray may come through unmet, in voxels: what `f64` rounds off.
const SKIN: f64 = 1e-9;
/// What a told distance is off by, in voxels: what `f32` rounds off.
const TOLD: f64 = 1e-4;

/// Holds what `shot`, from `from` in parts of `GRID`, was told it meets to the exact answer; whether it hit.
fn as_the_reference(shot: &Shot, hit: Option<Hit>, solids: &[Solid], from: [i64; 3]) -> bool {
    let Shot { toward, reach, .. } = *shot;
    let length = toward.map(|part| f64::from(part).powi(2)).iter().sum::<f64>().sqrt();
    // From multiples of the direction in parts of the grid to voxels along the ray.
    let along = |s: Fraction| s.value() * length / f64::from(GRID);
    let (middle, way) = (from.map(|c| c as f64), toward.map(f64::from));
    let first = solids
        .iter()
        .filter(|solid| solid.is_near(middle, way))
        .filter_map(|solid| solid.crossed(from, toward))
        .filter(|span| span.inside && along(span.to).min(reach) - along(span.from) > SKIN)
        .map(|span| along(span.from))
        .fold(f64::INFINITY, f64::min);
    let Some(hit) = hit else {
        assert!(first.is_infinite(), "{shot:?} passes, and is inside something at {first}");
        return false;
    };
    let far = f64::from(hit.distance) / f64::from(VOXEL_METRES);
    assert!(far <= first.min(reach) + TOLD, "{shot:?} meets {hit:?}, and is inside something at {first}");
    let at = [hit.voxel.x, hit.voxel.y, hit.voxel.z];
    let solid = solids.iter().find(|solid| solid.voxel == at).unwrap_or_else(|| panic!("{shot:?}: {hit:?} is open"));
    let place = std::array::from_fn(|i| from[i] as f64 + f64::from(toward[i]) / length * far * f64::from(GRID));
    let off = solid.off(place) / f64::from(GRID);
    assert!(off < TOLD, "{shot:?}: {hit:?} is {off} off what is there");
    if hit.kind != HitKind::Inside {
        assert!(off > -TOLD, "{shot:?}: {hit:?} is met on its skin, not {off} within");
    }
    true
}

/// How a ray of the many is laid: anywhere, or through an edge or a corner of the grid.
fn way(r: &mut Rng, through: bool) -> [i16; 3] {
    loop {
        let way = std::array::from_fn(|_| if through { r.to(9) - 4 } else { r.to(401) - 200 }).map(|c| c as i16);
        if way != [0; 3] {
            return way;
        }
    }
}

/// A million rays from a loft with a post and panels in it, a tenth of them through edges and corners of the grid, and
/// each turned round: they meet what exact fractions say they meet, and none passes the roof.
#[test]
fn a_million_rays_meet_what_exact_fractions_say_and_none_passes_from_loft_to_sky() {
    const RAYS: i32 = 1_000_000;
    let mut voxels = house();
    voxels.extend([
        ([1, 0, 2], Mark::Shaped(SolidShape::Post)),
        ([1, 1, 2], Mark::Shaped(SolidShape::Post)),
        ([0, 0, 3], Mark::Shaped(SolidShape::Panel(NEG_Z))),
        ([2, 0, 3], Mark::Shaped(SolidShape::Panel(POS_X))),
        ([2, 0, 4], Mark::Shaped(SolidShape::Panel(POS_X))),
        ([1, 0, -2], Mark::Shaped(SolidShape::Post)),
        ([1, 3, 7], Mark::Shaped(SolidShape::Panel(NEG_Z))),
    ]);
    let ground = ground_with(&voxels);
    let marks = Marks::of(&voxels);
    let solids: Vec<Solid> = voxels.iter().map(Solid::of).collect();
    let is_solid = |at: [i64; 3]| solids.iter().any(|solid| solid.off(at.map(|c| c as f64)) <= 0.0);
    let grid = i64::from(GRID);
    let in_loft = |at: [i64; 3]| {
        let [x, y, z] = at.map(|c| c.div_euclid(grid));
        let rows = i64::from(ROWS);
        (0..i64::from(LONG)).contains(&x) && y >= 0 && y < z.min(2 * rows - 1 - z) && !is_solid(at)
    };
    let mut r = Rng(seed(7331));
    let (mut thrown, mut out, mut passed) = (0, 0, 0);
    while thrown < RAYS * scale() {
        let through = thrown % 10 == 0;
        let toward = way(&mut r, through);
        let mut from: [i64; 3] = [LONG + 2, ROWS + 2, 2 * ROWS + 2].map(|most| i64::from(r.to(most * GRID) - GRID));
        if through {
            // A place on an edge of the grid or on its corner, and back along the ray from it.
            let free = usize::try_from(r.to(4)).expect("an axis or none");
            let back = i64::from(r.to(3 * GRID));
            from = std::array::from_fn(|i| {
                let on_grid = if i == free { from[i] } else { from[i].div_euclid(grid) * grid };
                on_grid - i64::from(toward[i]) * back / 4
            });
            if (0..3).any(|i| i64::from(toward[i]) * back % 4 != 0) {
                continue;
            }
        }
        if from.iter().any(|c| c.abs() > 14 * grid) {
            continue;
        }
        thrown += 1;
        let shot = |from: [i64; 3], toward, reach| Shot {
            from: from.map(|c| c as f64 / f64::from(GRID)),
            toward,
            reach: reach as f64 / f64::from(GRID),
        };
        let fine = |from: [i64; 3]| from.map(|c| c * FINER);
        let there = shot(from, toward, 12 * grid);
        let (hit, _) = goes_by_the_table(&there, fine(from), &ground, &marks);
        let hit = as_the_reference(&there, hit, &solids, from);
        passed += i32::from(!hit);
        // As far as a whole number of its direction takes it, so that it can be turned round exactly.
        let steps = i64::from(12 * GRID) / toward.iter().map(|&part| i64::from(part).abs()).sum::<i64>();
        let end = std::array::from_fn(|i| from[i] + i64::from(toward[i]) * steps);
        let length = toward.map(|part| f64::from(part).powi(2)).iter().sum::<f64>().sqrt();
        let reach = (length * steps as f64).ceil() as i64;
        let turned = toward.map(|part| -part);
        let back = shot(end, turned, reach);
        let (met, _) = goes_by_the_table(&back, fine(end), &ground, &marks);
        let back = as_the_reference(&back, met, &solids, end);
        let house = |at: [i64; 3]| (-1..=LONG).contains(&((at[0].div_euclid(grid)) as i32)) && at[1] < 3 * grid;
        if in_loft(from) && (!house(end) || end[2] < 0 || end[2] > 6 * grid) {
            out += 1;
            assert!(hit, "from the loft at {from:?} along {toward:?} into the sky");
            assert!(back, "from the sky at {end:?} along {turned:?} into the loft at {from:?}");
        }
    }
    assert!(out > thrown / 20 && passed > thrown / 20, "{out} from the loft and {passed} past everything of {thrown}");
}

/// Eyes anywhere `f32` can put them, also so near a chunk's low corner that what is left to a plane has more places than
/// `f64` holds, see as from the nearest part of `FINE`, along any direction an aim can have.
#[test]
fn eyes_anywhere_see_as_from_the_nearest_place_of_a_fine_grid() {
    let marks = Marks::of(&house());
    let ground = ground_with(&house());
    let mut r = Rng(seed(4_711));
    let mut long = 0;
    for _ in 0..100_000 * scale() {
        // A place in the corner's voxel, as many powers of two off its low sides.
        let from: [f64; 3] =
            std::array::from_fn(|_| f64::from((r.to(1 << 20) as f32 / (1 << 20) as f32) * 2.0_f32.powi(-r.to(40))));
        let most = if r.to(2) == 0 { 4 } else { i32::from(i16::MAX) };
        let toward = std::array::from_fn(|_| (r.to(2 * most + 1) - most) as i16);
        if toward == [0; 3] {
            continue;
        }
        let fine = from.map(|c| (c * FINE as f64).round_ties_even() as i64);
        let (_, went) = goes_by_the_table(&Shot { from, toward, reach: 12.0 }, fine, &ground, &marks);
        long += u32::from(went.len() > 3);
    }
    assert!(long > 10_000, "{long} rays through a few voxels");
}

/// A ray through edges and corners of the grid goes back through the voxels it came by.
#[test]
fn a_ray_through_edges_and_corners_goes_back_by_the_voxels_it_came_by() {
    let ground = open_air();
    let mut r = Rng(seed(90_210));
    let mut corners = 0;
    for _ in 0..20_000 * scale() {
        let toward: [i16; 3] = std::array::from_fn(|_| (r.to(15) - 7) as i16);
        if toward.iter().filter(|&&part| part != 0).count() < 2 {
            continue;
        }
        let place: [i32; 3] = std::array::from_fn(|_| r.to(4) + 2);
        let free = r.to(6) as usize;
        let [before, after] = [0; 2].map(|_| 2 * r.to(GRID / 2) + 1);
        let end = |steps: i32| {
            std::array::from_fn(|i| {
                let off_grid = if i == free || toward[i] == 0 { 341.5 / f64::from(GRID) } else { 0.0 };
                f64::from(place[i]) + off_grid + f64::from(i32::from(toward[i]) * steps) / f64::from(GRID)
            })
        };
        let length = toward.map(|part| f64::from(part).powi(2)).iter().sum::<f64>().sqrt();
        let shot = Shot { from: end(-before), toward, reach: length * f64::from(before + after) / f64::from(GRID) };
        let back = Shot { from: end(after), toward: toward.map(|part| -part), reach: shot.reach };
        let (_, went) = shot.aim(&ground);
        let (_, mut came) = back.aim(&ground);
        came.reverse();
        assert_eq!(went, came, "{shot:?}");
        assert_eq!(shot.climb(&ground, None).1, went, "{shot:?}, the ladder's");
        corners += u32::from(went.len() > 3);
    }
    assert!(corners > 5_000, "{corners} rays through a few voxels");
}
