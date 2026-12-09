use super::validate::validate_asset_pack_name;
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
