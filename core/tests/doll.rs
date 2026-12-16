//! The player doll loads from the pinned release: its rig, its eye and the clips a role map names, and every
//! fault in those files is an error at load naming the file. Its kind assembles its mesh on the rig and checks its
//! eye against the kind's. Reader tests own their role map; kind tests read the base dolls content.

mod fixtures;

use std::path::Path;

use mork_test_support::wall::Stopwatch;

use mork_core::actors::arena::{Arena, OwnedBlock};
use mork_core::actors::doll::{
    Airborne, ClipName, Doll, EYE_SLACK_METRES, PitchShare, RIG_REVISION, RoleMap, RoleMapFields,
};
use mork_core::actors::manifest::{DollFiles, Drawn, KindFiles, Manifest};
use mork_core::actors::pose::BoneXform;
use mork_core::actors::rig::Extent;
use mork_core::actors::rigs::{Figure, MAX_BONES, Rigs};
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::content::{DollContent, KindModel, PitchSharesContent, SharedContent};
use mork_core::protocol::LONGEST_BUILD_CLIP_SECONDS;
use mork_test_support::Scratch;
use serde_json::{Value, json};

fn files() -> DollFiles {
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    let model = KindModel::try_from("skelly.body/player".to_owned()).expect("<asset pack>/<name>");
    let Ok(Drawn::Doll(doll)) = manifest.resolve(&model) else {
        panic!("the player is a doll of skelly.body");
    };
    manifest.doll_files(&assets, doll).expect("its files")
}

fn clip(name: &str) -> ClipName {
    ClipName::try_from(name).expect("motions/clip")
}

fn fields() -> RoleMapFields {
    RoleMapFields {
        idle: clip("doll_locomotion/idle"),
        gaits: ["crouch_walk", "sneak", "walk", "run"].map(|gait| clip(&format!("doll_locomotion/{gait}"))).to_vec(),
        rising: Airborne::Hold,
        falling: Airborne::Hold,
        landing: Airborne::Hold,
        breaking: clip("doll_melee/unarmed_strike_jab"),
        placing: clip("doll_melee/unarmed_strike_hook"),
    }
}

/// The role map of `fields`, which validates.
fn role_map(fields: RoleMapFields) -> RoleMap {
    RoleMap::try_from(fields).expect("the role map validates")
}

fn roles() -> RoleMap {
    role_map(fields())
}

/// The base set's player doll entry with `roles`.
fn doll_content_with(roles: &RoleMap) -> DollContent {
    DollContent { clips: roles.clone(), ..fixtures::player_doll() }
}

fn load<T>(files: &DollFiles, roles: &RoleMap, check: impl for<'a> FnOnce(Doll<'a>) -> T) -> Result<T, String> {
    load_with(files, &doll_content_with(roles), check)
}

fn load_with<T>(
    files: &DollFiles,
    doll_content: &DollContent,
    check: impl for<'a> FnOnce(Doll<'a>) -> T,
) -> Result<T, String> {
    let bytes = Doll::footprint(files, doll_content).map_err(|error| error.to_string())?;
    let mut block = OwnedBlock::new(bytes);
    let arena: Arena<'_> = block.arena();
    Doll::load(&arena, files, doll_content).map(check).map_err(|error| error.to_string())
}

