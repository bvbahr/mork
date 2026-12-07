---
status: accepted
date: 2026-12-07
read_if:
  - you choose or change how a player or another humanoid actor is drawn or animated
  - you consider the UAL doll or UAL's clips
refs:
  - content/actors.json
---

# D-L5Z3CAXLHO5IQNRE The player is drawn as skelly-assets' player doll, posed with skelly's own clips

## Context
Players are posed actors drawn today as a stand-in, the shambler. skelly-assets ships two dolls on one reconciled body: its own player doll, posed with skelly's clips, holds and joint limits (arpg1, ahg3 and deadvox use it), and a UAL doll on the Quaternius UAL1 mannequin's skeleton for games that play UAL's clips (rog1); see skelly-assets docs/decisions/0023-ual-doll.md. mork's composer is a port of skelly's, held to its fixtures (D-BRIC4XEFD4VCJ7SO).

## Decision
The player avatar is skelly-assets' default player doll, posed with skelly's own clips. The UAL doll and UAL's clips are not used.

## Why
The composer already poses skelly's rig and is held to its fixtures, so the player doll needs no second rig, clip format or conformance set. The two dolls share one body and one set of garments, so nothing worn is lost by the choice.

## Consequences
Animation for the avatar comes from skelly's clips or new ones authored in skelly-assets, a request to that project. Revisit only if skelly's clips cannot cover what play needs.
