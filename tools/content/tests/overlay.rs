//! Overlays state only what they change, and are refused when that would change nothing. Covers
//! every rule and TypeScript addition of DESIGN.md section 2.

use mork_content::{Files, Set, compile, evaluate_given};

/// Compiles sets given as `(name, source)` in one evaluator run, so a test with several cases pays
/// one Node start, and answers each set's result in order.
fn evaluated<const N: usize>(sets: [(&str, &str); N]) -> [Result<Files, String>; N] {
    let results = evaluate_given(&sets).expect("evaluator succeeds as a whole");
    results.try_into().unwrap_or_else(|results: Vec<_>| panic!("{} results for {N} sets", results.len()))
}

/// The source of a set laying `changes` over `{ a: { b: 1 }, c: [1] }` with the repository's overlay.
fn overlay_source(changes: &str) -> String {
    format!(
        "import * as overlay from '../lib/overlay.ts';\n\
         export default {{ 'f.json': overlay.change({{ a: {{ b: 1 }}, c: [1] }}, {changes}) }};\n"
    )
}

/// Compiles a set for each of `changes` (`overlay_source`), in one evaluator run.
fn overlaid_all<const N: usize>(changes: [&str; N]) -> [Result<Files, String>; N] {
    let names: [String; N] = std::array::from_fn(|index| format!("overlay{index}"));
    let sources: [String; N] = std::array::from_fn(|index| overlay_source(changes[index]));
    evaluated(std::array::from_fn(|index| (names[index].as_str(), sources[index].as_str())))
}

/// Compiles a set laying `changes` over `{ a: { b: 1 }, c: [1] }` with the repository's overlay.
fn overlaid(changes: &str) -> Result<Files, String> {
    let [result] = overlaid_all([changes]);
    result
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
    let [missing_nested, missing_top] = overlaid_all(["{ a: { d: 2 } }", "{ e: 1 }"]);
    let missing_nested = missing_nested.expect_err("missing nested key");
    assert!(missing_nested.contains("which the base does not have"), "{missing_nested}");
    let missing_top = missing_top.expect_err("missing top key");
    assert!(missing_top.contains("which the base does not have"), "{missing_top}");
}

#[test]
fn an_addition_says_so_and_takes_no_key_that_is_there() {
    let [added, taken] = overlaid_all(["{ a: { d: overlay.added(2) } }", "{ a: { b: overlay.added(2) } }"]);
    let files = added.expect("compiles");
    assert_eq!(parsed(&files), serde_json::json!({ "a": { "b": 1, "d": 2 }, "c": [1] }));
    let taken = taken.expect_err("taken key");
    assert!(taken.contains("which is already there"), "{taken}");
}

#[test]
fn an_object_change_over_a_non_object_is_refused() {
    let [over_scalar, over_array] = overlaid_all(["{ a: { b: { nested: 1 } } }", "{ c: { nested: 1 } }"]);
    let over_scalar = over_scalar.expect_err("object over scalar");
    assert!(over_scalar.contains("which is not an object"), "{over_scalar}");
    let over_array = over_array.expect_err("object over array");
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
    let [direct, in_added] = overlaid_all(["{ a: { b: undefined } }", "{ a: { d: overlay.added(undefined) } }"]);
    let direct = direct.expect_err("direct undefined");
    assert!(direct.contains("the overlay sets /a/b to undefined"), "{direct}");
    let in_added = in_added.expect_err("added undefined");
    assert!(in_added.contains("the overlay sets /a/d to undefined"), "{in_added}");
}

#[test]
fn a_stray_added_marker_is_refused() {
    let nested = overlay_source("{ a: { d: overlay.added({ e: overlay.added(1) }) } }");
    let array = overlay_source("{ c: [overlay.added(1)] }");
    let [nested_in_added, in_array, outside] = evaluated([
        ("nested", &nested),
        ("array", &array),
        ("stray", "import { added } from '../lib/overlay.ts'; export default { 'f.json': added(1) };"),
    ]);
    let nested_in_added = nested_in_added.expect_err("nested added");
    assert!(nested_in_added.contains("non-plain object"), "{nested_in_added}");
    let in_array = in_array.expect_err("added in array");
    assert!(in_array.contains("non-plain object"), "{in_array}");
    let outside = outside.expect_err("stray added outside change");
    assert!(outside.contains("non-plain object"), "{outside}");
}
