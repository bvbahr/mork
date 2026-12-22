---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - on the impaired link, choosing the flashlight or the glowstick lights the player's own surroundings without waiting for the server, and the own beam points where the player looks
  - a choice the server refuses is taken back, and other players still see only what the server says
  - the owner judges it on the impaired server
  - The design answers D-HAFDQYA55JPRKLSW's reason, that a predicted light must not light ground the server has not put the player near, and the reviewer judges it before code
awaiting: owner
awaiting_since: 2026-12-22
---

# task/own-beam

## Purpose
On a slow link the player's own light is the one thing that still waits for the server, so it reads as broken beside a view and a walk that do not.

## Scope
In: the hand, look and place the player's own carried light is drawn by, on the player's own screen.
Out: what others see, what zombies judge, the protocol, `core/src/predict`, the shaders, a kit that changes in play, and the item shown in a hand.

## Context & constraints
- The picture may be brighter than the sim, never darker (D-DN5S2O3ILYK6OQWP). This unit reads that at the tick an input is for, not at the same instant, which narrows the decision and is the owner's to accept.
- The shown pose, its fallback and its bounds are the walk's prediction (D-HAFDQYA55JPRKLSW); this unit follows them and adds none.
- A restored character's kit may differ from the spawn kit, and the wire tells only the item in the hand.
- `task/ramp-modes` is being built and changes `capi/src/state.rs` and `core/src/replica.rs` as well.

### Origin
Promoted from backlog: B-PHRXRN2O2TTOZLF6 Your flashlight answers at once on a slow link

### Why
On the impaired server the owner found looking and walking good, "other than the '2' flashlight is pretty distinct in its latency" (ladder-play, own-feel, 2026-12-21). The own light is the server's: the choice of slot 2 travels up as an input and the light comes back in the actors' word, and the beam then points where the server last heard the player look, while the view and the walk are shown at once. The comment does not say whether the switch or the trailing beam is what shows; both have the same cause.

### Done-when
- on the impaired link, choosing the flashlight or the glowstick lights the player's own surroundings without waiting for the server, and the own beam points where the player looks
- a choice the server refuses is taken back, and other players still see only what the server says
- the owner judges it on the impaired server

### Notes
- D-HAFDQYA55JPRKLSW leaves a predicted light as a question for the owner, who has now raised it. DESIGN.md answers that decision's reason.
- Reads: capi/src/remotes.rs `show_own`, core/src/predict.rs, client/src/carried.c, client/src/beams.c, D-TKTNTXRXZDPJEZTA (how a hand choice travels).

## Next
Hold: The owner's answer on the review sheet own-light/own-light.ask.json (dert shelf): should your own light follow what you do at once, even before the server has caught up?

- Parts 1 and 2 of DESIGN.md's order of work are built on `task/own-beam-code` and reviewed (own-light/code-review.md on the shelf). One high and one medium are open: a placement heard in part lights the new place by the old word, and a pose that cannot be lit leaves the last light on.
- On an answer that goes ahead: those fixes, then parts 3 and 4, then `glow-beam-own`, `frame-walk` and `frame-beam` on the reference machine against main, and the owner's own play. Nothing of it merges before the answer.

## Evidence
- The delay, by a throwaway probe on the impaired link's settings, 2026-12-22: the table in DESIGN.md. The probe is not kept; the scenario phase in the design replaces it.

## Harvest
- [ ] decision: the own carried light is drawn from the shown pose, the frame's look and the newest hand chosen, a pure time shift; replaces the own-light point of D-HAFDQYA55JPRKLSW and narrows D-DN5S2O3ILYK6OQWP to the tick an input is for, once the owner has answered and judged it
- [ ] learning: on the 100 ms, 2 % link the own light trailed the look by 149 ms and the switch by 168 ms, against 36 and 56 on loopback; at half a turn a second that is a whole half angle of the beam
- [ ] backlog: the unit that lets a kit change in play tells the kit on the wire, as the own light starts from the spawn kit and learns a slot only from an answered choice
