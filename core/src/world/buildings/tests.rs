use std::collections::BTreeMap;

use super::*;
use crate::content::tests_support::test_shared;
use crate::content::{
    Axis, Band, BuildingCapacities, BuildingPlan, BuildingsContent, BulkheadDef, Dir, FoundationDef, GableEnd,
    LayoutDef, LetterDef, LoftWindowDef, LookDef, RoofDef, SlabDef, StoreyDef, StretchBand,
};
use crate::world::block::AIR;
use crate::world::coords::{ChunkPos, MAX_CHUNK_XZ, SHIFT};

fn sample_blocks() -> BTreeMap<String, String> {
    let mut blocks = BTreeMap::new();
    for (role, block) in [
        ("outer", "mork.test:brick"),
        ("slab", "mork.test:stone"),
        ("foundation", "mork.test:stone"),
        ("roof", "mork.test:wood"),
        ("gable", "mork.test:brick"),
        ("sill", "mork.test:wood"),
        ("window", "mork.test:glass"),
        ("door", "mork.test:wood"),
        ("stair", "mork.test:wood"),
        ("ladder", "mork.test:ladder"),
    ] {
        blocks.insert(role.into(), block.into());
    }
    blocks
}

fn sample_layouts() -> BTreeMap<String, LayoutDef> {
    let mut loft_windows = BTreeMap::new();
    loft_windows.insert(
        "east".into(),
        LoftWindowDef {
            end: GableEnd::High,
            span: [2, 6],
            dy: [2, 4],
            role: "window".into(),
            sill_role: Some("sill".into()),
        },
    );
    let mut layouts = BTreeMap::new();
    layouts.insert(
        "pitched".into(),
        LayoutDef {
            weight: 2,
            storeys: vec!["ground".into()],
            roof: RoofDef::Pitched {
                ridge_along: Axis::X,
                rise: 1,
                run: 1,
                overhang: 1,
                roof_role: "roof".into(),
                gable_role: "gable".into(),
                eave_role: "outer".into(),
                accessible: false,
                loft_windows,
            },
        },
    );
    layouts.insert(
        "flat".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into()],
            roof: RoofDef::Flat {
                parapet_height: 2,
                parapet_role: "outer".into(),
                bulkhead: Some(BulkheadDef { x: 4, z: 2, storey: "bh".into() }),
            },
        },
    );
    layouts
}

fn sample_buildings() -> BuildingsContent {
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), LetterDef::Column { bands: vec![Band { from: 0, to: 6, role: "outer".into() }] });
    letters.insert(".".into(), LetterDef::Column { bands: vec![] });
    letters.insert(
        "D".into(),
        LetterDef::Door {
            height: 4,
            open_toward: Dir::Nz,
            hinge_toward: Dir::Px,
            role: "door".into(),
            above: vec![Band { from: 4, to: 6, role: "outer".into() }],
        },
    );
    letters
        .insert("G".into(), LetterDef::Gate { height: 4, above: vec![Band { from: 4, to: 6, role: "outer".into() }] });
    letters.insert("1".into(), LetterDef::Stair { rise: 1, ascend: Dir::Px, role: "stair".into() });
    letters.insert("L".into(), LetterDef::Ladder { facing: Dir::Px, role: "ladder".into() });

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground".into(),
        StoreyDef {
            rows: vec![
                "###GGGG###".into(),
                "#........#".into(),
                "#.......L#".into(),
                "#..1.....#".into(),
                "#........#".into(),
                "#........#".into(),
                "#........#".into(),
                "##DD######".into(),
            ],
        },
    );
    storeys.insert("bh".into(), StoreyDef { rows: vec!["####".into(), "#.L#".into(), "#..#".into(), "####".into()] });

    // Deliberately name the higher-offset X band alphabetically earlier ("a_hi" at x=7, "z_lo" at x=4)
    // to prove `pick_variant` sorts bands by `from` before unstretching without straddling the gate edge.
    let mut stretches = BTreeMap::new();
    stretches.insert("a_hi".into(), StretchBand { axis: Axis::X, from: 7, width: 2, min_repeats: 0, max_repeats: 1 });
    stretches.insert("z_lo".into(), StretchBand { axis: Axis::X, from: 4, width: 2, min_repeats: 0, max_repeats: 1 });
    stretches.insert("mid_z".into(), StretchBand { axis: Axis::Z, from: 4, width: 2, min_repeats: 0, max_repeats: 1 });

    let blocks = sample_blocks();
    let mut alt_blocks = blocks.clone();
    alt_blocks.insert("outer".into(), "mork.test:wood".into());
    let mut looks = BTreeMap::new();
    looks.insert("alt".into(), LookDef { weight: 2, blocks: alt_blocks, trim: None });
    looks.insert("main".into(), LookDef { weight: 1, blocks, trim: None });

    let mut plans = BTreeMap::new();
    plans.insert(
        "mork.test:sample".into(),
        BuildingPlan {
            width: 10,
            depth: 8,
            storey_height: 6,
            allow_mirror: true,
            front: Dir::Pz,
            slab: SlabDef { depth: 1, role: "slab".into() },
            foundation: FoundationDef { max_depth: 6, role: "foundation".into() },
            stretches,
            letters,
            storeys,
            layouts: sample_layouts(),
            looks,
            porch: None,
            chimney: None,
            trim: None,
        },
    );

    BuildingsContent {
        capacities: BuildingCapacities {
            plans: 4,
            storeys: 8,
            layouts: 4,
            looks: 4,
            letters_per_plan: 16,
            max_footprint: 32,
            max_storeys: 4,
            max_doors: 8,
            max_variants_per_plan: 256,
            max_placed_buildings: 128,
        },
        plans,
        trim_colours: BTreeMap::new(),
    }
}

