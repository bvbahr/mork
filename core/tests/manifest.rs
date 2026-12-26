//! Every kind's files come from the pinned release's manifest, which the asset tool places beside the
//! asset packs it unpacks: the base mobs resolve to files that are there, and the player doll to its rig,
//! its parts and its motions.

use std::path::Path;

use mork_test_support::wall::Stopwatch;

use mork_core::actors::manifest::{Drawn, KindFiles, Manifest};
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::content::{KindModel, SharedContent};

fn manifest() -> Manifest {
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let started = Stopwatch::start();
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    println!("the manifest parsed in {}", started.wall());
    manifest
}

// That `dolls.json` covers the dolls only is `Manifest::kinds`' unit test, and that it names only kinds the
// one load's (`SharedContent::from_payload`): neither needs the release.

#[test]
fn the_base_kinds_resolve_to_their_files_in_their_asset_pack() {
    let (assets, content) =
        (mork_test_support::assets::unpacked(STAMP_FILE), mork_test_support::content::compiled("base"));
    let shared = SharedContent::load(&content).expect("the base shared content loads");
    let (actors, dolls) = (shared.actors(), shared.dolls());
    let files = manifest().kind_files(&assets, &shared).expect("every base kind is in the release");
    for (model, files) in actors.models().zip(&files) {
        let paths: Vec<&Path> = match files {
            KindFiles::Mob(mob) => {
                assert_eq!(mob.name, model.name);
                vec![&mob.body, &mob.clips, &mob.mesh]
            }
            KindFiles::Figure(figure) => {
                assert_eq!(figure.name, model.name);
                vec![&figure.mesh]
            }
            KindFiles::Doll { kind, files, doll_content, .. } => {
                assert_eq!((files.name.as_str(), doll_content), (model.name.as_str(), &dolls.kinds[kind]));
                vec![&files.rig]
            }
        };
        for file in paths {
            assert!(file.starts_with(assets.join(&model.asset_pack)) && file.is_file(), "{model}: {}", file.display());
        }
    }
    let dolls = files.iter().filter(|files| matches!(files, KindFiles::Doll { .. })).count();
    assert_eq!(dolls, 1, "the player is the one doll");
}

#[test]
fn the_player_doll_resolves_to_its_rig_parts_and_motions() {
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let manifest = manifest();
    let model = KindModel::try_from("skelly.body/player".to_owned()).expect("<asset pack>/<name>");
    let Ok(Drawn::Doll(doll)) = manifest.resolve(&model) else {
        panic!("the player is a doll of skelly.body");
    };
    let files = manifest.doll_files(&assets, doll).expect("its files");
    assert!(files.rig.is_file() && files.things.is_file(), "{files:?}");
    let parts: Vec<_> = files.parts.iter().map(|part| (part.name.as_str(), part.model.as_str())).collect();
    assert_eq!(
        parts,
        [
            ("arm", "player_arm"),
            ("bust", "player_bust"),
            ("clavicle", "player_clavicle"),
            ("leg", "player_leg"),
            ("thumb", "player_thumb")
        ]
    );
    assert!(files.parts.iter().all(|part| part.mesh.is_file()), "{files:?}");
    let motions: Vec<_> = files.motions.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(motions, ["doll_guns", "doll_locomotion", "doll_melee"]);
    assert!(files.motions.iter().all(|(_, path)| path.is_file()), "{files:?}");
}
