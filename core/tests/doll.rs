//! The player doll loads from the pinned release: its rig, its eye and the clips a role map names, and every
//! fault in those files is an error at load naming the file. The role map here is the test's own: which clip
//! plays each role is content's or code's to state (slice/avatar, step 7), not this reader's.

use std::path::Path;
use std::time::Instant;

use mork_core::actors::arena::{Arena, OwnedBlock};
use mork_core::actors::doll::{Airborne, ClipName, Doll, RIG_REVISION, RoleMap};
use mork_core::actors::manifest::{DollFiles, Drawn, Manifest};
use mork_core::actors::pose::BoneXform;
use mork_core::actors::rigs::MAX_BONES;
use mork_core::content::KindModel;
use mork_test_support::Scratch;
use serde_json::{Value, json};

fn files() -> DollFiles {
    let assets = mork_test_support::assets::unpacked();
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    let model = KindModel::try_from("skelly.body/player".to_owned()).expect("pack/name");
    let Ok(Drawn::Doll(doll)) = manifest.resolve(&model, &["skelly.body".to_owned()]) else {
        panic!("the player is a doll of skelly.body");
    };
    manifest.doll_files(&assets, doll).expect("its files")
}

fn clip(name: &str) -> ClipName {
    ClipName::try_from(name).expect("motions/clip")
}

fn roles() -> RoleMap {
    RoleMap {
        idle: clip("doll_locomotion/idle"),
        gaits: ["sneak", "walk", "run", "crouch_walk"].map(|gait| clip(&format!("doll_locomotion/{gait}"))).to_vec(),
        rising: Airborne::Hold,
        falling: Airborne::Hold,
        landing: Airborne::Hold,
        breaking: clip("doll_melee/unarmed_strike_jab"),
        placing: clip("doll_melee/unarmed_strike_hook"),
    }
}

fn load<T>(files: &DollFiles, roles: &RoleMap, check: impl for<'a> FnOnce(Doll<'a>) -> T) -> Result<T, String> {
    let bytes = Doll::footprint(files, roles).map_err(|error| error.to_string())?;
    let mut block = OwnedBlock::new(bytes);
    let arena: Arena<'_> = block.arena();
    Doll::load(&arena, files, roles).map(check).map_err(|error| error.to_string())
}

#[test]
fn the_player_doll_loads_its_rig_eye_and_named_clips() {
    let (files, roles) = (files(), roles());
    let started = Instant::now();
    let bytes = Doll::footprint(&files, &roles).expect("the player doll loads");
    println!("the player doll measured in {:?}: {bytes} bytes", started.elapsed());
    load(&files, &roles, |doll| {
        assert_eq!(doll.name, "player");
        assert_eq!(doll.rig.body.bones.len(), 50);
        assert_eq!(doll.rig.body.names[0], "pelvis");
        assert_eq!(doll.rig.body.names[doll.eye.bone], "head");
        assert!(doll.rig.binds.iter().all(|bind| doll.parts[bind.model].starts_with("player_")));
        assert_eq!(doll.clips.gaits.len(), 4);
        let walk = doll.clips.gaits[1];
        // As the file writes them.
        assert_eq!((walk.clip.looping, walk.speed_metres_per_second.to_bits()), (true, 1.5f64.to_bits()));
        assert_eq!(walk.stride_metres.to_bits(), 1.1345f64.to_bits());
        assert_eq!(walk.gait_period.to_bits(), std::f64::consts::TAU.to_bits(), "one cycle over the clip");
        assert!(doll.clips.rising.is_none() && doll.clips.falling.is_none() && doll.clips.landing.is_none());
        assert!(doll.clips.breaking.span > 0.0 && !doll.clips.breaking.looping);
        // The eye: the bust's eye anchors' midpoint at rest, and where the idle's base frame stands it.
        let [x, y, z] = doll.eye.at;
        assert!(x.abs() < 1e-12 && (y - 0.87).abs() < 1e-12 && (z - 0.102).abs() < 1e-12, "{:?}", doll.eye.at);
        let mut bones = vec![BoneXform::IDENTITY; doll.rig.body.bones.len()];
        let eye = doll.eye_in(doll.clips.idle.base.pose(), &mut bones);
        println!("the standing eye: {eye:?}");
        // Within PLAN.md's 1 mm of the reference's figure, [0, 1.7079, 0.102]; the head stands upright in the base.
        let reference = [0.0, 1.7079, 0.102];
        assert!(eye.iter().zip(reference).all(|(at, there)| (at - there).abs() < 1e-3), "{eye:?}");
    })
    .expect("the player doll loads into its measured block");
}

