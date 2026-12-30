use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::content::tests_support::{test_block, test_shared};
use crate::content::{BlockFinish, BlocksContent};
use crate::movement::facets::{CELL_VOXELS, NODES as FACET_NODES, NODES_A_SIDE};
use crate::world::ChunkPos;
use crate::world::block::{Facing, MORK_SHAPE_SLANT, MorkBlockId};
use crate::world::chunk::{self, SLOT_BYTES, air, store, words};
use crate::world::coords::{AREA, VOLUME, column_index, local_index, local_xyz};
use crate::world::ground::chunk_ground_from;
use crate::world::light::{
    ColumnTops, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour, neighbour_column_offset, neighbour_offset,
};
use crate::world::mesh::{JobGround, MAX_QUADS, Mesher};
use crate::world::voxel::{RampMode, Voxel};
use mork_test_support::thread_allocations;

/// A block's place in the centre chunk.
type Cell = [usize; 3];

/// Exact integer units per voxel matching both 1/64-voxel facets (`75`) and `MAX_SLIDE_MM / 3`
/// slide steps (`224`, since `(70 / 3) / 500 = 7 / 150` and `lcm(64, 150) = 4800`).
const UNIT_VOXEL: i32 = 4800;
const UNIT_FACET: i32 = 75;
const UNIT_SLIDE: i32 = 224;
const _: () = assert!(UNIT_VOXEL == 64 * UNIT_FACET && UNIT_VOXEL * MAX_SLIDE_MM as i32 == 3 * 500 * UNIT_SLIDE);

const ADJ: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

/// `dirt` slides the whole way, `brick` slides less, `wood` is upright; the rest state no finish.
fn table() -> MorkBlockTable {
    let mut table = test_shared().table();
    let finish = MorkFinish {
        panel: [2, 4],
        rows: [1, 2],
        upright: 0,
        tone_percent: 10,
        dirt_colour: [60, 50, 40],
        dirt_percent: 50,
        slide_mm: MAX_SLIDE_MM,
        seed: 2,
    };
    table.finish[usize::from(test_block("dirt"))] = finish;
    table.finish[usize::from(test_block("brick"))] = MorkFinish { slide_mm: 30, seed: 1, ..finish };
    table.finish[usize::from(test_block("wood"))] =
        MorkFinish { panel: [1, 3], rows: [1, 2], upright: 1, seed: 11, ..finish };
    table
}

/// The centre chunk holding what `fill` says, in the open: every open voxel has the whole sky.
fn volume_with(table: &MorkBlockTable, fill: &dyn Fn(Cell) -> MorkBlockId) -> LightVolume {
    let mut volume = LightVolume::new();
    volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
    for n in 0..NEIGHBOURS {
        let centre = n == neighbour(0, 0, 0);
        let blocks = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            if centre { fill([x, y, z]) } else { AIR }
        });
        volume.lay(n, blocks, table);
    }
    volume.flood(table);
    volume
}

fn volume(fill: &dyn Fn(Cell) -> MorkBlockId) -> LightVolume {
    volume_with(&table(), fill)
}

fn mesh_with(mesher: &mut Mesher, finisher: &mut Finisher, volume: &LightVolume, table: &MorkBlockTable) -> Vec<Quad> {
    let slopes = Slopes::default();
    let mut quads = Vec::with_capacity(MAX_QUADS);
    mesher.mesh(volume, &slopes, &mut quads);
    finisher.finish(volume, FinishGround::Slopes(&slopes), table, 0, &mut quads);
    quads
}

fn mesh(volume: &LightVolume) -> Vec<Quad> {
    mesh_with(&mut Mesher::new(), &mut Finisher::new(), volume, &table())
}

/// Each corner of each ordinary face: where it lies on the grid and how far it slides in world axes.
fn slid_corners(quads: &[Quad]) -> impl Iterator<Item = (Quad, Cell, Slide)> {
    quads.iter().filter(|q| !q.is_facet() && !q.is_sloped() && !q.is_ladder()).flat_map(|&quad| {
        let (_, ua, va) = AXES[quad.face() / 2];
        corners(quad).into_iter().enumerate().map(move |(k, at)| {
            let mut slide = [0; 3];
            [slide[ua], slide[va]] = quad.slide(k);
            (quad, at, slide)
        })
    })
}

/// Shapes a corner must hold still at or slide along: a wall one block thick with a hole one block
/// wide, a floor that ends at it, and blocks that touch at an edge and at a tip.
fn shapes([x, y, z]: Cell) -> MorkBlockId {
    let (dirt, brick) = (test_block("dirt"), test_block("brick"));
    let wall = z == 4 && (2..14).contains(&x) && (2..10).contains(&y) && [x, y] != [7, 5];
    let floor = y == 2 && (2..14).contains(&x) && (5..10).contains(&z);
    let edge = z == 8 && [[3, 12], [4, 13]].contains(&[x, y]);
    let tip = [[8, 12, 8], [9, 13, 9]].contains(&[x, y, z]);
    if wall && x >= 8 {
        brick
    } else if wall || floor || edge || tip {
        dirt
    } else {
        AIR
    }
}

/// A wall across the chunk, on ground, with a glass pane in it.
fn on_ground([x, y, z]: Cell) -> MorkBlockId {
    if y == 3 {
        test_block("stone")
    } else if z == 8 && (4..12).contains(&y) {
        if [x, y] == [5, 8] { test_block("glass") } else { test_block("dirt") }
    } else {
        AIR
    }
}

/// Which faces are which: each ordinary block's side.
fn sides(quads: &[Quad]) -> BTreeMap<(Cell, usize), Quad> {
    quads
        .iter()
        .filter(|q| !q.is_facet() && !q.is_sloped() && !q.is_ladder())
        .map(|&quad| {
            let mut block = quad.origin();
            block[quad.face() / 2] -= quad.face() % 2;
            ((block, quad.face()), quad)
        })
        .collect()
}

#[test]
fn all_faces_at_a_corner_give_it_one_place() {
    let quads = mesh(&volume(&shapes));
    let mut places = BTreeMap::new();
    for (quad, at, slide) in slid_corners(&quads) {
        let first = *places.entry(at).or_insert(slide);
        assert_eq!(slide, first, "corner {at:?} of {quad:?}");
    }
    let slid = places.values().filter(|&&slide| slide != [0; 3]).count();
    assert!(slid > 40, "only {slid} corners slide");
}

/// No point of a face leaves the true surface: each is still on a block's side that lies open.
#[test]
fn no_corner_leaves_the_surface() {
    const VOXEL_MM: i32 = 500;
    // A voxel in the unit of the points below: thirds of a millimetre, in quarters of a quarter of a face.
    const VOXEL: i32 = VOXEL_MM * 3 * 16;
    let volume = volume(&shapes);
    let quads = mesh(&volume);
    let full = |cell: [i32; 3]| {
        let [x, y, z] = cell.map(|c| CENTRE.checked_add_signed(c as isize).expect("in the volume"));
        volume.id(volume_index(x, y, z)) != AIR
    };
    for quad in &quads {
        let (axis, ua, va) = AXES[quad.face() / 2];
        let outward = if quad.face() % 2 == 1 { 1 } else { -1 };
        let points: Vec<[i32; 3]> = corners(*quad)
            .into_iter()
            .enumerate()
            .map(|(k, at)| {
                let mut point = at.map(|c| c as i32 * VOXEL_MM * 3);
                for (along, steps) in [ua, va].into_iter().zip(quad.slide(k)) {
                    point[along] += i32::from(steps) * i32::from(MAX_SLIDE_MM);
                }
                point
            })
            .collect();
        for (i, j) in (0..=4).flat_map(|i| (0..=4).map(move |j| (i, j))) {
            let weights = [(4 - i) * (4 - j), i * (4 - j), i * j, (4 - i) * j];
            let point: [i32; 3] =
                std::array::from_fn(|a| points.iter().zip(weights).map(|(p, w)| p[a] * w).sum::<i32>());
            let cells = |a: usize| [(point[a] - 1).div_euclid(VOXEL), point[a].div_euclid(VOXEL)];
            let open = cells(ua).iter().any(|&u| {
                cells(va).iter().any(|&v| {
                    let mut behind = [0; 3];
                    (behind[ua], behind[va]) = (u, v);
                    behind[axis] = point[axis] / VOXEL - i32::from(outward == 1);
                    let mut front = behind;
                    front[axis] += outward;
                    full(behind) && !full(front)
                })
            });
            assert!(open, "{quad:?} leaves the surface at {point:?}");
        }
    }
}

