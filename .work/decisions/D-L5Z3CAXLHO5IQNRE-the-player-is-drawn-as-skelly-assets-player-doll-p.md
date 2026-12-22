---
status: accepted
date: 2026-12-07
read_if:
  - you choose or change how a player or another humanoid actor is drawn or animated
  - you consider the UAL doll or UAL's clips
  - you load, assemble or dress the player doll
refs:
  - core/src/actors/doll.rs#Doll
  - core/src/actors/assemble.rs#assemble
  - core/src/actors/manifest.rs#doll_files
---

# D-L5Z3CAXLHO5IQNRE The player is drawn as skelly-assets' player doll, posed with skelly's own clips

## Context
Players are posed actors drawn today as a stand-in, the shambler. skelly-assets ships two dolls on one reconciled body: its own player doll, posed with skelly's clips, holds and joint limits (arpg1, ahg3 and deadvox use it), and a UAL doll on the Quaternius UAL1 mannequin's skeleton for games that play UAL's clips (rog1); see skelly-assets docs/decisions/0023-ual-doll.md. mork's composer is a port of skelly's, held to its fixtures (D-BRIC4XEFD4VCJ7SO).

## Decision
The player avatar is skelly-assets' default player doll, posed with skelly's own clips. The UAL doll and UAL's clips are not used. The core reads the doll's rig and seats its part models on the bones itself (amended 2026-12-08, owner): it does not load a pre-assembled export.

## Why
The doll is not in the mob form the composer already reads: it is part models seated on a 50-bone rig of its own format, with its own clips, so it needs a rig reader, a part assembler and a poser in the core, and a cross-check other than the mob fixtures. The decision was first made on the premise that none of that was needed; the owner kept the doll once the premise was found false, because the assembler is the same mechanism dressing needs, so one path serves the bare doll and the dressed one. The two dolls share one body and one set of garments, so nothing worn is lost by the choice.

## Consequences
Animation for the avatar comes from skelly's clips or new ones authored in skelly-assets, a request to that project (skelly-assets issues 497 to 499: jump, fall and land; place and dig; the eye exported with the rig). It holds for the placeholder only: since the owner's new look (D-CY5FH4CY3BX7P2ZV, 2026-12-21) the doll is to be replaced by a model of mork's own, and which rig and clips that one uses, UAL's among them, is open and settled in milestone/own-art.
