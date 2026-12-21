---
status: accepted
importance: structural
date: 2026-12-22
read_if:
  - you change how the client's drawn-actor table is sized, or world.remote_actors
  - a content set or a server is to announce more than 256 actors
  - you add or change a decline reason
refs:
  - core/src/content/client.rs#ClientWorldContent
  - core/src/protocol.rs#Decline
  - core/tests/shipped_sets.rs
---

# D-PAK4L33SHA4XJCYR A client that draws a server's actors refuses one that announces more than it can draw

## Context
A base client once drew 15 of the 48 zombies a demo-horde server told it, since its drawn table was sized from its own content. Which actors a client can meet is the server's world, so the table now follows the announcement, up to a most the client declares.

## Decision
The owner (2026-12-17, drive-calls/2026-12-17-drawn-capacity): the most is 256 in base, and a client that draws the server's actors declines a server announcing more, with a reason the player reads. A client that draws none joins. Every set the repo ships announces at most 256, held by a test.

## Why
- An actor the server knows and the client leaves undrawn could hunt a player who cannot see it, so no join may end there. Hiding what does not fit was the smaller change, and was refused for this.
- 256 is the milestone's target and what the bench holds by day and at night. Following the announcement without a bound would make the drawing ceiling and the graphics card's largest image explicit limits with a policy of their own, for frames nobody has measured.
- A bound the server enforces for each client would need it to count every actor a client still holds, which nothing computes.

## Consequences
- The refusal meets only third-party or misconfigured servers. A shipped horde past 256 raises the client's most and its measured frame together.
- The told set and the remotes still follow the announcement; only the drawn table is bounded.
