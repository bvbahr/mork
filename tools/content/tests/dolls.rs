//! Doll presentation is typed Local content, not an input to the peers' identities.

mod support;

use mork_core::announcement::MorkAnnouncement;
use mork_test_support::Scratch;

fn selection(kind: &str, placing: &str) -> String {
    format!(
        "{{ 'dolls.json': {{ kinds: {{ '{kind}': overlay.new({{ clips: {{
            idle: 'doll_locomotion/idle',
            gaits: ['doll_locomotion/walk', 'doll_locomotion/run'],
            rising: 'hold', falling: 'hold', landing: 'hold',
            breaking: 'doll_melee/unarmed_strike_jab', placing: '{placing}',
        }}, airborne: {{ fade_ms: 150 }},
        lower_body: {{ counter_bone: 'spine', yaw_limit_degrees: 60, turn_rate_degrees_per_second: 360 }},
        pitch: {{ up: {{ share_percent: {{ spine: 20, neck: 40, head: 40 }} }},
                 down: {{ share_percent: {{ spine: 30, neck: 30, head: 40 }} }} }} }}) }} }} }}"
    )
}

#[test]
fn a_doll_entry_cannot_name_an_unknown_actor_kind() {
    let scratch = Scratch::new("doll-kind");
    let error = support::overlaid(scratch.path(), "unknown", &selection("missing:kind", "motion/clip"))
        .expect_err("unknown kind");
    assert!(error.contains("dolls.json") && error.contains("missing:kind"), "{error}");
}

#[test]
fn changing_a_local_clip_selection_changes_neither_identity() {
    let scratch = Scratch::new("doll-identity");
    let identity = |name, placing| {
        // Both variants make the same test actor a doll. Only its local clip choice differs.
        let changes = format!(
            "{} + {{ 'actors.json': {{ kinds: {{ 'mork.test:player': {{
                model: 'skelly.body/player', habitus: {{ eye_height: 1.708 }},
            }} }} }} }}",
            selection("mork.test:player", placing)
        );
        let folder = support::overlaid(scratch.path(), name, &changes).expect("valid typed content");
        MorkAnnouncement::of_this_build(&folder).expect("announcement").content
    };
    assert_eq!(identity("jab", "doll_melee/unarmed_strike_jab"), identity("hook", "doll_melee/unarmed_strike_hook"),);
}
