# Design: the table of map squares

## Problem
DESIGN-map.md (slice/faceted-ground) says when a square is there: asked for, handed out in an order that follows from the sim alone, there at a fixed tick, let go. A model of the queue has run it, the engine has not. Today every reader of the seed's ground may read anywhere at any time, some of them outside any tick. So the rule needs a place in the server, and each reader needs an answer for a square that is not there.

Below, a square is *there* when the table says so, *asked for* while a body near it wants it, and P = 2 and K = 6 are the pace.

## Approach
**In one line: the seed's ground can only be read through a square that the table hands out, so a reader that forgets the rule does not compile.**

### 1. The table
- **The sim owns the table** and is the only one to write its states, as it owns the residency (D-NQZOY45L24TQMRQ7). The lists lie beside it in the shared block, a slot each, as the chunks' load slots do.
- **It is there only for content whose map has places.** Without one there is no table, no thread and no storage, and every reader finds its ground at once. The base game stays as it is until the new ground lands.
- **A tick goes in this order:** take in the squares that are due; who has left; the desk; the joins; who asks; hand one out; the chunks; the steps. So a square that is due serves a join on the same tick, and one asked for may be handed out on the same tick.
- **Ticks are counted by number,** as the chunks' are. If the sim's clock skips periods, a square is due at the first tick that runs at D+K or later, and the next hand-out is at the first that runs P after the last one. A replay needs the numbers of the ticks that ran, not only the inputs.
- **Who asks is settled once a tick, in three passes.** New asks for squares that have a slot are counted first, so a square that one player leaves as another comes keeps its age, whichever has the lower seat. Then the asks that ended are taken away, and a waiting square that nobody wants gives its slot back. Only then do new squares take slots. In any other order a full table could not take a body that changes all its squares at once.
- **What it shares with the chunks:** the piece by which a slot goes to a worker, is waited for when due, and is counted when late. That piece is taken out of the residency, with the tests' builder that works only once the sim waits, and serves both.
- **What it does not share:** the pool and the order. The chunks go ring by ring around seats and forget their order each tick. Squares go by how long they were wanted.

**Slots, all counted at load:**

| | Slots |
|---|---|
| Four for each player and mob | 4 × (players + mobs) |
| Handed out and wanted by nobody | K/P = 3 |
| The spawn's own (point 5) | as many as the seats' search windows touch, 4 for the base game's |

That is 1063 for 8 players and 256 mobs, 13.4 MB of lists, and 71 for the base game's 16 actors, under 1 MB. Refused at load, by name: a view so far that a player's box is wider than a square, and a table that does not fit its index.

### 2. The threads
- **One thread more, which makes squares and nothing else.** The chunks' threads stay as content says, at least one. The new one sleeps when nothing is handed out, so a server with few cores loses nothing by it at rest. When it cannot keep up, the sim waits at D+K and counts it. We do not make squares on a chunk thread there: a chunk has two ticks, and one square would make a dozen of them late.
- **A list is written in its slot and never copied.** The worker writes it under the slot's lock. The sim and the chunk threads read it under a shared one. The sim never meets the writer, since it reads only squares that are there.
- **Nothing has to keep a list alive.** A chunk job names its square. It looks whether the slot still holds that square and never waits for the lock. If the square is gone, or is being written over, the job says that it made nothing, and is handed back like any other:
  - *A chunk for the sim* is taken in only if its square has been there since the chunk was sent for. The sim decides that from the table before it copies anything, never from what the worker found.
  - *An answer to a client* is owed again (point 3).

  Two squares at one spot are equal, so a slot that holds the square again is as good as the first.
