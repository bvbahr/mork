---
date: 2026-12-23
read_if:
  - you reset or drop what a peer was last heard to say, to keep from asking it again
refs:
  - core/src/replica.rs#Ask
---

# L-ZQKEDGM4CSLO56B2 State forgotten to limit retries takes the order of what was heard with it

## Observation
When a whole chunk the server sent did not build, the replica forgot the server's last word of the chunk, so as not to ask again at once. That word was also what told a late message from a new one. An older digest that came next was taken for news, and the chunk it named, which was outdated, became current again.

## Why it matters
One field held two things: whether to ask, and how new the last word was. Clearing it to stop the asking also cleared the order. The wait before a retry needs a state of its own, and the newest word is kept for as long as the chunk is followed.
