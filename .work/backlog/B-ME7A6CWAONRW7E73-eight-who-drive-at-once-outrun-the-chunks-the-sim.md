---
created: 2026-12-29
---

# B-ME7A6CWAONRW7E73 Eight who drive at once outrun the chunks the sim takes in

## Why
Eight players who drive at 20 m/s in different directions wait about 24 % of their ticks (361 halts in `driver_halts::bench`, the longest 17 ticks) and get along at 14.8 to 15.9 m/s (gpc21, 2026-12-29). One driver needs about 3.2 chunk loads a tick and the sim takes in six for everyone, so this is the loads themselves, not a rule that waits for too much: on every tick waited, a chunk the step reads was missing. One and two drivers, two beside players who come back, and eight walkers wait on no tick. With so many no column tops get loaded either, so the sim works out standing plants on its own thread at each step.

Levers, none built: the step's box holds the look for a ladder, 5 m each way, though it is read only on a grab, so it often spans 12 to 18 chunks; loads ordered by how soon each is needed; a higher cap, which stops helping near 7.5 a tick because of `loads_in_flight` 16, and costs the siege's tick, which is at 7.7 of 8 ms.

## Done-when
- It is decided how many who drive at once the game is made for, and that many wait on no tick in `driver_halts::bench`, with the tick inside its budget on the reference machine

## Notes
- Owner, 2026-12-30 (sheet vehicles-and-light, how-many = four-eight): the aim is four players who drive at once. Two were fine; four were never measured, so driver_halts::bench with four comes first. It has to be done before the first car closes.
