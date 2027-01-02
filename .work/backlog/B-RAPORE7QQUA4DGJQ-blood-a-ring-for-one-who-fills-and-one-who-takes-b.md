---
created: 2027-01-02
---

# B-RAPORE7QQUA4DGJQ Blood: a ring for one who fills and one who takes before the network uses the sim, and the shape of its pool

## Why
The port's server hands values between its tick and its other threads through the channel of Blood's std (`blood/server/ring.blood` on `port/blood`). That channel makes the tick wait where the other side has claimed a slot and lost its processor before it was done: 16 ms at worst in the review's test, on a processor shared with two busy programs, and nothing without them. The Rust's rings have one who fills and one who takes, and no such wait. Until the network runs, no thread outside the server's own fills a ring, so it costs nothing yet. With the network, a player's packet could hold up everyone's tick.

The pool beside the tick has a shape of its own to settle with it, since loading and sending chunks is what it is for: it is one queue for every kind of job, so a load can't pass answers that wait, nobody can wait for one job, answers come back only through the sim, and its threads have no room of their own to work in. It also has several threads at one end of each ring, which a ring for one and one doesn't serve, unless each thread gets a pair.

## Done-when
- A ring for one who fills and one who takes stands behind `server.ring.new`, and a test holds that neither side waits for the other when that one stops in the middle of a value.
- The rings from and to each client, and to the network's thread, are of that kind before the network's rung ends.
- The brief for loading and holding chunks says which of the pool's four limits it lifts, and how its rings are then made. It also says what a stop signal does while a world loads, as the server hears none before its first tick is done.

## Notes
TODO
