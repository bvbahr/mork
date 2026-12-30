# Design: the table of map squares, with nothing reading it

## Problem
DESIGN-map.md (slice/faceted-ground) says when a square is there: asked for, handed out in an order that follows from the sim alone, there at a fixed tick, let go. A model of the queue has run it, the engine has not. And the pace, a square every 2 ticks and there after 6, was measured with nothing else on the machine. If it does not hold under the server's own load, everything built on it is built wrong.

So the table comes first and alone. It runs in the server with real players and mobs asking, and nobody reads a square yet. What reads it is in PLAN.md, "The parts that left", and CARRIED.md.

Below, a square is *there* when the table says so, *asked for* while a body near it wants it, and P = 2 and K = 6 are the pace. D is the tick on which a square is handed out.

## Approach

### 1. The table
- **The sim owns the table** and is the only one to write its states, as it owns the residency (D-NQZOY45L24TQMRQ7). The lists lie beside it in the shared block, a slot each, as the chunks' load slots do.
- **It is there only for content whose map has places.** Without one there is no table, no thread and no storage. On this branch the base game's content has one since task/map-squares, so its server makes squares too. The ground stays today's until the parts that read squares are built.
- **Its place in a tick:** squares that are due are taken in before the joins. Who asks is settled after the clients' departures and joins, and then one is handed out, before the chunks. So whoever is let in asks on that tick, and one of their squares may go out on it.
- **Ticks are counted by number,** as the chunks' are. If the sim's clock skips periods, a square is due at the first tick that runs at D+K or later, and the next hand-out is at the first that runs P after the last one. A replay needs the numbers of the ticks that ran, not only the inputs.
- **Who asks is settled once a tick, in three passes.** New asks for squares that have a slot are counted first, so a square that one player leaves as another comes keeps its age, whichever has the lower seat. Then the asks that ended are taken away, and a waiting square that nobody wants gives its slot back. Only then do new squares take slots. In any other order a full table could not take a body that changes all its squares at once.
- **A square that is being built keeps its slot until D+K, wanted or not.** It cannot be called back, and its worker writes there. At D+K it is dropped if nobody wants it. If someone asked again meanwhile, it is kept and not sent twice.
- **What it shares with the chunks:** the piece by which a slot goes to a worker, is waited for when due, and is counted when late. That piece is taken out of the residency, with the tests' builder that works only once the sim waits, and serves both.
- **What it does not share:** the pool and the order. The chunks go ring by ring around seats and forget their order each tick. Squares go by how long they were wanted.

**Slots, all counted at load:** 4 × (players + mobs), and K/P = 3 for those handed out and wanted by nobody. That is 1059 for 8 players and 256 mobs, 13.3 MB of lists, and 67 for the base game's 16 actors, under 1 MB. Nothing is held for the spawn yet, since nobody waits for a square.

### 2. Who asks
Everyone with a body in the world: a player let in, and a mob of either tier. An actor asks and not a seat, so asks end on the tick the sim takes the actor out, whatever its client's answers still wait for.

- **A player** asks out to 184 m of margin past the farther of two distances: the view, and the sim's own reach as the residency rounds it, up to whole chunks. The view alone is not enough. Content may say a reach of 216 m and a view of 8 m, and then the sim would hold chunks for ever in a square that nobody asked for. With the base game's 184 of view and 16 of reach it is 368 m, as before. They let go 32 m farther out.
- **A mob** asks out to 48 m and lets go beyond 64 m.
- **Checked at load, by name:** the box out to where one lets go may not be wider than a square, or a body would touch more than four. For a player that allows a view of up to 296 m, and so a reach of up to 288 m in whole chunks. Refused by name as well: a table that does not fit its index, which numbers 65535 slots, so only the very last number of actors the server allows is too many.
- **A body keeps the corners of its box.** Each axis is judged by itself: it asks the rows of squares that its asking distance reaches, and those it asked before that the letting go still reaches, and its squares are where the rows cross. So at a corner it may ask a square that it never came within asking of. Each tick its place is compared with the two distances: 8 shifts and 4 comparisons for each of 264 bodies, some 3200 whole-number steps. No slot is touched unless a border came in or out of reach. A body in a straight line has that about twice on each axis in 1024 m.
- **To hand one out** the waiting slots are gone through once, at most 1059, on every second tick, and only while one waits. **To take in,** at most three are looked at.

Beside that, the far tier's pass alone looks at the chunks around each of the 256 mobs every tick. Lists by distance, or a wake-up when a body nears a border, would save steps that nobody pays for.

