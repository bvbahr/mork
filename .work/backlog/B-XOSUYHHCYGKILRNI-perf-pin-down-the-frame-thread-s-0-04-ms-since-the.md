---
created: 2026-12-11
---

# B-XOSUYHHCYGKILRNI Perf: pin down the frame thread's 0.04 ms since the never-darker check

## Why
With the never-darker check merged, the standing frame run's frame thread costs about 0.04 ms more in the mean on the reference machine, inside its p99 spread: the thread's mean 1.58–1.66 ms against the merge base's 1.53–1.61, its p99 3.33–3.74 against 3.49–3.87, and the draw system's mean 173–182 µs against the merge base's 166–170 over five interleaved rounds, and the same in every sequence against that base since the check's client half (c69b693a). The GPU is unchanged. The lead filed it rather than pin it down before merge.

## Notes
- From task/check (U-FBJNSHRLHO5E46EF), criterion 5; its rounds are in that unit's closed STATE (`dev-proc dig U-FBJNSHRLHO5E46EF`).
- Candidates: the second pipeline kept per world stage, the settle epoch's counting per frame, the check state the frame loop reads; L-TREXIWCPV5R5QWPQ says how far the thread's p99 moves between rounds.
- task/cave-fog (U-FCCEKJST2FFYWIZF) saw it again against a base that has the check, with only a fragment shader changed: the frame thread's mean 1.66–1.69 ms against the merge base 82180da1's 1.61–1.64 over three interleaved rounds of the standing frame run, its p99 within spread (3.23–3.58 against 3.20–3.49). A shader-only change does not explain it, so it is a sign that the gap follows the run rather than the check's code (`dev-proc dig U-FCCEKJST2FFYWIZF`).
