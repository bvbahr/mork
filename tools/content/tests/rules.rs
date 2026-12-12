//! A rule between two files is held by the load that reads both, so the build holds it through the same
//! loads a peer starts with (`mork_core::content::validate_folder`): a set that breaks one is no content.
//! The rule that a kind's model is in a listed asset pack is `actors.rs`'s.

mod support;

use mork_test_support::Scratch;

#[test]
fn a_set_breaking_a_rule_between_its_files_is_refused_with_the_rules_reason() {
    let scratch = Scratch::new("content-rules");
    let ends = [
        // Shared with shared, held by the one load.
        (
            "role",
            "{ 'worldgen.json': { roles: { surface: 'mork.test:nothing' } } }",
            "worldgen.json: worldgen role surface names mork.test:nothing, which is no block",
        ),
        // Local with shared, held by a peer's load.
        (
            "place",
            "{ 'client.json': { controls: { place_block: 'mork.test:mist' } } }",
            "controls.place_block mork.test:mist is no block a player can place",
        ),
        (
            "crowd",
            "{ 'client.json': { world: { actor_kind: 'mork.test:nothing' } } }",
            "world.actor_kind mork.test:nothing is not one of the actor kinds",
        ),
    ];
    let mut cases: Vec<(&str, &str)> = ends.iter().map(|(name, changes, _)| (*name, *changes)).collect();
    cases.push(("tick", "{ 'server.json': { tick_hz: 5 } }"));
    cases.push(("script", "{ 'ui.json': { script: 'ui/missing.luau' } }"));
    // Local with local: a client and its server of one set.
    cases.push(("follow", "{ 'server.json': { world: { view_distance: { horizontal_m: 64 } } } }"));

    let refused: Vec<String> = support::overlaid_batch(scratch.path(), &cases)
        .into_iter()
        .zip(&cases)
        .map(|(result, (name, _))| result.expect_err(name))
        .collect();

    for ((name, _, why), actual) in ends.iter().zip(&refused) {
        assert!(actual.ends_with(why), "{name}: {actual}");
    }
    let tick = &refused[ends.len()];
    assert!(tick.contains("actor kind mork.test:crawler: an actor reaches "), "{tick}");
    let script = &refused[ends.len() + 1];
    assert!(script.contains("missing.luau: "), "{script}");
    let follow = &refused[ends.len() + 2];
    assert!(follow.contains("a client that keeps ") && follow.contains("would be refused some of them"), "{follow}");
}
