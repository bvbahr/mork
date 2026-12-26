---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - The owner starts one command from a checkout and walks, jumps, digs and builds on the new map's faceted ground in the real client, over its roads and through its tunnels
  - 'What is drawn is what a body stands on: ordinary walking over it brings no correction from the server that one sees'
  - Zombies hunt a player over the same ground
  - A second player joins, and both see the same digs and blocks
  - What it leaves out or has not proven is one list, each with what it costs in play, as what has to be done before main
---

# task/playable-ground

## Purpose
The first version of the new world that can be played: ground, body and map in one build. Nothing of them has been played together so far, and what the owner feels there decides more than another proof on paper.

## Scope
In:
- the map's ground as nodes for each chunk, the same on the server and the client
- walking, jumping, climbing, digging, placing and shooting on it, and zombies near and far
- drawing it in facets, near by and far enough to find one's way
- stand-in buildings where the map has places
- one command that starts it, and the list "Before main"
Out:
- a merge to main: what is on the list comes first, and the horde's lead has a say in it
- the study's light, haze, trees and models, which come on top of it as the next version
- squares that arrive in time under every load (task/square-table), the worst square, and whatever only a rare case meets

## Context & constraints
- The owner, 2026-12-25: "don't get too bogged down in the details in the first MVP revision". They agreed to have it playable first, with rare faults written down and mended after they have played. The rule that even the worst square fits the pace holds for main.
- It is a first version of the final form and no stopgap. Where something is thrown away later, it stands behind the seam that the final part will fill.
- The branch task/new-ground is main with task/facet-body and task/map-squares merged in.

## Next
Three lines are built side by side by `PLAN.md` on task/new-ground: the world and the server (task/new-ground), the drawing (task/new-ground-draw), the player's own prediction with digging and building (task/new-ground-body). The server's line is built and reviewed, but for how a hunter finds walls and doors on facets. When the drawing's second commit is in, it is joined to the server's line, main is merged in, and the owner is told how to start it. Main is merged in again after each merge of milestone/horde, whose changes to how zombies walk meet the same code.

What the reviews leave for later is one list, `gpc21:/opt/coding/share/mork/new-ground/before-main.md`, which moves into `PLAN.md` when the lines are joined.

## Evidence

## Harvest
- [ ] perf: what the ground costs in play on the reference machine, beside today's, before anything of it comes to main
