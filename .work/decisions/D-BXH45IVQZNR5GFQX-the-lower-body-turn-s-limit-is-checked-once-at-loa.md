---
status: accepted
date: 2026-12-10
read_if:
  - you change the doll's lower-body turn or add a runtime joint-limit layer
refs:
  - core/src/actors/doll.rs#read_lower_body
  - core/src/actors/compose.rs#turn_lower_body
---

# D-BXH45IVQZNR5GFQX The lower-body turn's limit is checked once, at load, against the counter bone's twist

## Context
A doll's lower body turns toward travel within a yaw limit, the counter bone turning the body above back onto the facing (task/locomotion).

## Decision
The lower-body turn checks its limit once, at load, against the counter bone's twist; locomotion adds no runtime joint-limit layer.

## Why
Content that fits at load cannot exceed the joint at run time, so a per-frame clamp would only cost. A joint's order is the joint's own (`rig::Joint::pronates`), which the load check, reading only the twist limit, does not need.

## Consequences
- A rig whose counter bone cannot twist through `lower_body.yaw_limit_degrees` is refused at load, naming the figure.
- A runtime source of yaw past the content limit (none today) would need its own clamp.
