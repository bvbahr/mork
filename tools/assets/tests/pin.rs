//! The committed pin and the compiled base content set must name the same release and asset packs: the
//! drift that otherwise surfaces only when someone next fetches.

use std::path::{Path, PathBuf};

use mork_assets::Pin;
use mork_core::content::{AssetsContent, Content};

fn repository_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(relative)
}

#[test]
fn the_pin_equals_what_content_names() {
    let pin = Pin::load(&repository_file("assets/skelly-release.json")).expect("the pin loads");
    let content = AssetsContent::load(&mork_test_support::content::compiled("base")).expect("the content loads");
    pin.agrees_with(&content).expect("pin and content agree");
}

/// The actor fixtures hold the composer to the mobs of the release the client draws.
#[test]
fn the_fixture_reference_is_the_pinned_release() {
    let pin = Pin::load(&repository_file("assets/skelly-release.json")).expect("the pin loads");
    let reference =
        std::fs::read_to_string(repository_file("tools/fixtures/reference.pin")).expect("the reference pin");
    let assets = reference
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .find(|fields| fields.first() == Some(&"skelly-assets"))
        .expect("the reference pin names skelly-assets");
    assert_eq!(assets[1..], [pin.tag.as_str(), pin.commit.as_str()], "the reference and the release pin differ");
}
