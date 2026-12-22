//! A measured view stands in for the shipped view statement in every set that inherits it, in a tree of its own, and
//! a set that states its own view keeps it. The shipped statement is held beside it: the default the game ships with.

use std::path::Path;

use mork_content::{Sets, compile_measured_sets, compile_sets};
use mork_test_support::Scratch;
use serde_json::{Value, json};

/// The sets the tests compile, each a re-export of a set of the checkout, so that what is read is what the
/// checkout's own sets say: the base and the test set inherit the view statement, and two of the view trial's
/// rungs state their own.
const SETS: [(&str, &str); 6] = [
    ("trial-shipped", "import set from './trial-view-shipped.content.ts'; export default set;"),
    // A set that imports the shipped statement itself, as one that holds the shipped offers does.
    (
        "imports-shipped",
        "import base from './base.content.ts'; import view from '../local/view_distance.ts'; \
         import { change } from '../lib/overlay.ts'; \
         export default change(base, { \
           'server.json': { world: { view_distance: view.server } }, \
           'client.json': { world: { view_distance: view.client } }, \
           'view.json': { fog: view.fog }, \
         });",
    ),
    ("inherits-base", "import set from './base.content.ts'; export default set;"),
    ("inherits-test", "import set from './test.content.ts'; export default set;"),
    ("states-up-96", "import set from './trial-view-128-up-96.content.ts'; export default set;"),
    ("states-64", "import set from './trial-view-64.content.ts'; export default set;"),
];

/// The JSON file of a compiled set.
fn file(out: &Path, set: &str, name: &str) -> Value {
    let text = std::fs::read_to_string(out.join(set).join(name)).expect("the file is compiled");
    serde_json::from_str(&text).expect("it is JSON")
}

/// What a compiled set says of its view: the server's, the client's with its coarse steps, and the fog.
fn view_of(out: &Path, set: &str) -> (Value, Value, Value) {
    let server = file(out, set, "server.json")["world"]["view_distance"].clone();
    let client = file(out, set, "client.json")["world"]["view_distance"].clone();
    (server, client, file(out, set, "view.json")["fog"].clone())
}

/// A view distance, `horizontal_m` on the ground and `vertical_m` up and down.
fn seeing(horizontal_m: u32, vertical_m: u32) -> Value {
    json!({"horizontal_m": horizontal_m, "vertical_m": vertical_m})
}

/// What a client of the one view distance `view`, coarse from the shares `coarse` of it, offers.
fn held(view: &Value, coarse: [f64; 2]) -> Value {
    json!({"offers": [view], "default": view, "coarse": [coarse], "default_coarse": coarse})
}

/// What the shipped statement offers a client.
fn shipped() -> Value {
    let offers = [seeing(64, 48), seeing(96, 64), seeing(128, 96), seeing(160, 96), seeing(184, 96)];
    json!({
        "offers": offers,
        "default": seeing(128, 96),
        "coarse": [[0.375, 0.625], [0.5625, 0.75], [0.75, 0.875]],
        "default_coarse": [0.5625, 0.75],
    })
}

#[test]
fn the_shipped_statement_offers_up_to_184_m_by_96_m_which_its_server_sees_and_defaults_to_128_m() {
    let scratch = Scratch::new("content-shipped-view");
    let out = scratch.path().join("out");
    assert_eq!(compile_sets(&Sets::Given(&SETS), &out), Ok(6));
    for set in ["inherits-base", "inherits-test"] {
        let (server, client, fog) = view_of(&out, set);
        assert_eq!(server, seeing(184, 96), "{set}: the largest offer");
        assert_eq!(client, shipped(), "{set}");
        assert_eq!(fog["start"], 0.625, "{set}: from 80 m at the default 128 m");
    }
}

#[test]
fn the_measured_view_stands_in_for_the_shipped_one_and_a_set_that_states_its_own_keeps_it() {
    let scratch = Scratch::new("content-measured-view");
    let out = scratch.path().join("out");
    assert_eq!(compile_measured_sets("reference-machine", &Sets::Given(&SETS), &out), Ok(6));
    for set in ["inherits-base", "inherits-test"] {
        let (server, client, fog) = view_of(&out, set);
        assert_eq!(server, seeing(128, 48), "{set}");
        // The one offer the reference machine's sessions, stores and baselines are of, coarse from 48 and 96 m.
        assert_eq!(client, held(&seeing(128, 48), [0.375, 0.75]), "{set}");
        assert_eq!(fog["start"], 0.625, "{set}: from 80 m at 128 m");
    }
    // A direct import of the shipped statement keeps the shipped view, beside the inherited one measured above.
    let (_, client, _) = view_of(&out, "imports-shipped");
    assert_eq!(client, shipped());
    let (server, client, _) = view_of(&out, "trial-shipped");
    assert_eq!((server, client), (seeing(184, 96), shipped()), "the trial of what ships, under a measured tree");
    let (_, client, _) = view_of(&out, "states-up-96");
    assert_eq!(client, held(&seeing(128, 96), [0.5625, 0.75]));
    let (_, client, _) = view_of(&out, "states-64");
    assert_eq!(client, held(&seeing(64, 48), [0.375, 0.75]));
}

#[test]
fn a_view_with_no_statement_fails_the_compile_before_any_set_is_placed() {
    let scratch = Scratch::new("content-no-measured-view");
    let out = scratch.path().join("out");
    for name in ["no-such-view", "../local/view_distance", ""] {
        let why = compile_measured_sets(name, &Sets::Given(&SETS), &out).expect_err("no statement of that name");
        assert!(why.contains("no measured view"), "{name:?}: {why}");
    }
    assert!(!out.exists(), "nothing was compiled");
}
