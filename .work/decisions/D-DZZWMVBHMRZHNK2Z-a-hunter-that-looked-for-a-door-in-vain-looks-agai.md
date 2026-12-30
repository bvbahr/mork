---
status: accepted
importance: structural
date: 2026-12-30
read_if:
  - you change how often a hunter looks for a door, or what it answers between looks
  - you look for what a siege costs the server's tick
refs:
  - server/src/spacing/door.rs#LOOK_EVERY
  - server/src/spacing/door.rs#Rest
---

# D-DZZWMVBHMRZHNK2Z A hunter that looked for a door in vain looks again on the third tick

## Context
Something that stops a hunter without routes has it look along that wall for a door beside it (D-DWQJH3EAM7R2VTTS). The look is most of what such a hunter costs, and nearly every one finds nothing. In a wood a trunk stops hunters as a wall does, and a siege there went over the server's tick.

## Decision
A hunter whose look led to no step looks again only on the third tick it stands, and answers in between as it did at that look, unless its goal went far. The first look comes at once when something stops it, and a door it holds on to is judged on every tick.

## Why
- It takes away the most common work, the look in vain, and leaves the judgement of doors as it is. Cheaper looks were tried beside it: they need more state in the walk itself, and weren't needed.
- Three ticks are a tenth of a second, in which a hunter goes less than the width of a door. Packs at doors get in as many and as soon as when each looks on every tick; longer waits weren't needed.
- The answer "the opening lies past my goal" is kept between looks, since the pack's push depends on it and would come and go otherwise.

## Consequences
- A door that opens beside a waiting hunter is found up to two ticks later.
- Hunters stopped at the same tick look at the same tick, so a horde that reaches a wall all at once saves nothing on that tick.
- Packs that break their way in where there is no door get past as many and no later.
