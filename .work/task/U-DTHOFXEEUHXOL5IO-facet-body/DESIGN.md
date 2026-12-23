# A body's box on facets

## Cost limits

Written before any of the new step was run, so that no figure of it could shape them.

**256 hunters: the step may add at most 1.3 ms to the tick's CPU p99, over today's step of the same bodies.** The tick's budget is 8 ms p99 on the reference machine. The newest recorded P256 with its burst stands at 5.31 ms there on the performance governor (run 20261223T195613Z-scenario-world), today's step included. That leaves 2.69 ms, and half of it is the most the ground may take: bashing, corpses and the wire of the new ground want the rest. It comes to 5 µs a hunter over today's.

**One player: a step takes at most 15 µs at p99.** The server steps few players, so the bound comes from prediction, which steps again every input the server has not answered. A connection of 250 ms has some 12 of them at 30 Hz. All of them together may take 2 % of a frame at 120 Hz, 0.17 ms. The 2 % is a choice, not a record.

**What disproves them.** Either figure over its limit on the reference machine. Over twice the limit the task stops and goes back to the design: at 2.6 ms the horde has no headroom left at all.