/// Every face's `(tone, dirt)` matches its exact panel from place (horizontal and upright), every
/// dirt step `0..=3` appears, unfinished blocks stay plain, and coarse faces match their outer
/// plane's `(tone, dirt)` with no slides.
fn assert_wall_panel_grid(
    tbl: &MorkBlockTable,
    kind: MorkBlockId,
    x0: usize,
    y0: usize,
    rows_top_down: &[&[(u8, u8)]],
    expected_top: Option<&[(u8, u8)]>,
) {
    let height = rows_top_down.len();
    let width = rows_top_down[0].len();
    let stone = test_block("stone");
    let glass = test_block("glass");
    // Place the wall on z = 9 (outer +z face at z = 10, whole-metre aligned) so coarse level-1
    // outer +z faces sit on the exact same panel plane as the fine wall.
    let fill = |[x, y, z]: Cell| {
        if z == 9 && (x0..x0 + width).contains(&x) && (y0..y0 + height).contains(&y) {
            kind
        } else if [x, y, z] == [x0, y0 - 1, 9] {
            stone
        } else if [x, y, z] == [x0 + width, y0, 9] {
            glass
        } else {
            AIR
        }
    };
    let vol = volume_with(tbl, &fill);
    let near = mesh_with(&mut Mesher::new(), &mut Finisher::new(), &vol, tbl);
    for &q in &near {
        if !tbl.finish(q.block()).is_stated() {
            assert_eq!((q.tone(), q.dirt(), q.is_slid()), (0, 0, false), "unfinished block stayed plain: {q:?}");
        }
    }
    for (row_from_top, expected_row) in rows_top_down.iter().enumerate() {
        let y = y0 + height - 1 - row_from_top;
        for (col, &expected) in expected_row.iter().enumerate() {
            let x = x0 + col;
            let quad = near
                .iter()
                .find(|q| q.face() == 5 && q.origin() == [x, y, 10])
                .unwrap_or_else(|| panic!("missing +z quad at [{x}, {y}, 10]"));
            assert_eq!((quad.tone(), quad.dirt()), expected, "fine +z mismatch at [{x}, {y}, 9]");
        }
    }
    if let Some(top_row) = expected_top {
        for (col, &expected) in top_row.iter().enumerate() {
            let x = x0 + col;
            let quad = near
                .iter()
                .find(|q| q.face() == 3 && q.origin() == [x, y0 + height, 9])
                .unwrap_or_else(|| panic!("missing +y top quad at [{x}, {}, 9]", y0 + height));
            assert_eq!((quad.tone(), quad.dirt()), expected, "fine +y top mismatch at [{x}, {}, 9]", y0 + height - 1);
        }
    }
    // Coarse level 1 matches the fine outer +z plane at every even (x, y) origin and never slides.
    let mut coarse = Vec::with_capacity(MAX_QUADS);
    let slopes = Slopes::default();
    Mesher::new().mesh_coarse(&vol, 1, &mut coarse);
    Finisher::new().finish(&vol, FinishGround::Slopes(&slopes), tbl, 1, &mut coarse);
    for &q in &coarse {
        assert!(!q.is_slid(), "coarse quad must never slide: {q:?}");
    }
    for y in (y0..y0 + height).step_by(2) {
        let row_from_top = y0 + height - 1 - y;
        for x in (x0..x0 + width).step_by(2) {
            let quad = coarse
                .iter()
                .find(|q| q.face() == 5 && q.origin() == [x, y, 10])
                .unwrap_or_else(|| panic!("missing coarse +z quad at [{x}, {y}, 10]"));
            assert_eq!(
                (quad.tone(), quad.dirt()),
                rows_top_down[row_from_top][x - x0],
                "coarse +z mismatch at [{x}, {y}, 10]"
            );
        }
    }
}

/// One small wall per kind (brick, concrete, upright wood with multi-block `rows`) is checked
/// against hand-written expected `(tone, dirt)` rows from an inspected run, plus coarse level-1
/// alignment, upright top orientation, every dirt step `0..=3`, and unfinished blocks staying plain.
#[test]
fn a_face_has_the_exact_panel_tone_and_dirt_and_coarse_matches() {
    let mut tbl = test_shared().table();
    let (brick, concrete, wood) = (test_block("brick"), test_block("dirt"), test_block("wood"));
    tbl.finish[usize::from(brick)] = MorkFinish {
        panel: [1, 2],
        rows: [1, 1],
        upright: 0,
        tone_percent: 17,
        dirt_colour: [84, 64, 58],
        dirt_percent: 25,
        slide_mm: 30,
        seed: 1,
    };
    tbl.finish[usize::from(concrete)] = MorkFinish {
        panel: [3, 6],
        rows: [1, 1],
        upright: 0,
        tone_percent: 7,
        dirt_colour: [95, 89, 76],
        dirt_percent: 40,
        slide_mm: 70,
        seed: 2,
    };
    tbl.finish[usize::from(wood)] = MorkFinish {
        panel: [1, 3],
        rows: [1, 2],
        upright: 1,
        tone_percent: 17,
        dirt_colour: [70, 60, 48],
        dirt_percent: 20,
        slide_mm: 70,
        seed: 11,
    };

    // Brick: 6x4 wall at x=2..8, y=4..8, z=9 (1-2 block horizontal courses, dirt 0..=3 present).
    let brick_rows: &[&[(u8, u8)]] = &[
        &[(3, 3), (6, 0), (3, 1), (6, 0), (6, 0), (5, 2)], // y=7
        &[(4, 2), (4, 2), (7, 0), (7, 0), (6, 0), (2, 3)], // y=6
        &[(5, 2), (3, 3), (3, 3), (4, 2), (3, 0), (3, 0)], // y=5
        &[(3, 0), (3, 0), (7, 0), (7, 0), (6, 2), (4, 0)], // y=4
    ];
    assert_wall_panel_grid(&tbl, brick, 2, 4, brick_rows, None);

    // Concrete: 8x4 wall at x=2..10, y=4..8, z=9 (3-6 block horizontal slabs).
    let concrete_rows: &[&[(u8, u8)]] = &[
        &[(2, 0), (2, 0), (2, 0), (2, 0), (5, 0), (5, 0), (5, 0), (1, 2)], // y=7
        &[(5, 3), (5, 3), (1, 0), (1, 0), (1, 0), (1, 0), (1, 0), (7, 0)], // y=6
        &[(6, 3), (2, 0), (2, 0), (2, 0), (2, 0), (6, 0), (6, 0), (6, 0)], // y=5
        &[(2, 3), (2, 3), (2, 3), (3, 3), (3, 3), (3, 3), (2, 3), (2, 3)], // y=4
    ];
    assert_wall_panel_grid(&tbl, concrete, 2, 4, concrete_rows, None);

    // Upright wood: 6x5 wall at x=2..8, y=4..9, z=9 with `rows: [1, 2]` (note 2-block-wide
    // vertical board across x=3..=4, vertical runs of 1-3 blocks, and horizontal +y top).
    let upright_wood_rows: &[&[(u8, u8)]] = &[
        &[(7, 0), (2, 3), (2, 3), (6, 3), (6, 0), (2, 2)], // y=8
        &[(2, 0), (2, 3), (2, 3), (4, 0), (4, 0), (1, 0)], // y=7
        &[(2, 0), (5, 0), (5, 0), (5, 0), (4, 0), (5, 0)], // y=6
        &[(4, 0), (6, 0), (6, 0), (5, 0), (4, 1), (5, 0)], // y=5
        &[(4, 0), (6, 0), (6, 0), (5, 0), (4, 1), (5, 0)], // y=4
    ];
    let upright_wood_top: &[(u8, u8)] = &[(3, 0), (3, 0), (6, 0), (6, 0), (6, 0), (2, 0)];
    assert_wall_panel_grid(&tbl, wood, 2, 4, upright_wood_rows, Some(upright_wood_top));
}

