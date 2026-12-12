//! Doll selection is tuning peers share (D-BRIC4XEFD4VCJ7SO): an entry names a kind, and a change of the
//! clips a doll plays moves the full digest, which the handshake compares, and keeps the structural
//! identity, as nothing stored or generated depends on it.

mod support;

use mork_core::content::SharedContent;
use mork_core::identity::MorkContentIdentity;
use mork_test_support::Scratch;

fn selection(kind: &str, placing: &str) -> String {
    format!(
        "{{ 'dolls.json': {{ kinds: {{ '{kind}': overlay.added({{ clips: {{
            idle: 'doll_locomotion/idle',
            gaits: ['doll_locomotion/walk', 'doll_locomotion/run'],
            rising: 'hold', falling: 'hold', landing: 'hold',
            breaking: 'doll_melee/unarmed_strike_jab', placing: '{placing}',
        }}, airborne: {{ fade_ms: 150 }},
        lower_body: {{ counter_bone: 'spine', yaw_limit_degrees: 60, turn_rate_degrees_per_second: 360 }},
        pitch: {{ up: {{ share_percent: {{ spine: 20, neck: 40, head: 40 }} }},
                 down: {{ share_percent: {{ spine: 30, neck: 30, head: 40 }} }} }},
        action: {{ bone: 'spine', fade_ms: 80, aim: {{ breaking: 'upperArm.L', placing: 'upperArm.L', up_limit_degrees: 30 }} }},
        first_person: {{ hides: ['neck', 'head'] }} }}) }} }} }}"
    )
}

#[test]
fn a_doll_entry_cannot_name_an_unknown_actor_kind() {
    let scratch = Scratch::new("doll-kind");
    let error = support::overlaid(scratch.path(), "unknown", &selection("missing:kind", "motion/clip"))
        .expect_err("unknown kind");
    assert!(error.contains("dolls.json: unknown actor kind missing:kind"), "{error}");
}

#[test]
fn a_clip_selection_keeps_the_structural_identity_and_changes_the_full_digest() {
    let scratch = Scratch::new("doll-identity");
    let identity = |name, placing| {
        // Both variants make the same test actor a doll. Only its clip choice differs.
        let changes = format!(
            "{{ ...{}, 'actors.json': {{ kinds: {{ 'mork.test:player': {{
                model: 'skelly.body/player', habitus: {{ eye_height: 1.708 }},
            }} }} }} }}",
            selection("mork.test:player", placing)
        );
        let folder = support::overlaid(scratch.path(), name, &changes).expect("valid typed content");
        MorkContentIdentity::of(&SharedContent::load(&folder).expect("the shared content loads"))
    };
    let (jab, hook) =
        (identity("jab", "doll_melee/unarmed_strike_jab"), identity("hook", "doll_melee/unarmed_strike_hook"));
    assert_eq!(jab.structural, hook.structural, "nothing stored or generated depends on a doll's clips");
    assert_ne!(jab.full, hook.full, "a doll's clips are content a peer shares");
}
