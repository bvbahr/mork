---
status: accepted
date: 2026-12-10
read_if:
  - changing how the own player's strikes or builds are shown, or the last build on the wire
refs:
  - capi/src/state.rs#send_input
  - capi/src/remotes.rs#Remotes
---

# D-XBNNKJR7UBBUIRZK The own player's strike plays from the click; the server's echo of its own build is not played

## Context
An actor's last build travels as state (D-N6QU5CUSP5XM562R), so every client plays others' strikes from the snapshot. The own player's strike, played from the echo, would start a round trip late.

## Decision
The own actor's strike starts at the click: sending the input hands the build to the core, which plays it at once. The server's echo of the own actor's last build is never played; other actors' builds play from the snapshot as before. A build that takes no effect does not swing on: once the server's word shows it was denied, refused or dropped, the own strike is cut short and fades out over the action layer's fade, so the own view ends as the others see it (owner, first-person sheet, cut-swing, 2026-12-10).

## Why
A strike that lags the click by the round trip reads as input lag, and the strike is presentation, not sim (D-276Z5EFVMZJ73CIW), so playing it early changes nothing the server decides.

## Consequences
A build the server denies, refuses or drops starts swinging at the click and is cut short once the server's word arrives, fading out over the action layer's fade.