#[test]
fn placed_building_is_compact_and_copy() {
    fn assert_copy<T: Copy>() {}
    assert_copy::<PlacedBuilding>();
    assert_eq!(size_of::<PlacedBuilding>(), 64);
}

#[test]
fn sample_voxel_agrees_bit_for_bit_with_reference_across_turns_stretches_and_slopes() {
    let shared = test_shared();
    let content = sample_buildings();
    let lib = CompiledLibrary::compile(&content, &shared.blocks);
    let plan = &content.plans["mork.test:sample"];
    let origin = [14, 10, -18];
    let foundation_id = shared.blocks.id("mork.test:stone").expect("stone");
    let slab_id = foundation_id;

    // Exercise many seeds spanning both layouts, all stretch combos, mirror, and all 4 turns.
    for seed in 0_u64..48 {
        for turn in 0_u8..4 {
            let spec = lib.pick_variant(0, seed, Some(turn));
            let pb = lib.place(&spec, origin);
            let expanded =
                pick_from_seed("mork.test:sample", plan, seed, Some(turn), &shared.blocks).expect("expanded variant");

            assert_eq!(i32::from(pb.out_w), expanded.out_w);
            assert_eq!(i32::from(pb.out_d), expanded.out_d);
            assert_eq!(i32::from(pb.overhang), expanded.overhang);
            assert_eq!(i32::from(pb.top_y), expanded.top_y);
            assert_eq!(i32::from(pb.roof_max_y), expanded.roof_max_y);

            let pad = expanded.overhang + 2;
            let min_ly = -(expanded.slab_depth + expanded.foundation_max_depth + 2);
            let max_ly = expanded.roof_max_y + 2;

            for ground_delta in [-12, -4, -1, 0, 3] {
                let col_ground = origin[1] + ground_delta;
                for lz in -pad..(expanded.out_d + pad) {
                    for lx in -pad..(expanded.out_w + pad) {
                        for ly in min_ly..max_ly {
                            let got = lib.sample_voxel(&pb, origin[0] + lx, origin[1] + ly, origin[2] + lz, col_ground);
                            let expected = expanded.voxel_at(lx, ly, lz, ground_delta);
                            assert_eq!(
                                got, expected,
                                "mismatch seed={seed} turn={turn} ground_delta={ground_delta} local=({lx},{ly},{lz})"
                            );
                        }
                    }
                }
            }

            // Explicit envelope spot checks: above peak is None, below foundation cap is None, slab is present.
            assert_eq!(
                lib.sample_block(&pb, origin[0], origin[1] + i32::from(pb.roof_max_y), origin[2], origin[1] - 1),
                None
            );
            assert_eq!(
                lib.sample_block(
                    &pb,
                    origin[0],
                    origin[1] - i32::from(pb.slab_depth) - i32::from(pb.foundation_max_depth) - 1,
                    origin[2],
                    origin[1] - 20
                ),
                None
            );
            assert_eq!(lib.sample_block(&pb, origin[0], origin[1] - 1, origin[2], origin[1] - 1), Some(slab_id));
            // On flat ground (col_ground = oy - 1), no foundation is emitted below slab.
            assert_eq!(lib.sample_block(&pb, origin[0], origin[1] - 2, origin[2], origin[1] - 1), None);
            // On downhill ground (col_ground = oy - 4), foundation reaches col_ground and returns None below it.
            assert_eq!(lib.sample_block(&pb, origin[0], origin[1] - 4, origin[2], origin[1] - 4), Some(foundation_id));
            assert_eq!(lib.sample_block(&pb, origin[0], origin[1] - 5, origin[2], origin[1] - 4), None);
        }
    }
}

