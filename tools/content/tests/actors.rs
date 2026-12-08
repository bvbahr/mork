//! A kind is drawn as a model of a pack the assets name, so that every client has it unpacked.

mod support;

use mork_test_support::Scratch;

#[test]
fn a_model_of_a_pack_the_assets_do_not_name_is_refused() {
    let scratch = Scratch::new("model-pack");
    let changes = "{ 'actors.json': { kinds: { 'mork.test:player': { model: 'skelly.other/shambler' } } } }";
    let refused = support::overlaid(scratch.path(), "other", changes).expect_err("the assets name no such pack");
    assert!(refused.contains("skelly.other/shambler"), "{refused}");
}
