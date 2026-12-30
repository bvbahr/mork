---
created: 2026-12-29
---

# B-IYDUOMD62FQARRVR Check a server's buildings off the join's path, or only once

## Why
A client checks a server's buildings on its way in. The dearest file that passes takes up to 2.7 s on an i7-4790, and the player waits for all of it, at every join. Our own sets take 10 to 15 ms, so only sets of others would show it.

## Done-when
- The checking of a server's buildings adds no more than 0.5 s to a join with the dearest file that passes, or a file once checked isn't checked again: in parallel, off the join's path, or by keeping the verdict by the payload's hash

## Notes
- 2026-12-29: the walk over a variant's grid is 2.5 times as fast since task/suite-room (17.7 to 6.9 ms for the base plans on an i5-7500). The dearest file that passes hasn't been timed again.
