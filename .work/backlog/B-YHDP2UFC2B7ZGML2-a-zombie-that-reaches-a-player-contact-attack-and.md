---
created: 2026-12-15
---

# B-YHDP2UFC2B7ZGML2 A zombie that reaches a player: contact, attack and damage

## Why
The zombie stops at its habitus's reach and nothing happens (owner, 2026-12-11), so the hunt has no stakes yet. Contact, attack and damage are survival-loop's, and they shape death, respawn and bodies (B-W4TQ5CVEYA62KRNH).

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- From slice zombie's harvest (U-45X757YODQ7ARBVM). An attack clip already meets its kind's wind-up, whichever is the longer (`MobState::input` in core/src/actors/table.rs), so a strike at a player can use both as they are.
- 2026-12-16 the owner (drive-calls/2026-12-16-after-told-tracer, r128-reach comment): actors having no collision is a gap. Horde's call 9 gives soft separation in steering (slice 3) and no hard collision between actors, so players and zombies pass through each other until this item's contact; collision between bodies belongs here when it is scoped.
- 2026-12-25 the owner, after playing among 48 zombies (the shelf's drive-calls/2026-12-25-crowd-play, crowd-on-the-move): "it's too easy to run through the horde". Asked in chat whether bodies that stop a player come forward into milestone/horde, whose call 9 left them to survival-loop.
- 2026-12-25: asked again on a sheet, `bodies` in drive-calls/2026-12-25-horde-open/horde-open.ask.json on the shelf: slow the player now, block now, or leave it to survival-loop.
- 2026-12-25, the owner's answer there: `later`. Contact between bodies stays here, and milestone/horde's call 9 stands.
