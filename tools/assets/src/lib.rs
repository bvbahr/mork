//! The asset packs inventory: which remote skelly-assets release and locally baked figure packs the game uses,
//! and proof that the bytes unpacked for the client are the exact bytes the pins name.

mod cache;
mod digest;
mod pin;
mod unpack;

pub use cache::{Cache, CacheError, download, download_ual, download_url, ensure_ual, verify_tag};
pub use digest::sha256_hex;
pub use pin::{
    FiguresPin, Inventory, LocalFilePin, LocalPackPin, Pin, PinError, PinnedFile, UalPin, pack_digest, release_url,
};
pub use unpack::{
    build_merged_manifest, unpack, unpack_inventory, verify_kind_files, verify_local_pack, verify_local_packs,
};
