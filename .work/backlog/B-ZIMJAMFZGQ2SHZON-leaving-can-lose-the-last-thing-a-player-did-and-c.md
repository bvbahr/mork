---
created: 2026-12-29
priority: '8'
---

# B-ZIMJAMFZGQ2SHZON Leaving can lose the last thing a player did, and can hang on a server that reads nothing

## Why
Two ways a leaving goes wrong, both older than task/inputs-first, whose coder and review found them (2026-12-29). They were read in the code, and nobody has met them in play.
- The goodbye goes on the control stream and the player's inputs on another. The client writes the inputs first, but the server reads the two streams apart (`carry_inputs` in `server/src/session.rs`) and stops reading inputs once it has the goodbye. So the last thing a player did before leaving, a block placed for one, can be lost.
- A `Disconnect` waits behind the requests for ground queued before it, and the write of the goodbye has no time limit. So a server that is alive but reads nothing from the control stream can hold a player who wants to leave.

## Done-when
- a test in which the goodbye arrives before the last inputs shows that the server still applies them
- a client that leaves a server which reads nothing is out within a fixed time, shown by a test with the clock held

## Notes
- Read further on 2026-12-29, and put off. The sim frees a leaver's seat first thing in a tick and empties its queue of inputs (`vacate_seat` in `server/src/sim.rs`), so what is lost is what the player did in about the last tick, 33 ms, before leaving. The owner has chosen since that a character is gone at once as its player leaves (2026-12-30), and slice/away does not touch this, so both halves are to be done here. The second needs a server that lives and answers nothing; the client's queue before a `Disconnect` holds at most 256 requests.
