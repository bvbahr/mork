//! Overlays state only what they change, and are refused when that would change nothing. Covers
//! every rule and TypeScript addition of DESIGN.md section 2.

use mork_content::{Files, Set, compile};

/// Compiles a set laying `changes` over `{ a: { b: 1 }, c: [1] }` with the repository's overlay.
fn overlaid(changes: &str) -> Result<Files, String> {
    let source = format!(
        "import * as overlay from '../lib/overlay.ts';\n\
         export default {{ 'f.json': overlay.change({{ a: {{ b: 1 }}, c: [1] }}, {changes}) }};\n"
    );
    compile(Set::Given { name: "overlay", source: &source })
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
    let missing_nested = overlaid("{ a: { d: 2 } }").expect_err("missing nested key");
    assert!(missing_nested.contains("which the base does not have"), "{missing_nested}");
    let missing_top = overlaid("{ e: 1 }").expect_err("missing top key");
    assert!(missing_top.contains("which the base does not have"), "{missing_top}");
}

#[test]
fn an_addition_says_so_and_takes_no_key_that_is_there() {
    let files = overlaid("{ a: { d: overlay.added(2) } }").expect("compiles");
    assert_eq!(parsed(&files), serde_json::json!({ "a": { "b": 1, "d": 2 }, "c": [1] }));
    let taken = overlaid("{ a: { b: overlay.added(2) } }").expect_err("taken key");
    assert!(taken.contains("which is already there"), "{taken}");
}

#[test]
fn an_object_change_over_a_non_object_is_refused() {
    let over_scalar = overlaid("{ a: { b: { nested: 1 } } }").expect_err("object over scalar");
    assert!(over_scalar.contains("which is not an object"), "{over_scalar}");
    let over_array = overlaid("{ c: { nested: 1 } }").expect_err("object over array");
    assert!(over_array.contains("which is not an object"), "{over_array}");
}

#[test]
fn an_array_and_null_replace_rather_than_recurse() {
    let files = overlaid("{ a: [10, 20], c: null }").expect("compiles");
    assert_eq!(parsed(&files), serde_json::json!({ "a": [10, 20], "c": null }));
}

#[test]
fn change_leaves_the_base_unchanged() {
    let source = "\
import * as overlay from '../lib/overlay.ts';
const base = { a: { b: 1 }, c: [1] };
const changed = overlay.change(base, { a: { b: 2, d: overlay.added(3) }, c: [9] });
export default { 'base.json': base, 'changed.json': changed };
";
    let files = compile(Set::Given { name: "immutable", source }).expect("compiles");
    let base: serde_json::Value = serde_json::from_str(&files["base.json"]).expect("JSON");
    let changed: serde_json::Value = serde_json::from_str(&files["changed.json"]).expect("JSON");
    assert_eq!(base, serde_json::json!({ "a": { "b": 1 }, "c": [1] }));
    assert_eq!(changed, serde_json::json!({ "a": { "b": 2, "d": 3 }, "c": [9] }));
}

#[test]
fn an_inherited_key_is_refused() {
    let err = overlaid("{ toString: 1 }").expect_err("inherited key");
    assert!(err.contains("which the base does not have"), "{err}");
}

#[test]
fn undefined_in_an_overlay_is_refused() {
    let direct = overlaid("{ a: { b: undefined } }").expect_err("direct undefined");
    assert!(direct.contains("the overlay sets /a/b to undefined"), "{direct}");
    let in_added = overlaid("{ a: { d: overlay.added(undefined) } }").expect_err("added undefined");
    assert!(in_added.contains("the overlay sets /a/d to undefined"), "{in_added}");
}

#[test]
fn a_stray_added_marker_is_refused() {
    let nested_in_added = overlaid("{ a: { d: overlay.added({ e: overlay.added(1) }) } }").expect_err("nested added");
    assert!(nested_in_added.contains("non-plain object"), "{nested_in_added}");
    let in_array = overlaid("{ c: [overlay.added(1)] }").expect_err("added in array");
    assert!(in_array.contains("non-plain object"), "{in_array}");
    let outside = compile(Set::Given {
        name: "stray",
        source: "import { added } from '../lib/overlay.ts'; export default { 'f.json': added(1) };",
    })
    .expect_err("stray added outside change");
    assert!(outside.contains("non-plain object"), "{outside}");
}
