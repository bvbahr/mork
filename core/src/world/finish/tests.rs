use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::content::tests_support::{test_block, test_shared};
use crate::world::ChunkPos;
use crate::world::block::{MorkBlockId, MorkBlockTable};
use crate::world::coords::{AREA, VOLUME, local_xyz};
use crate::world::light::{NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour, neighbour_offset};
use crate::world::mesh::{MAX_QUADS, Mesher};

/// A block's place in the centre chunk.
type Cell = [usize; 3];

/// `dirt` states a finish that slides the whole way and `brick` one that slides less; the rest state none.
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
    };
    table.finish[usize::from(test_block("dirt"))] = finish;
    table.finish[usize::from(test_block("brick"))] = MorkFinish { slide_mm: 30, ..finish };
    table
}

/// The centre chunk holding what `fill` says, in the open: every open voxel has the whole sky.
fn volume(fill: &dyn Fn(Cell) -> MorkBlockId) -> LightVolume {
    let table = table();
    let mut volume = LightVolume::new();
    volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
    for n in 0..NEIGHBOURS {
        let centre = n == neighbour(0, 0, 0);
        let blocks = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            if centre { fill([x, y, z]) } else { AIR }
        });
        volume.lay(n, blocks, &table);
    }
    volume.flood(&table);
    volume
}

fn mesh_with(mesher: &mut Mesher, volume: &LightVolume) -> Vec<Quad> {
    let mut quads = Vec::with_capacity(MAX_QUADS);
    mesher.mesh(volume, &mut quads);
    quads
}

fn mesh(volume: &LightVolume) -> Vec<Quad> {
    mesh_with(&mut Mesher::new(), volume)
}

/// Each corner of each face: where it lies on the grid and how far it slides along the world's axes.
fn slid_corners(quads: &[Quad]) -> impl Iterator<Item = (Quad, Cell, Slide)> {
    quads.iter().flat_map(|&quad| {
        let (_, ua, va) = AXES[quad.face() / 2];
        corners(quad).into_iter().enumerate().map(move |(k, at)| {
            let mut slide = [0; 3];
            [slide[ua], slide[va]] = quad.slide(k);
            (quad, at, slide)
        })
    })
}

/// Shapes a corner must hold still at or slide along: a wall one block thick with a hole one block wide, a floor
/// that ends at it, and blocks that touch at an edge and at a tip.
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
            // The cells the point lies in along the face, both where it is on the line between two.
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

/// Which faces are which: each block's side.
fn sides(quads: &[Quad]) -> BTreeMap<(Cell, usize), Quad> {
    quads
        .iter()
        .map(|&quad| {
            let mut block = quad.origin();
            block[quad.face() / 2] -= quad.face() % 2;
            ((block, quad.face()), quad)
        })
        .collect()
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
}

/// A block far from the rest changes no face of them: tones and slides follow from place, not from what was
/// meshed before them.
#[test]
fn a_block_elsewhere_changes_no_face() {
    let dirt = test_block("dirt");
    let wall = |[x, y, z]: Cell| z == 8 && (4..12).contains(&x) && (4..12).contains(&y);
    let alone = mesh(&volume(&|at| if wall(at) { dirt } else { AIR }));
    let beside = mesh(&volume(&|at| if wall(at) || at == [2, 2, 2] { dirt } else { AIR }));
    let (alone, beside) = (sides(&alone), sides(&beside));
    for (side, quad) in alone {
        assert_eq!(beside[&side], quad, "{side:?}");
    }
}

/// A wall across the chunk, on ground, with a pane in it.
fn on_ground([x, y, z]: Cell) -> MorkBlockId {
    if y == 3 {
        test_block("stone")
    } else if z == 8 && (4..12).contains(&y) {
        if [x, y] == [5, 8] { test_block("glass") } else { test_block("dirt") }
    } else {
        AIR
    }
}

#[test]
fn corners_on_the_chunk_s_border_stay_put() {
    let quads = mesh(&volume(&on_ground));
    let mut free = 0;
    for (quad, at, slide) in slid_corners(&quads) {
        if at.iter().any(|&c| c == 0 || c == EDGE) {
            assert_eq!(slide, [0; 3], "corner {at:?} of {quad:?}");
        } else {
            free += usize::from(slide != [0; 3]);
        }
    }
    assert!(free > 40, "only {free} slide");
}

