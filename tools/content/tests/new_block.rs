//! A block is content: an overlay adds one to a world, and the world takes it, with no code changed
//! (D-KXNRJ3JUHPPXMNEZ).

use std::path::Path;

use mork_content::{compile, validate, write};
use mork_core::content::WorldContent;
use mork_test_support::Scratch;

#[test]
fn a_block_an_overlay_adds_is_one_of_the_world_s() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let scratch = Scratch::new("new-block");
    let set = scratch.path().join("set.jsonnet");
    let source = format!(
        "local overlay = import '{overlay}';
        overlay.change(import '{test}', {{
          'blocks.json': {{
            'mork.test:marble': overlay.new({{ opaque: true, emission: 0, solid: true, colour: [240, 240, 235] }}),
          }},
        }})",
        overlay = repo.join("content/lib/overlay.libsonnet").display(),
        test = repo.join("content/sets/test.jsonnet").display(),
    );
    std::fs::write(&set, source).expect("the set is written");
    let folder = scratch.path().join("compiled");
    write(&compile(&set).expect("the set compiles"), &folder).expect("the set is written out");
    validate(&folder).expect("the set is content a peer can run");

    let world = WorldContent::load(&folder).expect("the world loads");
    let marble = world.blocks.id("mork.test:marble").expect("the world has the block");
    let table = world.table();
    assert!(table.knows(marble) && table.placeable(marble) && table.opaque(marble));
    assert_eq!(world.names()[usize::from(marble)], "mork.test:marble");
}
