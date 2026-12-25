# Plan

It starts once slice/tiers and slice/bashing have their code on main. The owner's four answers are in DESIGN.md. Each step merges and leaves the game playable. The base game has no hordes in this slice. They stand in the demo set.

Sizes are against each other: step 3 is 2.

## Steps
- [ ] 1. **Hordes stand in a new world, and come out** [5]. The table, seeds from content, coming out by the rule, waiting and widening, saving, the lines in the server's report, and a demo set. The save's format changes here and only here, so the fields of steps 2 and 3 go in now.
   - *The demo's first horde* has a fixed place, 250 m from the start on open ground, and stays there until step 3. So the owner meets it every time. The other 19 are drawn from the seed, 8 to 96 in each.
   - *To start afresh:* the demo server is started with an empty data folder, as the horde demo is today. Until step 2 those that are out stay out, so this is also how to empty a full table. README.md says both.
   - *Measured before it merges,* on the reference machine: the bounded pass by itself, on cold ground far apart, on blocked ground, and with every spot refused before its first read. The limits are written before the run.
   - *The owner sees:* they walk to a horde that nobody placed about them, and judge how zombies turn up at 96 m.
- [ ] 2. **Those left behind fold** [2]. The looks once a second, back into their own horde or one near by, a line of their own, and staying live where none of that will do. *The owner sees:* they walk away, wait, and come back to as many as they left.
- [ ] 3. **Hordes travel** [2]. Trips about a home, rests, the empty server, and live zombies that keep to their horde. *The owner sees:* they stand still, and one goes past and is gone.
- [ ] 4. **The gate** [2]. The world scenario's phases under "Costs" and "Tests" in DESIGN.md, on the reference machine, with their limits written before the first run.
   - *Judged, with the crowd live:* every tick on which a try was made. Ticks that placed one and ticks that refused every try are reported apart, at least 1,000 of each.
   - *The refused ones* come from the phase with no legal ground. It keeps a few slots free, and its ground is read before it is refused.

Not planned: coming out nearer, behind hills and walls. The owner chose only outside the reach (2026-12-25). If they ask for it after playing, it is a step of its own [3] and repeats step 4.

**With the map.** If slice/faceted-ground's generator lands first, step 3 asks it for goals from the start. If it lands later, that is a step of its own [2]: goals and seeds at places, heights at a spot, waiting for squares, and the distances in content.

## Children
One task a step, coded by the coder role and reviewed by the reviewer role. Step 1 may split where seeding and saving end and coming out begins.

## Verification
- *Meeting one, and the rule about 96 m*: the owner plays step 1 on the demo server. The test on every placement stands behind it, and the scenario's two tests of what is first drawn: crossing the edge on foot, and joining.
- *As many as before*: steps 2 and 3, by the report, by the test that counts on every tick, and by the one at the full sum.
- *Restart and kill*: the tests that save and start afresh, and one killed server in the scenario.
- *Empty and stopped server*: the module test, and the demo world left overnight.
- *Legal places*: the tests over houses, under overhangs, with no ground, and by changed ground.
- *8 ms*: step 4.
- *The same every time*: the test of two runs, one with slow workers and one with periods skipped.