#[test]
fn the_player_doll_loads_its_rig_eye_and_named_clips() {
    let (files, roles) = (files(), roles());
    let started = Stopwatch::start();
    let bytes = Doll::footprint(&files, &doll_content_with(&roles)).expect("the player doll loads");
    println!("the player doll measured in {}: {bytes} bytes", started.wall());
    load(&files, &roles, |doll| {
        assert_eq!(doll.name, "player");
        assert_eq!(doll.rig.body.bones.len(), 50);
        assert_eq!(doll.rig.body.names[0], "pelvis");
        assert_eq!(doll.rig.body.names[doll.eye.bone], "head");
        assert!(doll.rig.binds.iter().all(|bind| doll.parts[bind.model].starts_with("player_")));
        assert_eq!(doll.clips.gaits.len(), 4);
        let walk = doll.clips.gaits[2];
        // As the file writes them.
        assert_eq!((walk.clip.looping, walk.speed_metres_per_second.to_bits()), (true, 1.5f64.to_bits()));
        assert_eq!(walk.stride_metres.to_bits(), 1.1345f64.to_bits());
        assert!(doll.clips.rising.is_none() && doll.clips.falling.is_none() && doll.clips.landing.is_none());
        assert!(doll.clips.breaking.span > 0.0 && !doll.clips.breaking.looping);
        // The eye: the bust's eye anchors' midpoint at rest, and where the idle's base frame stands it.
        let [x, y, z] = doll.eye.at;
        assert!(x.abs() < 1e-12 && (y - 0.87).abs() < 1e-12 && (z - 0.102).abs() < 1e-12, "{:?}", doll.eye.at);
        let mut bones = vec![BoneXform::IDENTITY; doll.rig.body.bones.len()];
        let eye = doll.eye_in(doll.clips.idle.base.pose(), &mut bones);
        println!("the standing eye: {eye:?}");
        // Within 1 mm of the reference's figure, [0, 1.7079, 0.102]; the head stands upright in the base.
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
    let refusal = format!("{}: bones {} is outside 1..={MAX_BONES}", files.rig.display(), MAX_BONES + 1);
    assert_eq!(refused(&files, &roles()), refusal);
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
    let roles = role_map(RoleMapFields { gaits: vec![clip("doll_locomotion/hop")], ..fields() });
    assert_names(&refused(&files, &roles), locomotion, "role gait's clip hop: no such clip");
    let roles = role_map(RoleMapFields { placing: clip("doll_dance/twirl"), ..fields() });
    let error = refused(&files, &roles);
    assert!(error.contains("role placing's clip doll_dance/twirl names motions doll_dance"), "{error}");
}

#[test]
fn a_role_naming_a_clip_of_another_kind_is_refused() {
    let files = files();
    let (_, locomotion) = files.motions.iter().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    let roles = role_map(RoleMapFields { idle: clip("doll_locomotion/stand"), ..fields() });
    assert_names(&refused(&files, &roles), locomotion, "role idle's clip stand: a pose clip, not a stance");
    let roles = role_map(RoleMapFields { breaking: clip("doll_locomotion/idle"), ..fields() });
    assert_names(&refused(&files, &roles), locomotion, "role breaking's clip idle: not a pose clip");
}

#[test]
fn a_role_with_no_clip_is_refused() {
    assert!(ClipName::try_from("walk").is_err());
    assert!(ClipName::try_from("").is_err());
    assert!(Airborne::try_from("").is_err());
    assert_eq!(Airborne::try_from("hold"), Ok(Airborne::Hold));
    // A role map validates as it is made, before any doll reads it.
    let refused = RoleMap::try_from(RoleMapFields { gaits: Vec::new(), ..fields() }).expect_err("no gait");
    assert!(refused.starts_with("gaits 0 is outside 1.."), "{refused}");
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
    let roles = role_map(RoleMapFields { gaits: vec![clip("doll_locomotion/crouch")], ..fields() });
    assert_names(&refused(&files, &roles), locomotion, "role gait's clip crouch: no gait");
}

#[test]
fn a_gait_of_more_than_one_cycle_is_refused() {
    let (scratch, mut files) = (Scratch::new("doll-gait-cycles"), files());
    let (_, locomotion) = files.motions.iter_mut().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    *locomotion = changed(&scratch, locomotion, |motions| motions["clips"]["walk"]["cycles"] = json!(2));
    let locomotion = locomotion.clone();
    assert_names(
        &refused(&files, &roles()),
        &locomotion,
        "role gait's clip walk: cycles 2, where a doll's gait is one cycle",
    );
}

#[test]
fn an_airborne_role_plays_a_clip_once_and_a_looping_one_is_refused() {
    let files = files();
    let (_, locomotion) = files.motions.iter().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    let looping = role_map(RoleMapFields { rising: Airborne::Clip(clip("doll_locomotion/walk")), ..fields() });
    assert_names(&refused(&files, &looping), locomotion, "role rising's clip walk: a looping clip");
    let once = role_map(RoleMapFields { landing: Airborne::Clip(clip("doll_melee/unarmed_strike_jab")), ..fields() });
    let span = load(&files, &once, |doll| doll.clips.landing.map(|clip| (clip.looping, clip.span))).expect("loads");
    assert!(span.is_some_and(|(looping, span)| !looping && span > 0.0), "{span:?}");
}

#[test]
fn the_lower_body_counter_bone_is_the_roots_child_and_twists_as_far_as_the_turn() {
    let files = files();
    let base = fixtures::player_doll();
    let lower_body = load_with(&files, &base, |doll| doll.lower_body).expect("the base doll loads");
    assert_eq!(lower_body.yaw_limit, f64::from(base.lower_body.yaw_limit_degrees).to_radians());
    let with = |counter_bone: &str, yaw_limit_degrees| {
        let mut doll_content = base.clone();
        doll_content.lower_body.counter_bone = counter_bone.to_owned();
        doll_content.lower_body.yaw_limit_degrees = yaw_limit_degrees;
        load_with(&files, &doll_content, |_| ()).expect_err("refused")
    };
    assert_names(&with("tail", 60), &files.rig, "lower_body.counter_bone tail: no bone of the rig");
    assert_names(&with("head", 60), &files.rig, "lower_body.counter_bone head: not a child of the rig's root");
    assert_names(&with("pelvis", 60), &files.rig, "not a child of the rig's root");
    assert_names(&with("spine", 85), &files.rig, "short of lower_body.yaw_limit_degrees 85");
}

#[test]
fn first_person_hides_the_eye_s_bone_and_all_below_what_it_hides() {
    let files = files();
    let base = fixtures::player_doll();
    let hidden = load_with(&files, &base, |doll| {
        let names = &doll.rig.body.names;
        let hidden = doll.first_person.hidden;
        (0..hidden.len()).filter(|bone| hidden[*bone]).map(|bone| names[bone].to_owned()).collect::<Vec<_>>()
    })
    .expect("the base doll loads");
    assert_eq!(hidden, ["neck", "head"], "the base player hides its neck and head");
    let with = |hides: &[&str]| {
        let mut doll_content = base.clone();
        doll_content.first_person.hides = hides.iter().map(|name| (*name).to_owned()).collect();
        load_with(&files, &doll_content, |_| ()).expect_err("refused")
    };
    assert_names(&with(&["neck", "head", "tail"]), &files.rig, "first_person.hides: tail is no bone of the rig");
    assert_names(
        &with(&["upperArm.L", "forearm.L"]),
        &files.rig,
        "first_person.hides: the eye's bone head is not among them",
    );
    assert_names(&with(&["neck", "head", "upperArm.L"]), &files.rig, "is not among them, below upperArm.L, which is");
}

#[test]
fn the_pitch_bones_are_joints_their_limits_hold_and_take_their_shares() {
    fn named(doll: &Doll<'_>, shares: &[PitchShare]) -> Vec<(String, f64)> {
        shares.iter().map(|share| (doll.rig.body.names[share.bone].to_owned(), share.share)).collect()
    }
    let files = files();
    let base = fixtures::player_doll();
    let (up, down) = load_with(&files, &base, |doll| (named(&doll, doll.pitch.up), named(&doll, doll.pitch.down)))
        .expect("the base doll loads");
    let expected = |content: &PitchSharesContent| {
        content
            .share_percent
            .iter()
            .map(|(bone, &percent)| (bone.clone(), f64::from(percent) / 100.0))
            .collect::<Vec<_>>()
    };
    assert_eq!((up, down), (expected(&base.pitch.up), expected(&base.pitch.down)));
    let with = |direction: &str, bone: &str| {
        let mut doll_content = base.clone();
        let shares = if direction == "up" { &mut doll_content.pitch.up } else { &mut doll_content.pitch.down };
        shares.share_percent = [(bone.to_owned(), 100)].into();
        load_with(&files, &doll_content, |doll| {
            let shares = if direction == "up" { doll.pitch.up } else { doll.pitch.down };
            let joint = doll.rig.body.bones[shares[0].bone].joint.expect("a pitch bone is a framed joint");
            (named(&doll, shares), joint.pronates)
        })
    };
    for direction in ["up", "down"] {
        assert_names(
            &with(direction, "tail").expect_err("refused"),
            &files.rig,
            &format!("pitch.{direction}.share_percent.tail: no bone of the rig"),
        );
        // A bone that twists last bends in its own order (core/tests/doll_gaits.rs), so it is a pitch bone as any
        // other joint is.
        assert_eq!(
            with(direction, "forearm.L").expect("a pronating bone is taken"),
            (vec![("forearm.L".to_owned(), 1.0)], true)
        );
    }
}

#[test]
fn the_action_layer_is_below_the_root_aims_within_itself_and_fades_within_its_clips() {
    let files = files();
    let base = fixtures::player_doll();
    let (bone, posed, aims) = load_with(&files, &base, |doll| {
        let names = doll.rig.body.names;
        let posed: Vec<&str> = (0..names.len()).filter(|&at| doll.action.posed[at]).map(|at| names[at]).collect();
        let aims = (names[doll.action.aim_breaking].to_owned(), names[doll.action.aim_placing].to_owned());
        (names[doll.action.bone].to_owned(), posed.join(" "), aims)
    })
    .expect("the base doll loads");
    assert_eq!((bone.as_str(), aims), ("spine", ("upperArm.L".to_owned(), "upperArm.L".to_owned())));
    for name in ["spine", "neck", "head", "upperArm.L", "hand.R"] {
        assert!(posed.split(' ').any(|bone| bone == name), "{name} is posed: {posed}");
    }
    for name in ["pelvis", "thigh.L", "foot.R"] {
        assert!(!posed.split(' ').any(|bone| bone == name), "{name} walks on: {posed}");
    }
    let with = |change: &dyn Fn(&mut DollContent)| {
        let mut doll_content = base.clone();
        change(&mut doll_content);
        load_with(&files, &doll_content, |_| ()).expect_err("refused")
    };
    assert_names(
        &with(&|doll| doll.action.bone = "tail".into()),
        &files.rig,
        "action.bone: tail is no bone of the rig",
    );
    assert_names(
        &with(&|doll| doll.action.bone = "pelvis".into()),
        &files.rig,
        "action.bone: pelvis is the rig's root",
    );
    assert_names(
        &with(&|doll| doll.action.aim.placing = "thigh.L".into()),
        &files.rig,
        "action.aim.placing: thigh.L is not posed by the layer's bone",
    );
    assert_names(
        &with(&|doll| doll.action.aim.breaking = "tail".into()),
        &files.rig,
        "action.aim.breaking: tail is no bone",
    );
    assert_names(
        &with(&|doll| doll.action.fade_ms = 300),
        &files.rig,
        "action.fade_ms: 300 ms in and out is longer than role breaking's clip",
    );
    let (_, locomotion) = files.motions.iter().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    let looping = role_map(RoleMapFields { placing: clip("doll_locomotion/walk"), ..fields() });
    assert_names(
        &refused(&files, &looping),
        locomotion,
        "role placing's clip walk: a looping clip, where a build plays once",
    );
    // The base doll's clips play whole at every tick rate a server runs, and so does one as long as the age is told
    // for; one a millisecond longer is refused.
    let spans = load_with(&files, &base, |doll| [doll.clips.breaking.span, doll.clips.placing.span]).expect("loads");
    assert!(spans.iter().all(|&span| span <= LONGEST_BUILD_CLIP_SECONDS), "{spans:?}");
    let lasting = |seconds: f64| {
        let (scratch, mut files) = (Scratch::new("doll-action-span"), files.clone());
        let (_, melee) = files.motions.iter_mut().find(|(id, _)| id == "doll_melee").expect("melee");
        *melee = changed(&scratch, melee, |motions| {
            let jab = motions["clips"]["unarmed_strike_jab"].as_object_mut().expect("the jab");
            jab.remove("durationRealSeconds");
            jab.insert("durationSimSeconds".into(), json!(seconds));
        });
        let melee = melee.clone();
        (load_with(&files, &base, |doll| doll.clips.breaking.span), melee, scratch)
    };
    let (longest, _, _scratch) = lasting(LONGEST_BUILD_CLIP_SECONDS);
    assert_eq!(longest.expect("as long as the age is told for"), LONGEST_BUILD_CLIP_SECONDS);
    let (longer, melee, _scratch) = lasting(LONGEST_BUILD_CLIP_SECONDS + 0.001);
    assert_names(
        &longer.expect_err("refused"),
        &melee,
        "role breaking's clip unarmed_strike_jab: a clip of 65.536 s, longer than the 65.535 s a build's age is told",
    );
}

#[test]
fn duplicate_reversed_and_equal_speed_gaits_are_refused() {
    let files = files();
    let duplicate = RoleMap::try_from(RoleMapFields { gaits: vec![clip("doll_locomotion/walk"); 2], ..fields() });
    assert_eq!(duplicate, Err("gaits names doll_locomotion/walk twice".to_owned()));
    let reversed =
        role_map(RoleMapFields { gaits: vec![clip("doll_locomotion/run"), clip("doll_locomotion/walk")], ..fields() });
    assert!(refused(&files, &reversed).contains("strictly increasing"));
    let scratch = Scratch::new("doll-equal-gaits");
    let mut files = files;
    let (_, locomotion) = files.motions.iter_mut().find(|(id, _)| id == "doll_locomotion").expect("locomotion");
    *locomotion = changed(&scratch, locomotion, |motions| {
        motions["clips"]["run"]["speedMetresPerSecond"] = json!(1.5);
    });
    let selected =
        role_map(RoleMapFields { gaits: vec![clip("doll_locomotion/walk"), clip("doll_locomotion/run")], ..fields() });
    assert!(refused(&files, &selected).contains("strictly increasing"));
}

/// The player kind's files as content would give them, with `eye_height`.
fn kind_files(eye_height: f64) -> KindFiles {
    KindFiles::Doll { kind: "player".to_owned(), files: files(), doll_content: fixtures::player_doll(), eye_height }
}

fn load_kinds<T>(files: &[KindFiles], check: impl for<'a> FnOnce(Rigs<'a>) -> T) -> Result<T, String> {
    let bytes = Rigs::footprint(files, &[]).map_err(|error| error.to_string())?;
    let mut block = OwnedBlock::new(bytes);
    let arena: Arena<'_> = block.arena();
    let rigs = Rigs::load(&arena, files, &[]).map(check).map_err(|error| error.to_string());
    assert_eq!(arena.used(), bytes, "the kinds fill exactly what was measured");
    rigs
}

/// The standing eye of the base doll: the reference's figure, within 1 mm.
const STANDING_EYE: f64 = 1.7079;

/// Every vertex the assembler seats lies in the box the rig ships for its bone's part, and every triangle still
/// faces the way its vertices' normals do, a mirrored copy's too.
#[test]
fn every_assembled_vertex_lies_in_its_bones_shipped_bind_box() {
    let started = Stopwatch::start();
    load_kinds(&[kind_files(STANDING_EYE)], |rigs| {
        println!("the player kind loaded in {}", started.wall());
        let kind = rigs.kinds[0];
        let Figure::Doll(doll) = kind.figure else { panic!("the player is a doll") };
        let mesh = kind.mesh;
        println!("the doll's mesh: {} vertices, {} triangles", mesh.vertices.len(), mesh.indices.len() / 3);
        assert_eq!(mesh.bones, doll.rig.body.names);
        let mut seated = vec![0usize; doll.rig.binds.len()];
        let mut worst = 0f64;
        for vertex in mesh.vertices {
            let bone = vertex.bone as usize;
            seated[bone] += 1;
            let Extent { min, max, .. } = doll.rig.binds[bone].extent;
            for (axis, at) in vertex.position.into_iter().map(f64::from).enumerate() {
                worst = worst.max(min[axis] - at).max(at - max[axis]);
            }
            assert!(vertex.color.iter().all(|c| (0.0..=1.0).contains(c)), "{vertex:?}");
        }
        // The seat is f64 and the vertex f32: half a micrometre of rounding, and the boxes' own few micrometres.
        assert!(worst < 1e-5, "a vertex lies {worst} m outside its bone's box");
        assert!(seated.iter().all(|&n| n > 0), "a bone seats no part: {seated:?}");
        let mut against = 0;
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let [one, two, three] = triangle.map(|index| mesh.vertices[index as usize]);
            let edge = |from: [f32; 3], to: [f32; 3]| [0, 1, 2].map(|i| f64::from(to[i] - from[i]));
            let (u, v) = (edge(one.position, two.position), edge(one.position, three.position));
            let face = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let normal = [0, 1, 2].map(|i| f64::from(one.normal[i] + two.normal[i] + three.normal[i]));
            if face.iter().zip(normal).map(|(f, n)| f * n).sum::<f64>() < 0.0 {
                against += 1;
            }
        }
        assert_eq!(against, 0, "triangles facing against their normals");
    })
    .expect("the player kind loads");
}

