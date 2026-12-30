---
date: 2026-12-25
read_if:
  - you work out on the client where another actor stands, falls or is stopped, from the world it holds
refs:
  - capi/src/remotes.rs#carry_fallen
---

# L-2FZOLKYEPH4L2XVV Ask the ground about an actor from the place it was told, never about the drawn body

## Observation
A zombie dropping off a ledge was drawn dipping under the ground. Four designs tried to stop the drawn body at the ground, and each stopped it on ground the actor never touched: a floor it had passed, a platform beside its fall, a wall it had cleared. The drawn body lags behind the actor by the easing, so at any moment it stands somewhere the actor is not. The fifth lets the place the actor was told fall on by itself against the ground, and only draws the height that comes out.

## Why it matters
Where an actor goes or falls is a question about the actor. Asked at the drawn body it gives an answer that is right for a body nobody has. How the drawn body then gets to that way is another question, and one about the drawn body: whether a new block lies between the two depends on where it is drawn (L-2QHUYKA4PB3D2EXH). Holding the body out of the ground on that way was tried once more, by moving it as a box towards the actor (task/falls-against-walls, 44489efb4), and taken out again: it stayed on the far side of a wall that had come in late, stalled at an edge its actor had left, and each rule for letting it go of ground the actor had passed let it into other ground. A body that cuts a corner while it closes a small gap is the lesser fault.
