use serde::Deserialize;

use super::{Content, PeerShared, between};
use crate::announcement::{MORK_ASSET_PACK_NAME_BYTES, MORK_MAX_ASSET_PACKS};
use crate::identity::{Identified, IdentityHasher};

/// `assets.json`: the release the art comes from and the asset packs the game wants of it; which of their
/// models a kind is drawn as is the kind's (`KindContent::model`).
/// The server announces its asset packs, and the content identities cover all of it. `PeerShared`: a
/// world is made of what the asset packs hold.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetsContent {
    pub release: String,
    pub asset_packs: Vec<String>,
}

impl Content for AssetsContent {
    const FILE: &'static str = "assets.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        if self.release.is_empty() {
            return Err("release is empty".to_owned());
        }
        // No more than an announcement carries.
        between("asset_packs", self.asset_packs.len(), 0, MORK_MAX_ASSET_PACKS)?;
        self.asset_packs.iter().map(String::as_str).try_for_each(validate_asset_pack_name)
    }
}

/// Fails with the reason when `name` is not an asset pack's name an announcement carries: printable
/// ASCII that fits its field with the NUL.
fn validate_asset_pack_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() >= MORK_ASSET_PACK_NAME_BYTES || !name.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err(format!("asset pack '{name}' is not 1..{MORK_ASSET_PACK_NAME_BYTES} printable ASCII characters"));
    }
    Ok(())
}

impl Identified for AssetsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { asset_packs, release: _ } = self;
        // The names stand in for what the asset packs hold until slice 5c hashes the contents: a world
        // made with other asset packs is another world, and a name is all that can say so before then.
        into.texts(asset_packs.iter().map(String::as_str));
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { release, asset_packs: _ } = self;
        into.text(release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_asset_pack_is_named_in_printable_ascii_that_fits_its_field() {
        assert!(validate_asset_pack_name("skelly.bestiary").is_ok());
        assert!(validate_asset_pack_name(&"a".repeat(MORK_ASSET_PACK_NAME_BYTES - 1)).is_ok());
        let named = |asset_packs: &[&str]| {
            let asset_packs = asset_packs.iter().map(|&name| name.to_owned()).collect();
            AssetsContent { release: "v1".to_owned(), asset_packs }.validate()
        };
        let spaced =
            format!("asset pack 'two words' is not 1..{MORK_ASSET_PACK_NAME_BYTES} printable ASCII characters");
        assert_eq!(named(&["skelly.body", "two words"]), Err(spaced));
        assert!(named(&[""]).is_err_and(|why| why.starts_with("asset pack ''")));
        let long = "a".repeat(MORK_ASSET_PACK_NAME_BYTES);
        assert!(named(&[&long]).is_err_and(|why| why.contains(&long)));
        let many = vec!["p"; MORK_MAX_ASSET_PACKS + 1];
        let past = MORK_MAX_ASSET_PACKS + 1;
        assert_eq!(named(&many), Err(format!("asset_packs {past} is outside 0..={MORK_MAX_ASSET_PACKS}")));
    }
}
