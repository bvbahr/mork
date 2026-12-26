---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you change how light is computed, replicated or rendered
  - you add perception or stealth that depends on light
  - you edit terrain above a client's held volume
  - you apply a block edit on the server
  - you add a replicated subject
refs:
  - core/src/world/light.rs#perceived
  - core/src/world/mesh/tests.rs#every_face_is_drawn_once_and_no_darker_than_the_sim_in_front_of_it
  - core/src/replica/check.rs#LightCheck
---

# D-DN5S2O3ILYK6OQWP Light: skylight from an authority-owned column height summary, a sim light model in the core, and rendering never darker than the sim

## Context
Cubic chunks bound what a client holds vertically, yet sky light depends on everything above a point. Light also decides gameplay: the server's perception must know how lit a point is, and a player must never see a place as darker than the game treats it, or hiding becomes a lie. The chunk-light spike measured both on this machine, turd1 and the rob1 reference.

## Decision
- Sky light comes from a versioned per-column height summary that only the authority edits and every replica applies; block light floods within chunks with a cap.
- The core carries a sim light model that answers how lit a point is, flashlight cones included, for server perception.
- Rendering may show a point brighter than the sim, never darker, and a check compares them in every scene a check run shoots.
- Night is black where neither sky light nor a light source reaches (D-XYRAJCMSOPZD7246) and moonlit blue under open sky.

## Why
- A roof far above a client's held volume must still darken it. The summary reaches every replica at about 1 byte per column and a 5–6 byte delta per change, where replicating the voxels above would cost the whole column.
- Making the authority the only writer keeps replicas deterministic: light rebuilt from scratch equals light kept incrementally, under random edits and streaming orders.
- One model in the core, shared by server and client, keeps perception and picture from drifting apart; the check makes drift a test failure instead of a bug report.
- Brighter-than-sim is tolerated because filtering and edges brighten a little; darker would let the picture hide what the game exposes.

## Consequences
- Every light change touches the core model, the shader and the check together.
- A flashlight on an actor is held to less than the third rule: it lights limb by limb, so a pixel may be darker than its own point (D-3X5JCTHQJTKKMLS6).
- The check is the GPU's, in check runs only, on every GPU we measure on and drawn in software in CI; a shader or driver that darkens the light factor it judges fails it, while what a run that does not check draws rests on a product the check does not judge (D-YFHP4XFISQ2KNXGW, which says what is and is not judged). A core test also holds each face's corner levels to the sim's in front of it.
- Unloading came with D-KFVSEX4SLQPSYIIH, and coarse far meshes left occlusion culling unneeded (D-ZNEPML7YU2PGJMU4); the light cost of far terrain is not measured.