- **This rests on departures that follow from the tick alone.** Today a seat whose player left stays taken until no thread holds one of its answers (`release`). So a worker's speed already decides when the character is let go, how long it has played, and when the next can join, and a square that is gone would shift it again. It becomes: on the tick that sees the player gone, before the joins, the character is let go and the seat is free, and its answers are marked as dropped. The threads already pass a dropped answer on, and the sim takes its slot and buffer back whenever that is done. The next client in the seat has fewer answers at first, which the world never sees. It is a small change and comes before the server lives on the table.
- **Refused in favour of this:** a count of users on each list. Answers may be in flight by the thousand (256 for each of 8 players), so its safe bound would triple the lists. A copy in each job costs 12.5 KB for each of them.

### 3. Who reads the seed's ground
Everything else in the sim reads chunks that are held. So steps, sight, light, hearing, routes, the pack, doors and players' own building need no change. They see solid ground where nothing is held, as today.

| Reader | Can it meet a square not there? | What it does |
|---|---|---|
| Chunks and column tops for the sim | yes | passed over, and the tick's six go to the next (below) |
| A client's want of an unedited chunk | yes | followed at once, answered when the square is there (below) |
| A want of an edited chunk, or of a column's heights | no | the sim has both in hand |
| Someone who comes back | yes | waits at the gate with a seat and the character held (point 5) |
| A new player, and a respawn at the spawn | no | the spawn's squares are always there |
| Someone moved elsewhere | yes | stands still until the chunks are held, as today. Only tests do it now. Whoever adds a teleport that looks for a place to stand must ask first, as a join does |
| A player's edit | no | it needs a held chunk. The sky's heights under it are of the same square |
| The desk's edit, or its spawn of a mob | yes | refused by name (below) |
| The content's mobs in a new world | no | the squares of their search windows are made before the first tick |
| A far mob's points | yes | not read, marked apart from "past the allowance" (below) |
| A save's edited columns | yes | read square by square before the first tick (point 6) |
| `Server::chunk_state`, on the caller's thread | yes | the caller makes the square itself. It is a tool's read, no part of the sim |
| Tests and measurements that make ground without a server | yes | the same |
| The client's chunks and column tops | yes | wait in the client (point 7), those of a view and those wanted one by one |
| The client's prediction, aim and drawn falls | no | they read held chunks only |

- **What the residency holds goes with its square.** When the table drops one, the residency gives up the chunks and the column tops it holds there, and its revision moves, so that no light is kept that was worked out from them. A wanted chunk whose square is not there keeps it from being settled. Else someone who stands still would never get theirs.
- **A want whose square is not there is owed.** The client's list of what it follows notes it. While anything is owed, a pass of bounded length goes over that list, as the digests' does, and starts what can be started, within the client's part of the tick. The wants behind it go on. The client is told nothing: a chunk that takes long is no new case for it. One far from its player stays owed until the player comes or the client lets go, and costs nothing else.
  - *Refused:* a new refusal. The client takes one as final, so a player who was moved, or looked from the wrong place first, would keep a hole in the view. *Refused:* to hold the queue at the first such want. It keeps back chunks whose squares are there.
- **The desk refuses** an edit or a spawn in a square that is not there. Tools and tests act where players or mobs are, and there the squares are. To make it wait would need slots of its own, a queue that keeps its head, and a place in the players' order, for nobody. *Shown wrong* by a tool that has to act in empty land.
- **A far mob** reads no farther than 16 m from where it stood when its turn began, and nothing in a square that is not there. The table is asked before the store's edits. The first point past either ends the way, and the mob asks again at its next turn. A falling one hangs and keeps its speed. Neither may count as "past the allowance": that would give the mob the whole tick alone, and then the next, for ground that no allowance brings. Since a mob asks for squares out to 48 m, all it reads and walks until its next turn lies in squares of its own. Without the 16 m, a fast mob could walk on ground that only another's asking brought.

### 4. Who asks
A body keeps the corners of the box of squares it asks for. Each tick its place is compared with the distances in DESIGN-map.md: out to the near one it asks, beyond the far one it lets go.
- **Count:** for each of 264 bodies 8 shifts and 4 comparisons, some 3200 whole-number steps a tick. No slot is touched unless a border came in or out of reach. A body in a straight line has that about twice on each axis in 1024 m.
- **To hand one out** the waiting slots are gone through once, at most 1063, on every second tick, and only while one waits. **To take in,** at most three are looked at.
- Beside it, the far tier's pass alone looks at the chunks around each of the 256 mobs every tick.

