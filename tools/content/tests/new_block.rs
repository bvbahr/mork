//! A block is content: an overlay adds one to a world, and the world takes it, with no code changed
//! (D-KXNRJ3JUHPPXMNEZ).

mod support;

use mork_core::content::WorldContent;
use mork_test_support::Scratch;

#[test]
fn a_block_an_overlay_adds_is_one_of_the_world_s() {
    let scratch = Scratch::new("new-block");
    let changes = "{
      'blocks.json': {
        'mork.test:marble': overlay.new({ opaque: true, emission: 0, solid: true, colour: [240, 240, 235] }),
      },
    }";
    let folder = support::overlaid(scratch.path(), "marble", changes).expect("the set is content a peer can run");

    let world = WorldContent::load(&folder).expect("the world loads");
    let marble = world.blocks.id("mork.test:marble").expect("the world has the block");
    let table = world.table();
    assert!(table.knows(marble) && table.placeable(marble) && table.opaque(marble));
    assert_eq!(world.names()[usize::from(marble)], "mork.test:marble");
}