#[test]
fn pick_variant_resolves_real_exterior_entrances_across_all_transforms() {
    let shared = test_shared();
    let content = sample_buildings();
    let lib = CompiledLibrary::compile(&content, &shared.blocks);
    let origin = [0, 0, 0];

    for seed in 0_u64..16 {
        for turn in 0_u8..4 {
            let spec = lib.pick_variant(0, seed, Some(turn));
            let pb = lib.place(&spec, origin);

            // Sample plan has exactly 1 exterior Door (width 2) and 1 exterior Gate (width 4 or 6 if stretched).
            assert_eq!(spec.entrances.len(), 2, "seed={seed} turn={turn}: {:?}", spec.entrances);
            assert!(spec.entrances.iter().any(|e| e.kind == EntranceKind::Door));
            assert!(spec.entrances.iter().any(|e| e.kind == EntranceKind::Gate));

            for entrance in &spec.entrances {
                let (odx, odz) = entrance.outward.delta();
                // Every opening cell must be on the perimeter and emit AIR for ly = 0..height.
                for lx in entrance.opening_min[0]..entrance.opening_max[0] {
                    for lz in entrance.opening_min[1]..entrance.opening_max[1] {
                        let on_perimeter =
                            lx == 0 || lx == i32::from(spec.out_w) - 1 || lz == 0 || lz == i32::from(spec.out_d) - 1;
                        assert!(on_perimeter, "opening cell ({lx},{lz}) not on perimeter");
                        for ly in 0..i32::from(entrance.height) {
                            assert_eq!(
                                lib.sample_block(&pb, lx, ly, lz, -1),
                                Some(AIR),
                                "opening cell ({lx},{ly},{lz}) should emit AIR"
                            );
                        }
                        // Stepping one cell outward leaves the footprint.
                        let out_x = lx + odx;
                        let out_z = lz + odz;
                        let outside =
                            out_x < 0 || out_x >= i32::from(spec.out_w) || out_z < 0 || out_z >= i32::from(spec.out_d);
                        assert!(outside, "outward {:?} from ({lx},{lz}) stayed inside footprint", entrance.outward);
                    }
                }
                // Approach box is strictly outside the footprint and 2 voxels deep along outward.
                for lx in entrance.approach_min[0]..entrance.approach_max[0] {
                    for lz in entrance.approach_min[1]..entrance.approach_max[1] {
                        let outside = lx < 0 || lx >= i32::from(spec.out_w) || lz < 0 || lz >= i32::from(spec.out_d);
                        assert!(outside, "approach cell ({lx},{lz}) lies inside footprint");
                    }
                }
            }
        }
    }
}