Lists by distance, or a wake-up when a body nears a border, would save steps that nobody pays for.

### 5. Joining
Today a request for a seat waits at the gate, and the sim finds the place where one stands before it answers. Only then are chunks sent for.

- **The spawn's squares belong to the server.** All that the search for a place can read, for any seat and with the body's own reach, are asked for from the start and never let go. So a new player waits for no square, and neither does one who finds a seat walled in and tries the next.
- **Someone who comes back asks from the gate.** They are given a vacant seat to hold at once, and the seat asks as a player at the place they left. Once the squares that finding a place reads are there, they are let in as today. Without a held seat, more joins than vacant seats would take turns at asking, and none would have wanted its squares without a break. It also keeps the slots at four for each player.
- **The character is held with the seat.** Otherwise a newcomer could be given its place in a full table of characters while it waits. Its time of play starts only when it is let in.
- **What is held is the player's and not the gate's.** Each tick first looks at who knocks at all gates, then lets go what is held for a player who no longer knocks, and only then gives out seats. Two gates of one player share the one seat: the first is let in, and the second takes over as today. A gate that another player has taken since is no longer that player's knock.
- **The first squares there suffice.** The others of the view may still wait.

**Waits, in ticks.** The first square is handed out on the tick that asks, or on the next if a mob's was handed out just before. So the last of 4p squares is there after (4p − 1) × P + K.

| | Let in | One tick more, after a mob's | Stands after its last square, all six chunks a tick for joiners | DESIGN-map.md's bound until one stands |
|---|---|---|---|---|
| One who comes back to a corner of four squares | 12 | 13 | 7 | 23 |
| Eight, each at a corner, far apart | 68 | 69 | 38 | 110 |
| Eight new ones | 0 | 0 | 38 | 40 |

The 14 and 70 of DESIGN-map.md are safe bounds of the first two columns.

**The time a request lives** is 5000 ms, `join_patience_ms`, by the clock and from before it has a gate. That is at most 150 ticks, and fewer when ticks are skipped or all gates are taken. Eight joins need eight gates, or some of them wait for one as well.

**The six chunks a tick stay open until the run.** What shares them is the residency (`chunk_loads_per_tick`), not the answers' budget of D-GMUQHCL2EVCVVUDV, which paces what clients are sent. The residency goes ring by ring over all players, and nobody comes first for having just joined. One who walks mostly holds the first two rings, which are a joiner's 27 chunks. One who drives may not, and then takes from the same six.

A model that counted ticks, thrown away since, compared this with joiners first. It had the rings, turns and slots, but no column tops and no mobs. It bounds nothing:

| Beside those who move | Joiner stands after its squares: today | With joiners first | Longest halt of a mover: today | With joiners first |
|---|---|---|---|---|
| 1 joins, 7 at 7 m/s | 6 | 6 | 11 | 11 |
| 7 join, 1 at 7 m/s | 9 | 9 | 3 | 3 |
| 1 joins, 7 at 20 m/s | 9 | 6 | 17 | 13 |
| 7 join, 1 at 20 m/s | 11 | 9 | 7 | 16 |
| 4 join, 4 at 20 m/s | 16 | 7 | 12 | 22 |

- So PLAN.md's demand in slice/faceted-ground stays: joiners get the six, or a share. The run's second scene decides. If a joiner there stands more than 40 ticks after its last square, a share is set aside for joiners. If none does, the demand has been shown to need nothing.
- We do not build the share first, because in the model it doubles a driver's longest halt.
- **Found beside it:** two drivers at 20 m/s stop now and then on six chunks a tick with nobody joining, and so do eight walkers far apart. That is milestone/vehicles' to settle.

