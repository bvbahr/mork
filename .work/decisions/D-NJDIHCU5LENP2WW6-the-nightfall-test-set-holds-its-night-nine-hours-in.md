---
status: accepted
date: 2026-12-15
read_if:
  - you change the nightfall test set's day or a night test's phases
  - the nightfall test waits a game day before it watches dusk
refs:
  - content/sets/test-nightfall.content.ts
  - server/tests/night.rs#dark_window
  - server/tests/night.rs#night_falls_on_the_servers_clock
---

# D-NJDIHCU5LENP2WW6 The nightfall test set holds its night nine hours in a day of two halves; a night test watches the next whole dusk

## Context
With a single night phase at 14:00, the day interpolates back toward noon as soon as night is reached, so open sky sat below `seen_from_level` 4 for some 9 s of wall time: too short for night hunt phases with joins and walks.

Night falls at tick 150, five seconds after the server's start, and a test that asserted its clients were joined and set up before then asserted the host's speed: CI's runner, with the heavier world scenarios beside, needed more than 150 ticks where an idle host needs 19 (main's CI, 2026-12-17). The server's clock runs on from its start and repeats the day.

## Decision
The set's overlay authors a day of two halves alike, each a dusk of two game hours from its noon (night at 14:00 and at 02:00), a night of nine hours (to 23:00 and 11:00) and a dawn of one. A night test derives its window from `Day::sky_at` and the threshold, and each phase checks it ended inside the window.

A night test watches the next dusk it can see whole: once set up, it takes the current half's if the watched window and a few ticks still fit before nightfall, and waits for the next half's otherwise, deriving nightfall and the dark window from that half's start, and asserting the halves alike. A slow host waits up to half a day, 30 s, longer; none fails for it.

## Why
An authored plateau on the set's own clock needs no new server option and keeps one time control for every night test. Deriving the window rather than trusting a figure makes a slow host fail by name instead of running into dawn. Choosing the dusk from where the client's clock is leaves no assertion about how fast it got there (D-XZPKTZAKR3B25SHE).

Two halves, as `game_time_factor` stops at 1440 (a day is a minute at the least): a dusk missed on a slow host cost a day, 60 s, which made the test the suite's long pole on CI (79 s, 2026-12-17) and broke its hold. The night of nine hours, 22 s, is what the hunt phases (14 s on CI) need and a dusk of five seconds what the watch needs, so the half cannot be much shorter.

## Consequences
If the night phases outgrow the night on a loaded host, the remedy is a longer night in the overlay, which lengthens a missed dusk's wait; the other night tests read neither its length nor its level. The test relies on the day starting at the sky's fall, which it asserts.