#[test]
fn seed_selection_is_pinned_and_chunk_overlap_matches_bounds() {
    let shared = test_shared();
    let content = sample_buildings();
    let lib = CompiledLibrary::compile(&content, &shared.blocks);
    assert_eq!(lib.plan_count(), 1);
    assert_eq!(lib.plan_index("mork.test:sample"), Some(0));
    assert_eq!(lib.plan_name(0), Some("mork.test:sample"));
    assert!(lib.memory_bytes() > 0);

    // Three pinned seeds covering both layouts, both looks, mirror, turns, and stretch repeats.
    let expected = [
        (0_u64, 1_u8, 0_u8, [(4_i16, 2_i16, 1_i16), (7, 2, 1)], (4_i16, 2_i16, 1_i16), false, 0_u8, 14_i16, 10_i16),
        (9_u64, 0_u8, 1_u8, [(4_i16, 2_i16, 0_i16), (7, 2, 0)], (4_i16, 2_i16, 1_i16), true, 0_u8, 10_i16, 10_i16),
        (42_u64, 0_u8, 0_u8, [(4_i16, 2_i16, 1_i16), (7, 2, 0)], (4_i16, 2_i16, 1_i16), true, 3_u8, 10_i16, 12_i16),
    ];
    for (seed, layout_idx, look_idx, x_bands, z0, mirror_x, turn, out_w, out_d) in expected {
        let spec = lib.pick_variant(0, seed, None);
        assert_eq!(spec.layout_idx, layout_idx, "seed={seed} layout");
        assert_eq!(spec.look_idx, look_idx, "seed={seed} look");
        assert_eq!(spec.x_bands, x_bands, "seed={seed} x_bands");
        assert_eq!(spec.z_bands[0], z0, "seed={seed} z_band[0]");
        assert_eq!(spec.mirror_x, mirror_x, "seed={seed} mirror");
        assert_eq!(spec.turn, turn, "seed={seed} turn");
        assert_eq!((spec.out_w, spec.out_d), (out_w, out_d), "seed={seed} dims");
    }

    let pb = lib.place(&lib.pick_variant(0, 0, None), [14, 0, 14]);
    assert!(pb.overlaps_chunk(ChunkPos::new(0, 0, 0)));
    assert!(pb.overlaps_chunk(ChunkPos::new(1, 0, 1)));
    assert!(pb.overlaps_chunk(ChunkPos::new(0, -1, 0)));
    assert!(!pb.overlaps_chunk(ChunkPos::new(-2, 0, 0)));
    assert!(!pb.overlaps_chunk(ChunkPos::new(0, 4, 0)));
}

#[test]
fn flat_roof_door_approach_extends_bounds_across_chunk_edge() {
    let shared = test_shared();
    let content = sample_buildings();
    let lib = CompiledLibrary::compile(&content, &shared.blocks);

    // Layout 0 ("flat") has overhang = 0, unstretched depth = 8, south door at z = 7 with 2-vox approach (z = 8..10).
    let spec = lib.build_variant(0, 0, 0, &[0, 0, 0], false, 0);
    assert_eq!(spec.overhang, 0);
    assert_eq!((spec.out_w, spec.out_d), (10, 8));
    // North gate (+2 on -z) and south door (+2 on +z); no openings on -x or +x.
    assert_eq!(spec.envelope_pad, [0, 0, 2, 2]);

    // Place flush against chunk boundary z = 16: walls occupy z = 8..16 (chunk cz = 0),
    // while the south door's 1 m approach reaches z = 16..18 (chunk cz = 1).
    let pb = lib.place(&spec, [0, 0, 8]);
    assert_eq!(pb.bounds_min(), [0, -7, 6]);
    assert_eq!(pb.bounds_max(), [10, 12, 18]);
    assert!(pb.overlaps_chunk(ChunkPos::new(0, 0, 0)));
    assert!(pb.overlaps_chunk(ChunkPos::new(0, 0, 1)), "south door approach must overlap next chunk");
    assert!(pb.overlaps_chunk(ChunkPos::new(0, -1, 0)), "foundation must overlap chunk below");
    assert!(!pb.overlaps_chunk(ChunkPos::new(1, 0, 0)), "east side has no door or overhang");
}

