use std::collections::BTreeMap;

use super::validate::validate_asset_pack_name;
use super::*;
use crate::announcement::{MORK_ASSET_PACK_NAME_BYTES, MORK_MAX_ASSET_PACKS};
use crate::content::Content;

const DIGEST: &str = "4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b";

/// Assets of release `v1` wanting `asset_packs`, each at `DIGEST`, as is the manifest.
fn wanting(asset_packs: &[&str]) -> AssetsContent {
    let asset_packs: BTreeMap<String, String> =
        asset_packs.iter().map(|&name| (name.to_owned(), DIGEST.to_owned())).collect();
    AssetsContent { release: "v1".to_owned(), manifest: DIGEST.to_owned(), asset_packs }
}

#[test]
fn an_asset_pack_is_named_in_printable_ascii_that_fits_its_field() {
    assert!(validate_asset_pack_name("skelly.bestiary").is_ok());
    assert!(validate_asset_pack_name(&"a".repeat(MORK_ASSET_PACK_NAME_BYTES - 1)).is_ok());
    let named = |asset_packs: &[&str]| wanting(asset_packs).validate();
    let spaced = format!(r#"asset pack "two words" is not 1..{MORK_ASSET_PACK_NAME_BYTES} printable ASCII characters"#);
    assert_eq!(named(&["skelly.body", "two words"]), Err(spaced));
    assert!(named(&[""]).is_err_and(|why| why.starts_with(r#"asset pack """#)));
    let long = "a".repeat(MORK_ASSET_PACK_NAME_BYTES);
    assert!(named(&[&long]).is_err_and(|why| why.contains(&long)));
    let many: Vec<String> = (0..=MORK_MAX_ASSET_PACKS).map(|n| format!("p{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let past = MORK_MAX_ASSET_PACKS + 1;
    assert_eq!(named(&many), Err(format!("asset_packs {past} is outside 0..={MORK_MAX_ASSET_PACKS}")));
}

/// Each digest is held to `validate_sha256`, the one rule the asset pin holds its own to, and named by what it
/// is the digest of.
#[test]
fn the_manifest_and_every_asset_pack_are_held_to_a_sha256() {
    assert_eq!(wanting(&["skelly.body"]).validate(), Ok(()));
    let short = AssetsContent { manifest: "abc".to_owned(), ..wanting(&["skelly.body"]) };
    assert_eq!(short.validate(), Err(r#"manifest "abc" is not 64 lowercase hex digits"#.to_owned()));
    let mut upper = wanting(&["skelly.body"]);
    upper.asset_packs.insert("skelly.body".to_owned(), DIGEST.to_uppercase());
    let why = format!("asset pack skelly.body {:?} is not 64 lowercase hex digits", DIGEST.to_uppercase());
    assert_eq!(upper.validate(), Err(why));
}

/// A release is the tag the pin names and the asset tool places in a download URL, so it stays one
/// plain path component.
#[test]
fn a_release_is_a_plain_tag() {
    assert_eq!(validate_release("v0.16.0"), Ok(()));
    let form = "is not a plain tag: A-Z, a-z, 0-9, '_', '-' and '.', the first not '.'";
    for (release, quoted) in [("", r#""""#), (".v1", r#"".v1""#), ("v1/x", r#""v1/x""#), ("v 1", r#""v 1""#)] {
        assert_eq!(validate_release(release), Err(format!("release {quoted} {form}")), "{release:?}");
    }
    let unnamed = AssetsContent { release: String::new(), ..wanting(&["skelly.body"]) };
    assert_eq!(unnamed.validate(), Err(format!(r#"release "" {form}"#)));
}