### 6. Before the first tick, and on a slow host
**Before the first tick** the server makes, on the starting thread, with the builder that the squares' thread then takes:
1. the spawn's squares
2. those that the content's mobs need to find a place, and those the content's or the save's mobs ask for, so a horde walks on after a restart instead of standing
3. those of edited columns. A save has the edits and not the heights of the sky over them, so their columns are read again. Each such square not in the table is made once in a spare slot, used for all its columns, and dropped

- That is at most 1024 squares for 256 mobs and 1024 for the edits, and in play a few dozen: a square of 1024 m holds a whole camp. At the 5 ms that a usual square takes, even the most is some ten seconds.
- To keep the heights in the save instead would change its format for a start that is seldom slow. *Shown wrong* by a real save that starts more than a few seconds later.
- The save's watch starts with the first tick, so a long start does not trip it. The server says that it listens only after this.

**What is counted:** squares made, dropped before use, waiting and there, the longest wait of a player, how often the sim waited for a square and the longest of these. The last two stand beside the chunks' overruns in the same line of the stats.

**What a log says:** one line at the start, with how many squares it made and how long that took. A square that comes late is counted and not logged each time: a slow host would write a line for each square.

**A slow host** has at most three squares out. The sim waits, the clock skips periods, and hand-outs follow the ticks that run. So the queue cannot grow by the host's slowness, and the world is the same. The save's watch allows 60 s without a tick, far more than any wait.

### 7. The client
- **Its squares are a small cache that only the making of ground reads,** a chunk's blocks or a column's tops. A chunk that is held needs none. So nothing is refused, nothing is let go for a square's sake, and it does not matter how many squares the wanted chunks lie in.
- **What lacks its square waits in a list of its own,** oldest first. The retry lists of today stop at the first that fails, and one late square would hold up everything behind it. When a square lands, the list is gone through once. The first that still lacks one asks for the next.
- **One is made at a time,** in five slots: four for a view, which never touches more, and one more to be written. A slot is taken again when no job uses it, the longest unused first, and never before the list was gone through for it. So each square made starts at least what asked for it, and the list always gets shorter.
- **Cost for a view:** four squares at the start or after a leap, and one or two at a border. **For chunks wanted one by one** far apart, as only tests and tools do: a square each, made again if a chunk there has to be made anew after five others. It costs time and is never wrong.
- **No margin, no ticks.** The server's margin is there because the sim may not wait. For the client a square starts when the view's edge, 184 m off, comes to it, and shows that much later: some 5 to 24 ms on the reference machine, a few frames on a slower one.
- **Memory:** 63 KB of lists and one builder of 61 KB, both in the session's block and only for content with a map. The builder is lent to the one task that is out. The workers' own scratch is made before any content is known, so to put it there would charge every game, once for each worker.
- **The workers it has.** A square is one more kind of task. Only one is out at a time, so with two workers one is always left for meshes. A thread of its own would sleep all but a few milliseconds of a walk of a kilometre. *Shown wrong* on a machine with one worker if a player's own block shows late there at a border of squares.
- **A square that is late** looks like chunks that have not come: nothing is drawn there. The prediction has its case already: it shows the server's own pose until the ground is held.

### 8. The ground on this branch
**The chunks are today's, with the height of the surface taken from `List::foot`,** and without buildings, wherever content has a map. It is thrown away with the first real chunk. Every reader then really needs its square, the server, the far tier and the client must agree through it, and a wrong or missing list shows as a wrong hash.
- *The first piece of the real chunk* instead would wait for task/facet-body, and an error in it would look like one of the table.
- *Today's ground with a square's number mixed in* is cheaper, but would not show a list that is wrong inside.

The map itself becomes plain data of fixed room. It holds growing lists now, and neither the server's options nor the client's blocks may.