### 3. The worker and the storage
- **One thread more, which makes squares and nothing else.** The chunks' threads stay as content says, at least one. The new one sleeps when nothing is handed out. When it cannot keep up, the sim waits at D+K and counts it. We do not make squares on a chunk thread: a chunk has two ticks, and one square would make a dozen of them late.
- **A list is written in its slot,** under the slot's lock, with the thread's own builder of 53 KB. How others come to read it is settled with them.
- **The map becomes plain data of fixed room.** It holds growing lists now, and what the server's options hand to a thread may not grow. The caps it needs are in the core already. It is 2192 bytes and lies in the options, which the shared block holds. So a content without a map pays that room too, and the few hundred bytes of the empty places for a table and its slots.
- **A slow host** has at most three squares out. The sim waits, the clock skips periods, and hand-outs follow the ticks that run. So the queue cannot grow by the host's slowness, and the world is the same. The save's watch allows 60 s without a tick, far more than any wait.

### 4. What is counted
- **In the stats, always:** squares made, those nobody wanted any more when they were due, waiting and there, the longest wait of a player, how often the sim waited for a square and the longest of these. The last two stand beside the chunks' overruns in the same line. A square that comes late is counted and not logged each time: a slow host would write a line for each square.
- **By tick, while stages are recorded:** the square handed out and the squares taken in, the time from each hand-out until its worker was done and how long the worker took over it by itself, the answers started, the chunks sent to be generated, columns apart, and how many squares still wait. The far reads are counted already. The times are read for the counts alone, and nothing the sim does depends on them.

### 5. Tests
In the modules, without a server. The seconds are estimates by the number of squares made, at 10 ms each in a test build. "Prompt" is a worker that is always done early, "slow" is one that builds only once the sim waits.

| Test | What would disprove it | s |
|---|---|---|
| The table, with no squares made, runs 20 000 ticks beside a plain second table that follows the rule word by word: bodies come, go, turn back and join, ticks are skipped, a full table changes all its squares at one tick with three abandoned builds out, and an abandoned square is asked for again before it is due | a hand-out or an arrival, by square and tick, that differs; a slot too few; a slot being built that is given up before D+K, or kept after it unasked; a run in which one of these cases never came up | 0.3 |
| Eight join far apart in the sim beside mobs, some leave again, prompt and slow | after any tick that ran, a table or a world that differs between the two; a list that differs from one built by itself; a square of a player's there more than 70 ticks after it was asked for; not every square counted late in the slow run | 0.8 |
| The block's size is counted from its parts, with a map and without; content that does not fit; a player who stands still with a reach wider than the view | an allocation past the count; a byte or a thread more for content without a map; a refusal that names nothing; a chunk the residency wants in a square nobody asked for | 0.1 |

That is 1.2 s.

### 6. The run on the reference machine
**What it asks:** does one worker keep the pace while the server does all it does today.

**Scene.** A server of the base set, the one content with both a map and a flight of 20 m/s, 8 seats, and 248 mobs or more in the save, dispersed and wandering, each at a corner of four squares of its own. Eight characters stand each at such a corner, far apart. The corners are found by the counts of map-squares' fit: the eight whose squares take the most work together are the players', the next are the mobs'. Five passes, each from a fresh start:
1. *Before the joins,* 10 s: the mobs' squares alone keep the queue full, some 990 of them.
2. *The joins:* eight come back at one tick, and their squares go ahead of the mobs' that wait.
3. *After:* all eight ask to fly at 20 m/s until the last square that waits is there, a minute or so. They get on more slowly, as the server holds a player back whose chunks are not there yet.

Real seats and mobs do all the asking. Nobody waits for a square to be let in, so a join is answered as today.

**The load is offered and counted, not demanded.** Clients ask for the whole view that the loaded content gives a player, on the reference machine the one every budget is judged at (D-CBCY4M2MH23FPM7A), round the chunk the server tells them they are in. A wider one would fill the load with cheap air. They hash nothing, and let go and ask again, so that they always have wants waiting. Full budgets cannot be had: before the first is let in there is nobody to answer, and one client has 256 answers out at most, against the 512 that a tick may start. Mobs read when their turn comes, one tick in 15. So the run writes down the counts of point 4 for each span, and says beside them what each span could offer.

**Limits:**
1. *The worker is done* with every square within 200 ms of its hand-out.
2. No square takes the worker more than 67 ms by itself.
3. *Every square is there* on the first tick that ran at D+K or later, with no wait for it.
4. While squares wait, one is handed out every second tick. A gap is a failure of the server.
5. No tick is skipped.
6. All squares that the eight asked for as they came are there within 70 ticks.