#[test]
fn far_world_endpoints_never_overflow_sample_or_overlap() {
    let shared = test_shared();
    let content = sample_buildings();
    let lib = CompiledLibrary::compile(&content, &shared.blocks);
    let spec = lib.build_variant(0, 1, 0, &[0, 0, 0], false, 0);
    let slab_id = shared.blocks.id("mork.test:stone").expect("stone");

    let edge_vox = (MAX_CHUNK_XZ as i32) << SHIFT;
    let neg_origin = [-edge_vox, 0, -edge_vox];
    let pos_origin = [edge_vox, 0, edge_vox];
    let pb_neg = lib.place(&spec, neg_origin);
    let pb_pos = lib.place(&spec, pos_origin);

    // Opposite world end queries must never overflow subtraction and must return None / false.
    assert_eq!(lib.sample_block(&pb_neg, edge_vox, 0, edge_vox, -1), None);
    assert_eq!(lib.sample_block(&pb_neg, i32::MAX, 0, i32::MAX, i32::MIN), None);
    assert_eq!(lib.sample_block(&pb_pos, -edge_vox, 0, -edge_vox, -1), None);
    assert_eq!(lib.sample_block(&pb_pos, i32::MIN, 0, i32::MIN, i32::MAX), None);
    assert!(!pb_neg.overlaps_chunk(ChunkPos::new(MAX_CHUNK_XZ as i32, 0, MAX_CHUNK_XZ as i32)));
    assert!(!pb_pos.overlaps_chunk(ChunkPos::new(-(MAX_CHUNK_XZ as i32), 0, -(MAX_CHUNK_XZ as i32))));

    // Sampling at the building's own far origin still emits the exact slab block.
    assert_eq!(lib.sample_block(&pb_neg, neg_origin[0], -1, neg_origin[2], -1), Some(slab_id));
    assert_eq!(lib.sample_block(&pb_pos, pos_origin[0], -1, pos_origin[2], -1), Some(slab_id));
    assert!(pb_neg.overlaps_chunk(ChunkPos::new(-(MAX_CHUNK_XZ as i32), 0, -(MAX_CHUNK_XZ as i32))));
    assert!(pb_pos.overlaps_chunk(ChunkPos::new(MAX_CHUNK_XZ as i32, 0, MAX_CHUNK_XZ as i32)));
}

fn hand_drawn_plan() -> BuildingsContent {
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), LetterDef::Column { bands: vec![Band { from: 0, to: 6, role: "outer".into() }] });
    letters.insert(".".into(), LetterDef::Column { bands: vec![] });
    letters.insert(
        "w".into(),
        LetterDef::Column {
            bands: vec![
                Band { from: 0, to: 2, role: "sill".into() },
                Band { from: 2, to: 4, role: "window".into() },
                Band { from: 4, to: 6, role: "outer".into() },
            ],
        },
    );
    letters.insert(
        "D".into(),
        LetterDef::Door {
            height: 4,
            open_toward: Dir::Px,
            hinge_toward: Dir::Nz,
            role: "door".into(),
            above: vec![Band { from: 4, to: 6, role: "outer".into() }],
        },
    );
    letters.insert("L".into(), LetterDef::Ladder { facing: Dir::Px, role: "ladder".into() });

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground".into(),
        StoreyDef { rows: ["######", "#...L#", "D....w", "D....w", "#....#", "######"].map(str::to_owned).to_vec() },
    );

    let mut loft_windows = BTreeMap::new();
    loft_windows.insert(
        "east".into(),
        LoftWindowDef { end: GableEnd::High, span: [2, 4], dy: [0, 2], role: "window".into(), sill_role: None },
    );
    let mut layouts = BTreeMap::new();
    layouts.insert(
        "pitched".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into()],
            roof: RoofDef::Pitched {
                ridge_along: Axis::X,
                rise: 1,
                run: 1,
                overhang: 1,
                roof_role: "roof".into(),
                gable_role: "gable".into(),
                eave_role: "outer".into(),
                accessible: false,
                loft_windows,
            },
        },
    );
    let mut stretches = BTreeMap::new();
    stretches.insert("mid".into(), StretchBand { axis: Axis::X, from: 2, width: 2, min_repeats: 1, max_repeats: 1 });

    let mut looks = BTreeMap::new();
    looks.insert("base".into(), LookDef { weight: 1, blocks: sample_blocks(), trim: None });

    let mut plans = BTreeMap::new();
    plans.insert(
        "mork.test:hand".into(),
        BuildingPlan {
            width: 6,
            depth: 6,
            storey_height: 6,
            allow_mirror: true,
            front: Dir::Nx,
            slab: SlabDef { depth: 1, role: "slab".into() },
            foundation: FoundationDef { max_depth: 4, role: "foundation".into() },
            stretches,
            letters,
            storeys,
            layouts,
            looks,
            porch: None,
            chimney: None,
            trim: None,
        },
    );
    BuildingsContent {
        capacities: BuildingCapacities {
            plans: 4,
            storeys: 4,
            layouts: 4,
            looks: 4,
            letters_per_plan: 16,
            max_footprint: 16,
            max_storeys: 4,
            max_doors: 4,
            max_variants_per_plan: 32,
            max_placed_buildings: 64,
        },
        plans,
        trim_colours: BTreeMap::new(),
    }
}