#[test]
fn a_kind_whose_eye_is_two_centimetres_off_the_dolls_fails_at_load() {
    for off in [0.02, -0.02] {
        let error = load_kinds(&[kind_files(STANDING_EYE + off)], |_| ()).expect_err("the eye is off");
        assert!(error.starts_with("actor kind player: its eye_height"), "{error}");
        assert!(error.contains("doll player's standing eye at 1.7079 m"), "{error}");
        assert!(error.contains(&format!("the {EYE_SLACK_METRES} m")), "{error}");
    }
    load_kinds(&[kind_files(STANDING_EYE + EYE_SLACK_METRES * 0.9)], |_| ()).expect("within the slack");
}

/// The player kind of `files`, refused at load: its error.
fn kind_refused(files: DollFiles) -> String {
    let kind = KindFiles::Doll {
        kind: "player".to_owned(),
        files,
        doll_content: fixtures::player_doll(),
        eye_height: STANDING_EYE,
    };
    load_kinds(&[kind], |_| ()).expect_err("the kind is refused")
}

/// A copy of the GLB `file`, its JSON chunk and binary chunk changed by `change`, written into `scratch` under `name`.
fn glb_changed(
    scratch: &Scratch,
    file: &Path,
    name: &str,
    change: impl FnOnce(&mut Value, &mut [u8]),
) -> std::path::PathBuf {
    let bytes = std::fs::read(file).expect("the GLB");
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes")) as usize;
    let json_end = 20 + word(12);
    let mut json: Value = serde_json::from_slice(&bytes[20..json_end]).expect("its JSON chunk");
    let mut bin = bytes[json_end + 8..json_end + 8 + word(json_end)].to_vec();
    change(&mut json, &mut bin);
    // A chunk is padded to four bytes, the JSON's with spaces.
    let mut text = json.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let chunk = |kind: &[u8; 4], data: &[u8]| {
        let length = u32::try_from(data.len()).expect("a small chunk").to_le_bytes();
        [&length[..], kind, data].concat()
    };
    let body = [chunk(b"JSON", &text), chunk(b"BIN\0", &bin)].concat();
    let total = u32::try_from(12 + body.len()).expect("a small file").to_le_bytes();
    let to = scratch.path().join(name);
    std::fs::write(&to, [&bytes[..8], &total[..], &body].concat()).expect("the copy");
    to
}

