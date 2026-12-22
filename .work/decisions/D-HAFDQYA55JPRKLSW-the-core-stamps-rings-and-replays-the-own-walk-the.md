---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - changing how the client stamps, sends or predicts its own walk
  - moving logic between the C walk and the core
  - the own light or the step lag under prediction
refs:
  - capi/src/state.rs#walk
  - capi/src/walking.rs#Walking
  - client/src/walk.c#walk_step
  - capi/src/remotes.rs#show_own
---

# D-HAFDQYA55JPRKLSW The core stamps, rings and replays the own walk; the C walk supplies controls, the step lag follows the pose shown, the own light the server's

## Context
Predicting the own walk (slice predict-walk) needs a stamp for each input, a ring of the inputs sent, a replay from the server's word and a pose to show. The C walk used to stamp inputs itself, one tick after the last clock heard, and the camera, the own body, the step lag and the own carried light all read the server's pose.

## Decision
- The core owns the stamp schedule, the input ring and the replay; one generated call takes the frame's controls and answers whether an input was sent, skipped or found the queue full (`mork_core_walk`).
- The C walk holds only what a turn that sent nothing would otherwise lose (a build, a hand, a mode asked), and supplies controls; it does no tick arithmetic.
- The step lag follows the pose shown: a climb shown ahead of the server's word lags the eye once, and the word that later tells of it adds none.
- The own carried light stays at the server's pose, look and hand (the owner, own-light-lag = accept-tracer; asked again after play on the slow link, own-light = as-today, 2026-12-22). It is not predicted.

## Why
- The schedule, the replay and the pilot's due rule are one piece of arithmetic on both peers (D-EXHBTKQYWWCHTYMC); split across C and Rust they would drift, and only the core can test them against the server's own step.
- A turn that sends nothing must not lose the one-shots the player asked for in it, and only the C walk knows what those are; the core never sees a choice that was not sent.
- A lag taken from the server's word would lift the eye a second time when the echo of a predicted climb arrives.
- A predicted light would light terrain the server has not yet put the player near, and zombies judge only what the server knows: the player could be seen by a light their own screen no longer shows. On the 100 ms, 2 % link the light trails the look by 149 ms and a switch by 168 ms, against 36 and 56 on loopback. The owner was told both and kept the wait; a design and two of its four parts were built and dropped (task/own-beam, U-OWJ7KIOLKJZPX46J).

## Consequences
- A scripted client walks through the same call as the windowed one, so scenarios exercise the production path.
- An explicit stamp (`send_input`) stays for protocol tests and records through the same enqueue.
