# Design: the table of map squares

## Problem
DESIGN-map.md (slice/faceted-ground) says when a square is there: asked for, handed out in an order that follows from the sim alone, there at a fixed tick, let go. A model of the queue has run it, the engine has not. Today every reader of the seed's ground may read anywhere at any time, some of them outside any tick. So the rule needs a place in the server, and each reader needs an answer for a square that is not there.

Below, a square is *there* when the table says so, *asked for* while a body near it wants it, and P = 2 and K = 6 are the pace.

## Approach
**In one line: the seed's ground can only be read through a square that the table hands out, so a reader that forgets the rule does not compile.**

### 1. The table
- **The sim owns the table** and is the only one to write its states, as it owns the residency (D-NQZOY45L24TQMRQ7). The lists lie beside it in the shared block, a slot each, as the chunks' load slots do.
- **It is there only for content whose map has places.** Without one there is no table, no thread and no storage, and every reader finds its ground at once. The base game stays as it is until the new ground lands.
- **A tick goes in this order:** take in the squares that are due; the desk; the joins; who asks; hand one out; the chunks; the steps. So a square that is due serves a join on the same tick, and one asked for may be handed out on the same tick.
- **Ticks are counted by number,** as the chunks' are. If the sim's clock skips periods, a square is due at the first tick that runs at D+K or later, and the next hand-out is at the first that runs P after the last one. A replay runs the same tick numbers.
- **New asks count before asks that end** within a tick. If one player leaves a square as another comes, its wait has no break, whichever has the lower seat.
- **What it shares with the chunks:** the piece by which a slot goes to a worker, is waited for when due, and is counted when late. That piece is taken out of the residency, with the tests' builder that works only once the sim waits, and serves both.
- **What it does not share:** the pool and the order. The chunks go ring by ring around seats and forget their order each tick. Squares go by how long they were wanted.

**Slots, all counted at load:**

| | Slots |
|---|---|
| Four for each player and mob | 4 × (players + mobs) |
| Handed out and wanted by nobody | K/P = 3 |
| The spawn's own (point 5) | as many as the seats' columns touch, 4 for the base game's |
| One request of the desk (point 3) | 4 |

That is 1067 for 8 players and 256 mobs, 13.4 MB of lists, and 75 for the base game's 16 actors, under 1 MB. Refused at load, by name: a view so far that a player's box is wider than a square, and a table that does not fit its index.

### 2. The threads
- **One thread more, which makes squares and nothing else.** The chunks' threads stay as content says, at least one. The new one sleeps when nothing is handed out, so a server with few cores loses nothing by it at rest. When it cannot keep up, the sim waits at D+K and counts it. We do not make squares on a chunk thread there: a chunk has two ticks, and one square would make a dozen of them late.
- **A list is written in its slot and never copied.** The worker writes it under the slot's lock. The sim and the chunk threads read it under a shared one. The sim never meets the writer, since it reads only squares that are there.
- **Nothing has to keep a list alive.** A chunk job names its square. It looks whether the slot still holds that square and never waits for the lock. If the square is gone, or is being written over, the job makes nothing. That is safe because nobody wants the result:
  - *A chunk for the sim* is taken in only if its square has been there since the chunk was sent for. The sim decides that from the table, never from what the worker found.
  - *An answer to a client* becomes a refusal. It takes a player who was moved more than 400 m within the few ticks an answer takes.

  Two squares at one spot are equal, so a slot that holds the square again is as good as the first.
- **Refused in favour of this:** a count of users on each list. Answers may be in flight by the thousand (256 for each of 8 players), so its safe bound would triple the lists. A copy in each job costs 12.5 KB for each of them.

### 3. Who reads the seed's ground
Everything else in the sim reads chunks that are held. A chunk is held only if its square is there: the residency passes over the others, and gives up its places in a square that the table drops. So steps, sight, light, hearing, routes, the pack, doors and players' own building need no change. They see solid ground where nothing is held, as today.

| Reader | Can it meet a square not there? | What it does |
|---|---|---|
| Chunks for the sim | yes | passed over, and the tick's six go to the next chunk |
| A client's want of an unedited chunk | yes | stays at the head of its queue until the square is there; refused if its player does not ask for the square |
| A want of an edited chunk, or of a column's heights | no | the sim has both in hand |
| Someone who comes back | yes | waits at the gate with a seat held (point 5) |
| A new player, and a respawn at the spawn | no | the spawn's squares are always there |
| Someone moved elsewhere | yes | stands still until the chunks are held, as today. Only tests do it now. Whoever adds a teleport that looks for a place to stand must ask first, as a join does |
| A player's edit | no | it needs a held chunk. The sky's heights under it are of the same square |
| The desk's edit | yes | waits (below) |
| The desk's spawn of a mob | yes | waits |
| The content's mobs in a new world | no | their squares are made before the first tick |
| A far mob's points | yes | read as solid, marked apart from "past the allowance" (below) |
| A save's edited columns | yes | read square by square before the first tick (point 6) |
| `Server::chunk_state`, on the caller's thread | yes | the caller makes the square itself. It is a tool's read, no part of the sim |
| The client's chunks and column tops | yes | not wanted until the square is there (point 7) |
| The client's prediction, aim and drawn falls | no | they read held chunks only |