/// The index of the `nth` node of `glb` that carries a mesh.
fn mesh_node(glb: &Value, nth: usize) -> usize {
    let nodes = glb["nodes"].as_array().expect("nodes");
    (0..nodes.len()).filter(|&at| nodes[at].get("mesh").is_some()).nth(nth).expect("a mesh node")
}

/// `value` as an index.
fn index(value: &Value) -> usize {
    usize::try_from(value.as_u64().unwrap_or_else(|| panic!("{value} is no index"))).expect("an index fits")
}

/// The arm's first primitive's normals' accessor.
fn normals(glb: &Value) -> usize {
    index(&glb["meshes"][0]["primitives"][0]["attributes"]["NORMAL"])
}

/// A fault of a GLB, written into its JSON and binary chunks.
type GlbFault = fn(&mut Value, &mut [u8]);
/// A fault of a rig, written into its JSON.
type RigFault = fn(&mut Value);

/// The arm's first mesh node, `fore`.
fn fore(glb: &mut Value) -> &mut Value {
    let at = mesh_node(glb, 0);
    &mut glb["nodes"][at]
}

/// Every fault of a part's GLB the thing reader refuses is an error at load naming the GLB and the fault.
#[test]
fn a_part_glb_at_fault_is_refused_naming_its_file_and_fault() {
    let scratch = Scratch::new("doll-thing");
    let arm = files().parts.iter().position(|part| part.name == "arm").expect("an arm");
    let faults: [(&str, GlbFault, &str); 11] = [
        (
            "no-name",
            |glb, _| drop(fore(glb)["extras"].as_object_mut().expect("extras").remove("part")),
            "the node of mesh 0 has no name in extras.part",
        ),
        (
            "twice",
            |glb, _| {
                let second = mesh_node(glb, 1);
                glb["nodes"][second]["extras"]["part"] = json!("fore");
            },
            "two mesh nodes are named fore",
        ),
        (
            "turned",
            |glb, _| fore(glb)["rotation"] = json!([0.0, 0.0, 0.6, 0.8]),
            "node fore rotates, scales or carries a matrix",
        ),
        (
            "scaled",
            |glb, _| fore(glb)["scale"] = json!([1.0, 2.0, 1.0]),
            "node fore rotates, scales or carries a matrix",
        ),
        (
            "matrix",
            |glb, _| fore(glb)["matrix"] = json!(vec![1.0; 16]),
            "node fore rotates, scales or carries a matrix",
        ),
        ("no-mesh", |glb, _| fore(glb)["mesh"] = json!(99), "node fore has no mesh 99"),
        (
            "lines",
            |glb, _| glb["meshes"][0]["primitives"][0]["mode"] = json!(1),
            "a primitive of node fore is not a triangle list",
        ),
        (
            "no-material",
            |glb, _| glb["meshes"][0]["primitives"][0]["material"] = json!(9),
            "node fore names no material 9",
        ),
        (
            "no-colour",
            |glb, _| {
                drop(
                    glb["materials"][0]["pbrMetallicRoughness"].as_object_mut().expect("pbr").remove("baseColorFactor"),
                );
            },
            "material 0 states no finite baseColorFactor",
        ),
        (
            "counts",
            |glb, _| {
                let normal = normals(glb);
                let count = glb["accessors"][normal]["count"].as_u64().expect("a count");
                glb["accessors"][normal]["count"] = json!(count - 1);
            },
            "node fore's vertex attributes differ in count",
        ),
        (
            "flat-normal",
            |glb, bin| {
                let accessor = &glb["accessors"][normals(glb)];
                let view = &glb["bufferViews"][index(&accessor["bufferView"])];
                let offset = |value: &Value| value.get("byteOffset").map_or(0, index);
                let at = offset(view) + offset(accessor);
                bin[at..at + 12].fill(0);
            },
            "node fore's normal 0 has no direction",
        ),
    ];
    for (name, fault, why) in faults {
        let mut files = files();
        let mesh = &files.parts[arm].mesh;
        files.parts[arm].mesh = glb_changed(&scratch, mesh, &format!("{name}.glb"), fault);
        let path = files.parts[arm].mesh.clone();
        assert_names(&kind_refused(files), &path, why);
    }
}

