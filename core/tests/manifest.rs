//! Every kind's files come from the pinned release's manifest, which the asset tool places beside the
//! packs it unpacks: the shipped mobs resolve to the files they were loaded from before mork stopped
//! copying skelly-assets' layout, and the player doll to its rig, its parts and its motions.

use std::time::Instant;

use mork_core::actors::manifest::{Drawn, Manifest};
use mork_core::actors::rigs::KindFiles;
use mork_core::content::{ActorsContent, AssetsContent, Content, KindModel};

fn manifest() -> Manifest {
    let assets = mork_test_support::assets::unpacked();
    let started = Instant::now();
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    println!("the manifest parsed in {:?}", started.elapsed());
    manifest
}

#[test]
fn the_shipped_kinds_resolve_to_the_files_of_skelly_assets_layout() {
    let (assets, content) = (mork_test_support::assets::unpacked(), mork_test_support::content::compiled("base"));
    let actors = ActorsContent::load(&content).expect("the shipped actors load");
    let packs = AssetsContent::load(&content).expect("the shipped assets load");
    let manifest = manifest();
    let drawn = manifest.kinds(&actors, &packs).expect("every shipped kind is in the release");
    for (model, drawn) in actors.models().zip(drawn) {
        let Drawn::Mob(mob) = drawn else { panic!("{model} is drawn as a mob") };
        let files = Manifest::mob_files(&assets, mob).expect("a mob's files");
        // How the core built a mob's paths before the manifest named them.
        let (pack, name) = (assets.join(&model.pack), &model.name);
        let laid_out = KindFiles {
            name: name.clone(),
            body: pack.join("actors").join(format!("{name}.body.json")),
            clips: pack.join("actors").join(format!("{name}.clips.json")),
            mesh: pack.join("assets/models/actors").join(format!("{name}.glb")),
        };
        assert_eq!(files, laid_out, "{model}");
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
    let parts: Vec<_> = files.parts.iter().map(|part| (part.role.as_str(), part.model.as_str())).collect();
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