- **The desk** serves its requests in order, and one that does not fit a tick ends the tick's take. A request whose squares are not there does the same: the first in line asks for them as a player would, and the rest wait. An edit then takes up to 8 ticks longer, or longer yet behind players. To refuse it would make every tool and test try again by itself.
- **A far mob** gets nothing for a point in a square not there. The piece of its way that read it ends the way, and it asks again at its next turn. A falling one hangs and keeps its speed. It may not count as "past the allowance": that would give it the whole tick alone, and then the next, for ground that no allowance brings.
- **Whether a want waits is no matter of the sim's,** since answers never reach the world. It waits all the same, because the list is not there for the thread either.
- **A want at the head holds back the ones behind it,** also those whose square is there. With one joining that is 14 ticks at most. With eight it is up to 70, and the view fills later. To pass over it would take a second list of wants for each client, or a scan of 16 000 chunks for each when a square comes. The run shows whether anyone would see it.

### 4. Who asks
A body keeps the corners of the box of squares it asks for. Each tick its place is compared with the distances in DESIGN-map.md: out to the near one it asks, beyond the far one it lets go.
- **Count:** for each of 264 bodies 8 shifts and 4 comparisons, some 3200 whole-number steps a tick. No slot is touched unless a border came in or out of reach. A body in a straight line has that about twice on each axis in 1024 m.
- **To hand one out** the waiting slots are gone through once, at most 1067, on every second tick, and only while one waits. **To take in,** at most three are looked at.
- Beside it, the far tier's pass alone looks at the chunks around each of the 256 mobs every tick.

Lists by distance, or a wake-up when a body nears a border, would save steps that nobody pays for.

### 5. Joining
Today a request for a seat waits at the gate, and the sim finds the place where one stands before it answers. Only then are chunks sent for.

- **The spawn's squares belong to the server.** All that the seats' columns can touch are asked for from the start and never let go. So a new player waits for no square, and neither does one who finds a seat walled in and tries the next.
- **Someone who comes back asks from the gate.** They are given a vacant seat to hold at once, and the seat asks as a player at the place they left. Once the squares that finding a place reads are there, they are let in as today. If they have given up, no one knocks at the next tick, and the seat is vacant and its asks end. Without a held seat, more joins than vacant seats would take turns at asking, and none would have wanted its squares without a break. It also keeps the slots at four for each player.
- **The first squares there suffice.** The others of the view may still wait.

**Waits, in ticks from the request until one stands:**

| | Let in, model | Let in, at most | Stands, model | Stands, at most |
|---|---|---|---|---|
| One who comes back to a corner of four squares | 12 | 14 | 18 | 23 |
| Eight, each at a corner, far apart | 68 | 70 | 77 | 110 |
| Eight new ones | 0 | 0 | not modelled | 40 |

A request lives 150 ticks. A desk that asks for four squares just then adds 8 to a wait.

**The six chunks a tick need no change.** What shares them is the residency (`chunk_loads_per_tick`), not the answers' budget of D-GMUQHCL2EVCVVUDV, which only paces what clients are sent. The residency goes ring by ring over all players. A joiner's 27 chunks are the first two rings, and one who walks already holds those and only needs the third. So joiners come first today.

A model of the two orders, counting ticks. It was thrown away. It has the residency's rings, turns and slots, a squares' queue without mobs, and one drive for each row. It leaves out the columns' heights, which come last. It bounds nothing, the run does:

| Beside those who move | Joiner stands after its squares: today | With joiners first | Longest halt of a mover: today | With joiners first |
|---|---|---|---|---|
| 1 joins, 7 at 7 m/s | 6 | 6 | 11 | 11 |
| 7 join, 1 at 7 m/s | 9 | 9 | 3 | 3 |
| 1 joins, 7 at 20 m/s | 9 | 6 | 17 | 13 |
| 7 join, 1 at 20 m/s | 11 | 9 | 7 | 16 |
| 4 join, 4 at 20 m/s | 16 | 7 | 12 | 22 |

