# Plan: milestone/vehicles

What is left after the new ground: bodies that tumble, a car, a slope a player builds, and lying prone. The numbers 1 to 6 are the milestone's
success criteria in STATE.md, in their order. Criterion 1 is done but for slice/faceted-ground's last task.

The load to test with (the owner, 2026-12-30): four players driving, eight cars moving in all, 16 things tumbling, 64 lying about. Below, **the full load** means all of
these at once. It is no promise yet of what the game will hold. The 1.5 ms of the tick for it is the lead's aim, not a limit of the owner's: the owner's are 8 ms for 99 of
100 whole ticks, and 10 in the dearest case. If the aim is missed, the owner hears what does fit. The other answers are in STATE.md, Context.

A run is `mise run deploy <unit> world --ignored --exact <name>::bench` on the reference machine. Names marked *new* don't exist yet. A slice writes its
limits into its own DESIGN.md before it measures.

## Order

Two lanes, since a lead works on two tasks at a time. Lane A needs the engine, lane B doesn't.

| # | Slice | What one can play | Proves | Starts after | The run that judges it |
|---|---|---|---|---|---|
| A0 | **task/engine-choice** (under way) | nothing; a probe on its branch | the choice in 4 | – | the strikes, the loads, and the last gate below |
| A1 | **Bodies** | kick a crate downhill, watch it tumble and lie still, dig under it and it falls; a second player sees the same | 4 | A0 | `bodies::bench` *new* |
| A2 | **First car** | get in, drive over natural ground and road, get out; others see it and can ride along | 2 | A1; closes after B2 | `cars::bench` *new* |
| A3 | **Two cars over a bad link** | two people drive side by side, bump and push | 2, under loss | A2 | `two_cars::bench` *new*, and the owner drives both |
| A4 | **A slope for a car** (B-GIAH5NUQUSLYKRS3) | build a slope up a bank and drive up it | 3 | its sheet any time; its proof after A2 | `cars::bench`, case `built-slope` *new* |
| A5 | **Motorbike** (B-GUJXU7W4EHUSGB5P), after the first version | ride one | none: it isn't needed to close the milestone | A3 | `cars::bench`, case `motorbike` *new* |
| B1 | **Prone** | hold C, lie along the hillside, crawl, get up | 5 | – | `prone::bench` *new* |
| B2 | **Ground ahead of the drivers** (B-ME7A6CWAONRW7E73) | nobody halts while driving | part of 6, for A2 | – | `driver_halts::bench`, with four drivers *new* |

Every slice of lane A also passes one whole `scenarios` run with its bodies or cars added: network, tick, frame.

## What each run must show, and can fail on

**A0, the last gate.** Strikes and loads don't settle an engine by themselves. The owner chose Jolt in 64 bits on 2026-12-31 (D-SELCD3GEJU4FD2IF);
before anything is built on it, it passes these too, and if one fails the owner chooses again:
- meetings of two cars, and restarts from a save, in 64 bits, against bounds written beforehand; 32 bits run beside them for comparison alone
- what it holds and asks for in memory, for the named exception
- a chunk's colliders built off the tick, and put in within a limit
- a server built with it for every platform we ship

**A1, Bodies.**
- 16 moving and 64 at rest, on calm, rough and dug ground, within the stage's limit
- *Colliders are this slice's:* built off the tick, put in, and replaced after an edit. The run counts bodies that waited for one, and none may move without its ground.
  They are up to 9 ms dear in a high-rise in the probe
- *Too many:* one more than fits. Of those that nobody sees now, that nobody owns and that hold nothing, the one that has lain longest goes; if none may go, the new one is refused and the player told
- *Far away:* every player leaves and comes back. No physics meanwhile, and everything lies where it lay
- *Restart:* saved asleep and tumbling, and taken up again
- *What others see:* a body at rest is told only when it changes, and actors are told by datagram. So the run loses the last update before sleep, loses the
  first ones after a sleeping body starts to move again, lets a client join late, and lets one
  come back into range; each must have the right pose within a limit
- a limit in bytes for a moving body

