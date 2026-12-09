//! A rule between two files is held by the load that reads both, so the build holds it through the same
//! loads a peer starts with (`mork_core::content::validate_folder`): a set that breaks one is no content.
//! The rule that a kind's model is in a listed asset pack is `actors.rs`'s.

mod support;

use mork_test_support::Scratch;

/// Why the test set with `changes` laid over it is refused.
fn refused(scratch: &Scratch, name: &str, changes: &str) -> String {
    support::overlaid(scratch.path(), name, changes).expect_err(name)
}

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
    for (name, changes, why) in ends {
        let refused = refused(&scratch, name, changes);
        assert!(refused.ends_with(why), "{name}: {refused}");
    }
    let tick = refused(&scratch, "tick", "{ 'server.json': { tick_hz: 5 } }");
    assert!(tick.contains("actor kind mork.test:crawler: an actor reaches "), "{tick}");
    let script = refused(&scratch, "script", "{ 'ui.json': { script: 'ui/missing.luau' } }");
    assert!(script.contains("missing.luau: "), "{script}");
    // Local with local: a client and its server of one set.
    let follow = refused(&scratch, "follow", "{ 'server.json': { world: { view_distance: { horizontal_m: 64 } } } }");
    assert!(follow.contains("a client that keeps ") && follow.contains("would be refused some of them"), "{follow}");
}
