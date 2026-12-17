---
status: accepted
date: 2026-12-15
read_if:
  - you change the nightfall test set's day or a night test's phases
  - the nightfall test waits a game day before it watches dusk
  - a night test needs a dark sky for longer than a dusk takes
refs:
  - content/sets/test-nightfall.content.ts
  - server/tests/night.rs#night_falls_on_the_servers_clock
  - server/tests/night.rs#a_watchers_frames_allocate_nothing_while_a_carrier_walks_across_a_load_and_a_release
  - server/tests/night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt
  - server/tests/night.rs#nightlong_day
  - server/tests/support/mod.rs#start_server_under
---

# D-NJDIHCU5LENP2WW6 The nightfall test set's day is two alike halves; the dusk is watched on the live clock and the hunt under a sky that stays dark

## Context
Night falls at tick 150, five seconds after the server's start, and a test that asserted its clients were joined and set up before then asserted the host's speed: CI's runner, with the heavier world scenarios beside, needed more than 150 ticks where an idle host needs 19 (main's CI, 2026-12-17). The server's clock runs on from its start and repeats the day.

The night hunt's five phases then ran inside the live night, each asserting it ended before the dark ended: a host that joined, walked and observed slowly failed a correct game (review 64, finding 3).

## Decision
The set's overlay authors a day of two halves alike, each a dusk of two game hours from its noon, a night and a dawn. The dusk test watches the next dusk it can see whole on the server's own clock: once set up, it takes the current half's if the watch still fits before nightfall, and waits for the next half's otherwise, asserting the halves alike.

The dusk is watched in the walking-light scenario of the night binary, whose watcher and carrier already live on the set's own day, before that scenario's counted frames: its allocation baseline is taken after the dusk, with the carrier standing. The glowstick, hand and hunt phases share one server whose day is the set's night at every phase, so its sky is dark at every tick and no phase has a window to end inside.

## Why
Choosing the dusk from where the client's clock is leaves no assertion about how fast it got there (D-XZPKTZAKR3B25SHE), and two halves keep a missed dusk's wait to half a day, 30 s, as `game_time_factor` stops at 1440 (a whole missed day, 60 s, broke CI's hold, 2026-12-17). The hunt needs darkness, not a dusk: separating the two takes the host's speed out of the hunt, where a longer authored night only moved the deadline and lengthened the dusk's wait.

## Consequences
The dark server and the live one are the two the night binary already needed, so the separation adds no server: the dusk's wait, up to half a day, sits in the walking-light scenario, which has nothing else to wait for. A second server for the hunt alone was tried first (the night test took 54.6 s of the measured suite's 144 s, 2026-12-17, against about 20 s before) and review 65 (finding 2) moved the dusk instead. The night's length in the overlay no longer bounds any test.