/// A row's border hits its set spread every `ROW_SPAN` blocks and interpolates linearly between
/// them, including across negative world coordinates.
#[test]
fn a_row_border_runs_linearly_between_set_places() {
    for y in [-5, 0, 7] {
        for cz in [-2, 0, 3] {
            for cx in [-3, 0, 2] {
                let s00 = spread(&[cx, y, cz, 1]);
                let s10 = spread(&[cx + 1, y, cz, 1]);
                let s01 = spread(&[cx, y, cz + 1, 1]);
                let s11 = spread(&[cx + 1, y, cz + 1, 1]);
                assert_eq!(row_border(cx * ROW_SPAN, y, cz * ROW_SPAN), s00);
                for fz in 0..=ROW_SPAN {
                    for fx in 0..=ROW_SPAN {
                        let near = s00 * (ROW_SPAN - fx) + s10 * fx;
                        let far = s01 * (ROW_SPAN - fx) + s11 * fx;
                        let expected = (near * (ROW_SPAN - fz) + far * fz) / (ROW_SPAN * ROW_SPAN);
                        assert_eq!(
                            row_border(cx * ROW_SPAN + fx, y, cz * ROW_SPAN + fz),
                            expected,
                            "bilinear slant at ({cx}*4+{fx}, {y}, {cz}*4+{fz})"
                        );
                    }
                }
                // Along a wall line (fz == 0), values run monotonically between set places.
                let line: Vec<i32> =
                    (0..=ROW_SPAN).map(|fx| row_border(cx * ROW_SPAN + fx, y, cz * ROW_SPAN)).collect();
                let increasing = line.windows(2).all(|w| w[0] <= w[1]);
                let decreasing = line.windows(2).all(|w| w[0] >= w[1]);
                assert!(increasing || decreasing, "row border must slant monotonically: {line:?}");
            }
        }
    }
}

/// Independent geometric classification of all 256 ways to fill the 8 cells around a corner:
/// builds the exposed unit faces at `(0, 0, 0)` and checks whether sliding along each axis keeps
/// every exposed face in its own plane and inside the exposed surface both ways.
#[test]
fn all_256_cell_fillings_match_independent_surface_geometry() {
    let geometric_free_axes = |full: [bool; 8]| -> [bool; 3] {
        let mut faces: BTreeSet<(usize, usize, usize)> = BTreeSet::new();
        for a in 0..8 {
            if !full[a] {
                continue;
            }
            for face_axis in 0..3 {
                let b = a ^ (1 << face_axis);
                if !full[b] {
                    faces.insert((a, b, face_axis));
                }
            }
        }
        if faces.is_empty() {
            return [false; 3];
        }
        std::array::from_fn(|axis| {
            faces.iter().all(|&(a, b, face_axis)| {
                face_axis != axis && faces.contains(&(a ^ (1 << axis), b ^ (1 << axis), face_axis))
            })
        })
    };

    let mut counts = [0usize; 4];
    for mask in 0..=255u8 {
        let full: [bool; 8] = std::array::from_fn(|c| (mask >> c) & 1 != 0);
        let actual = free_axes(full);
        let expected = geometric_free_axes(full);
        assert_eq!(actual, expected, "mask {mask:#04x} ({full:?})");
        let n_free = actual.into_iter().filter(|&ok| ok).count();
        counts[n_free] += 1;
    }
    assert_eq!(counts, [220, 30, 6, 0], "counts by free axes across all 256 fillings");
}

/// The farthest a corner slides is the largest whole step within what its block states, never past
/// it; where kinds meet, a corner takes the smallest slide.
#[test]
fn a_slide_never_passes_what_its_block_states() {
    for (stated_mm, steps) in [(0, 0), (15, 0), (23, 0), (24, 1), (40, 1), (47, 2), (70, 3)] {
        let farthest = (-UNIT..=UNIT).map(|spread| step(spread, stated_mm).unsigned_abs()).max();
        assert_eq!(farthest, Some(steps), "{stated_mm} mm");
    }

    let quads = mesh(&volume(&shapes));
    let brick = test_block("brick");
    let stiff: BTreeSet<Cell> =
        quads.iter().filter(|quad| quad.block() == brick).flat_map(|&quad| corners(quad)).collect();
    let most = |at_brick: bool| {
        slid_corners(&quads)
            .filter(|(_, at, _)| stiff.contains(at) == at_brick)
            .flat_map(|(_, _, slide)| slide)
            .map(i8::abs)
            .max()
    };
    assert_eq!((most(true), most(false)), (Some(1), Some(3)));
}

