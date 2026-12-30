# Exemptions

ope_0401: disabled tests that are conditionally enabled when troubleshooting observed issues.

World `crowd`, night's glowstick and hunt scenario and night's carrier and allocation scenario carry the only
live-world checks of some light, allocation and crowd-hunt behaviour (review 67), so leaving them out of the
ordinary suite must not leave them unrun: they are the named suite, `mise run suite-named`. It runs:
- before each overarching review;
- on a merge that touches light, allocation or the crowd's hunt.

A failure blocks the next counted merge until the suite passes or the owner rules.

The scenario `dig_together::three_players_dig_and_build_where_chunks_meet_and_it_lasts` is in the named suite
too, because it takes about 10 s alone where the suite has no room. It runs:
- before each overarching review;
- on a merge that touches how builds are taken, applied, sent, guessed or saved (`core/src/build.rs`, the sim's
  edit path, `core/src/predict/builds.rs`, the save's capture).

Accepted losses under ope_0401, kept on record so the shorter suite is not read as equal coverage:
- walk (clean and impaired) and doll: their end-to-end checks are listed in B-GMWKGKJRQX5U3OZM, which restores them
  (owner, drive-calls/agent2-merge, 2026-12-18).