- With squares coming one every two ticks, joiners' chunks are spread out as well, so 110 is never near.
- A share set aside would win a joiner 9 ticks at most, and make a driver's longest halt about twice as long. We leave it out.
- **What players who move lose** is what they lose today: up to 38 ticks without a third ring when eight stand up at once. At 7 m/s that is 9 m, a chunk and a bit.
- **Found beside it:** two drivers at 20 m/s stop now and then on six chunks a tick with nobody joining, and so do eight walkers far apart. That is milestone/vehicles' to settle.
- *Shown wrong* if in the run a joiner stands more than 40 ticks after its last square.

### 6. Before the first tick, and on a slow host
**Before the first tick** the server makes, on the starting thread, with the builder that the squares' thread then takes:
1. the spawn's squares
2. those the content's or the save's mobs ask for, so a horde walks on after a restart instead of standing
3. those of edited columns. A save has the edits and not the heights of the sky over them, so their columns are read again. Each such square not in the table is made once in a spare slot, used for all its columns, and dropped

- That is at most 1024 squares for 256 mobs and 1024 for the edits, and in play a few dozen: a square of 1024 m holds a whole camp. At the 5 ms that a usual square takes, even the most is some ten seconds.
- To keep the heights in the save instead would change its format for a start that is seldom slow. *Shown wrong* by a real save that starts more than a few seconds later.
- The save's watch starts with the first tick, so a long start does not trip it. The server says that it listens only after this.

**What is counted:** squares made, dropped before use, waiting and there, the longest wait of a player, how often the sim waited for a square and the longest of these. The last two stand beside the chunks' overruns in the same line of the stats.

**What a log says:** one line at the start, with how many squares it made and how long that took. A square that comes late is counted and not logged each time: a slow host would write a line for each square.

**A slow host** has at most three squares out. The sim waits, the clock skips periods, and hand-outs follow the ticks that run. So the queue cannot grow by the host's slowness, and the world is the same. The save's watch allows 60 s without a tick, far more than any wait.

### 7. The client
- **It makes its own squares, when it needs them and one at a time.** Before it wants a chunk, it looks whether the squares of the chunk and of the columns around it are there. If one is not, it asks for it, and the walk outwards from the player stops there until it is. The walk goes nearest first, so the square underfoot comes first.
- **Everything after the want is untouched.** A chunk that is wanted has its square, for its blocks, its tops and a repair alike.
- **No margin, no ticks.** The server's margin is there because the sim may not wait. For the client a square starts when the view's edge, 184 m off, comes to it, and shows that much later: some 5 to 24 ms on the reference machine, a few frames on a slower one.
- **Eight slots,** 100 KB in the session's block: four around where it looks, and four around where it was. A slot is held while a chunk, a column or a job of its square is. With none free the farthest chunks are let go, by the way that makes room today.
- **The workers it has.** A square is one more kind of task, with 61 KB more scratch for each worker. Only one is out at a time, so with two workers one is always left for meshes. A thread of its own would sleep all but a few milliseconds of a walk of a kilometre. *Shown wrong* on a machine with one worker if a player's own block shows late there at a border of squares.
- **A square that is late** looks like chunks that have not come: nothing is drawn there. The prediction has its case already: it shows the server's own pose until the ground is held.

### 8. The ground on this branch
**The chunks are today's, with the height of the surface taken from `List::foot`,** and without buildings, wherever content has a map. It is thrown away with the first real chunk. Every reader then really needs its square, the server, the far tier and the client must agree through it, and a wrong or missing list shows as a wrong hash.
- *The first piece of the real chunk* instead would wait for task/facet-body, and an error in it would look like one of the table.
- *Today's ground with a square's number mixed in* is cheaper, but would not show a list that is wrong inside.

The map itself becomes plain data of fixed room. It holds growing lists now, and neither the server's options nor the client's blocks may.

**Tests.** All but one are in the modules, without a server. The seconds are estimates by the number of squares made, at 10 ms each in a test build.

