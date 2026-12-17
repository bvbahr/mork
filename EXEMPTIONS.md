# Exemptions

ope_0401: disabled tests that are conditionally enabled when troubleshooting observed issues.

World `crowd`, night's glowstick and hunt scenario and night's carrier and allocation scenario carry the only
live-world checks of some light, allocation and crowd-hunt behaviour (review 67), so leaving them out of the
ordinary suite must not leave them unrun: they are the named suite, `mise run suite-named`. It runs:
- before each overarching review;
- on a merge that touches light, allocation or the crowd's hunt.

A failure blocks the next counted merge until the suite passes or the owner rules.

Accepted losses under ope_0401, kept on record so the shorter suite is not read as equal coverage:
- walk (clean and impaired) and doll: their end-to-end checks are listed in B-GMWKGKJRQX5U3OZM, which restores them
  (owner, drive-calls/agent2-merge, 2026-12-18).