fn assert_slice_matches(
    lib: &CompiledLibrary,
    pb: &PlacedBuilding,
    blocks: &crate::content::BlocksContent,
    ly: i32,
    origin_xz: (i32, i32),
    ladder_facing: usize,
    rows: &[&str],
) {
    let brick = blocks.id("mork.test:brick").expect("brick");
    let wood = blocks.id("mork.test:wood").expect("wood");
    let glass = blocks.id("mork.test:glass").expect("glass");
    let ladder = blocks.facing_id("mork.test:ladder", ladder_facing).expect("ladder");
    for (rz_i, row) in rows.iter().enumerate() {
        for (rx_i, ch) in row.chars().enumerate() {
            let wx = pb.origin[0] + origin_xz.0 + rx_i as i32;
            let wz = pb.origin[2] + origin_xz.1 + rz_i as i32;
            let want = match ch {
                ' ' => None,
                '.' => Some(AIR),
                '#' => Some(brick),
                'R' => Some(wood),
                'w' => Some(glass),
                'L' => Some(ladder),
                other => panic!("unexpected legend char '{other}'"),
            };
            let got = lib.sample_block(pb, wx, pb.origin[1] + ly, wz, pb.origin[1] - 1);
            assert_eq!(
                got,
                want,
                "ly={ly} local=({},{}) char='{ch}'",
                origin_xz.0 + rx_i as i32,
                origin_xz.1 + rz_i as i32
            );
        }
    }
}

fn assert_hand_drawn_turn0(lib: &CompiledLibrary, blocks: &crate::content::BlocksContent, origin: [i32; 3]) {
    // Turn 0 (8x6, ladder faces +x = 1): wall slice at ly=2 and full roof courses ly=6..=9.
    let pb0 = lib.place(&lib.build_variant(0, 0, 0, &[1], false, 0), origin);
    assert_slice_matches(
        lib,
        &pb0,
        blocks,
        2,
        (0, 0),
        1,
        &["########", "#.....L#", ".......w", ".......w", "#......#", "########"],
    );
    assert_slice_matches(
        lib,
        &pb0,
        blocks,
        6,
        (-1, -1),
        1,
        &[
            "RRRRRRRRRR",
            " ######## ",
            " #......# ",
            " #......w ",
            " #......w ",
            " #......# ",
            " ######## ",
            "RRRRRRRRRR",
        ],
    );
    assert_slice_matches(
        lib,
        &pb0,
        blocks,
        7,
        (-1, -1),
        1,
        &[
            "          ",
            "RRRRRRRRRR",
            " #......# ",
            " #......w ",
            " #......w ",
            " #......# ",
            "RRRRRRRRRR",
            "          ",
        ],
    );
    assert_slice_matches(
        lib,
        &pb0,
        blocks,
        8,
        (-1, -1),
        1,
        &[
            "          ",
            "          ",
            "RRRRRRRRRR",
            " #......# ",
            " #......# ",
            "RRRRRRRRRR",
            "          ",
            "          ",
        ],
    );
    assert_slice_matches(
        lib,
        &pb0,
        blocks,
        9,
        (-1, -1),
        1,
        &[
            "          ",
            "          ",
            "          ",
            "RRRRRRRRRR",
            "RRRRRRRRRR",
            "          ",
            "          ",
            "          ",
        ],
    );
}