/// A ramp resting on a **finished** block still pins every corner touching its open sloped voxel
/// (`Slopes::has_slope`), which guessing from the block below misses.
#[test]
fn a_ramp_on_a_finished_block_pins_touching_corners() {
    let table = table();
    let dirt = test_block("dirt");
    let mut blocks_buf = air();
    for y in 0..EDGE {
        for z in 0..EDGE {
            for x in 0..EDGE {
                // Finished `dirt` step floor rising from y=3 to y=4 at x>=8, marked to ramp over
                // the finished blocks, alongside a finished `dirt` wall at z=8.
                let is_floor = y == 3 || (y == 4 && x >= 8 && z < 8);
                let is_wall = z == 8 && (4..12).contains(&y) && (2..14).contains(&x);
                let voxel = if is_floor {
                    Voxel::new(dirt, RampMode::On(3)).expect("fits")
                } else if is_wall {
                    Voxel::new(dirt, RampMode::Off).expect("fits")
                } else {
                    Voxel::default()
                };
                blocks_buf[local_index(x, y, z)] = voxel;
            }
        }
    }
    let mut slot = vec![0u8; SLOT_BYTES];
    store(&blocks_buf, &mut slot);
    let mut vol = LightVolume::new();
    vol.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
    vol.lay(neighbour(0, 0, 0), words(&slot), &table);
    vol.flood(&table);

    let mut sources: [Option<&[u8]>; NEIGHBOURS] = [None; NEIGHBOURS];
    sources[neighbour(0, 0, 0)] = Some(&slot);
    let ground = JobGround::new(ChunkPos::new(0, 0, 0), sources);
    let mut slopes = Slopes::default();
    slopes.derive(&vol, &ground, &table, 3);

    // Collect every open voxel directly beside the wall that carries a slope over a finished block.
    let mut slope_corners: BTreeSet<Cell> = BTreeSet::new();
    let mut slope_cells_beside_wall = 0usize;
    for y in 0..EDGE {
        for z in 0..EDGE {
            for x in 0..EDGE {
                if slopes.has_slope([x, y, z]) {
                    if z == 7 {
                        slope_cells_beside_wall += 1;
                    }
                    for dy in 0..=1 {
                        for dz in 0..=1 {
                            for dx in 0..=1 {
                                slope_corners.insert([x + dx, y + dy, z + dz]);
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(slope_cells_beside_wall > 0, "expected slopes on finished blocks beside the wall");

    let mut quads = Vec::with_capacity(MAX_QUADS);
    Mesher::new().mesh(&vol, &slopes, &mut quads);
    Finisher::new().finish(&vol, FinishGround::Slopes(&slopes), &table, 0, &mut quads);

    let mut pinned_checked = 0usize;
    let mut higher_slid = 0usize;
    for (quad, at, slide) in slid_corners(&quads) {
        if slope_corners.contains(&at) {
            assert_eq!(slide, [0; 3], "corner {at:?} touching ramp on finished block must stay put: {quad:?}");
            pinned_checked += 1;
        } else if at[1] >= 7 && slide != [0; 3] {
            higher_slid += 1;
        }
    }
    assert!(pinned_checked > 4, "checked pinned ramp corners: {pinned_checked}");
    assert!(higher_slid > 10, "upper wall corners still slide: {higher_slid}");
}

/// Digging unfinished ground from under a wall unpins the corners that touched it without
/// recolouring any face of the wall above.
#[test]
fn ground_dug_from_under_a_wall_unpins_corners_without_recolouring() {
    let table = table();
    let (dirt, stone) = (test_block("dirt"), test_block("stone"));
    let scene = |dug: bool| {
        move |[x, y, z]: Cell| {
            if z == 8 && (2..14).contains(&x) && (4..12).contains(&y) {
                dirt
            } else if y == 3 && !(dug && (4..12).contains(&x) && (7..=9).contains(&z)) {
                stone
            } else {
                AIR
            }
        }
    };
    let before = sides(&mesh(&volume_with(&table, &scene(false))));
    let after = sides(&mesh(&volume_with(&table, &scene(true))));

    let mut wall_faces = 0usize;
    let mut unpinned_foot = 0usize;
    for (&(voxel, face), &was) in &before {
        if was.block() != dirt {
            continue;
        }
        let now = after[&(voxel, face)];
        assert_eq!((now.tone(), now.dirt()), (was.tone(), was.dirt()), "wall face {voxel:?} face {face} recoloured");
        wall_faces += 1;
        let (_, ua, va) = AXES[face / 2];
        for (k, at) in corners(was).into_iter().enumerate() {
            let mut s_was = [0; 3];
            let mut s_now = [0; 3];
            [s_was[ua], s_was[va]] = was.slide(k);
            [s_now[ua], s_now[va]] = now.slide(k);
            if at[1] == 4 && (5..12).contains(&at[0]) {
                assert_eq!(s_was, [0; 3], "foot corner {at:?} must be pinned while touching stone");
                if s_now != [0; 3] {
                    unpinned_foot += 1;
                }
            }
        }
    }
    assert!(wall_faces > 100, "checked wall faces: {wall_faces}");
    assert!(unpinned_foot > 0, "digging ground under the wall must unpin foot corners");
}

#[test]
fn corners_at_border_glass_and_uneven_light_stay_put() {
    let quads = mesh(&volume(&on_ground));
    let mut free = 0usize;
    let mut at_glass = 0usize;
    for (quad, at, slide) in slid_corners(&quads) {
        if at.iter().any(|&c| c == 0 || c == EDGE) {
            assert_eq!(slide, [0; 3], "border corner {at:?} of {quad:?}");
        } else if (5..=6).contains(&at[0]) && (8..=9).contains(&at[1]) && (8..=9).contains(&at[2]) {
            assert_eq!(slide, [0; 3], "glass corner {at:?} of {quad:?}");
            at_glass += 1;
        } else {
            free += usize::from(slide != [0; 3]);
        }
    }
    assert!(free > 40 && at_glass >= 8, "free={free} at_glass={at_glass}");

    let (dirt, lamp) = (test_block("dirt"), test_block("lamp"));
    let lit_quads = mesh(&volume(&|[x, y, z]: Cell| {
        if [x, y, z] == [2, 2, 10] {
            lamp
        } else if z == 8 && (1..15).contains(&x) && (1..15).contains(&y) {
            dirt
        } else {
            AIR
        }
    }));
    let uneven: BTreeSet<Cell> = lit_quads
        .iter()
        .filter(|quad| (1..4).any(|k| quad.corner(k).light != quad.corner(0).light))
        .flat_map(|&quad| corners(quad))
        .collect();
    assert!(!uneven.is_empty());
    for (quad, at, slide) in slid_corners(&lit_quads) {
        if uneven.contains(&at) {
            assert_eq!(slide, [0; 3], "unevenly lit corner {at:?} of {quad:?}");
        }
    }
    assert!(slid_corners(&lit_quads).any(|(_, _, slide)| slide != [0; 3]), "far corners still slide");

    // Two chunks meshed in either order come out bit-for-bit identical (no stale `pinned` state).
    let tbl = table();
    let lit = volume(&|at| if at == [8, 7, 10] { lamp } else { on_ground(at) });
    let dark = volume(&on_ground);
    let (mut mesher, mut finisher) = (Mesher::new(), Finisher::new());
    let (lit_first, dark_second) =
        (mesh_with(&mut mesher, &mut finisher, &lit, &tbl), mesh_with(&mut mesher, &mut finisher, &dark, &tbl));
    let (mut mesher, mut finisher) = (Mesher::new(), Finisher::new());
    let (dark_first, lit_second) =
        (mesh_with(&mut mesher, &mut finisher, &dark, &tbl), mesh_with(&mut mesher, &mut finisher, &lit, &tbl));
    assert_eq!(dark_first, dark_second);
    assert_eq!(lit_first, lit_second);
}

#[test]
fn a_block_taken_out_changes_no_face_that_does_not_touch_it() {
    let dirt = test_block("dirt");
    let gone = [7, 7, 8];
    let wall = |missing: bool| {
        move |[x, y, z]: Cell| {
            let there = z == 8 && (1..15).contains(&x) && (1..15).contains(&y) && !(missing && [x, y, z] == gone);
            if there { dirt } else { AIR }
        }
    };
    let whole = mesh(&volume(&wall(false)));
    let holed = mesh(&volume(&wall(true)));
    let (before, after) = (sides(&whole), sides(&holed));
    let touches = |quad: Quad| corners(quad).iter().any(|at| (0..3).all(|a| (gone[a]..=gone[a] + 1).contains(&at[a])));
    let mut kept = 0;
    for (side, &quad) in &after {
        if let Some(&was) = before.get(side).filter(|_| !touches(quad)) {
            assert_eq!(quad, was, "{side:?}");
            kept += 1;
        }
    }
    assert!(kept > 300, "only {kept} faces stay");
    assert_eq!(mesh(&volume(&wall(false))), whole, "the block put back");

    // A block far from the rest changes no face of them.
    let patch = |[x, y, z]: Cell| z == 8 && (4..12).contains(&x) && (4..12).contains(&y);
    let alone = sides(&mesh(&volume(&|at| if patch(at) { dirt } else { AIR })));
    let beside = sides(&mesh(&volume(&|at| if patch(at) || at == [2, 2, 2] { dirt } else { AIR })));
    for (side, quad) in alone {
        assert_eq!(beside[&side], quad, "{side:?}");
    }
}

/// A voxel, a corner of the grid or a chunk in the world.
type Place = [i32; 3];

/// A wall one block thick through the world's origin, the corner block of a chunk, with a lamp
/// behind it, which the block at the origin, once `gone`, lets through to the front.
fn crossed([x, y, z]: Place, gone: bool) -> MorkBlockId {
    if [x, y, z] == [2, 1, -3] {
        test_block("lamp")
    } else if z != 0 || !(-6..6).contains(&x) || !(-6..6).contains(&y) || (gone && [x, y] == [0; 2]) {
        AIR
    } else if x < 0 {
        test_block("brick")
    } else {
        test_block("dirt")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drawn {
    tone: (u8, u8),
    corners: [(Place, Slide, u8); 4],
}

type Drawing = BTreeMap<(Place, usize), Drawn>;

fn around_the_origin(gone: bool, backwards: bool) -> Drawing {
    let tbl = table();
    let (mut volume, mut mesher, mut finisher) = (LightVolume::new(), Mesher::new(), Finisher::new());
    let mut chunks: Vec<Place> = (0..8).map(|i| [0, 1, 2].map(|a| (i >> a & 1) - 1)).collect();
    let mut neighbours: Vec<usize> = (0..NEIGHBOURS).collect();
    if backwards {
        chunks.reverse();
        neighbours.reverse();
    }
    let mut drawing = Drawing::new();
    for chunk in chunks {
        let first = chunk.map(|c| c * EDGE as i32);
        volume.begin(ChunkPos::new(chunk[0], chunk[1], chunk[2]), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
        for &n in &neighbours {
            let offset = neighbour_offset(n);
            let blocks = (0..VOLUME).map(|i| {
                let (x, y, z) = local_xyz(i);
                let local = [x, y, z];
                crossed(std::array::from_fn(|a| first[a] + offset[a] * EDGE as i32 + local[a] as i32), gone)
            });
            volume.lay(n, blocks, &tbl);
        }
        volume.flood(&tbl);
        for quad in mesh_with(&mut mesher, &mut finisher, &volume, &tbl) {
            let (axis, ua, va) = AXES[quad.face() / 2];
            let (w, h) = quad.size();
            for (u, v) in (0..w).flat_map(|u| (0..h).map(move |v| (u, v))) {
                let mut voxel = quad.origin().map(|c| c as i32);
                voxel[axis] -= (quad.face() % 2) as i32;
                voxel[ua] += u as i32;
                voxel[va] += v as i32;
                let voxel: Place = std::array::from_fn(|a| first[a] + voxel[a]);
                let corners = std::array::from_fn(|k| {
                    let mut at = voxel;
                    at[axis] += (quad.face() % 2) as i32;
                    at[ua] += i32::from(k == 1 || k == 2);
                    at[va] += i32::from(k >= 2);
                    let mut slide = [0; 3];
                    [slide[ua], slide[va]] = quad.slide(k);
                    (at, slide, quad.corner(k).light)
                });
                drawing.insert((voxel, quad.face()), Drawn { tone: (quad.tone(), quad.dirt()), corners });
            }
        }
    }
    drawing
}

type Meeting = BTreeSet<((Place, usize), [u8; 4])>;

fn light_at(drawing: &Drawing) -> BTreeMap<Place, Meeting> {
    let mut at = BTreeMap::<_, BTreeSet<_>>::new();
    for (&side, drawn) in drawing {
        for &(corner, ..) in &drawn.corners {
            at.entry(corner).or_default().insert((side, drawn.corners.map(|(_, _, light)| light)));
        }
    }
    at
}

fn is_uneven(meeting: &Meeting) -> bool {
    meeting.iter().any(|(_, lights)| (1..4).any(|k| lights[k] != lights[0]))
}

/// The block at a chunk's corner out, back, and loaded in another order: a non-touching face keeps
/// its tone and dirt, and a corner moves after an edit ONLY when its own light-evenness flips (not
/// merely when its light level changes).
#[test]
fn a_block_at_a_chunk_s_corner_out_and_back_changes_no_face_that_does_not_touch_it() {
    let whole = around_the_origin(false, false);
    let holed = around_the_origin(true, false);
    assert_eq!(around_the_origin(false, false), whole, "put back");
    assert_eq!(around_the_origin(false, true), whole, "loaded again in another order");
    assert_eq!(around_the_origin(true, true), holed, "loaded without it in another order");

    let (lit_whole, lit_holed) = (light_at(&whole), light_at(&holed));
    let touches = |at: &Place| at.iter().all(|c| (0..=1).contains(c));
    let (mut kept, mut slid, mut flipped_evenness) = (0, 0, 0);
    for (side, after) in &holed {
        let Some(before) = whole.get(side).filter(|_| !after.corners.iter().any(|(at, ..)| touches(at))) else {
            continue;
        };
        kept += 1;
        assert_eq!(after.tone, before.tone, "{side:?}");
        for (&(at, now, _), &(_, was, _)) in after.corners.iter().zip(&before.corners) {
            slid += usize::from(was != [0; 3]);
            if now != was {
                assert_ne!(
                    is_uneven(&lit_holed[&at]),
                    is_uneven(&lit_whole[&at]),
                    "{side:?} moved at {at:?} though light-evenness did not flip"
                );
                flipped_evenness += 1;
            }
        }
    }
    assert!(
        kept > 250 && slid > 100 && flipped_evenness > 0,
        "kept={kept} slid={slid} flipped_evenness={flipped_evenness}"
    );
    assert!(whole.keys().any(|side| !holed.contains_key(side)), "the block was never there");

    // Changing the sky level uniformly (every face stays evenly lit, with different light values)
    // must NOT move any corner's slide.
    let tbl = table();
    let dirt = test_block("dirt");
    let wall = |[x, y, z]: Cell| if z == 8 && (2..14).contains(&x) && (2..14).contains(&y) { dirt } else { AIR };
    let open = volume_with(&tbl, &wall);
    let mut shaded = LightVolume::new();
    let roofed = [100; AREA];
    shaded.begin(ChunkPos::new(0, 0, 0), [&roofed; NEIGHBOUR_COLUMNS]);
    for n in 0..NEIGHBOURS {
        let centre = n == neighbour(0, 0, 0);
        let blk = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            if centre { wall([x, y, z]) } else { AIR }
        });
        shaded.lay(n, blk, &tbl);
    }
    shaded.flood(&tbl);
    let q_open = sides(&mesh_with(&mut Mesher::new(), &mut Finisher::new(), &open, &tbl));
    let q_shaded = sides(&mesh_with(&mut Mesher::new(), &mut Finisher::new(), &shaded, &tbl));
    let mut different_light_same_slide = 0usize;
    for (side, &a) in &q_open {
        let b = q_shaded[side];
        assert_ne!(a.corner(0).light, b.corner(0).light, "light level must differ");
        assert_eq!((a.tone(), a.dirt()), (b.tone(), b.dirt()));
        assert_eq!([0, 1, 2, 3].map(|k| a.slide(k)), [0, 1, 2, 3].map(|k| b.slide(k)));
        if a.is_slid() {
            different_light_same_slide += 1;
        }
    }
    assert!(different_light_same_slide > 50, "even light change moved no slides: {different_light_same_slide}");
}

/// Decodes every drawn triangle of `quads` (both `Quad::facet` and ordinary `Quad::new`, WITH its
/// corner slides applied!) into exact integer world coordinates (`UNIT_VOXEL = 4800` per voxel).
fn world_triangles_slid(chunk: ChunkPos, quads: &[Quad]) -> Vec<[[i32; 3]; 3]> {
    let base =
        [chunk.x * EDGE as i32 * UNIT_VOXEL, chunk.y * EDGE as i32 * UNIT_VOXEL, chunk.z * EDGE as i32 * UNIT_VOXEL];
    let mut tris = Vec::new();
    for &q in quads {
        if q.is_ladder() {
            continue;
        }
        if q.is_facet() {
            let cell = q.facet_cell();
            let v = q.facet_verts().map(|p| {
                std::array::from_fn(|k| base[k] + (cell[k] * 4) as i32 * UNIT_VOXEL + i32::from(p[k]) * UNIT_FACET)
            });
            tris.push(v);
        } else {
            let (_, ua, va) = AXES[q.face() / 2];
            let v: [[i32; 3]; 4] = std::array::from_fn(|k| {
                let at = corners(q)[k];
                let [du, dv] = q.slide(k);
                let mut p = std::array::from_fn(|a| base[a] + at[a] as i32 * UNIT_VOXEL);
                p[ua] += i32::from(du) * UNIT_SLIDE;
                p[va] += i32::from(dv) * UNIT_SLIDE;
                p
            });
            if q.face() % 2 == 1 {
                tris.push([v[0], v[1], v[2]]);
                tris.push([v[0], v[2], v[3]]);
            } else {
                tris.push([v[0], v[2], v[1]]);
                tris.push([v[0], v[3], v[2]]);
            }
        }
    }
    tris
}

#[derive(Debug, Default)]
struct SurfaceCheck {
    triangles: usize,
    open: usize,
    twice: usize,
    degenerate: usize,
    where_open: Vec<([i32; 3], [i32; 3], i32)>,
}

fn check_closed(tris: &[[[i32; 3]; 3]], low: [i32; 3], high: [i32; 3]) -> SurfaceCheck {
    let mut walked: BTreeMap<([i32; 3], [i32; 3]), i32> = BTreeMap::new();
    let mut seen: BTreeMap<[[i32; 3]; 3], usize> = BTreeMap::new();
    let mut out = SurfaceCheck { triangles: tris.len(), ..SurfaceCheck::default() };
    for &t in tris {
        let e1 = [0, 1, 2].map(|k| i64::from(t[1][k] - t[0][k]));
        let e2 = [0, 1, 2].map(|k| i64::from(t[2][k] - t[0][k]));
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        if n == [0, 0, 0] {
            out.degenerate += 1;
        }
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            *walked.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
        }
        let mut sorted = t;
        sorted.sort_unstable();
        *seen.entry(sorted).or_default() += 1;
    }
    out.twice = seen.values().filter(|&&c| c > 1).count();
    let on_rim = |a: [i32; 3], b: [i32; 3]| {
        (0..3).any(|k| (a[k] == low[k] && b[k] == low[k]) || (a[k] == high[k] && b[k] == high[k]))
    };
    for (&(a, b), &way) in &walked {
        if way != 0 && !on_rim(a, b) {
            out.open += 1;
            if out.where_open.len() < 16 {
                out.where_open.push((a, b, way));
            }
        }
    }
    out
}

fn nodes_from(chunk: ChunkPos, depth_fn: impl Fn(i32, i32, i32) -> i16) -> [i16; FACET_NODES] {
    let base = chunk.voxel(0);
    let mut nodes = [0i16; FACET_NODES];
    for y in 0..NODES_A_SIDE {
        for z in 0..NODES_A_SIDE {
            for x in 0..NODES_A_SIDE {
                let wx = base.x + (x * CELL_VOXELS) as i32;
                let wy = base.y + (y * CELL_VOXELS) as i32;
                let wz = base.z + (z * CELL_VOXELS) as i32;
                nodes[x + NODES_A_SIDE * (z + NODES_A_SIDE * y)] = depth_fn(wx, wy, wz);
            }
        }
    }
    nodes
}

fn build_hillside_scene(
    tbl: &MorkBlockTable,
    wall_block: MorkBlockId,
    natural: MorkBlockId,
    dug: bool,
) -> (LightVolume, ChunkGround, Vec<Quad>, u64) {
    let depth = |x: i32, y: i32, z: i32| ((7 - y) * 256 + (x - 3) * 96 + (z - 7) * 64 - 48) as i16;
    let override_voxel = |wx: i32, wy: i32, wz: i32| -> Option<Voxel> {
        if dug && (1..=2).contains(&wx) && (6..=9).contains(&wz) && (4..=8).contains(&wy) {
            return Some(Voxel::new(AIR, RampMode::Off).expect("fits"));
        }
        if !(3..=13).contains(&wx) || !(3..=13).contains(&wz) || !(4..=13).contains(&wy) {
            return None;
        }
        let shell = wx == 3 || wx == 13 || wz == 3 || wz == 13 || wy == 4;
        // Open-topped doorway so skylight stays uniform on the jamb faces and Pass 1 cut-facet
        // pinning is tested independently of uneven-light pinning.
        let door = wx == 3 && (7..=8).contains(&wz) && wy >= 5;
        if shell && !door {
            Some(Voxel::new(wall_block, RampMode::Off).expect("fits"))
        } else {
            Some(Voxel::new(AIR, RampMode::Off).expect("fits"))
        }
    };
    build_scene(tbl, natural, &depth, &override_voxel)
}

/// The centre chunk of a faceted world of `natural` ground whose depth is `depth`, with the voxels `override_voxel`
/// gives, meshed and finished; and what the finisher allocated.
fn build_scene(
    tbl: &MorkBlockTable,
    natural: MorkBlockId,
    depth: &dyn Fn(i32, i32, i32) -> i16,
    override_voxel: &dyn Fn(i32, i32, i32) -> Option<Voxel>,
) -> (LightVolume, ChunkGround, Vec<Quad>, u64) {
    let centre = ChunkPos::new(0, 0, 0);
    let mut map: BTreeMap<ChunkPos, (chunk::Blocks, ChunkGround)> = BTreeMap::new();
    for dy in -1..=1 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let p = ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz);
                let nodes = nodes_from(p, depth);
                let raw = ChunkGround::new(nodes);
                let mut blk = air();
                let base = p.voxel(0);
                for i in 0..VOLUME {
                    let (lx, ly, lz) = local_xyz(i);
                    let (wx, wy, wz) = (base.x + lx as i32, base.y + ly as i32, base.z + lz as i32);
                    blk[i] = if let Some(v) = override_voxel(wx, wy, wz) {
                        v
                    } else if raw.filled([lx, ly, lz]) {
                        Voxel::new(natural, RampMode::Default).expect("fits")
                    } else {
                        Voxel::default()
                    };
                }
                let ground = chunk_ground_from(nodes, &blk, tbl);
                map.insert(p, (*blk, ground));
            }
        }
    }
    let mut col_tops: BTreeMap<(i32, i32), ColumnTops> = BTreeMap::new();
    for (&pos, (blk, _)) in &map {
        let tops = col_tops.entry((pos.x, pos.z)).or_insert([NO_TOP; AREA]);
        let base_y = pos.y * EDGE as i32;
        for y in 0..EDGE {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    if tbl.opaque(blk[local_index(x, y, z)].block()) {
                        let ci = column_index(x, z);
                        tops[ci] = tops[ci].max(base_y + y as i32);
                    }
                }
            }
        }
    }
    let empty_tops: ColumnTops = [NO_TOP; AREA];
    let all_tops: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|ci| {
        let [dx, dz] = neighbour_column_offset(ci);
        col_tops.get(&(centre.x + dx, centre.z + dz)).unwrap_or(&empty_tops)
    });
    let mut vol = LightVolume::new();
    vol.begin(centre, all_tops);
    let mut slot = vec![0u8; SLOT_BYTES];
    for n in 0..NEIGHBOURS {
        let [dx, dy, dz] = neighbour_offset(n);
        let np = ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz);
        store(&map[&np].0, &mut slot);
        vol.lay(n, words(&slot), tbl);
    }
    vol.flood(tbl);

    let ground = &map[&centre].1;
    let adj = ADJ.map(|[dx, dy, dz]| map.get(&ChunkPos::new(dx, dy, dz)).map(|(_, g)| g));
    let mut mesher = Mesher::new();
    let mut finisher = Finisher::new();
    let mut quads = Vec::with_capacity(MAX_QUADS);
    mesher.mesh_faceted(&vol, ground, adj, |_, _| natural, 0, &mut quads);
    let alloc_before = thread_allocations();
    finisher.finish(&vol, FinishGround::Faceted(ground), tbl, 0, &mut quads);
    let allocs = thread_allocations() - alloc_before;
    (vol, ground.clone(), quads, allocs)
}

