//! Overlays state only what they change, and are refused when that would change nothing.

use std::path::Path;

use mork_content::{Files, compile_searching};
use mork_test_support::Scratch;

/// Compiles a set laying `changes` over `{a: {b: 1}, c: [1]}` with the repository's overlay, which
/// it imports from the content folder as its library path.
fn overlaid(changes: &str) -> Result<Files, String> {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let scratch = Scratch::new("overlay");
    let set = scratch.path().join("set.jsonnet");
    let source = format!(
        "local overlay = import 'lib/overlay.libsonnet'; {{ 'f.json': overlay.change({{ a: {{ b: 1 }}, c: [1] }}, {changes}) }}"
    );
    std::fs::write(&set, source).expect("the set is written");
    compile_searching(&set, &[&content])
}

fn parsed(files: &Files) -> serde_json::Value {
    serde_json::from_str(&files["f.json"]).expect("JSON")
}

#[test]
fn an_overlay_changes_what_the_base_has() {
    let files = overlaid("{ a: { b: 2 }, c: [2, 3] }").expect("compiles");
    assert_eq!(parsed(&files), serde_json::json!({ "a": { "b": 2 }, "c": [2, 3] }));
}

#[test]
fn an_overlay_naming_what_the_base_lacks_is_refused() {
    assert!(overlaid("{ a: { d: 2 } }").is_err());
    assert!(overlaid("{ e: 1 }").is_err());
}

#[test]
fn an_addition_says_so_and_takes_no_key_that_is_there() {
    let files = overlaid("{ a: { d: overlay.new(2) } }").expect("compiles");
    assert_eq!(parsed(&files), serde_json::json!({ "a": { "b": 1, "d": 2 }, "c": [1] }));
    assert!(overlaid("{ a: { b: overlay.new(2) } }").is_err());
}