fn assert_hand_drawn_turn1(lib: &CompiledLibrary, blocks: &crate::content::BlocksContent, origin: [i32; 3]) {
    // Turn 1 (6x8, ladder faces -z = 2): rotated footprint, loft window on north gable, roof ridge along Z.
    let pb1 = lib.place(&lib.build_variant(0, 0, 0, &[1], false, 1), origin);
    assert_slice_matches(
        lib,
        &pb1,
        blocks,
        2,
        (0, 0),
        2,
        &["##ww##", "#L...#", "#....#", "#....#", "#....#", "#....#", "#....#", "##..##"],
    );
    assert_slice_matches(
        lib,
        &pb1,
        blocks,
        6,
        (-1, -1),
        2,
        &[
            "R      R", "R##ww##R", "R#....#R", "R#....#R", "R#....#R", "R#....#R", "R#....#R", "R#....#R", "R######R",
            "R      R",
        ],
    );
    assert_slice_matches(
        lib,
        &pb1,
        blocks,
        7,
        (-1, -1),
        2,
        &[
            " R    R ", " R#ww#R ", " R....R ", " R....R ", " R....R ", " R....R ", " R....R ", " R....R ", " R####R ",
            " R    R ",
        ],
    );
    assert_slice_matches(
        lib,
        &pb1,
        blocks,
        9,
        (-1, -1),
        2,
        &[
            "   RR   ", "   RR   ", "   RR   ", "   RR   ", "   RR   ", "   RR   ", "   RR   ", "   RR   ", "   RR   ",
            "   RR   ",
        ],
    );
}

fn assert_hand_drawn_turns23_and_mirror(
    lib: &CompiledLibrary,
    blocks: &crate::content::BlocksContent,
    origin: [i32; 3],
) {
    // Turn 2 (8x6, ladder faces -x = 3) and Turn 3 (6x8, ladder faces +z = 0).
    let pb2 = lib.place(&lib.build_variant(0, 0, 0, &[1], false, 2), origin);
    assert_slice_matches(
        lib,
        &pb2,
        blocks,
        2,
        (0, 0),
        3,
        &["########", "#......#", "w.......", "w.......", "#L.....#", "########"],
    );
    assert_slice_matches(
        lib,
        &pb2,
        blocks,
        6,
        (-1, -1),
        3,
        &[
            "RRRRRRRRRR",
            " ######## ",
            " #......# ",
            " w......# ",
            " w......# ",
            " #......# ",
            " ######## ",
            "RRRRRRRRRR",
        ],
    );

    let pb3 = lib.place(&lib.build_variant(0, 0, 0, &[1], false, 3), origin);
    assert_slice_matches(
        lib,
        &pb3,
        blocks,
        2,
        (0, 0),
        0,
        &["##..##", "#....#", "#....#", "#....#", "#....#", "#....#", "#...L#", "##ww##"],
    );
    assert_slice_matches(
        lib,
        &pb3,
        blocks,
        6,
        (-1, -1),
        0,
        &[
            "R      R", "R######R", "R#....#R", "R#....#R", "R#....#R", "R#....#R", "R#....#R", "R#....#R", "R##ww##R",
            "R      R",
        ],
    );

    // Mirror X + Turn 0 (8x6, ladder faces -x = 3): loft window moves to west gable.
    let pbm = lib.place(&lib.build_variant(0, 0, 0, &[1], true, 0), origin);
    assert_slice_matches(
        lib,
        &pbm,
        blocks,
        2,
        (0, 0),
        3,
        &["########", "#L.....#", "w.......", "w.......", "#......#", "########"],
    );
    assert_slice_matches(
        lib,
        &pbm,
        blocks,
        6,
        (-1, -1),
        3,
        &[
            "RRRRRRRRRR",
            " ######## ",
            " #......# ",
            " w......# ",
            " w......# ",
            " #......# ",
            " ######## ",
            "RRRRRRRRRR",
        ],
    );
}

/// Independent hand-drawn reference for all four turns plus mirror of a stretched pitched-roof
/// building, using none of `world::buildings`'s transform, stretch, or roof-height helpers.
#[test]
fn compiled_sampler_matches_hand_drawn_four_turns_stretched_pitched() {
    let shared = test_shared();
    let content = hand_drawn_plan();
    let lib = CompiledLibrary::compile(&content, &shared.blocks);
    let origin = [10, 4, -6];
    assert_hand_drawn_turn0(&lib, &shared.blocks, origin);
    assert_hand_drawn_turn1(&lib, &shared.blocks, origin);
    assert_hand_drawn_turns23_and_mirror(&lib, &shared.blocks, origin);
}