/// Independent geometric check that `quad` is a cut facet lying on `face` of chunk-local voxel
/// `owner` (all 3 vertices on the voxel's face plane and inside its 1/64-voxel tangent span).
fn facet_lies_on_voxel_face(quad: Quad, owner: Cell, face: usize) -> bool {
    if !quad.is_facet() || !quad.facet_cut() || quad.face() != face {
        return false;
    }
    let cell = quad.facet_cell();
    let axis = face / 2;
    let plane = (owner[axis] + face % 2) * 64;
    quad.facet_verts().into_iter().all(|v| {
        (0..3).all(|a| {
            let p = cell[a] * 256 + usize::from(v[a]);
            if a == axis { p == plane } else { (owner[a] * 64..=(owner[a] + 1) * 64).contains(&p) }
        })
    })
}

/// Checks named hillside cut-wall blocks against hand-written `(tone, dirt)` expectations without
/// calling `cut_facet_owner` or `face_tone_dirt`, and verifies natural facets stay `(0, 0)`.
fn check_named_hillside_cut_facets(quads: &[Quad], wall_block: MorkBlockId, natural: MorkBlockId) {
    let named_cuts: [(Cell, usize, (u8, u8)); 16] = [
        // Doorway jamb cut block [3, 6, 6] (+z jamb and -x outer wall).
        ([3, 6, 6], 5, (7, 0)),
        ([3, 6, 6], 0, (6, 0)),
        // North wall (z = 3, -z face 4): [4..=6, 6, 3] share one horizontal panel (3, 3).
        ([3, 5, 3], 4, (7, 2)),
        ([3, 6, 3], 4, (6, 2)),
        ([4, 6, 3], 4, (3, 3)),
        ([5, 6, 3], 4, (3, 3)),
        ([6, 6, 3], 4, (3, 3)),
        ([7, 7, 3], 4, (4, 1)),
        // South wall (z = 13, +z face 5): [6..=9, 10, 13] share one horizontal panel (5, 0).
        ([3, 8, 13], 5, (7, 2)),
        ([4, 8, 13], 5, (7, 2)),
        ([6, 10, 13], 5, (5, 0)),
        ([9, 10, 13], 5, (5, 0)),
        ([12, 12, 13], 5, (2, 3)),
        // East wall (x = 13, +x face 1): [13, 10, 5..=7] share one horizontal panel (6, 3).
        ([13, 10, 5], 1, (6, 3)),
        ([13, 10, 6], 1, (6, 3)),
        ([13, 10, 7], 1, (6, 3)),
    ];
    for (owner, face, expected) in named_cuts {
        let matching: Vec<Quad> = quads
            .iter()
            .copied()
            .filter(|&q| q.block() == wall_block && facet_lies_on_voxel_face(q, owner, face))
            .collect();
        assert!(!matching.is_empty(), "expected cut facet on named block {owner:?} face {face}");
        for q in matching {
            assert_eq!((q.tone(), q.dirt()), expected, "cut facet on {owner:?} face {face} tone/dirt mismatch");
        }
    }
    let natural_facets = quads.iter().filter(|q| q.is_facet() && q.block() == natural).count();
    assert!(natural_facets > 10, "expected natural facets: {natural_facets}");
    for &q in quads {
        if q.is_facet() && q.block() == natural {
            assert_eq!((q.tone(), q.dirt()), (0, 0), "natural facet stayed plain: {q:?}");
        }
    }
}

