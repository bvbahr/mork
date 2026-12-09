use super::AssetsContent;
use crate::announcement::{MORK_ASSET_PACK_NAME_BYTES, MORK_MAX_ASSET_PACKS};
use crate::content::{Content, SharedFile, between, is_plain, validate_sha256};

impl Content for AssetsContent {
    const FILE: &'static str = "assets.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        validate_release(&self.release)?;
        validate_sha256("manifest", &self.manifest)?;
        // No more than an announcement carries.
        between("asset_packs", self.asset_packs.len(), 0, MORK_MAX_ASSET_PACKS)?;
        self.asset_packs.iter().try_for_each(|(name, digest)| {
            validate_asset_pack_name(name)?;
            validate_sha256(&format!("asset pack {name}"), digest)
        })
    }
}

/// Fails with the reason when `release` cannot name a skelly-assets release: its tag, which the pin
/// must name too and the asset tool places in a download URL as one path component, so it is as
/// plain as a file name (`is_plain`).
pub fn validate_release(release: &str) -> Result<(), String> {
    if is_plain(release) {
        Ok(())
    } else {
        Err(format!("release {release:?} is not a plain tag: A-Z, a-z, 0-9, '_', '-' and '.', the first not '.'"))
    }
}

/// Fails with the reason when `name` is not an asset pack's name an announcement carries: printable
/// ASCII that fits its field with the NUL.
pub(super) fn validate_asset_pack_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() >= MORK_ASSET_PACK_NAME_BYTES || !name.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err(format!("asset pack {name:?} is not 1..{MORK_ASSET_PACK_NAME_BYTES} printable ASCII characters"));
    }
    Ok(())
}