fn multi_front_plan() -> BuildingsContent {
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), LetterDef::Column { bands: vec![Band { from: 0, to: 6, role: "outer".into() }] });
    letters.insert(".".into(), LetterDef::Column { bands: vec![] });
    letters.insert(
        "D".into(),
        LetterDef::Door {
            height: 4,
            open_toward: Dir::Nz,
            hinge_toward: Dir::Px,
            role: "door".into(),
            above: vec![Band { from: 4, to: 6, role: "outer".into() }],
        },
    );
    letters.insert(
        "B".into(),
        LetterDef::Door {
            height: 4,
            open_toward: Dir::Pz,
            hinge_toward: Dir::Px,
            role: "door".into(),
            above: vec![Band { from: 4, to: 6, role: "outer".into() }],
        },
    );

    let mut storeys = BTreeMap::new();
    // Width 16: back door on Nz (row 0), two front doors on Pz (row 7) at x=2..4 (off-centre)
    // and x=8..10 (closest to middle 8).
    storeys.insert(
        "ground".into(),
        StoreyDef {
            rows: vec![
                "##BB############".into(),
                "#..............#".into(),
                "#..............#".into(),
                "#..............#".into(),
                "#..............#".into(),
                "#..............#".into(),
                "#..............#".into(),
                "##DD####DD######".into(),
            ],
        },
    );
    let mut layouts = BTreeMap::new();
    layouts.insert(
        "flat".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into()],
            roof: RoofDef::Flat { parapet_height: 2, parapet_role: "outer".into(), bulkhead: None },
        },
    );
    let mut looks = BTreeMap::new();
    looks.insert("base".into(), LookDef { weight: 1, blocks: sample_blocks(), trim: None });
    let mut plans = BTreeMap::new();
    plans.insert(
        "mork.test:multi_front".into(),
        BuildingPlan {
            width: 16,
            depth: 8,
            storey_height: 6,
            allow_mirror: true,
            front: Dir::Pz,
            slab: SlabDef { depth: 1, role: "slab".into() },
            foundation: FoundationDef { max_depth: 4, role: "foundation".into() },
            stretches: BTreeMap::new(),
            letters,
            storeys,
            layouts,
            looks,
            porch: None,
            chimney: None,
            trim: None,
        },
    );
    BuildingsContent {
        capacities: BuildingCapacities {
            plans: 4,
            storeys: 4,
            layouts: 4,
            looks: 4,
            letters_per_plan: 16,
            max_footprint: 32,
            max_storeys: 4,
            max_doors: 8,
            max_variants_per_plan: 32,
            max_placed_buildings: 64,
        },
        plans,
        trim_colours: BTreeMap::new(),
    }
}

#[test]
fn front_side_with_multiple_entrances_picks_closest_to_middle() {
    let shared = test_shared();
    let content = multi_front_plan();
    let lib = CompiledLibrary::compile(&content, &shared.blocks);

    let (mut saw_plain, mut saw_mirrored) = (false, false);
    for seed in 0..64_u64 {
        let fp = lib.pick_variant_footprint(0, seed);
        let free_spec = lib.pick_variant(0, seed, None);
        assert_eq!(fp.front_outward, free_spec.front_outward.to_index() as u8);
        assert_eq!(fp.front_before, free_spec.front_before);
        if free_spec.mirror_x {
            saw_mirrored = true;
        } else {
            saw_plain = true;
        }

        for want in [Dir::Pz, Dir::Px, Dir::Nz, Dir::Nx] {
            let spec = lib.pick_variant_facing(0, seed, Some(want));
            assert_eq!(spec.front_outward, want);
            assert_eq!(spec.entrances.len(), 3);
            let front = &spec.entrances[0];
            assert_eq!(front.outward, want, "entrances[0] must lie on the requested front side");

            // Middle-most entrance on the front side: x=8..10 (plain) or x=6..8 (mirrored),
            // never the off-centre x=2..4 / x=12..14 door (distance 5 from centre vs 1).
            let mid_dist2 = match want {
                Dir::Nz | Dir::Pz => ((front.opening_min[0] + front.opening_max[0]) - i32::from(spec.out_w)).abs(),
                Dir::Nx | Dir::Px => ((front.opening_min[1] + front.opening_max[1]) - i32::from(spec.out_d)).abs(),
            };
            assert_eq!(mid_dist2, 2, "seed={seed} want={want:?} mirror={}: picked off-centre {front:?}", spec.mirror_x);
        }
        if saw_plain && saw_mirrored {
            break;
        }
    }
    assert!(saw_plain && saw_mirrored, "expected both unmirrored and mirrored seeds");
}
