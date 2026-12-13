# What persist's tracer taught about the big picture

Slice/persist's tracer (storage and playable, tasks 1–2 of U-HKUYPFM3MGI22KKB) merged at 7697d78e and is on the demo server at ccc26dd1. The direction review that followed is `/opt/coding/share/mork/agent-herder/mork.direction-review-persist.01M9R133RXC32MP89RSW7D5AXM.6.md`.

- **A world's identity is its history, not only its seed.** A matching generated seed no longer says two worlds are the same: edits, characters, surviving mobs and time make the world. Everything that restores later (prediction's rejoin, horde's offline mobs) starts from the saved state, never from regeneration.
- **Creation and restoration are different moments.** Content mobs are placed when a world is created and never again, so a restart keeps what players changed. Defaults that are re-applied on every start would quietly undo play.
- **A checkpoint is one boundary across everything.** Terrain, characters, mobs and the clock are cut together, so a restart sees one consistent moment. Mixing pieces from different cuts is the failure to design against.
- **Durability is measured from the confirmed cut.** How much play can be lost counts from the last publication that was confirmed, not from the last write that seemed to succeed. That is why a failed write gets one retry inside the same minute and then stops play: the owner chose to lose the session rather than keep playing beyond what is saved.
- **Terminal paths need the same care as the hot path.** A blocked error stream or a slow write can keep a failed process alive, and so can supervision that ends too early. The review rounds found more there than in the happy path.

**After the tracer:** persist's tasks 3–5 (fault proof, a full character table, the measured capture) and predicted walking proceed side by side.