**Tests.** All are in the modules, without a server. The seconds are estimates by the number of squares made, at 10 ms each in a test build. "Prompt" is a worker that is always done early, "slow" is one that builds only once the sim waits.

| Criterion | Test | What would disprove it | s |
|---|---|---|---|
| 1 | The table, with no squares made, runs 20 000 ticks beside a plain second table that follows the rule word by word: bodies come, go, turn back, join and give up, ticks are skipped, and a full table changes all its squares at one tick with three abandoned builds out | a hand-out or an arrival, by square and tick, that differs; a slot too few; a run in which one of these cases never came up | 0.3 |
| 1 | A player leaves with an answer out, and another joins at once, prompt and slow | a different tick for the seat, the character's time of play or the admission; an answer of the first sent to the second; a buffer lost | 0.1 |
| 1, 2 | Eight come back far apart in the sim, with mobs, prompt and slow, and some leave again | after any tick that ran, a pose, a character, a held chunk or an admission that differs; one let in after tick 70 or standing after 110; not every square counted late in the slow run | 0.8 |
| 3 | A mob falls where four squares meet; a player turns back and forth at 368 m and at 400 m; a far mob is saved in the air at a border and restored | a fall that goes on, or ends elsewhere than on the ground; a second asking for one square; a hunter that passes the border before its tick, or reads past 16 m | 0.3 |
| 3 | Joins with every character taken: one waits while a newcomer comes, one player knocks at two gates, one gives up while its square waits and while it is built, and a gate is taken again by another | the character lost; two seats held for one; a seat, character or slot still held a tick later | 0.1 |
| 3 | A client's want before its square is there, one whose square goes while the answer is made, and a player moved off and back who stands still | a chunk followed and never answered; one behind it that waited; a residency that settles without its chunks, or keeps tops of a square that is gone | 0.2 |
| 3 | The voxel, the chunk, the column and the far reader agree over a border; the desk refuses where no square is | any block that differs; a refusal that names nothing | 0.2 |
| 4 | The blocks' sizes, the server's and the client's, are counted from their parts, with a map and without; content that does not fit; a session let go while a square is made, and the next one | an allocation past it; a byte more for content without a map; a refusal that names nothing | 0.1 |
| 1, client | The replica with its workers over a corner of four squares, after a leap far off, and with chunks wanted in nine squares far apart, slow | fewer chunks than the counted number wanted; a hash that is not the server's; a list that stops getting shorter | 0.4 |

That is 2.5 s. It may not pass 3, or the third row makes do with three who join, and the eight go to the run by hand. The run on the reference machine is a test by hand and adds nothing.

### 9. The run on the reference machine
A server of the test's content with a map, 8 seats, and 248 mobs or more in the save, dispersed and wandering, so that nearly all are of the far tier. The characters stand each at a corner of four squares, far apart. The corners are found by the counts of map-squares' fit, as the eight of one seed that take the most work together. Clients ask for the whole view, hash nothing, and let go and ask again, so that they always have wants waiting. Five passes of each scene, each from a fresh start.

- **Scene A:** eight come back at one tick.
- **Scene B:** four are in and move, once at 7 m/s and once at 20, and four come back at one tick.

**The load is offered and counted, not demanded.** Full budgets cannot be had: before the first is let in there is nobody to answer, and one client has 256 answers out at most, against the 512 that a tick may start. Mobs read when their turn comes, one tick in 15. So for each tick the run writes down the answers started, the far reads, the chunks sent and the squares handed out, and sums them for three spans: before the joins, from the asking until the last one stands, and 10 s after. What each span could offer is said beside what it did. The answers and the squares by tick are not counted today and are added; the far reads are.

**Limits,** from the pace, the patience and DESIGN-map.md's bounds:
1. No square is waited for, and none is there later than 200 ms after its hand-out.
2. No square takes the worker more than 67 ms by itself.
3. While squares wait, one is handed out every second tick. A gap is a failure of the server.
4. Each who comes back is let in within 70 ticks, and stands within 40 ticks of its last needed square. No request runs out.
5. No tick is skipped while they join.

