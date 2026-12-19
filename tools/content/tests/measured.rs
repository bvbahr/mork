//! A measured view stands in for the shipped view statement in every set that inherits it, in a tree of its own, and
//! a set that states its own view keeps it. The shipped statement is held beside it: the default the game ships with.

use std::path::Path;

use mork_content::{Sets, compile_measured_sets, compile_sets};
use mork_test_support::Scratch;
use serde_json::{Value, json};

/// The sets the tests compile, each a re-export of a set of the checkout, so that what is read is what the
/// checkout's own sets say: the base and the test set inherit the view statement, and two of the view trial's
/// rungs state their own.
const SETS: [(&str, &str); 5] = [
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

#[test]
fn the_shipped_default_sees_96_m_up_and_down_with_coarse_steps_from_72_and_96_m() {
    let scratch = Scratch::new("content-shipped-view");
    let out = scratch.path().join("out");
    assert_eq!(compile_sets(&Sets::Given(&SETS), &out), Ok(5));
    for set in ["inherits-base", "inherits-test"] {
        let (server, client, fog) = view_of(&out, set);
        assert_eq!(server, json!({"horizontal_m": 128, "vertical_m": 96}), "{set}");
        assert_eq!(client, json!({"horizontal_m": 128, "vertical_m": 96, "coarse_beyond_m": [72, 96]}), "{set}");
        assert_eq!(fog["start_m"], 80, "{set}");
        assert_eq!(fog["end_m"], 128, "{set}: the fog ends at the view's edge");
    }
}

#[test]
fn the_measured_view_stands_in_for_the_shipped_one_and_a_set_that_states_its_own_keeps_it() {
    let scratch = Scratch::new("content-measured-view");
    let out = scratch.path().join("out");
    assert_eq!(compile_measured_sets("reference-machine", &Sets::Given(&SETS), &out), Ok(5));
    for set in ["inherits-base", "inherits-test"] {
        let (server, client, fog) = view_of(&out, set);
        assert_eq!(server, json!({"horizontal_m": 128, "vertical_m": 48}), "{set}");
        assert_eq!(client, json!({"horizontal_m": 128, "vertical_m": 48, "coarse_beyond_m": [48, 96]}), "{set}");
        assert_eq!(fog["start_m"], 80, "{set}");
        assert_eq!(fog["end_m"], 128, "{set}");
    }
    // A direct import of the shipped statement keeps the shipped view, beside the inherited one measured above.
    let (_, client, _) = view_of(&out, "imports-shipped");
    assert_eq!(client, json!({"horizontal_m": 128, "vertical_m": 96, "coarse_beyond_m": [72, 96]}));
    let (_, client, _) = view_of(&out, "states-up-96");
    assert_eq!(client, json!({"horizontal_m": 128, "vertical_m": 96, "coarse_beyond_m": [72, 96]}));
    let (_, client, _) = view_of(&out, "states-64");
    assert_eq!(client["horizontal_m"], 64);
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
