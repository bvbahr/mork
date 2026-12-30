---
created: 2026-12-29
---

# B-K5ISNCRRCVVEWW25 Three server tests fail on a host at load 100 with nothing wrong

## Why
On the build host at a load of about 100 three server tests failed on 2026-12-29 that each pass alone: `walk::the_same_inputs_take_every_seat_to_the_same_place` ("an input missed its tick or was sent too early", 5 where 0 is asked), the world's `viewer` (60 s for the view distance to open) and `allocation::steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` (60 s for the hunter to arrive). The suite says that a loaded run tests robustness (D-4DCUEZRCVRYPM5K4), so a load that only slows things down should fail none of them. The first counts an input that missed its tick as a fault, which a client that isn't scheduled in time makes true with nothing wrong.

## Done-when
- The walk test tells inputs that were late because its own client wasn't run from those the game made late, or is held to no wall time
- It is known for the other two whether 60 s was only too short at that load or something waits that shouldn't

## Notes
TODO
