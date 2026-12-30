//! Which change of content moves which identity (D-2SMYAVH65PNJUJ37, D-4LRBHAGACUTIZZP6): tuning a
//! value keeps the structural identity, by which saves and caches are to be kept, and changes the full
//! digest, which the handshake compares; a change of what stored data or generation depends on
//! moves the structural identity. Each change is an overlay of the test set stating only itself.

mod support;

use mork_core::content::SharedContent;
use mork_core::identity::MorkContentIdentity;
use mork_test_support::Scratch;

/// The identities of a batch of overlays of the test set, evaluated in one Node run.
fn identities_batch(scratch: &Scratch, cases: &[(&str, &str)]) -> Vec<MorkContentIdentity> {
    support::overlaid_batch(scratch.path(), cases)
        .into_iter()
        .zip(cases)
        .map(|(result, (name, _))| {
            let folder = result.unwrap_or_else(|why| panic!("{name}: {why}"));
            MorkContentIdentity::of(&SharedContent::load(&folder).unwrap_or_else(|why| panic!("{name}: {why}")))
        })
        .collect()
}

#[test]
fn a_tuned_value_keeps_the_structural_identity_and_changes_the_full_digest() {
    let scratch = Scratch::new("identity-tuned");
    let tuned = [
        ("walk_speed", "{ 'actors.json': { kinds: { 'mork.test:player': { habitus: { walk_speed: 6.0 } } } } }"),
        ("eye_height", "{ 'actors.json': { kinds: { 'mork.test:crawler': { habitus: { eye_height: 0.7 } } } } }"),
        // A kind's model is tuning (D-4LRBHAGACUTIZZP6).
        ("model", "{ 'actors.json': { kinds: { 'mork.test:player': { model: 'skelly.bestiary/bogling' } } } }"),
        ("emission", "{ 'blocks.json': { 'mork.test:lamp': { emission: 13 } } }"),
        ("solid", "{ 'blocks.json': { 'mork.test:glass': { solid: false } } }"),
        ("colour", "{ 'blocks.json': { 'mork.test:stone': { colour: [1, 2, 3] } } }"),
        ("threshold", "{ 'blocks.json': { 'mork.test:stone': { toughness: { threshold: 21 } } } }"),
        ("durability", "{ 'blocks.json': { 'mork.test:stone': { toughness: { durability: 241 } } } }"),
        ("toughness", "{ 'blocks.json': { 'mork.test:stone': { toughness: null } } }"),
        ("release", "{ 'assets.json': { release: 'v9' } }"),
        // Asset packs are tuning: the server holds none, so nothing a world stores or generates depends on one.
        ("manifest", "{ 'assets.json': { manifest: '0'.repeat(64) } }"),
        ("asset pack", "{ 'assets.json': { asset_packs: { more: overlay.added('0'.repeat(64)) } } }"),
        ("asset pack digest", "{ 'assets.json': { asset_packs: { 'skelly.body': '0'.repeat(64) } } }"),
        // The day is tuning: a save keeps the game time itself, which no change of the day misreads.
        ("game_time_factor", "{ 'time.json': { game_time_factor: 8 } }"),
        ("start_hour", "{ 'time.json': { day: { start_hour: 19 } } }"),
        ("phase", "{ 'time.json': { day: { phases: { 'mork.test:night': { sky_level: 3 } } } } }"),
        ("light colour", "{ 'time.json': { day: { phases: { 'mork.test:night': { light_colour: [255, 0, 0] } } } } }"),
        // An item's light and the spawn kit are tuning: a kept kit is item numbers in slots, which neither moves.
        ("item light level", "{ 'items.json': { kinds: { 'mork.test:glowstick': { light: { level: 9 } } } } }"),
        (
            "item light colour",
            "{ 'items.json': { kinds: { 'mork.test:glowstick': { light: { colour: [255, 0, 0] } } } } }",
        ),
        ("item light", "{ 'items.json': { kinds: { 'mork.test:glowstick': { light: null } } } }"),
        // What a house wears is drawn alone (D-NVOJ2FN3W5UURZRF).
        ("trim colour", "{ 'buildings.json': { trim_colours: overlay.added({ slate: [1, 2, 3] }) } }"),
        ("spawn kit", "{ 'items.json': { spawn_kit: ['mork.test:candle', 'mork.test:rope'] } }"),
    ];
    let mut cases: Vec<(&str, &str)> = vec![("base", "{}")];
    cases.extend_from_slice(&tuned);
    cases.push(("local", "{ 'server.json': { idle_timeout_ms: 2000 } }"));
    cases.push(("view", "{ 'view.json': { actor_light: { sun_from: [0, 1, 0] } } }"));
    // One time of day written otherwise is one content: hours are identified as the day's milliseconds.
    cases.push(("written", "{ 'time.json': { day: { start_hour: 12.0000000001 } } }"));
    // Adding or retuning a block's finish is tuning: nothing stored or generated depends on it.
    cases.push((
        "finish plain",
        "{ 'blocks.json': { 'mork.test:finished': overlay.added({ opaque: true, emission: 0, solid: true, shape: 'cube', colour: [150, 70, 55], ramp_length: 0, slopes_from: 'any', toughness: null, finish: null }) } }",
    ));
    cases.push((
        "finish added",
        "{ 'blocks.json': { 'mork.test:finished': overlay.added({ opaque: true, emission: 0, solid: true, shape: 'cube', colour: [150, 70, 55], ramp_length: 0, slopes_from: 'any', toughness: null, finish: { panel: [1, 2], rows: [1, 1], upright: false, tone_percent: 17, dirt_colour: [84, 64, 58], dirt_percent: 25, slide_mm: 30 } }) } }",
    ));
    cases.push((
        "finish tuned",
        "{ 'blocks.json': { 'mork.test:finished': overlay.added({ opaque: true, emission: 0, solid: true, shape: 'cube', colour: [150, 70, 55], ramp_length: 0, slopes_from: 'any', toughness: null, finish: { panel: [1, 3], rows: [1, 1], upright: false, tone_percent: 17, dirt_colour: [84, 64, 58], dirt_percent: 25, slide_mm: 30 } }) } }",
    ));

    let all = identities_batch(&scratch, &cases);
    let base = all[0];
    for ((name, _), identities) in tuned.iter().zip(&all[1..=tuned.len()]) {
        assert_eq!(identities.structural, base.structural, "{name} is tuning");
        assert_ne!(identities.full, base.full, "{name} is content a peer shares");
    }
    let tail = &all[1 + tuned.len()..];
    assert_eq!(tail[0], base, "a server's own settings are no peer's concern");
    assert_eq!(tail[1], base, "how one client shows the world is no peer's concern");
    assert_eq!(tail[2], base, "{:?}", tail[2]);
    let [finish_plain, finish_added, finish_tuned] = [tail[3], tail[4], tail[5]];
    assert_eq!(finish_added.structural, finish_plain.structural, "adding finish is tuning");
    assert_ne!(finish_added.full, finish_plain.full, "adding finish enters the full digest");
    assert_eq!(finish_tuned.structural, finish_added.structural, "tuning finish is tuning");
    assert_ne!(finish_tuned.full, finish_added.full, "tuning finish enters the full digest");
}

