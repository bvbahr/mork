---
status: accepted
importance: structural
date: 2026-12-31
read_if:
  - you add a physics body, a vehicle or anything that falls or tumbles
  - you choose or change a physics engine, its precision or its settings
  - you touch the ground's colliders
refs:
---

# D-SELCD3GEJU4FD2IF Vehicles and loose bodies run on Jolt, with places in 64 bits

## Context
Cars, loose things and wrecks need a physics engine. Rapier and Jolt went through the same strikes and loads in a probe that is never merged (branches task/engine-choice at 5776526b8 and task/engine-jolt at e17e95878; tables in `vehicles/two-engines.md` on the shelf). Neither passed all that was asked: Rapier takes too much time, Jolt has faults that Rapier doesn't. The rule of 2026-12-30 was that Jolt comes in only if it passes every test. The owner gave that rule up on 2026-12-31 (sheet `vehicles/engine/engine.ask.json`, answer `jolt-64`: "Jolt now, in 64-bit, faults and all").

## Decision
Physics bodies run on Jolt, built with places in 64-bit numbers, inside the server alone. Nothing is built on it before the rest of the gate is passed: meetings of two cars and restarts from a save within bounds written beforehand, memory measured for the named exception, a chunk's colliders built off the tick, and a server with it for every platform that ships. If one of these fails, the choice goes back to the owner.

## Why
- Time. With eight cars moving, Jolt takes 0.38 ms a tick in the middle on the reference machine and Rapier 0.87; the longest tick of a car driven into 64 crates is 2.0 against 3.9 ms, at worst 8.1. The hardest siege alone fills 7.5 to 7.8 of the tick's 8 ms, so what physics takes decides whether both fit.
- At the speeds people drive it judges more crashes right: 10 wrong of 5,780 at 8.9 m/s, Rapier 61.
- 64 bits and not 32: in both engines some starts go wrong in 32 bits alone and others in 64 alone, so 32 bits don't hold as well in every case, which is what the owner asked of them. Jolt keeps the places in 64 bits, not the speeds.

## Consequences
- Accepted by the owner, and no reason to call a test failed: a crate that falls onto a lone thin panel at 30 m/s goes through it (95 of 256 tries); a wheel sliding over flat ground leaves its line by up to 19 mm; in a pile-up things sink more than 5 cm into the ground for a while. No other fault is accepted by this.
- The ground must be the parts of one compound body: Jolt smooths the edges between pieces only within one body, and cars are thrown at the borders of chunks that are bodies of their own.
- Jolt is C++. The server's build gets a C++ library for every platform, and a boundary of our own around it.
- It asks for memory in play, so it needs the named and measured exception of D-PSG42SGCEEZ762OS, and D-NQZOY45L24TQMRQ7 must name it before a step of it runs in the server's tick.
- It wakes no sleeping body when the ground under it changes: whoever edits the ground does.
