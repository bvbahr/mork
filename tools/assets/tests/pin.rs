//! The committed pin and the committed content must name the same release: the drift that
//! otherwise surfaces only when someone next fetches.

use std::path::{Path, PathBuf};

use mork_assets::{AssetContent, Pin};

fn repository_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(relative)
}

#[test]
fn the_pin_equals_what_content_names() {
    let pin = Pin::load(&repository_file("assets/skelly-release.json")).expect("the pin loads");
    let content = AssetContent::load(&repository_file("content/assets.json")).expect("the content loads");
    pin.agrees_with(&content).expect("pin and content agree");
}
