//! The actor conformance fixtures, which scripts/fixtures.sh generates from the pinned reference
//! into the build folder; `mise run test` makes them first.

// Each test file uses the part it needs.
#![allow(dead_code)]

use std::path::PathBuf;

use serde_json::Value;

/// Room for every fixture mob's rig, with clips to spare: a test is not where the content block is
/// measured, so it takes plenty.
pub const BLOCK_BYTES: usize = 64 << 20;

pub fn dir() -> PathBuf {
    let out = std::env::var("MORK_OUT").expect("MORK_OUT: run the tests through `mise run test`");
    let dir = PathBuf::from(out).join("fixtures");
    assert!(dir.join("manifest.json").exists(), "no fixtures in {}: run scripts/fixtures.sh", dir.display());
    dir
}

pub fn mobs() -> PathBuf {
    dir().join("mobs")
}

pub fn read(path: &str) -> Value {
    let text = std::fs::read_to_string(dir().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The shipped player's configured doll figure, its roles and tuning; no production fallback is used by fixtures.
pub fn doll_figure() -> mork_core::content::FigureContent {
    use mork_core::content::{ActorsContent, Content, FiguresContent};
    let folder = mork_test_support::content::compiled("base");
    let actors = ActorsContent::load(&folder).expect("shipped actors");
    let mut figures = FiguresContent::load(&folder).expect("shipped figures");
    figures.kinds.remove(&actors.player).expect("player figure")
}

/// A mob's body or clips file.
pub fn mob_text(name: &str, file: &str) -> String {
    std::fs::read_to_string(mobs().join(format!("{name}.{file}.json"))).unwrap_or_else(|e| panic!("{name}.{file}: {e}"))
}
