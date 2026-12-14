---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - changing how the own player's strikes or builds are shown, or the last build on the wire
refs:
  - capi/src/state.rs#enqueue
  - capi/src/state.rs#CoreApi::walk
  - capi/src/state.rs#CoreApi::hear_build_outcome
  - capi/src/remotes.rs#Remotes
  - core/src/predict/builds.rs#Builds::commit_first_judgements
---

# D-XBNNKJR7UBBUIRZK The own player's strike plays from the click; the server's echo of its own build is not played

## Context
An actor's last build travels as state (D-N6QU5CUSP5XM562R), so every client plays others' strikes from the snapshot. The own player's strike, played from the echo, would start a round trip late.

## Decision
For a tracked predicted build, the own actor's strike follows its first judgement: it starts when first judged to land or unjudged, and does not start at send when judged denied (an untracked build sent with no world held still starts at send). The server's echo of the own actor's last build is never played; other actors' builds play from the snapshot as before. Once the server's `Event::BuildOutcome` arrives, a landed outcome keeps the strike playing and any non-landing outcome (denied, unstored, refused or dropped) cuts it short to fade out over the action layer's fade, so the own view ends as the others see it (owner, first-person sheet, cut-swing, 2026-12-10).

## Why
A strike that lags the click by the round trip reads as input lag, and the strike is presentation, not sim (D-276Z5EFVMZJ73CIW), so playing it early changes nothing the server decides.

## Consequences
A tracked build judged denied starts no strike at send; a build that plays on a landed or unjudged first judgement (or untracked at send) is kept on a landed `Event::BuildOutcome` and cut short on a non-landing outcome, fading out over the action layer's fade.
