//! The skelly-assets pin: which release the game's art comes from, and proof that the bytes we use
//! are the bytes the pin names.
//!
//! Content names the release and asset packs the game wants (`assets.json`) and the model each actor kind
//! is drawn as (`actors.json`). The pin (`assets/skelly-release.json`) names the commit and the
//! digests that release must have. Each is checked against the other, every kind's model against
//! the release's manifest, and the downloaded files against the pin, so a retagged release, a
//! corrupted download or a content edit that outruns the pin is an error, never a silent drift. A
//! retagged release is caught by `fetch --remote`, which CI runs.

mod cache;
mod digest;
mod pin;
mod unpack;

pub use cache::{Cache, CacheError, download, verify_tag};
pub use digest::sha256_hex;
pub use pin::{Pin, PinError, PinnedFile};
pub use unpack::unpack;
