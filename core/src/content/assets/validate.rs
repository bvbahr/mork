use super::AssetsContent;
use crate::announcement::{MORK_ASSET_PACK_NAME_BYTES, MORK_MAX_ASSET_PACKS};
use crate::content::{Content, PeerShared, between};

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
pub(super) fn validate_asset_pack_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() >= MORK_ASSET_PACK_NAME_BYTES || !name.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err(format!("asset pack '{name}' is not 1..{MORK_ASSET_PACK_NAME_BYTES} printable ASCII characters"));
    }
    Ok(())
}