The first and the third are apart because six ticks are 200 ms already. A tick that begins a little late, as they do, would fail a square that was long ready.

**Disproved** by one square or one tick past these in any pass. **Void** is a pass only that failed while other processes took more than half a core, which is measured beside it. The server's own four threads fill the machine's four cores, so more than that is taken from them. A pass that holds in spite of others counts.

The harness voids a whole run at 7 % of others' CPU, 0.28 of the four cores (D-V5L3RY3OGNJDL3DT). The passes of such a run are read by the rule above all the same. That is the harder of the two on the pace: a pass that failed beside 0.35 cores of others stays failed.

**A pass in which the load fell short is no pass,** neither held nor failed: a client that stopped asking or flying, eight that came on two ticks, mobs that stand. It is run again, at most five times in a run, and each is printed. A square that never came is not that, but a failure of the third limit.

*What a flight that fell short is* (changed knowing that the eight get on at 13 to 15 m/s on the build host; the bar of 19 came from the speed they are told, not from the way they make). The flight is there to keep the chunks' threads as busy as the server lets them be. So that is asked, in the span after the joins:
- the server sent at least nine tenths of the chunks that it may send to be generated in that many ticks. Eight views of 33 by 33 by 13 chunks uncover more than those six a tick from 0.5 m/s on, so being held back takes nothing from the load, and a client that stops does.
- each client made 5 m/s or more over its flight, which is ten times that and a quarter of what it asks.

If 1 or 2 fails, the pace is wrong and not the table: P and K are numbers here. P = 3 and K = 9 is the slowest that lets eight in within the time their requests live. If 3 or 5 fails and 1 holds, something else on the tick is too slow, and the run says so and not that the pace failed.

**What this run does not show:**
- that anyone stands in time. No join waits for a square, and no chunk does.
- that joiners get the chunks they need beside players who move
- what it costs to read a list, or that nobody reads one too soon
- the pace beside the new ground. Chunks and far reads are today's, and the new ones may cost more. So the pace is run again when the server lives on the table, and when the real chunk comes.
- anything of the client, whose machine makes squares of its own

## Alternatives considered
- **Squares as more places in the residency's pool.** It knows seats and rings, while a square has 264 askers and an order by age. Two rules in one pool would share its name and little else.
- **The run with a made-up load,** askers and chunks from a program without a server. It was done so for map-squares, and what it left out is what we want to know.
- **The table with its readers in one unit.** That was this design until its review. The readers' faults had nothing to do with whether the pace holds, and would have been mended for nothing if it does not.

## Where DESIGN-map.md has to change
Lines as of the commit this branch starts from. Of the nine corrections that this design once had, only half of one stands on what stays here. The others wait in CARRIED.md with their words. Two new ones come from the check.

**Now:**
- **242 and 247, how far a player asks** (new). In the table: "368 m: 184 of view or of the sim's reach, whichever is farther, and 184 of margin". After "So a player's distances follow from content" put: "The sim's reach counts as the residency rounds it, up to whole chunks. A content whose reach is farther than its view would else hold chunks in a square that nobody asks for." And "a view of up to some 290 m" becomes "a view or a reach of up to some 290 m".
- **435, what disproves the pace** (new). Its last sentence becomes: "The server with eight who join at once has to show it again under its own load. The pace is disproved by a square that takes its worker more than 67 ms by itself, by a worker that is done later than 200 ms after the hand-out, and by a square that is not there on the first tick that runs at D+K or later, without a wait and with no tick skipped."
- **270, the join's 5 s** (the second half of the old 2). After "At 30 Hz that is 150 ticks" put: "at most, since the 5 s are clock time and begin before the join has a gate. They are fewer when ticks are skipped or all gates are taken."

**Later:** the old 1, the first half of 2, and 3 to 8 with the server on the table, 9 with the client. So 1059 slots is right until the spawn's squares are held, and nothing is said yet of lists that outlive their slots.

## Risks & open questions
- **The pace under load.** It is what this unit is for. Two chunk threads, the sim, the network and the squares' thread share four cores, and it was measured with one chunk thread and nothing else.
- **The piece shared with the chunks** is taken out of code that every game runs. The chunks' own tests, prompt and slow, have to stay as they are.
- **The tick's order is in the horde's code** as well (`run_tick`). Two calls are added there and nothing is moved.