#[test]
fn corners_at_ground_stay_put() {
    let quads = mesh(&volume(&on_ground));
    // The ground's cells are y 3; its surface may pass through the air over them, y 4, beside the wall.
    for (quad, at, slide) in slid_corners(&quads) {
        if at[1] <= 5 {
            assert_eq!(slide, [0; 3], "corner {at:?} of {quad:?}");
        }
    }
    assert!(slid_corners(&quads).any(|(_, at, slide)| at[1] == 6 && slide != [0; 3]));
}

#[test]
fn corners_at_glass_stay_put() {
    let quads = mesh(&volume(&on_ground));
    let mut at_glass = 0;
    for (quad, at, slide) in slid_corners(&quads) {
        if (5..=6).contains(&at[0]) && (8..=9).contains(&at[1]) && (8..=9).contains(&at[2]) {
            assert_eq!(slide, [0; 3], "corner {at:?} of {quad:?}");
            at_glass += 1;
        }
    }
    assert!(at_glass >= 8, "{at_glass}");
}

#[test]
fn corners_at_an_unevenly_lit_face_stay_put() {
    let (dirt, lamp) = (test_block("dirt"), test_block("lamp"));
    let quads = mesh(&volume(&|[x, y, z]: Cell| {
        if [x, y, z] == [2, 2, 10] {
            lamp
        } else if z == 8 && (1..15).contains(&x) && (1..15).contains(&y) {
            dirt
        } else {
            AIR
        }
    }));
    let uneven: BTreeSet<Cell> = quads
        .iter()
        .filter(|quad| (1..4).any(|k| quad.corner(k).light != quad.corner(0).light))
        .flat_map(|&quad| corners(quad))
        .collect();
    assert!(!uneven.is_empty());
    for (quad, at, slide) in slid_corners(&quads) {
        if uneven.contains(&at) {
            assert_eq!(slide, [0; 3], "corner {at:?} of {quad:?}");
        }
    }
    assert!(slid_corners(&quads).any(|(_, _, slide)| slide != [0; 3]), "the far corners slide");
}

#[test]
fn where_kinds_meet_a_corner_slides_as_little_as_the_stiffest() {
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

#[test]
fn two_chunks_meshed_in_either_order_come_out_the_same() {
    let lamp = test_block("lamp");
    let lit = volume(&|at| if at == [8, 7, 10] { lamp } else { on_ground(at) });
    let dark = volume(&on_ground);
    let mut mesher = Mesher::new();
    let (lit_first, dark_second) = (mesh_with(&mut mesher, &lit), mesh_with(&mut mesher, &dark));
    let mut mesher = Mesher::new();
    let (dark_first, lit_second) = (mesh_with(&mut mesher, &dark), mesh_with(&mut mesher, &lit));
    assert_eq!(dark_first, dark_second);
    assert_eq!(lit_first, lit_second);
}

#[test]
fn a_face_has_the_tone_and_dirt_of_its_panel_and_a_coarse_one_keeps_them() {
    let volume = volume(&on_ground);
    let (near, ground) = (mesh(&volume), test_block("stone"));
    for quad in &near {
        let (tone, dirt) = quad.tone();
        let finished = quad.block() != ground && quad.block() != test_block("glass");
        assert_eq!(tone != 0, finished, "{quad:?}");
        assert!(finished || dirt == 0, "{quad:?}");
    }
    let tones: BTreeSet<(u8, u8)> = near.iter().map(|quad| quad.tone()).collect();
    assert!(tones.len() > 6, "{tones:?}");
    let mut coarse = Vec::with_capacity(MAX_QUADS);
    Mesher::new().mesh_coarse(&volume, 1, &mut coarse);
    assert!(coarse.iter().any(|quad| quad.tone().0 != 0));
    assert!(coarse.iter().all(|quad| !quad.is_slid()));
}

#[test]
fn a_slide_is_packed_as_it_is_given() {
    let quads = mesh(&volume(&on_ground));
    let mut quad = *quads.iter().find(|quad| !quad.is_slid() && quad.block() == test_block("dirt")).expect("one");
    let (was, block) = ((quad.origin(), quad.face(), quad.tone(), quad.corner(3)), quad.block());
    let slides = [[-3, 3], [1, -1], [0, 2], [-2, 0]];
    quad.set_slides(slides);
    assert_eq!([0, 1, 2, 3].map(|k| quad.slide(k)), slides);
    assert_eq!((quad.origin(), quad.face(), quad.tone(), quad.corner(3)), was);
    assert_eq!((quad.block(), quad.size(), quad.level(), quad.is_ladder()), (block, (1, 1), 0, false));
}

/// The farthest a corner slides is the largest whole step within what its block states, never the nearest one.
#[test]
fn a_slide_never_passes_what_its_block_states() {
    for (stated_mm, steps) in [(0, 0), (15, 0), (23, 0), (24, 1), (40, 1), (47, 2), (70, 3)] {
        let farthest = (-UNIT..=UNIT).map(|spread| step(spread, stated_mm).unsigned_abs()).max();
        assert_eq!(farthest, Some(steps), "{stated_mm} mm");
    }
}

/// A voxel, a corner of the grid or a chunk in the world.
type Place = [i32; 3];

/// A wall one block thick through the world's origin, the corner block of a chunk, with a lamp behind it, which
/// the block at the origin, once `gone`, lets through to the front.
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

/// What a voxel's side is drawn with: its tone and dirt, and at each of its corners the slide and the light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drawn {
    tone: (u8, u8),
    corners: [(Place, Slide, u8); 4],
}