| Criterion | Test | What would disprove it | s |
|---|---|---|---|
| 1 | The table, with no squares made, runs 20 000 ticks of bodies that come, go, turn back, join and give up, beside a plain second table that follows the rule word by word | a state, an order or a tick that differs; a slot too few | 0.3 |
| 1, 2 | Eight come back far apart in the sim, with mobs, twice: with a prompt worker, and with one that builds only once the sim waits | a pose, a chunk or an admission that differs; one let in after tick 70 or standing after 110; not every square counted late in the second | 0.8 |
| 3 | In the same world: a mob falls where four squares meet; a player turns back and forth at 368 m and at 400 m; a far mob is saved in the air at a border and restored; a join is given up while its square waits, and one while it is built | a fall that goes on, or ends elsewhere than on the ground; a second asking for one square; a hunter that passes the border before its tick; a seat or slot still held a tick later | 0.4 |
| 3 | The desk edits and spawns in a square nobody asks for | an answer before the square is there, or a later request served first | 0.1 |
| 3 | The voxel, the chunk, the column and the far reader agree over a border | any block that differs | 0.2 |
| 4 | The block's size is counted from its parts, as today, with a table; content that does not fit | an allocation past it; a refusal that names nothing | 0.1 |
| 1, client | The replica with its workers, over a corner of four squares and after a leap far off | a chunk whose hash is not the server's; a walk that stops for good | 0.3 |

That is 2.2 s. It may not pass 3, or the second row makes do with three who join, and the eight go to the run by hand. The run on the reference machine is a test by hand and adds nothing.

### 9. The run on the reference machine
**Scene.** A server of the test's content with a map, 8 players and 256 mobs. The save has eight characters, each at a corner of four squares, far apart. The corners are found by the counts of map-squares' fit, as the eight of one seed that take the most work together. The mobs stand in the save dispersed, so that the far tier is served in full. The eight ask for seats at one tick. Their clients ask for the whole view and hash nothing, so that they do not load the machine as a player's own would. Five passes, each from a fresh start, on a quiet machine.

**Limits,** from the pace and the patience:
1. No square is waited for, and none is there later than 200 ms after its hand-out.
2. No square takes the worker more than 67 ms by itself.
3. Each is let in within 70 ticks and stands within 110, and no request runs out.
4. No tick is skipped while they join.

**Disproved** by one square, one player or one tick past these in any pass. *Void* if other processes took part, if the 32 squares were not handed out at every second tick, or if the far tier or the answers had less to do than they can do in a tick.

If 1 or 2 fails, the pace is wrong and not the table: P and K are numbers here. P = 3 still lets eight in within 105 ticks of the 150.

## Alternatives considered
- **Squares as more places in the residency's pool.** It knows seats and rings, while a square has 264 askers and an order by age. Two rules in one pool would share its name and little else.
- **One order for chunks and squares,** where a chunk's job makes the square it lacks. It puts milliseconds into a job that has two ticks, and which job pays would depend on the order.
- **A join that is let in at once and stands in the dark.** The sim would need a body without a place, which every reader of a player would have to know.
- **Chunks of the client that wait each by itself.** Its retry list stops at the first that fails, so one late square would hold up everything behind it.
- **To count a mob's reach by its speed.** The far reader's "not there" already covers a mob that is too fast, and it looks 48 m ahead.

## Where DESIGN-map.md has to change
Lines as of the commit this branch starts from.
1. *Lines 268 and 439, and PLAN.md's point 3, "Joiners get the six chunks".* They come first already, by the order of rings. Nothing has to be set aside, and D-GMUQHCL2EVCVVUDV is not about these chunks.
2. *Lines 270 and 440, the join's 5 s.* The answer waits for squares and not for chunks, so it takes 70 of the 150 ticks and has 80 to spare, not 40.
3. *The slots,* 4 × (players + mobs) + K/P, miss the spawn's squares and the desk: 1067, not 1059.
4. *"A square's list outlives its slot"* and point 13 of the generator's list. No list has to. A job whose square is gone makes nothing, and nobody wanted it.
5. *Line 274, after a restart.* Not only the mobs' squares are made before the first tick, but the spawn's and those of the edited columns.
6. *"Someone who joins is not placed yet."* True for those who come back. New ones and a respawn at the spawn never wait.
7. *The rule that a way ends 16 m from the mob.* It needs no code. A point in a square that is not there ends the way wherever it is.
8. *"The server makes every chunk a client asks for."* It refuses one in a square that its player does not ask for. Else a client could make one want wait for ever.
9. *"An edit waits with its chunk"* is true only of the desk's.

## Risks & open questions
- **The far tier and the desk are in the horde's code,** which changes on main meanwhile. What this needs there is in PLAN.md, step 4, to be shown first.
- **Criterion 1 says that the client's prediction has a square after a fixed number of ticks.** It cannot: it does not wait for its worker, and DESIGN-map.md lets a slow client see land late. What is the same is the square, not the tick. We propose to take the client out of that criterion's first half.
- **Two chunk threads under load.** They and the squares' thread share the machine with the sim and the network. The pace was measured with one chunk thread and nothing else. Step 4's run is what says.
- **The wants held back by the first,** when many join at once.
- **The start of an old save** with edits all over the world.
