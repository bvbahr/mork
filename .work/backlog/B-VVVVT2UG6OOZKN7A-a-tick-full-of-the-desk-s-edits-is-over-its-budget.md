---
created: 2026-12-22
---

# B-VVVVT2UG6OOZKN7A A tick full of the desk's edits is over its budget, and the scenario that judges it hid that

## Why
The desk takes 24 edits a tick, sized so that a tick of edits which each generate a chunk stays under 8 ms (D-6SOY4R5SXJMLFWWL). The world scenario judges that with rock placed at one height, and 92 of its 288 voxels are rock already. The server skips those, so they cost nothing, and they are the dear ones: a chunk with ground in it costs about twice an open one to generate. With ramp modes the same edits are real ones, and the figure reads what they cost: 346 us an edit instead of 181, 8.3 ms for the average full tick and 12.5 ms at p95 (reference machine, 20261222T011932Z-scenarios). Ramp modes themselves make a real edit 2.3 % dearer (the median of 100 pairs of runs), so what the figure shows was there before them. No tick was missed; only the operator's desk can do this, not a player.

## Done-when
- the desk's phase places a block that is never there already, and says what it judges
- a full tick of the dearest edits holds the tick's budget on the reference machine, or the owner has accepted that it does not

## Notes
- By the measured cost the cap that holds is 15. A lower cap makes everything laid through the desk slower, the test worlds' floors among them, so the suite's time is part of the price.
- The spawn's weight of 23 has to follow a cap below it; the owner accepted that a spawn takes most of a tick's budget.
- The choice is with the owner: sheet desk-tick/desk-tick.ask.json on the shelf (accept 13 ms for this figure, 15 edits a tick, or cheaper edits first)
- held: the desk-tick sheet's one question
- held: desk-tick/desk-tick-2.ask.json on the shelf: a tick full of only the desk's edits measured 13.06, 13.06 and 13.18 ms at p95 on the reference machine (08b07268, 2026-12-22), over the 13 ms the owner allowed; 14 ms, 22 edits a tick, or cheaper edits first
- the owner, 2026-12-23 (desk-tick-2, fewer): 22 edits a tick; U-YF3JPOCRDJZAJSW5 makes the change