/// A finished wall with a doorway cut into sloped faceted ground stays watertight WITH corner
/// slides applied, paints its cut built facets with their owner's exact tone and dirt, leaves
/// natural facets unfinished, allocates nothing, and stays watertight and un-recoloured after
/// digging ground away from the doorway.
#[test]
fn hillside_doorway_on_faceted_ground_stays_watertight_and_finished_before_and_after_digging() {
    let tbl = table();
    let (wall_block, natural) = (test_block("dirt"), test_block("stone"));
    let (vol_before, ground_before, quads_before, allocs_before) =
        build_hillside_scene(&tbl, wall_block, natural, false);
    assert_eq!(allocs_before, 0, "Finisher::finish must allocate nothing on faceted ground");

    let rim = [EDGE as i32 * UNIT_VOXEL; 3];
    let tris_before = world_triangles_slid(ChunkPos::new(0, 0, 0), &quads_before);
    let chk_before = check_closed(&tris_before, [0; 3], rim);
    assert!(chk_before.triangles > 0, "before dig produced triangles");
    assert_eq!((chk_before.open, chk_before.twice, chk_before.degenerate), (0, 0, 0), "before dig: {chk_before:?}");

    let slid_before = quads_before.iter().filter(|q| q.is_slid()).count();
    assert!(slid_before > 30, "wall faces must actually slide: {slid_before}");
    check_named_hillside_cut_facets(&quads_before, wall_block, natural);

    // Verify Pass 1's cut-facet pinning actively holds at least one evenly lit lattice corner that
    // `slide_at` alone would have slid (proving the watertight check is load-bearing).
    let uneven_before: BTreeSet<Cell> = quads_before
        .iter()
        .filter(|q| !q.is_facet() && !q.is_sloped() && !q.is_ladder())
        .filter(|q| (1..4).any(|k| q.corner(k).light != q.corner(0).light))
        .flat_map(|&q| corners(q))
        .collect();
    let mut cut_pinned_would_slide = 0usize;
    let mut ordinary_before: BTreeMap<(Cell, usize), (u8, u8)> = BTreeMap::new();
    for &q in &quads_before {
        if q.is_facet() && q.facet_cut() && q.block() == wall_block {
            assert_ne!(q.tone(), 0, "every cut built facet carries a tone: {q:?}");
            let cell = q.facet_cell();
            for v in q.facet_verts() {
                if v[0].is_multiple_of(64) && v[1].is_multiple_of(64) && v[2].is_multiple_of(64) {
                    let at = [
                        cell[0] * 4 + usize::from(v[0] / 64),
                        cell[1] * 4 + usize::from(v[1] / 64),
                        cell[2] * 4 + usize::from(v[2] / 64),
                    ];
                    if !uneven_before.contains(&at)
                        && slide_at(&vol_before, FinishGround::Faceted(&ground_before), &tbl, at) != [0; 3]
                    {
                        cut_pinned_would_slide += 1;
                    }
                }
            }
        } else if !q.is_facet() && !q.is_sloped() && !q.is_ladder() && q.block() == wall_block {
            let mut owner = q.origin();
            owner[q.face() / 2] -= q.face() % 2;
            ordinary_before.insert((owner, q.face()), (q.tone(), q.dirt()));
        }
    }
    assert!(
        cut_pinned_would_slide > 0,
        "at least one cut-facet lattice corner must be held solely by Pass 1 cut-facet pinning"
    );

    // After digging hillside ground beside and under the doorway: still watertight with slides,
    // no surviving wall face recolours, and newly exposed doorway wall faces unpin and slide.
    let (_, _, quads_after, allocs_after) = build_hillside_scene(&tbl, wall_block, natural, true);
    assert_eq!(allocs_after, 0, "Finisher::finish must allocate nothing after dig");
    let tris_after = world_triangles_slid(ChunkPos::new(0, 0, 0), &quads_after);
    let chk_after = check_closed(&tris_after, [0; 3], rim);
    assert!(chk_after.triangles > 0, "after dig produced triangles");
    assert_eq!((chk_after.open, chk_after.twice, chk_after.degenerate), (0, 0, 0), "after dig: {chk_after:?}");

    let slid_after = quads_after.iter().filter(|q| q.is_slid()).count();
    assert!(
        slid_after > slid_before,
        "digging ground beside doorway must unpin wall faces: {slid_before} -> {slid_after}"
    );
    // Surviving cut built facet on the un-dug east wall keeps its hand-written `(6, 3)`, and
    // surviving ordinary wall faces keep their tone and dirt across the dig.
    let east_after = quads_after
        .iter()
        .copied()
        .find(|&q| q.block() == wall_block && facet_lies_on_voxel_face(q, [13, 10, 6], 1))
        .expect("un-dug east-wall cut facet survives dig");
    assert_eq!((east_after.tone(), east_after.dirt()), (6, 3));
    let mut kept_tones = 0usize;
    for &q in &quads_after {
        if q.is_facet() && q.block() == natural {
            assert_eq!((q.tone(), q.dirt()), (0, 0));
        } else if !q.is_facet() && !q.is_sloped() && !q.is_ladder() && q.block() == wall_block {
            let mut owner = q.origin();
            owner[q.face() / 2] -= q.face() % 2;
            if let Some(&was) = ordinary_before.get(&(owner, q.face())) {
                assert_eq!((q.tone(), q.dirt()), was, "wall quad recoloured after dig at {owner:?}");
                kept_tones += 1;
            }
        }
    }
    assert!(kept_tones > 100, "surviving wall faces kept tone and dirt: {kept_tones}");
}

