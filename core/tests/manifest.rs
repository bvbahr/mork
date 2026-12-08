//! Every kind's files come from the pinned release's manifest, which the asset tool places beside the
//! packs it unpacks: the shipped mobs resolve to files that are there, and the player doll to its rig,
//! its parts and its motions.

use std::time::Instant;

use mork_core::actors::manifest::{Drawn, Manifest};
use mork_core::content::{ActorsContent, AssetsContent, Content, KindModel};

fn manifest() -> Manifest {
    let assets = mork_test_support::assets::unpacked();
    let started = Instant::now();
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    println!("the manifest parsed in {:?}", started.elapsed());
    manifest
}

#[test]
fn the_shipped_kinds_resolve_to_their_files_in_their_pack() {
    let (assets, content) = (mork_test_support::assets::unpacked(), mork_test_support::content::compiled("base"));
    let actors = ActorsContent::load(&content).expect("the shipped actors load");
    let packs = AssetsContent::load(&content).expect("the shipped assets load");
    let manifest = manifest();
    let drawn = manifest.kinds(&actors, &packs).expect("every shipped kind is in the release");
    for (model, drawn) in actors.models().zip(drawn) {
        let Drawn::Mob(mob) = drawn else { panic!("{model} is drawn as a mob") };
        let files = manifest.mob_files(&assets, mob).expect("a mob's files");
        assert_eq!(files.name, model.name);
        for file in [&files.body, &files.clips, &files.mesh] {
            assert!(file.starts_with(assets.join(&model.pack)) && file.is_file(), "{model}: {}", file.display());
        }
    }
}

#[test]
fn the_player_doll_resolves_to_its_rig_parts_and_motions() {
    let assets = mork_test_support::assets::unpacked();
    let manifest = manifest();
    let model = KindModel::try_from("skelly.body/player".to_owned()).expect("pack/name");
    let Ok(Drawn::Doll(doll)) = manifest.resolve(&model, &["skelly.body".to_owned()]) else {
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
