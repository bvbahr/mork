use serde::Deserialize;

use super::{Content, PeerShared};
use crate::announcement::{MORK_MAX_PACKS, MORK_PACK_NAME_BYTES};
use crate::identity::{Identified, IdentityHasher};

/// `assets.json`: the release the art comes from and the packs and models the game wants of it.
/// The server announces its packs, and the content identities cover all of it. `PeerShared`: a
/// world is made of what the packs hold.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetsContent {
    pub release: String,
    pub packs: Vec<String>,
    pub models: Vec<String>,
}

impl Content for AssetsContent {
    const FILE: &'static str = "assets.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        if self.release.is_empty() {
            return Err("release is empty".to_owned());
        }
        if self.packs.len() > MORK_MAX_PACKS {
            return Err(format!(
                "{} packs are more than the {MORK_MAX_PACKS} an announcement carries",
                self.packs.len()
            ));
        }
        for pack in &self.packs {
            if pack.is_empty()
                || pack.len() >= MORK_PACK_NAME_BYTES
                || !pack.bytes().all(|byte| byte.is_ascii_graphic())
            {
                return Err(format!("pack '{pack}' is not 1..{MORK_PACK_NAME_BYTES} printable ASCII characters"));
            }
        }
        Ok(())
    }
}

impl Identified for AssetsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { packs, release: _, models: _ } = self;
        // The names stand in for what the packs hold until slice 5b hashes the contents: a world
        // made with other packs is another world, and a name is all that can say so before then.
        into.texts(packs.iter().map(String::as_str));
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { release, models, packs: _ } = self;
        into.text(release);
        into.texts(models.iter().map(String::as_str));
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::tests_support::shipped;
    use super::*;

    #[test]
    fn the_skewed_scenario_content_is_the_shipped_content_but_for_a_pack() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/test-content-skewed");
        let (skewed, shipped) =
            (AssetsContent::load(&folder).expect("loads"), AssetsContent::load(&shipped()).expect("loads"));
        assert_eq!((&skewed.release, &skewed.models), (&shipped.release, &shipped.models));
        assert!(skewed.packs.len() > shipped.packs.len() && skewed.packs.starts_with(&shipped.packs));
    }
}