/// The voxel a face of a block belongs to, and which of its sides it is.
fn owner_of(quad: Quad) -> (Cell, usize) {
    let face = quad.face();
    let owner = if quad.is_facet() {
        // Just behind the triangle's middle, whichever plane it lies in.
        let middle = [0, 1, 2].map(|k| {
            let sum = quad.facet_verts().iter().map(|v| i32::from(v[k])).sum::<i32>();
            quad.facet_cell()[k] as i32 * 256 * 3 + sum
        });
        let behind = |k: usize| if k == face / 2 { 1 - 2 * (face % 2) as i32 } else { 0 };
        [0, 1, 2].map(|k| ((middle[k] + behind(k)) / 192) as usize)
    } else {
        let mut owner = quad.origin();
        if !(quad.is_slant() && face == 3) {
            owner[face / 2] -= face % 2;
        }
        owner
    };
    (owner, face)
}

/// The depth of a hill that a `roofed` house stands in.
fn roofed_hill(x: i32, y: i32, z: i32) -> i16 {
    ((7 - y) * 256 + (x - 3) * 96 + (z - 7) * 64 - 48) as i16
}

/// The voxels of a roof of `roof`, a slant, that rises east over four blocks of `wall`.
fn roofed(roof: MorkBlockId, wall: MorkBlockId) -> impl Fn(i32, i32, i32) -> Option<Voxel> {
    let east = Facing::of_turns(1).expect("a quarter");
    move |x, y, z| {
        if !(2..14).contains(&x) || !(2..14).contains(&z) {
            return None;
        }
        match y - (x - 2) {
            1 => Some(Voxel::new(roof, RampMode::Faced(east)).expect("fits")),
            -3..=0 => Some(Voxel::new(wall, RampMode::Off).expect("fits")),
            _ => None,
        }
    }
}

