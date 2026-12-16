//! The base kinds' meshes derived at the base client's levels (D-R37EWRSJYI4E3JIJ): the content block holds exactly
//! what was measured, the same files derive the same values twice, and each level stays a part-by-part simplification
//! of the mesh it came from.

use mork_core::actors::arena::{Arena, OwnedBlock};
use mork_core::actors::glb::{Mesh, MorkActorVertex};
use mork_core::actors::manifest::{KindFiles, Manifest};
use mork_core::actors::rigs::Rigs;
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::content::{ClientContent, Local, SharedContent};

/// The base kinds as the release holds them, and the share of its triangles each of the base client's levels keeps.
fn base() -> (Vec<KindFiles>, Vec<f64>) {
    let (assets, content) =
        (mork_test_support::assets::unpacked(STAMP_FILE), mork_test_support::content::compiled("base"));
    let shared = SharedContent::load(&content).expect("the base shared content loads");
    let files = Manifest::load(&assets)
        .expect("the placed manifest loads")
        .kind_files(&assets, &shared)
        .expect("every base kind is in the release");
    let keeps = ClientContent::load(&content).expect("the base client content loads").world.actor_lod_keeps();
    (files, keeps)
}

/// What a mesh holds, by value: a `Mesh` holds pointers, which two loads do not share.
#[derive(Debug, PartialEq)]
struct Values {
    vertices: Vec<MorkActorVertex>,
    indices: Vec<u32>,
}

impl Values {
    fn of(mesh: &Mesh<'_>) -> Self {
        Self { vertices: mesh.vertices.to_vec(), indices: mesh.indices.to_vec() }
    }
}

/// Each kind's name, its mesh and its levels, by value.
fn kinds_by_value(rigs: &Rigs<'_>) -> Vec<(String, Values, Vec<Values>)> {
    rigs.kinds
        .iter()
        .map(|kind| (kind.name.to_owned(), Values::of(&kind.mesh), kind.lods.levels.iter().map(Values::of).collect()))
        .collect()
}

fn loaded<T>(files: &[KindFiles], keeps: &[f64], check: impl for<'a> FnOnce(&Arena<'a>, Rigs<'a>) -> T) -> T {
    let bytes = Rigs::footprint(files, keeps).expect("the kinds load");
    let mut block = OwnedBlock::new(bytes);
    let arena = block.arena();
    let rigs = Rigs::load(&arena, files, keeps).expect("the kinds fit what was measured");
    assert_eq!(arena.used(), bytes, "the kinds fill exactly what was measured");
    check(&arena, rigs)
}

#[test]
fn the_block_holds_exactly_what_was_measured_and_the_levels_are_what_it_adds() {
    let (files, keeps) = base();
    assert!(!keeps.is_empty(), "the base client derives levels");
    let without = Rigs::footprint(&files, &[]).expect("the kinds load");
    let with = Rigs::footprint(&files, &keeps).expect("the kinds load with their levels");
    println!(
        "the base kinds' block: {without} bytes without levels, {with} with {keeps:?}: {} bytes more",
        with - without
    );
    loaded(&files, &keeps, |_, rigs| {
        for kind in rigs.kinds {
            let full = kind.mesh.indices.len() / 3;
            let levels: Vec<usize> = kind.lods.levels.iter().map(|level| level.indices.len() / 3).collect();
            println!(
                "{}: {full} triangles, {} vertices; levels {levels:?} triangles, {:?} vertices; mixed-bone faces {}",
                kind.name,
                kind.mesh.vertices.len(),
                kind.lods.levels.iter().map(|level| level.vertices.len()).collect::<Vec<_>>(),
                kind.lods.mixed_bone_faces
            );
            assert_eq!(kind.lods.levels.len(), keeps.len());
        }
    });
    assert!(with > without);
}

#[test]
fn a_pinned_mesh_derived_twice_gives_the_same_vertex_and_index_values() {
    let (files, keeps) = base();
    let first = loaded(&files, &keeps, |_, rigs| kinds_by_value(&rigs));
    let second = loaded(&files, &keeps, |_, rigs| kinds_by_value(&rigs));
    assert_eq!(first, second);
}

#[test]
fn every_level_triangle_keeps_to_one_bone_and_each_level_is_coarser_than_the_one_before() {
    let (files, keeps) = base();
    loaded(&files, &keeps, |_, rigs| {
        for kind in rigs.kinds {
            let mut before = kind.mesh.indices.len();
            for level in kind.lods.levels {
                for triangle in level.indices.as_chunks::<3>().0 {
                    let bones = triangle.map(|index| level.vertices[index as usize].bone);
                    assert!(bones.iter().all(|&bone| bone == bones[0]), "{}: a triangle across bones", kind.name);
                }
                assert_eq!(level.bones, kind.mesh.bones);
                assert!(level.indices.len() <= before, "{}: a level keeps no more than the one before", kind.name);
                before = level.indices.len();
            }
        }
    });
}