/// Every fault of a bind the assembler refuses is an error at load naming the rig and the fault. A scale that is not
/// finite cannot be written in a rig, as JSON has no such number, so a zero scale stands for both.
#[test]
fn a_bind_the_assembler_cannot_seat_is_refused_naming_the_rig_and_fault() {
    let leg = files().parts.iter().find(|part| part.name == "leg").expect("a leg").mesh.clone();
    let absent = format!("bone thigh.R binds node knee, which {} has none of", leg.display());
    let faults: [(&str, RigFault, &str); 3] = [
        ("absent", |rig| rig["bones"][1]["bind"]["part"] = json!("knee"), &absent),
        (
            "flat",
            |rig| rig["bones"][1]["bind"]["rest"]["scale"] = json!([1.0, 0.0, 1.0]),
            "bone thigh.R's rest scales node thigh by [1.0, 0.0, 1.0]",
        ),
        (
            "mirror",
            |rig| rig["bones"][1]["bind"]["mirror"] = json!(true),
            "bone thigh.R's bind says mirror true, where its rest scale [1.0, 1.0, 1.0] says false",
        ),
    ];
    for (name, fault, why) in faults {
        let (scratch, mut files) = (Scratch::new(&format!("doll-seat-{name}")), files());
        files.rig = changed(&scratch, &files.rig, fault);
        let path = files.rig.clone();
        assert_names(&kind_refused(files), &path, why);
    }
}

/// The base set's kinds load, the player as the doll at the eye it states.
#[test]
fn the_base_set_loads() {
    let (assets, content) =
        (mork_test_support::assets::unpacked(STAMP_FILE), mork_test_support::content::compiled("base"));
    let shared = SharedContent::load(&content).expect("the base shared content loads");
    let actors = shared.actors();
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    let files = manifest.kind_files(&assets, &shared).expect("every base kind is in the release");
    let started = Stopwatch::start();
    let bytes = Rigs::footprint(&files, &[]).expect("the base kinds load");
    println!("the base kinds measured in {}: {bytes} bytes", started.wall());
    let player = usize::from(actors.player_kind());
    load_kinds(&files, |rigs| {
        let Figure::Doll(doll) = rigs.kinds[player].figure else { panic!("the player is drawn as the doll") };
        let eye = f64::from(actors.kinds[&actors.player].habitus.eye_height);
        assert!((eye - doll.standing_eye_height()).abs() <= EYE_SLACK_METRES, "{eye}");
        assert_eq!(rigs.max_bones, doll.rig.body.bones.len(), "the doll is the largest rig");
    })
    .expect("the base kinds load");
}
