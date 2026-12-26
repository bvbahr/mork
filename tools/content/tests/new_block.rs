//! A block is content: an overlay adds one to a world, and the world takes it, with no code changed
//! (D-KXNRJ3JUHPPXMNEZ).

mod support;

use mork_core::content::SharedContent;
use mork_test_support::Scratch;

#[test]
fn a_block_an_overlay_adds_is_one_of_the_world_s() {
    let scratch = Scratch::new("new-block");
    let changes = "{
      'blocks.json': {
        'mork.test:marble': overlay.added({ opaque: true, emission: 0, solid: true, shape: 'cube', colour: [240, 240, 235], ramp_length: 0, slopes_from: 'any', toughness: null, finish: null }),
      },
    }";
    let folder = support::overlaid(scratch.path(), "marble", changes).expect("the set is content a peer can run");

    let shared = SharedContent::load(&folder).expect("the shared content loads");
    let marble = shared.blocks().id("mork.test:marble").expect("the world has the block");
    let table = shared.table();
    assert!(table.knows(marble) && table.placeable(marble) && table.opaque(marble));
    assert_eq!(shared.names()[usize::from(marble)], "mork.test:marble");
}