/// A copy of `file`'s JSON, changed by `change`, written into `scratch`.
fn changed(scratch: &Scratch, file: &Path, change: impl FnOnce(&mut Value)) -> std::path::PathBuf {
    let mut value: Value = serde_json::from_str(&std::fs::read_to_string(file).expect("the file")).expect("JSON");
    change(&mut value);
    let to = scratch.path().join(file.file_name().expect("a file name"));
    std::fs::write(&to, value.to_string()).expect("the copy");
    to
}

fn refused(files: &DollFiles, roles: &RoleMap) -> String {
    load(files, roles, |_| ()).expect_err("the doll is refused")
}

fn assert_names(error: &str, path: &Path, why: &str) {
    assert!(error.starts_with(&path.display().to_string()), "{error} names {}", path.display());
    assert!(error.contains(why), "{error} says {why}");
}

#[test]
fn a_rig_of_another_revision_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-revision"), files());
    files.rig = changed(&scratch, &files.rig, |rig| rig["revision"] = json!(RIG_REVISION + 1));
    assert_names(&refused(&files, &roles()), &files.rig, "rig revision 16");
}

#[test]
fn a_rig_of_more_bones_than_a_pose_holds_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-bones"), files());
    files.rig = changed(&scratch, &files.rig, |rig| {
        let bones = rig["bones"].as_array_mut().expect("bones");
        let leaf = bones.last().expect("a bone").clone();
        for extra in bones.len()..=MAX_BONES {
            let mut bone = leaf.clone();
            bone["id"] = json!(format!("extra{extra}"));
            bones.push(bone);
        }
    });
    assert_names(&refused(&files, &roles()), &files.rig, &format!("{} bones", MAX_BONES + 1));
}

#[test]
fn a_bind_to_a_model_the_manifest_entry_lacks_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-bind"), files());
    files.parts.retain(|part| part.name != "thumb");
    assert_names(
        &refused(&files, &roles()),
        &files.rig,
        "binds model player_thumb, which the doll's manifest entry lacks",
    );
    files.parts = self::files().parts;
    files.rig = changed(&scratch, &files.rig, |rig| rig["bones"][3]["bind"]["model"] = json!("ual_bust"));
    assert_names(&refused(&files, &roles()), &files.rig, "binds model ual_bust");
}

#[test]
fn a_bind_to_a_site_of_another_model_or_none_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-site"), files());
    let rig = files.rig.clone();
    files.rig = changed(&scratch, &rig, |rig| rig["bones"][3]["bind"]["site"] = json!(99));
    assert_names(&refused(&files, &roles()), &files.rig, "bone foot.R binds site 99, which is no site of player_leg");
    files.rig = changed(&scratch, &rig, |rig| rig["bones"][3]["bind"]["site"] = json!(0));
    assert_names(&refused(&files, &roles()), &files.rig, "bone foot.R binds site 0, which is no site of player_leg");
}

