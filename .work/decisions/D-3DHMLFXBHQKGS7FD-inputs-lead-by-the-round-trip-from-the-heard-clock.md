---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - changing the input lead or the stamp schedule
  - smoothing or measuring corrections of the own pose
refs:
  - core/src/predict.rs#lead_ticks
  - core/src/predict.rs#claim
  - core/src/predict.rs#rebase
  - core/src/shared.rs#publish_rtt
---

# D-3DHMLFXBHQKGS7FD Inputs lead by the round trip from the heard clock; a correction is compared at the shown horizon and snapped, never blended

## Context
An input must reach the server before the tick it is stamped for. The client hears the server's clock (D-GYSU6IRHWRKW2AAF) a trip late and its input takes another trip back. A replay that disagrees with what was shown must be corrected somehow.

## Decision
- For each new clock heard, the input is stamped once, `1 + floor(rtt * hz)` ticks ahead, the round trip being the transport's smoothed one, cut to the server's allowed lead; a shrinking lead waits, a growing one leaves a gap, and nothing is ever stamped at or before an earlier target.
- A correction is measured by replaying to the horizon last shown and comparing there, and the shown pose snaps to the replay with no blend.

## Why
- The heard clock is already a trip old, so a lead that covers only the trip back arrives late on a slow link; the first tick beyond a whole round trip keeps one tick ahead on a LAN.
- The transport's round trip excludes the lead the client chose and the server's own stalls, which a send-to-applied measure would count.
- Comparing successive rendered poses counts normal travel as error; only the same horizon tells a correction from a step.
- A blended pose can pass through a wall the replay stops at, putting the eye inside it; the corrections measured are sub-millimetre (route at rtt-100, p95 under a quarter millimetre), so a snap does not show.

## Consequences
- L-A7M3MVIYH64DNZCV and D-HR6SQVUPUB32GVK5 hold as written with the walk predicted.
- The visible tail is the rare correction a lost upstream packet makes at a key change (0.236 m, two bases in a thousand at rtt-100); the owner played it and judged the walk good overall (2026-12-15).
