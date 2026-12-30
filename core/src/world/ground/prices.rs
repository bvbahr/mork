//! What each kind of work of placing a square's buildings costs, each timed by itself in one batch
//! (task/square-table), so that no clock is read inside a loop that is judged. The work is the placement's own
//! functions, on the ground and the buildings of one square.

use std::hint::black_box;
use std::time::Duration;

use super::{
    BuiltBuilding, CELL, EntranceAccess, OutsideDoor, PlacementCtx, STANDING_HEADROOM, boxes_overlap_xz,
    build_buildings, cell_low_ground_y, step_margin_ground_clears, strip_voxel,
};
use crate::world::map::{Builder, List, Map, Square};

/// One kind of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A lattice column worked out.
    Column,
    /// A voxel of an entrance strip whose ground is worked out to find the steps.
    StripGround,
    /// A voxel of an entrance strip asked whether a road treads it.
    RoadTread,
    /// The same voxel's cell held against the tread's height.
    StripCell,
    /// A voxel of the building sampled.
    VoxelSample,
    /// Two entrances of one building compared.
    Pair,
    /// A door's box compared between a try and a building that stands.
    DoorBox,
    /// A road query of the road clearance.
    RoadClear,
    /// A further spot of a lone plot asked for.
    LoneTry,
}

pub const KINDS: [Kind; 9] = [
    Kind::Column,
    Kind::StripGround,
    Kind::RoadTread,
    Kind::StripCell,
    Kind::VoxelSample,
    Kind::Pair,
    Kind::DoorBox,
    Kind::RoadClear,
    Kind::LoneTry,
];

/// What one kind took: `ops` pieces of it in `time`. No pieces where the square has none of that kind.
#[derive(Clone, Copy, Debug)]
pub struct Price {
    pub kind: Kind,
    pub ops: u64,
    pub time: Duration,
}

/// Times of each kind that a batch repeats its work.
const REPS: u32 = 20;
/// Entrances whose strips are walked.
const DOORS: usize = 16;
/// Lattice steps a strip is walked to, out from its wall.
const STRIPS: i32 = 6;

/// Prices every kind on `square`, in the order of [`KINDS`], with the caller's clock.
#[must_use]
pub fn measure(map: &Map, seed: u64, square: Square, clock: fn() -> Option<Duration>) -> Vec<Price> {
    let now = || clock().expect("the caller's clock tells the time");
    let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
    builder.build(map, seed, square, &mut list);
    let (standing, all_doors) = build_buildings(map, seed, &list, square);
    let accesses: Vec<Vec<EntranceAccess>> = standing
        .iter()
        .map(|b| b.doors.of(&all_doors).iter().map(|door| door.access(&b.placed, &map.buildings)).collect())
        .collect();
    let mut ctx = PlacementCtx::new(map, seed, &list, square);
    let doors: Vec<(&BuiltBuilding, &EntranceAccess)> =
        standing.iter().zip(&accesses).flat_map(|(b, of)| of.iter().map(move |a| (b, a))).take(DOORS).collect();
    let timed = |kind, work: &mut dyn FnMut() -> u64| {
        let began = now();
        let ops = work();
        Price { kind, ops, time: now().saturating_sub(began) }
    };

    let column = timed(Kind::Column, &mut || {
        let mut ops = 0;
        for b in &standing {
            let [x0, z0] = [b.placed.origin[0], b.placed.origin[2]].map(|at| at.div_euclid(CELL) * CELL);
            let [x1, z1] = [b.bounds_max[0], b.bounds_max[2]].map(|at| at.div_euclid(CELL) * CELL);
            for z in (z0..=z1).step_by(CELL as usize) {
                for x in (x0..=x1).step_by(CELL as usize) {
                    if ctx.in_square_voxel(x, z) {
                        black_box(ctx.foot(x, z));
                        ops += 1;
                    }
                }
            }
        }
        ops
    });

    let [ground, tread, cell, voxel] = [Kind::StripGround, Kind::RoadTread, Kind::StripCell, Kind::VoxelSample]
        .map(|kind| strips(&mut ctx, map, &doors, kind, clock));

    let pair = timed(Kind::Pair, &mut || {
        let mut ops = 0;
        for _ in 0..REPS {
            for of in &accesses {
                ops += pairs(black_box(of));
            }
        }
        ops
    });
    let door_box = timed(Kind::DoorBox, &mut || {
        let mut ops = 0;
        for a in &standing {
            for b in &standing {
                if !std::ptr::eq(a, b) {
                    black_box(intrudes(black_box(a), black_box(b), &all_doors));
                    ops += u64::from(a.doors.len + b.doors.len);
                }
            }
        }
        ops
    });
    let road = timed(Kind::RoadClear, &mut || {
        let mut ops = 0;
        for b in &standing {
            let [min, max] = [b.bounds_min, b.bounds_max].map(|at| [at[0], at[2]]);
            black_box(ctx.clear_of_roads(min, max));
            // As many queries as it asks of a building that is clear of them.
            let [w, d] = [0, 1].map(|i| u64::from((max[i] - min[i]).unsigned_abs().div_ceil(2) + 1));
            ops += w * d;
        }
        ops
    });
    let lone = timed(Kind::LoneTry, &mut || {
        let mut ops = 0;
        for at in 0..list.lone_count() {
            let Some(first) = list.lone_at(map, seed, at) else { continue };
            for spot in 1..4 {
                black_box(list.lone_try_spot(map, seed, first.plot, first.kind, spot));
                ops += 1;
            }
        }
        ops
    });
    vec![column, ground, tread, cell, voxel, pair, door_box, road, lone]
}