#[test]
fn a_rig_without_a_head_on_the_bust_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-head"), files());
    let rig = files.rig.clone();
    files.rig = changed(&scratch, &rig, |rig| {
        for bone in rig["bones"].as_array_mut().expect("bones") {
            if bone["id"] == "head" {
                bone["id"] = json!("skull");
            }
        }
    });
    assert_names(&refused(&files, &roles()), &files.rig, "the rig has no bone head");
    files.rig = changed(&scratch, &rig, |rig| {
        for bone in rig["bones"].as_array_mut().expect("bones") {
            if bone["id"] == "head" {
                bone["bind"]["model"] = json!("player_arm");
                bone["bind"]["site"] = json!(1);
            }
        }
    });
    assert_names(&refused(&files, &roles()), &files.rig, "bone head binds player_arm, not the doll's bust");
}

#[test]
fn a_bust_without_eye_anchors_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-eye"), files());
    files.things = changed(&scratch, &files.things, |things| {
        for thing in things.as_array_mut().expect("things") {
            if thing["id"] == "player_bust" {
                thing["anchors"].as_object_mut().expect("anchors").remove("eye_left");
            }
        }
    });
    assert_names(&refused(&files, &roles()), &files.things, "player_bust has no eye_left and eye_right anchors");
}

#[test]
fn a_motions_file_of_another_rig_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-motions-rig"), files());
    let (_, melee) = files.motions.iter_mut().find(|(id, _)| id == "doll_melee").expect("melee");
    *melee = changed(&scratch, melee, |motions| motions["rig"]["revision"] = json!(RIG_REVISION - 1));
    let melee = melee.clone();
    assert_names(&refused(&files, &roles()), &melee, "poses rig doll revision 14, not the doll's doll revision 15");
}

#[test]
fn a_role_naming_a_clip_the_motions_lack_is_refused() {
    let files = files();
    let (_, locomotion) = files.motions.iter().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    let roles = RoleMap { gaits: vec![clip("doll_locomotion/hop")], ..roles() };
    assert_names(&refused(&files, &roles), locomotion, "role gait's clip hop: no such clip");
    let roles = RoleMap { placing: clip("doll_dance/twirl"), ..self::roles() };
    let error = refused(&files, &roles);
    assert!(error.contains("role placing's clip doll_dance/twirl names motions doll_dance"), "{error}");
}

#[test]
fn a_role_naming_a_clip_of_another_kind_is_refused() {
    let files = files();
    let (_, locomotion) = files.motions.iter().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    let roles = RoleMap { idle: clip("doll_locomotion/stand"), ..roles() };
    assert_names(&refused(&files, &roles), locomotion, "role idle's clip stand: a pose clip, not a stance");
    let roles = RoleMap { breaking: clip("doll_locomotion/idle"), ..self::roles() };
    assert_names(&refused(&files, &roles), locomotion, "role breaking's clip idle: not a pose clip");
}

#[test]
fn a_role_with_no_clip_is_refused() {
    assert!(ClipName::try_from("walk").is_err());
    assert!(ClipName::try_from("").is_err());
    assert!(Airborne::try_from("").is_err());
    assert_eq!(Airborne::try_from("hold"), Ok(Airborne::Hold));
    let roles = RoleMap { gaits: Vec::new(), ..roles() };
    assert!(refused(&files(), &roles).contains("the role map names no gait"));
}

#[test]
fn a_gait_without_its_speed_stride_or_cycles_is_refused() {
    for (gait, field) in [("run", "speedMetresPerSecond"), ("walk", "strideMetres"), ("sneak", "cycles")] {
        let (scratch, mut files) = (Scratch::new("doll-gait"), files());
        let (_, locomotion) = files.motions.iter_mut().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
        *locomotion = changed(&scratch, locomotion, |motions| {
            motions["clips"][gait].as_object_mut().expect("the gait").remove(field);
        });
        let locomotion = locomotion.clone();
        assert_names(&refused(&files, &roles()), &locomotion, &format!("role gait's clip {gait}: no gait"));
    }
    // A clip that is not a loop is no gait either.
    let files = files();
    let (_, locomotion) = files.motions.iter().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    let roles = RoleMap { gaits: vec![clip("doll_locomotion/crouch")], ..roles() };
    assert_names(&refused(&files, &roles), locomotion, "role gait's clip crouch: no gait");
}