/// A block that a mod adds, whose name sorts before all others and so moves every id, leaves the pattern of the
/// others as it was: on fine and coarse faces, on slants, and on faces the ground cuts.
#[test]
fn a_new_block_changes_no_other_blocks_pattern() {
    let named = |name: &str| format!("mork.test:{name}");
    let mut blocks = test_shared().blocks.clone();
    let finish = BlockFinish {
        panel: [1, 3],
        rows: [1, 2],
        upright: false,
        tone_percent: 17,
        dirt_colour: [60, 50, 40],
        dirt_percent: 50,
        slide_mm: 70,
    };
    for name in ["brick", "dirt"] {
        blocks.blocks.get_mut(&named(name)).expect("a test block").block.finish = Some(finish);
    }
    blocks.blocks.get_mut(&named("brick")).expect("a test block").shape = MORK_SHAPE_SLANT;
    let mut more = blocks.clone();
    let added = more.blocks[&named("glass")];
    more.blocks.insert("a.mod:first".to_owned(), added);

    // What is drawn, each face with the id its block has without the new one.
    let drawn = |blocks: &BlocksContent, moved: MorkBlockId| {
        let tbl = blocks.table();
        let id = |name: &str| blocks.id(&named(name)).expect("a test block");
        assert_eq!(id("brick"), test_block("brick") + moved);
        let (vol, _, fine, _) = build_scene(&tbl, id("stone"), &roofed_hill, &roofed(id("brick"), id("dirt")));
        let mut coarse = Vec::with_capacity(MAX_QUADS);
        Mesher::new().mesh_coarse(&vol, 1, &mut coarse);
        Finisher::new().finish(&vol, FinishGround::Slopes(&Slopes::default()), &tbl, 1, &mut coarse);
        [fine, coarse].map(|quads| {
            let look = |q: &Quad| (q.block() - moved, q.face(), q.is_facet(), q.is_slant(), q.tone(), q.dirt());
            quads.iter().map(look).collect::<Vec<_>>()
        })
    };
    let ([fine, coarse], [fine_with, coarse_with]) = (drawn(&blocks, 0), drawn(&more, 1));
    assert!(fine == fine_with, "a near face is of another tone or dirt");
    assert!(coarse == coarse_with, "a far face is of another tone or dirt");

    // Each sort of face is there, and in more than one tone.
    let tones = |quads: &[(MorkBlockId, usize, bool, bool, u8, u8)], facet: bool, slant: bool| {
        let of_sort = quads.iter().filter(|q| q.4 != 0 && (q.2, q.3) == (facet, slant));
        of_sort.map(|q| q.4).collect::<BTreeSet<_>>().len()
    };
    let sorts = [tones(&fine, false, false), tones(&fine, false, true), tones(&fine, true, false)];
    assert!(sorts.iter().all(|&tones| tones > 3), "whole faces, slants and cut faces in tones: {sorts:?}");
    assert!(tones(&coarse, false, false) > 3, "coarse faces in tones");
}

/// A roof of slants takes its panels as cubes do, whole or cut by the ground it stands in, and no corner of it slides,
/// nor any corner of a block that touches it: it is stood on where it is.
#[test]
fn a_roof_takes_its_tone_in_the_ground_and_out_of_it_and_holds_its_corners() {
    let mut tbl = table();
    let (roof, wall, natural) = (test_block("brick"), test_block("dirt"), test_block("stone"));
    tbl.blocks[usize::from(roof)].shape = MORK_SHAPE_SLANT;
    let house = roofed(roof, wall);
    let deep = |_: i32, y: i32, _: i32| ((-40 - y) * 256).clamp(-20_000, 20_000) as i16;
    let (_, _, inside, allocs) = build_scene(&tbl, natural, &roofed_hill, &house);
    assert_eq!(allocs, 0);
    let (_, _, open, _) = build_scene(&tbl, natural, &deep, &house);

    let said = |quads: &[Quad]| {
        let mut said: BTreeMap<(Cell, usize), BTreeSet<(u8, u8)>> = BTreeMap::new();
        for &quad in quads.iter().filter(|q| q.block() == roof) {
            let owner = owner_of(quad);
            // A sliver of ground the edit left on a roof's block is drawn as that block, and is no face of it.
            if owner.0[1] + 1 != owner.0[0] {
                continue;
            }
            assert!(quad.tone() != 0 && !quad.is_slid(), "{quad:?}");
            said.entry(owner).or_default().insert((quad.tone(), quad.dirt()));
        }
        said
    };
    let (cut, whole) = (said(&inside), said(&open));
    assert_eq!(whole.keys().filter(|(_, face)| *face == 3).count(), 12 * 12);
    let tones: BTreeSet<_> = whole.values().flatten().collect();
    assert!(tones.len() > 8, "panels of one look: {tones:?}");
    let mut same = 0;
    for (at, looks) in &cut {
        assert_eq!(looks.len(), 1, "one face of two looks at {at:?}");
        assert_eq!(whole.get(at), Some(looks), "at {at:?}");
        same += 1;
    }
    assert!(same > 100, "{same}");
    let pieces = inside.iter().filter(|q| q.block() == roof && q.is_facet() && q.face() == 3).count();
    assert!(pieces > 10, "{pieces} pieces of slopes the ground cuts");

    let held: BTreeSet<Cell> = open.iter().filter(|q| q.is_slant()).flat_map(|&q| corners(q)).collect();
    let (mut beside_slants, mut moved) = (0, 0);
    for (_, at, slide) in slid_corners(&open).filter(|(quad, ..)| quad.block() == wall) {
        // Every corner of a voxel that a slant fills.
        let touches = (0..8).any(|n| {
            let v = [0, 1, 2].map(|k| at[k] as i32 - (n >> k & 1));
            (2..14).contains(&v[0]) && (2..14).contains(&v[2]) && v[1] == v[0] - 1
        });
        assert!(!touches || slide == [0; 3], "corner {at:?} slides by {slide:?}");
        beside_slants += usize::from(touches);
        moved += usize::from(slide != [0; 3]);
    }
    assert!(held.len() > 100 && beside_slants > 100 && moved > 0, "{} {beside_slants} {moved}", held.len());
}

/// Finishing a wall chunk and skipping an unfinished chunk both allocate zero heap bytes, and an
/// unfinished chunk's quads remain untouched.
#[test]
fn finisher_allocates_nothing_and_skips_unfinished_chunks() {
    let tbl = table();
    let slopes = Slopes::default();
    let mut mesher = Mesher::new();
    let mut finisher = Finisher::new();
    let mut quads = Vec::with_capacity(MAX_QUADS);

    // Finished wall chunk.
    let wall_vol = volume_with(&tbl, &shapes);
    mesher.mesh(&wall_vol, &slopes, &mut quads);
    let before = thread_allocations();
    finisher.finish(&wall_vol, FinishGround::Slopes(&slopes), &tbl, 0, &mut quads);
    assert_eq!(thread_allocations() - before, 0, "Finisher::finish allocated on wall chunk");
    assert!(quads.iter().any(|q| q.is_slid() && q.tone() != 0));

    // Unfinished stone chunk.
    let stone = test_block("stone");
    let plain_vol = volume_with(&tbl, &|[_, y, _]| if y < 6 { stone } else { AIR });
    mesher.mesh(&plain_vol, &slopes, &mut quads);
    let snapshot = quads.clone();
    let before = thread_allocations();
    finisher.finish(&plain_vol, FinishGround::Slopes(&slopes), &tbl, 0, &mut quads);
    assert_eq!(thread_allocations() - before, 0, "Finisher::finish allocated on plain chunk");
    assert_eq!(quads, snapshot, "unfinished chunk quads must be untouched");
}