**Disproved** by one square, one player or one tick past these in any pass. The movers' halts in scene B are written down beside the same drive with nobody joining, for milestone/vehicles, and are no limit here.

**Void** is a pass only that failed while other processes took more than half a core, which is measured beside it. The server's own four threads fill the machine's four cores, so more than that is taken from them. A pass that holds in spite of others counts.

If 1 or 2 fails, the pace is wrong and not the table: P and K are numbers here. P = 3 still lets eight in within 105 ticks. If only the 40 ticks fail, in scene B, joiners get a share of the six.

## Alternatives considered
- **Squares as more places in the residency's pool.** It knows seats and rings, while a square has 264 askers and an order by age. Two rules in one pool would share its name and little else.
- **One order for chunks and squares,** where a chunk's job makes the square it lacks. It puts milliseconds into a job that has two ticks, and which job pays would depend on the order.
- **A join that is let in at once and stands in the dark.** The sim would need a body without a place, which every reader of a player would have to know.
- **A client that keeps its squares as long as it holds chunks of them.** A view has at most four and would do. Chunks wanted one by one could lie in any number, so it needs a bound, a refusal past it, and a rule for what to let go. All it saves is a few milliseconds now and then.

## Where DESIGN-map.md has to change
Lines as of the commit this branch starts from. The 16 m rule (237, 418) stays as it is.
1. **268 and 439, joiners and the six chunks.** The demand stays, and so does slice/faceted-ground's PLAN.md, point 3. Put after it: "Today the residency shares the six ring by ring over all players, and nobody comes first for having joined. A model that counted ticks had a joiner on its chunks 16 ticks after its last square at most, beside four who drive at 20 m/s. The run of task/square-table decides whether a share has to be set aside."
2. **270 and 440, the join's 5 s.** Put: "The answer to a join waits for squares and not for chunks: 12 ticks for one and 68 for eight, and one more if a mob's square was handed out just before. The 5 s are clock time from before the join has a gate, so they are at most 150 ticks, and fewer when ticks are skipped. With K = 3P, eight are let in after 102 to 104 at P = 3, and after 136 to 139 at P = 4."
3. **253 and 281, the slots.** Put: "4 × (players + mobs) + K/P + the squares that the search for a place at the spawn can read. With 8 players, 256 mobs and the base game's spawn that is 1063."
4. **254 and 431, a list that outlives its slot.** Put: "No list outlives its slot. A job whose square is gone makes nothing: the sim did not want it any more, and a client's answer is owed again."
5. **274, after a restart.** Put: "Before its first tick the server builds the squares of the spawn, those its mobs ask for or need to find a place, and, one after the other, those of the edited columns."
6. **Someone who joins "is not placed yet".** Put: "One who comes back is not placed yet, and holds a seat and the character while they wait. A new player and a respawn at the spawn never wait, since the spawn's squares are always there."
7. **247, "the server makes every chunk a client asks for".** Put: "… and one in a square that is not there is answered when it is."
8. **260, "an edit waits with its chunk".** Put: "A player's edit needs a held chunk, so it never meets a square that is not there. The desk's is refused by name."
9. **261, the client.** Put: "The client makes its squares one at a time and keeps the last few. What it makes of the seed's ground waits for them."

## Risks & open questions
- **The far tier, the departures, the joins and the desk are in the horde's code,** which changes on main meanwhile. What this needs there is in PLAN.md, steps 2, 4 and 5, to be shown first.
- **Two chunk threads under load.** They and the squares' thread share the machine with the sim and the network. The pace was measured with one chunk thread and nothing else. Step 1 tries it early, step 6's run is what says.
- **The six chunks a tick,** beside players who drive.
- **The pass over what is owed** when a whole view of up to 16 000 chunks waits for squares. Its length a tick is a number that the run may have to change.
- **The start of an old save** with edits all over the world.
