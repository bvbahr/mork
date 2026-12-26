use super::*;
use crate::announcement::MorkAnnouncement;
use crate::content::tests_support::{base_shared, test_shared};
use crate::identity::MorkContentIdentity;

/// The test set's shared files, in the payload's order.
fn texts() -> Vec<String> {
    let folder = mork_test_support::content::compiled("test");
    FILES.iter().map(|file| std::fs::read_to_string(folder.join(file)).expect("a shared file reads")).collect()
}

/// `texts` as a payload: each after its length.
fn payload_of(texts: &[String]) -> Vec<u8> {
    let length = |text: &String| u32::try_from(text.len()).expect("a short text").to_le_bytes();
    texts.iter().flat_map(|text| length(text).into_iter().chain(text.bytes())).collect()
}

/// The test set's shared content with the file `file` changed by `change`, loaded, or why not.
fn changed(file: &str, change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut texts = texts();
    let at = FILES.iter().position(|known| *known == file).expect("a shared file");
    let mut value: serde_json::Value = serde_json::from_str(&texts[at]).expect("JSON");
    change(&mut value);
    texts[at] = value.to_string();
    SharedContent::from_payload(&payload_of(&texts)).expect_err("a rule is broken").to_string()
}

#[test]
fn a_payload_loads_again_as_the_content_it_was_loaded_from() {
    for shared in [test_shared(), &base_shared()] {
        let again = SharedContent::from_payload(shared.payload()).expect("its own payload loads");
        assert_eq!(&again, shared);
    }
    assert_eq!(test_shared().payload(), payload_of(&texts()), "each file's text after its length, in order");
}

/// The asset packs are a set keyed by name (D-KXNRJ3JUHPPXMNEZ): two `assets.json` texts that list them in
/// other orders are one content, with one identity and one announcement, the names in sorted order.
#[test]
fn asset_packs_written_in_another_order_are_the_same_content() {
    let assets = test_shared().assets();
    let packs: Vec<(&String, &String)> = assets.asset_packs.iter().collect();
    assert!(packs.len() > 1, "the test set wants more than one asset pack");
    let written = |packs: &[(&String, &String)]| {
        let packs: Vec<String> = packs.iter().map(|(name, digest)| format!("{name:?}: {digest:?}")).collect();
        let (release, manifest) = (&assets.release, &assets.manifest);
        format!(r#"{{"release": {release:?}, "manifest": {manifest:?}, "asset_packs": {{{}}}}}"#, packs.join(", "))
    };
    let reversed: Vec<_> = packs.iter().rev().copied().collect();
    let (sorted, unsorted) = (written(&packs), written(&reversed));
    assert_ne!(sorted, unsorted);
    let loaded = |text: String| {
        let mut texts = texts();
        texts[FILES.iter().position(|file| *file == AssetsContent::FILE).expect("a shared file")] = text;
        SharedContent::from_payload(&payload_of(&texts)).expect("loads")
    };
    let (sorted, unsorted) = (loaded(sorted), loaded(unsorted));
    assert_eq!(MorkContentIdentity::of(&sorted), MorkContentIdentity::of(&unsorted));
    let names: Vec<&String> = sorted.assets().asset_packs.keys().collect();
    assert!(names.is_sorted() && names.len() == packs.len(), "{names:?}");
    let (sorted, unsorted) = (MorkAnnouncement::of_this_build(&sorted), MorkAnnouncement::of_this_build(&unsorted));
    assert_eq!(sorted, unsorted);
}

#[test]
fn the_base_set_is_under_a_quarter_of_what_a_payload_holds() {
    let bytes = base_shared().payload().len();
    assert!(bytes < MAX_SHARED_CONTENT_BYTES / 4, "{bytes} bytes");
}

#[test]
fn a_payload_cut_short_running_on_or_past_the_bound_is_refused() {
    let payload = test_shared().payload();
    let short = SharedContent::from_payload(&payload[..payload.len() - 1]).expect_err("cut short").to_string();
    assert!(short.starts_with("buildings.json: the payload ends "), "{short}");
    let mut longer = payload.to_vec();
    longer.push(b' ');
    let longer = SharedContent::from_payload(&longer).expect_err("running on").to_string();
    assert_eq!(longer, "1 bytes follow the shared files");
    let past = SharedContent::from_payload(&vec![0; MAX_SHARED_CONTENT_BYTES + 1]).expect_err("past").to_string();
    assert!(past.contains("is past the"), "{past}");
    let lengthless = SharedContent::from_payload(&[]).expect_err("empty").to_string();
    assert_eq!(lengthless, "blocks.json: the payload ends before its length");
}

#[test]
fn every_rule_between_shared_files_is_held_once_by_the_one_load() {
    let role = changed(WorldgenContent::FILE, |worldgen| worldgen["roles"]["surface"] = "mork.test:nothing".into());
    assert_eq!(role, "worldgen.json: worldgen role surface names mork.test:nothing, which is no block");
    let model = changed(ActorsContent::FILE, |actors| {
        actors["kinds"]["mork.test:player"]["model"] = "skelly.other/shambler".into();
    });
    assert_eq!(
        model,
        "actors.json: actor kind mork.test:player: model skelly.other/shambler is in asset pack skelly.other, which \
         the assets do not list"
    );
    let base_dolls = std::fs::read_to_string(crate::content::tests_support::base().join(DollsContent::FILE))
        .expect("the base dolls read");
    let base_dolls: serde_json::Value = serde_json::from_str(&base_dolls).expect("JSON");
    let entry = base_dolls["kinds"].as_object().and_then(|kinds| kinds.values().next()).expect("a base doll").clone();
    let doll = changed(DollsContent::FILE, |dolls| dolls["kinds"]["missing:kind"] = entry);
    assert_eq!(doll, "dolls.json: unknown actor kind missing:kind");
    let building = changed(BuildingsContent::FILE, |buildings| {
        buildings["plans"]["mork.test:hut"]["looks"]["timber"]["blocks"]["outer"] = "mork.test:nothing".into();
    });
    assert!(
        building.starts_with("buildings.json: [C02] mork.test:hut (look:timber) @ looks.timber.blocks.outer: ")
            && building.contains("mork.test:nothing"),
        "{building}"
    );
}

/// A shared file's own refusal is named by its file, then the key and the value (`time.json`'s, for one).
#[test]
fn a_shared_files_refusal_names_the_file_the_key_and_the_value() {
    let phase = changed(TimeContent::FILE, |time| time["day"]["phases"]["mork.test:night"]["sky_level"] = 16.into());
    assert_eq!(phase, "time.json: day phase mork.test:night: sky_level 16 is outside 0..=15");
}