/// Walks each of `doors`' strips for one kind of work, the walk timed [`REPS`] times over after one that
/// fills the cache.
fn strips(
    ctx: &mut PlacementCtx<'_>,
    map: &Map,
    doors: &[(&BuiltBuilding, &EntranceAccess)],
    kind: Kind,
    clock: fn() -> Option<Duration>,
) -> Price {
    let now = || clock().expect("the caller's clock tells the time");
    let mut all = Price { kind, ops: 0, time: Duration::ZERO };
    for &(building, access) in doors {
        let (lat_min, lat_max) = (access.lat_min, access.lat_max);
        let walk = |ctx: &mut PlacementCtx<'_>| {
            let mut ops = 0;
            for s in 1..=STRIPS {
                if kind == Kind::StripGround {
                    black_box(ctx.try_strip_ground_q(access.outward, access.wall, lat_min, lat_max, s));
                    ops += u64::from((lat_max - lat_min).unsigned_abs());
                    continue;
                }
                for lat in (lat_min - 1)..=lat_max {
                    let (wx, wz) = strip_voxel(access.outward, access.wall, s, lat);
                    if !ctx.in_square_voxel(wx, wz) {
                        continue;
                    }
                    match kind {
                        Kind::RoadTread => {
                            black_box(ctx.on_road_tread(wx, wz));
                            ops += 1;
                        }
                        Kind::StripCell => {
                            let (feet, lx, lz) = ctx.cell_feet_for_voxel(wx, wz);
                            black_box(cell_low_ground_y(&feet));
                            black_box(step_margin_ground_clears(
                                &feet,
                                lx,
                                lz,
                                access.floor_y,
                                2,
                                crate::movement::facets::Limit::FIFTY_DEGREES,
                            ));
                            ops += 1;
                        }
                        _ => {
                            for wy in access.floor_y..access.floor_y + STANDING_HEADROOM {
                                let low = access.floor_y;
                                black_box(map.buildings.sample_voxel(&building.placed, wx, wy, wz, low));
                                ops += 1;
                            }
                        }
                    }
                }
            }
            ops
        };
        walk(ctx);
        let began = now();
        all.ops += (0..REPS).map(|_| walk(ctx)).sum::<u64>();
        all.time += now().saturating_sub(began);
    }
    all
}

/// Compares each entrance with those before it, as a try does, and returns how many pairs.
fn pairs(accesses: &[EntranceAccess]) -> u64 {
    let mut many = 0;
    for (at, access) in accesses.iter().enumerate() {
        let (min, max) = (access.bounds_min(), access.bounds_max());
        let (smin, smax) = access.strip_bounds_xz();
        for prev in accesses.iter().take(at) {
            let (low, high) = (prev.bounds_min(), prev.bounds_max());
            let (walk_low, walk_high) = prev.strip_bounds_xz();
            black_box(
                boxes_overlap_xz([min[0], min[2]], [max[0], max[2]], walk_low, walk_high)
                    || boxes_overlap_xz([low[0], low[2]], [high[0], high[2]], smin, smax),
            );
            many += 1;
        }
    }
    many
}

/// Whether either building's entrances reach into the other's box, as a try asks of one that stands.
fn intrudes(a: &BuiltBuilding, b: &BuiltBuilding, doors: &[OutsideDoor]) -> bool {
    let into = |from: &BuiltBuilding, of: &BuiltBuilding| {
        from.doors.of(doors).iter().any(|access| {
            let (min, max) = access.strip_bounds_xz();
            boxes_overlap_xz(min, max, [of.bounds_min[0], of.bounds_min[2]], [of.bounds_max[0], of.bounds_max[2]])
        })
    };
    into(a, b) || into(b, a)
}