**A2, First car.**
- the full load together, on road and field, on a server that loads its chunks, each car held by the reach of a real one, and
  each driver asking for the ground of its own real view; the physics stage timed by itself against the aim of 1.5 ms, and the whole tick against its limit
- *the full load colliding:* cars into each other, into what tumbles and into what lies, all in one place, within the same limit
- no halt for chunks and none for colliders, counted apart
- cars seen by a second client, as in A1: late join, coming back, a lost last update, lost first ones
- a parked car over a restart; **an empty car that nobody owns stays when room is short**; far from every player it has no physics
- *The dearest case:* the worst siege, eight players, the full load and a client drawn on the same machine, together. No run does this today: `scripts/scenarios.sh`
  runs world and drawing one after the other. No skipped tick, no late ground, a smooth picture: then, and only in this case, 10 ms for 99 of 100 ticks. If one fails, 8 ms stay
- *Room on the wire:* the busiest client with cars, both in an edit burst (496 of 500 kbit/s today) and in steady play, and how much later zombies are told than without cars, against a limit. The crowd's
  picture run doesn't notice a zombie that is told too seldom
- a play course with the real client: the camera behind the car (B-VQSGKBTRW4UB5PSD), and controls that change with what one does

**A3, Two cars.** One and the same meeting, once eased and once with an experimental prediction, over 100 ms round trip with 2 % loss each way and over a
clean link. Bounds for both are written first. One of the meetings is from behind at 40 m/s, looked at drawn: there Jolt
pushes two cars apart by up to 9 cm in one step, which may show as a hitch (`vehicles/jolt-gate.md` on the shelf, part 1). The owner drives the same meeting in the client. It settles two decisions, prediction and wheels: cast wheels are provisional
until then (the owner, 2026-12-17), and first-game's own slice on vehicles waits for it.

**A4, A slope.** The sheet with pictures comes first. The run begins at the bare bank: a player's own edits build the slope, then a car drives up what stands there.

**A5, Motorbike.** It stays upright where it should, and falls where it should.

**B1, Prone.** Eight prone players crawl on rough ground among 256 hunters. On slopes of known angle: the body lies along the ground, eyes and hit box are down, rising always has room and lying down needs it for the legs, a hit
lands on the body that is drawn. One picture of the pose. Tap, hold and flight keep their keys (D-Q444HUINPIEZKE4O).

**B2, Ground ahead.** Its bench has one, two and eight drivers today, and its players fly without asking for a view: it proves the queue, and A2 proves the car.
One driver needs 3.2 chunks a tick, and 6 are taken in for everybody; that four halt follows from it and isn't measured yet, so the run with four comes first.

## Why this order

- **Bodies before the car** (the owner, 2026-12-17). A crate is the thinnest thing that goes through every layer the car needs: a stage in the tick, a full
  rotation on the wire, drawing, the save, sleep, digging beneath it. The car adds wheels, a seat and controls.
- **One car can be driven before B2 is done.** B2 keeps A2 from closing, not from starting.
- **Prone runs beside** (the lead's call). It touches nothing of the engine. If only one lane is free, the engine goes first: three slices wait for it.
- **The slope's proof waits for the car,** because how steep is too steep is the car's answer. The spike's car got up natural slopes of 30 to 35° on 73 to 93 % of its lines, on calm ground
  only. The slanted block we have rises at 45°, too steep for it.

## Thin first rungs

- **A1:** one crate kind in content, dropped by a developer's tool, falls on flat ground, and one client draws it.
- **A2:** one car kind in content, one driver, a flat road, no other client.
- **A4:** the sheet, one way to build, one car up it.
- **B1:** lying on flat ground, then along a slope, then crawling, then what a hit and a zombie make of it.

## What can upset it

- *The tick.* The dearest siege alone takes 7.5 to 7.8 of 8 ms, so physics doesn't fit beside it without the 10 ms, and those hang on A2's dearest case.
- *The engine.* Jolt is chosen with faults known; what is left of A0's gate can still turn it down. Then the owner hears what fits: Rapier, fewer cars or simpler crashes.
- *slice/hanging-ground* is deferred. If its pieces are to fall one day, they are A1's bodies.
- *Not in this plan:* people who drive by themselves, what a crash breaks, trailers, and vehicles with neither four wheels nor two.
