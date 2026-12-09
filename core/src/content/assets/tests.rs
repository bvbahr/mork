use super::validate::{validate_asset_pack_name, validate_release};
use super::*;
use crate::announcement::{MORK_ASSET_PACK_NAME_BYTES, MORK_MAX_ASSET_PACKS};
use crate::content::Content;

#[test]
fn an_asset_pack_is_named_in_printable_ascii_that_fits_its_field() {
    assert!(validate_asset_pack_name("skelly.bestiary").is_ok());
    assert!(validate_asset_pack_name(&"a".repeat(MORK_ASSET_PACK_NAME_BYTES - 1)).is_ok());
    let named = |asset_packs: &[&str]| {
        let asset_packs = asset_packs.iter().map(|&name| name.to_owned()).collect();
        AssetsContent { release: "v1".to_owned(), asset_packs }.validate()
    };
    let spaced = format!("asset pack 'two words' is not 1..{MORK_ASSET_PACK_NAME_BYTES} printable ASCII characters");
    assert_eq!(named(&["skelly.body", "two words"]), Err(spaced));
    assert!(named(&[""]).is_err_and(|why| why.starts_with("asset pack ''")));
    let long = "a".repeat(MORK_ASSET_PACK_NAME_BYTES);
    assert!(named(&[&long]).is_err_and(|why| why.contains(&long)));
    let many = vec!["p"; MORK_MAX_ASSET_PACKS + 1];
    let past = MORK_MAX_ASSET_PACKS + 1;
    assert_eq!(named(&many), Err(format!("asset_packs {past} is outside 0..={MORK_MAX_ASSET_PACKS}")));
}

/// A release is the tag the pin names and the asset tool places in a download URL, so it stays one
/// plain path component.
#[test]
fn a_release_is_a_plain_tag() {
    assert_eq!(validate_release("v0.16.0"), Ok(()));
    let form = "is not a tag of A-Z, a-z, 0-9, '_', '-' and '.' that does not start with '.'";
    for (release, quoted) in [("", r#""""#), (".v1", r#"".v1""#), ("v1/x", r#""v1/x""#), ("v 1", r#""v 1""#)] {
        assert_eq!(validate_release(release), Err(format!("release {quoted} {form}")), "{release:?}");
    }
    let unnamed = AssetsContent { release: String::new(), asset_packs: vec!["skelly.body".to_owned()] };
    assert_eq!(
        unnamed.validate(),
        Err(r#"release "" is not a tag of A-Z, a-z, 0-9, '_', '-' and '.' that does not start with '.'"#.to_owned())
    );
}
