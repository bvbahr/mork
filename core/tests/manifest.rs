//! Every kind's files come from the pinned release's manifest, which the asset tool places beside the
//! asset packs it unpacks: the base mobs resolve to files that are there, and the player doll to its rig,
//! its parts and its motions.

use std::path::Path;
use std::time::Instant;

use mork_core::actors::manifest::{Drawn, KindFiles, Manifest};
use mork_core::content::{ActorsContent, AssetsContent, Content, FiguresContent, KindModel};

fn manifest() -> Manifest {
    let assets = mork_test_support::assets::unpacked();
    let started = Instant::now();
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    println!("the manifest parsed in {:?}", started.elapsed());
    manifest
}

#[test]
fn figures_cover_dolls_only_and_do_not_invent_kinds() {
    let assets = mork_test_support::assets::unpacked();
    let content = mork_test_support::content::compiled("base");
    let actors = ActorsContent::load(&content).expect("actors");
    let assets_content = AssetsContent::load(&content).expect("assets");
    let figures = FiguresContent::load(&content).expect("figures");
    let check = |figures: &FiguresContent| match manifest().kind_files(&assets, &actors, &assets_content, figures) {
        Err(why) => why,
        Ok(_) => panic!("invalid coverage loaded"),
    };
    let mut changed = figures.clone();
    let doll = changed.kinds.remove(&actors.player).expect("player figure");
    let error = check(&changed);
    assert!(error.contains(&actors.player) && error.contains("no figure entry"), "{error}");
    changed.kinds.insert("unknown:actor".to_owned(), doll.clone());
    assert!(check(&changed).contains("unknown actor kind unknown:actor"));
    changed = figures;
    let mob = actors.kinds.iter().find(|(key, _)| !changed.kinds.contains_key(*key)).expect("mob").0;
    changed.kinds.insert(mob.clone(), doll);
    let error = check(&changed);
    assert!(error.contains(mob) && error.contains("not a doll"), "{error}");
}

#[test]
fn the_base_kinds_resolve_to_their_files_in_their_asset_pack() {
    let (assets, content) = (mork_test_support::assets::unpacked(), mork_test_support::content::compiled("base"));
    let actors = ActorsContent::load(&content).expect("the base actors load");
    let assets_content = AssetsContent::load(&content).expect("the base assets load");
    let figures = FiguresContent::load(&content).expect("base figures");
    let files =
        manifest().kind_files(&assets, &actors, &assets_content, &figures).expect("every base kind is in the release");
    for (model, files) in actors.models().zip(&files) {
        let paths: Vec<&Path> = match files {
            KindFiles::Mob(mob) => {
                assert_eq!(mob.name, model.name);
                vec![&mob.body, &mob.clips, &mob.mesh]
            }
            KindFiles::Doll { kind, files, roles, .. } => {
                assert_eq!((files.name.as_str(), roles), (model.name.as_str(), &figures.kinds[kind].clips));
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
    let assets = mork_test_support::assets::unpacked();
    let manifest = manifest();
    let model = KindModel::try_from("skelly.body/player".to_owned()).expect("<asset pack>/<name>");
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
