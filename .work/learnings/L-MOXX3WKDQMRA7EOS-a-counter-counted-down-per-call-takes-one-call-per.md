---
date: 2026-12-15
read_if:
  - telling the replica an actor's light, or any per-item counted call in the pump
refs:
  - capi/src/state.rs#show_own_word
  - capi/tests/c_api.rs#a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit
---

# L-MOXX3WKDQMRA7EOS A counter counted down per call takes one call per item; a second call fails only when a pump ends mid-frame

## Observation
The replica counts a frame's actors down, one for each light told. The pump told the own actor's light a second time when it showed the own word, so a pump that ended inside a frame returned early or used up another actor's place, and that actor's light went out.

## Why it matters
A counter the callee counts down per call takes exactly one call per item; a second, later call for the same item fails only when a pump ends mid-frame, which a test has to provoke (one event a pump).
