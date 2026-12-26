# Plan

It starts once slice/tiers and slice/bashing have their code on main. The owner's four answers are in DESIGN.md. Each step merges and leaves the game playable. The base game has no hordes in this slice. They stand in the demo set.

Sizes are against each other: step 3 is 2.

## Steps
- [x] 1a. **Hordes stand in a new world** [2]. task/horde-table (U-TCRCVR6GRVWY3DEU), on main with 48567f3ce. The table, what content says of it and what it refuses, seeds, saving, the horde's number on each live zombie, the lines in the server's report. Nothing comes out yet, so there is nothing to see. The save's format changes here, so the fields of steps 1b, 2 and 3 go in now. (It changed once more in 1b, to 5: whose turn it is among the hordes has to be saved, or a restart gives other places. Steps 2 and 3 leave it alone.)
- [x] 1b. **They come out** [3]. task/horde-come-out (U-LBVJNB4KJ6E7O6NP), on main with d1cab222d; the unit stays open until the owner has met one. Coming out by the rule, waiting and widening, and a demo set.
   - *The demo's first horde* has a fixed place, 250 m from the start on open ground, and stays there until step 3. So the owner meets it every time. The other 19 are drawn from the seed, 8 to 96 in each.
   - *To start afresh:* the demo server is started with an empty data folder, as the horde demo is today. Until step 2 those that are out stay out, so this is also how to empty a full table. README.md says both.
   - *Measured before it merges,* on the reference machine: the bounded pass by itself, on cold ground far apart, on blocked ground, and with every spot refused before its first read. The limits are written before the run.
   - *The owner sees:* they walk to a horde that nobody placed about them, and judge how zombies turn up at 96 m.
- [x] 2. **Those left behind fold** [2]. task/horde-fold (U-M2PIULBUS7FBKHEV), on main with ce67c916c; the unit stays open until the owner has left a horde and come back. The looks once a second, back into their own horde or one near by, a line of their own, and staying live where none of that will do. *The owner sees:* they walk away, wait, and come back to as many as they left.
- [x] 3. **Hordes travel** [2]. task/horde-travel (U-GDEXE25B2UO4OCDZ), on main with 8b04dbba3; the unit stays open until the owner has seen one come and go. Trips about a home, rests, the empty server, and live zombies that keep to their horde. *The owner sees:* they stand still, and one goes past and is gone.
- [x] 4. **The gate** [2]. task/horde-gate (U-X47IRIN7LWA45W7D), on main with 318951ee5 and closed. The world scenario's phases under "Costs" and "Tests" in DESIGN.md, on the reference machine, with their limits written before the first run.
   - *Judged, with the crowd live:* every tick on which a try was made. Ticks that placed one and ticks that refused every try are reported apart, at least 1,000 of each.
   - *The refused ones* come from the phase with no legal ground. It keeps a few slots free, and its ground is read before it is refused.

Not planned: coming out nearer, behind hills and walls. The owner chose only outside the reach (2026-12-25). If they ask for it after playing, it is a step of its own [3] and repeats step 4.

**With the map.** If slice/faceted-ground's generator lands first, step 3 asks it for goals from the start. If it lands later, that is a step of its own [2]: goals and seeds at places, heights at a spot, waiting for squares, and the distances in content.

## Children
One task a step, coded by the coder role and reviewed by the reviewer role.

## Verification
- *Meeting one, and the rule about 96 m*: the owner plays step 1b on the demo server. The test on every placement stands behind it, and the scenario's two tests of what is first drawn: crossing the edge at walking pace, and joining.
- *As many as before*: steps 2 and 3, by the report, by the test that counts on every tick, and by the one at the full sum.
- *Restart and kill*: the tests that save and start afresh, and in the scenario a server started from the save another wrote while it ran.
- *Empty and stopped server*: the module test, and the demo world left overnight.
- *Legal places*: the tests over houses, under overhangs, with no ground, and by changed ground.
- *8 ms*: step 4.
- *The same every time*: the test of two runs, one with slow workers and one with periods skipped.
