//! A kind is drawn as a model of an asset pack the assets name, so that every client has it unpacked.

mod support;

use mork_test_support::Scratch;

#[test]
fn a_model_of_an_asset_pack_the_assets_do_not_name_is_refused() {
    let scratch = Scratch::new("model-asset-pack");
    let changes = "{ 'actors.json': { kinds: { 'mork.test:player': { model: 'skelly.other/shambler' } } } }";
    let refused = support::overlaid(scratch.path(), "other", changes).expect_err("the assets name no such asset pack");
    assert!(
        refused.ends_with(
            "actor kind mork.test:player: model skelly.other/shambler is in asset pack skelly.other, which the assets \
             do not list"
        ),
        "{refused}"
    );
}
