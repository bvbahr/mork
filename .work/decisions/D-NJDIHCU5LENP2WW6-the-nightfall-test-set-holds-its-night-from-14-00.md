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

# D-NJDIHCU5LENP2WW6 The nightfall test set holds its night from 14:00 to 10:00; a night test watches the next whole dusk

## Context
With a single night phase at 14:00, the day interpolates back toward noon as soon as night is reached, so open sky sat below `seen_from_level` 4 for some 9 s of wall time: too short for night hunt phases with joins and walks.

Night falls at tick 150, five seconds after the server's start, and a test that asserted its clients were joined and set up before then asserted the host's speed: CI's runner, with the heavier world scenarios beside, needed more than 150 ticks where an idle host needs 19 (main's CI, 2026-12-17). The server's clock runs on from its start and repeats the day.

## Decision
The set's overlay authors a second night phase at 10:00 at the night's level, so night holds from 14:00 to 10:00. A night test derives its window from `Day::sky_at` and the threshold, and each phase checks it ended inside the window.

A night test watches the next dusk it can see whole: once set up, it takes today's if the watched window and a few ticks still fit before nightfall, and waits for the next game day's otherwise, deriving nightfall and the dark window from that day's start. A slow host waits a minute longer; none fails for it.

## Why
An authored plateau on the set's own clock needs no new server option and keeps one time control for every night test. Deriving the window rather than trusting a figure makes a slow host fail by name instead of running into dawn. Choosing the dusk from where the client's clock is leaves no assertion about how fast it got there (D-XZPKTZAKR3B25SHE).

## Consequences
If the night phases outgrow the plateau on a loaded host, the remedy is a longer plateau in the overlay; the other night tests read neither its length nor its level. The test relies on the day starting at the sky's fall, which it asserts.