#[test]
fn a_structural_change_moves_the_structural_identity() {
    let scratch = Scratch::new("identity-structural");
    let structural = [
        // Where sky light starts, which a column's heights follow.
        ("opaque", "{ 'blocks.json': { 'mork.test:lamp': { opaque: true, emission: 0 } } }"),
        // A block first by name renumbers every block after it.
        (
            "added block",
            "{ 'blocks.json': { 'mork.a:first': overlay.added({ opaque: true, emission: 0, solid: true, shape: 'cube', colour: [1, 2, 3], ramp_length: 0, slopes_from: 'any', toughness: null, finish: null }) } }",
        ),
        ("shape", "{ 'worldgen.json': { shape: { storey: 9 } } }"),
        ("role", "{ 'worldgen.json': { roles: { surface: 'mork.test:stone' } } }"),
        // A kind first by name renumbers every kind after it.
        (
            "added kind",
            "{ 'actors.json': { kinds: { 'mork.a:first': overlay.added(test['actors.json'].kinds['mork.test:crawler']) } } }",
        ),
        // The noise is the player kind's alone, so a change of player is a change of which kind has the mechanism.
        (
            "player",
            "{ 'actors.json': { player: 'mork.test:crawler', kinds: { \
             'mork.test:crawler': { noise: overlay.added(test['actors.json'].kinds['mork.test:player'].noise) }, \
             'mork.test:player': { noise: null } } } }",
        ),
        // An item first by name renumbers every item after it, which a kept kit holds by number.
        ("added item", "{ 'items.json': { kinds: { 'mork.a:first': overlay.added({ light: null }) } } }"),
        // A kept kit is that many slots.
        ("kit slots", "{ 'items.json': { kit_slots: 5 } }"),
        // Building plans generate world chunks, so changing one moves the structural identity.
        (
            "building plan",
            "{ 'buildings.json': { plans: { 'mork.test:hut': { looks: { timber: { blocks: { outer: 'mork.test:brick' } } } } } } }",
        ),
        // A kind's wander mechanism selection is structural (D-JVZKFAZKHJMQBQBJ).
        (
            "added wander",
            "{ 'actors.json': { kinds: { 'mork.test:hunter': { wander: overlay.added({ pace_m_per_s: 0.9, pause_min_s: 2.0, pause_max_s: 4.0, radius_m: 6.0 }) } } } }",
        ),
    ];
    let mut cases: Vec<(&str, &str)> = vec![("base", "{}")];
    cases.extend_from_slice(&structural);
    // Retuning wander's values keeps the structural identity of a wandering kind and moves its full digest.
    cases.push((
        "tuned wander",
        "{ 'actors.json': { kinds: { 'mork.test:hunter': { wander: overlay.added({ pace_m_per_s: 1.2, pause_min_s: 3.0, pause_max_s: 5.0, radius_m: 8.0 }) } } } }",
    ));
    // A kind's herd mechanism selection is structural, and its values are tuning (D-JVZKFAZKHJMQBQBJ).
    cases.push((
        "added herd",
        "{ 'actors.json': { kinds: { 'mork.test:hunter': { wander: overlay.added({ pace_m_per_s: 0.9, pause_min_s: 2.0, pause_max_s: 4.0, radius_m: 6.0 }), herd: overlay.added({ pace_m_per_s: 0.5, rest_min_s: 300.0, rest_max_s: 900.0, roam_radius_m: 600.0 }) } } } }",
    ));
    cases.push((
        "tuned herd",
        "{ 'actors.json': { kinds: { 'mork.test:hunter': { wander: overlay.added({ pace_m_per_s: 0.9, pause_min_s: 2.0, pause_max_s: 4.0, radius_m: 6.0 }), herd: overlay.added({ pace_m_per_s: 0.6, rest_min_s: 200.0, rest_max_s: 800.0, roam_radius_m: 500.0 }) } } } }",
    ));
    let all = identities_batch(&scratch, &cases);
    let base = all[0];
    for ((name, _), identities) in structural.iter().zip(&all[1..=structural.len()]) {
        assert_ne!(identities.structural, base.structural, "{name} is structural");
    }
    let added_wander = all[structural.len()];
    let tuned_wander = all[structural.len() + 1];
    assert_eq!(tuned_wander.structural, added_wander.structural, "wander values are tuning");
    assert_ne!(tuned_wander.full, added_wander.full, "wander values enter the full digest");
    let added_herd = all[structural.len() + 2];
    let tuned_herd = all[structural.len() + 3];
    assert_ne!(added_herd.structural, added_wander.structural, "adding herd is structural");
    assert_eq!(tuned_herd.structural, added_herd.structural, "herd values are tuning");
    assert_ne!(tuned_herd.full, added_herd.full, "herd values enter the full digest");
}
