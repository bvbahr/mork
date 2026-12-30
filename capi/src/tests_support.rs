//! What this crate's own tests share.

use std::sync::OnceLock;

use mork_core::content::SharedContent;

/// The base set's shared content, loaded once a process: a load checks every building of the set, and a test may ask
/// for it for every walk it draws.
pub fn base_shared() -> &'static SharedContent {
    static SHARED: OnceLock<SharedContent> = OnceLock::new();
    SHARED.get_or_init(|| {
        SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base shared content loads")
    })
}
