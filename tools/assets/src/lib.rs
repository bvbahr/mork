//! The skelly-assets pin: which release the game's art comes from, and proof that the bytes we use
//! are the bytes the pin names.
//!
//! Content (compiled `assets.json`) names the release, packs and models the game wants. The pin
//! (`assets/skelly-release.json`) names the commit and the digests that release must have. Each is
//! checked against the other, and the downloaded files against the pin, so a retagged release, a
//! corrupted download or a content edit that outruns the pin is an error, never a silent drift. A
//! retagged release is caught by `fetch --remote`, which CI runs.

mod cache;
mod content;
mod digest;
mod pin;
mod unpack;

pub use cache::{Cache, CacheError, download, verify_tag};
pub use content::{AssetContent, ContentError};
pub use digest::sha256_hex;
pub use pin::{Pin, PinError, PinnedFile};
pub use unpack::unpack;