type Drawing = BTreeMap<(Place, usize), Drawn>;

/// The eight chunks that meet at the origin, each meshed with those around it, as they come in from the server:
/// `backwards` has the chunks arrive, and each one's neighbours, in the other order.
fn around_the_origin(gone: bool, backwards: bool) -> Drawing {
    let table = table();
    let (mut volume, mut mesher) = (LightVolume::new(), Mesher::new());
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
            volume.lay(n, blocks, &table);
        }
        volume.flood(&table);
        for quad in mesh_with(&mut mesher, &volume) {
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
                drawing.insert((voxel, quad.face()), Drawn { tone: quad.tone(), corners });
            }
        }
    }
    drawing
}

/// The faces that meet at a corner, each with the light of its four corners.
type Meeting = BTreeSet<((Place, usize), [u8; 4])>;

/// The faces that meet each corner, each with its light: a corner holds still where one of them is unevenly lit,
/// for all of them, or they would part.
fn light_at(drawing: &Drawing) -> BTreeMap<Place, Meeting> {
    let mut at = BTreeMap::<_, BTreeSet<_>>::new();
    for (&side, drawn) in drawing {
        for &(corner, ..) in &drawn.corners {
            at.entry(corner).or_default().insert((side, drawn.corners.map(|(_, _, light)| light)));
        }
    }
    at
}

/// The block at a chunk's corner taken out, put back, and everything loaded again in another order: a face that
/// does not touch it keeps its tone and dirt, and changes a slide only where a face at that corner was relit.
#[test]
fn a_block_at_a_chunk_s_corner_out_and_back_changes_no_face_that_does_not_touch_it() {
    let whole = around_the_origin(false, false);
    let holed = around_the_origin(true, false);
    assert_eq!(around_the_origin(false, false), whole, "put back");
    assert_eq!(around_the_origin(false, true), whole, "loaded again in another order");
    assert_eq!(around_the_origin(true, true), holed, "loaded without it in another order");

    let (lit_whole, lit_holed) = (light_at(&whole), light_at(&holed));
    let touches = |at: &Place| at.iter().all(|c| (0..=1).contains(c));
    let (mut kept, mut slid, mut relit) = (0, 0, 0);
    for (side, after) in &holed {
        let Some(before) = whole.get(side).filter(|_| !after.corners.iter().any(|(at, ..)| touches(at))) else {
            continue;
        };
        kept += 1;
        assert_eq!(after.tone, before.tone, "{side:?}");
        for (&(at, now, _), &(_, was, _)) in after.corners.iter().zip(&before.corners) {
            slid += usize::from(was != [0; 3]);
            if now != was {
                assert_ne!(lit_holed[&at], lit_whole[&at], "{side:?} moved at {at:?}");
                relit += 1;
            }
        }
    }
    assert!(kept > 250 && slid > 100 && relit > 0, "{kept} faces stay, {slid} corners slide, {relit} of them relit");
    assert!(whole.keys().any(|side| !holed.contains_key(side)), "the block was never there");
}
