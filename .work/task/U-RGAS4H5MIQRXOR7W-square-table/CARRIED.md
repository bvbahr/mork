# Carried: designed for the parts that left this unit, and not reviewed as sound

This is the text of the design as mended once on 2026-12-24 (b3ccad16), for the parts that PLAN.md lists under "The parts that left". A check of the mends found open faults in it. They are marked **Open** where they stand, with what the check asks. Each part is designed and reviewed again before it is built, and takes from here what holds. When the last part has done so, this file goes.

The table itself is in DESIGN.md and is not repeated. P = 2 and K = 6 are the pace there. *There* and *asked for* have the same meaning.

## For all of them
**In one line: the seed's ground can only be read through a square that the table hands out, so a reader that forgets the rule does not compile.**

**A tick then goes in this order:** take in the squares that are due; the desk; the knocks and the departures; the joins; who asks; hand one out; the chunks; the steps. So a square that is due serves a join on the same tick.

## Part 1: a departure by the tick alone
Its text is in PLAN.md, with the rule for a player who takes over their own session.

## Part 2: the server on the table

### The lists and their readers
- **A list is read where it was written and never copied.** The sim and the chunk threads read it under a shared lock on its slot. The sim never meets the writer, since it reads only squares that are there.
- **Nothing has to keep a list alive.** A chunk job names its square. It looks whether the slot still holds that square and never waits for the lock. If the square is gone, or is being written over, the job says that it made nothing, and is handed back like any other:
  - *A chunk for the sim* is taken in only if its square has been there since the chunk was sent for. The sim decides that from the table before it copies anything, never from what the worker found.
  - *An answer to a client* is owed again (below).

  Two squares at one spot are equal, so a slot that holds the square again is as good as the first. This rests on part 1: without it, the worker's speed decides when a seat is free.
- **Refused in favour of this:** a count of users on each list. Answers may be in flight by the thousand (256 for each of 8 players), so its safe bound would triple the lists. A copy in each job costs 12.5 KB for each of them.

### Who reads the seed's ground
Everything else in the sim reads chunks that are held. So steps, sight, light, hearing, routes, the pack, doors and players' own building need no change. They see solid ground where nothing is held, as today.

| Reader | Can it meet a square not there? | What it does |
|---|---|---|
| Chunks and column tops for the sim | yes | passed over, and the tick's six go to the next (below) |
| A client's want of an unedited chunk | yes | followed at once, answered when the square is there (below) |
| A want of an edited chunk, or of a column's heights | no | the sim has both in hand |
| Someone who comes back | yes | waits at the gate with a seat and the character held |
| A new player, and a respawn at the spawn | no | the spawn's squares are always there |
| Someone moved elsewhere | yes | stands still until the chunks are held, as today. Only tests do it now. Whoever adds a teleport that looks for a place to stand must ask first, as a join does |
| A player's edit | no | it needs a held chunk. The sky's heights under it are of the same square |
| The desk's edit, or its spawn of a mob | yes | refused by name (below) |
| The content's mobs in a new world | no | the squares of their search windows are made before the first tick |
| A far mob's points | yes | not read, marked apart from "past the allowance" (part 3) |
| A save's edited columns | yes | read square by square before the first tick (below) |
| `Server::chunk_state`, on the caller's thread | yes | the caller makes the square itself. It is a tool's read, no part of the sim |
| Tests and measurements that make ground without a server | yes | the same |
| The client's chunks and column tops | yes | wait in the client (part 4), those of a view and those wanted one by one |
| The client's prediction, aim and drawn falls | no | they read held chunks only |

- **What the residency holds goes with its square.** When the table drops one, the residency gives up the chunks and the column tops it holds there, and its revision moves, so that no light is kept that was worked out from them. A wanted chunk whose square is not there keeps it from being settled. Else someone who stands still would never get theirs.
- **A want whose square is not there is owed.** The client's list of what it follows notes it, and whether the whole chunk was asked for. While anything is owed, a pass of bounded length goes over that list, as the digests' does, and starts what can be started, within the client's part of the tick. The wants behind it go on. The client is told nothing: a chunk that takes long is no new case for it. One far from its player stays owed until the player comes or the client lets go, and costs nothing else.
  - **Open (high): the pass is not sure to be served.** A client that keeps sending new wants can spend every part before the pass has a turn. And if what is owed counted as "wants more", the rounds that share out a tick's answers could go on without spending anything. *The check asks:* give what can be started and new wants turns by a fair rule; keep the pass's place and let it go round; keep a want for a whole chunk as one; drop what is owed when the client lets go or leaves; and take part in a further round only after spending the whole part. Test it with wants that never stop, with letting go, and with nothing that can be started.
  - *Refused:* a new refusal. The client takes one as final, so a player who was moved, or looked from the wrong place first, would keep a hole in the view. *Refused:* to hold the queue at the first such want. It keeps back chunks whose squares are there.
- **The desk refuses** an edit or a spawn in a square that is not there. Tools and tests act where players or mobs are, and there the squares are. To make it wait would need slots of its own, a queue that keeps its head, and a place in the players' order, for nobody. *Shown wrong* by a tool that has to act in empty land.

### Joining
Today a request for a seat waits at the gate, and the sim finds the place where one stands before it answers. Only then are chunks sent for.

- **The spawn's squares belong to the server.** All that the search for a place can read, for any seat and with the body's own reach, are asked for from the start and never let go. So a new player waits for no square, and neither does one who finds a seat walled in and tries the next. They take slots of their own, 4 with the base game's spawn, so the table grows to 1063 for 8 players and 256 mobs, and 71 for 16 actors.
- **Someone who comes back asks from the gate.** They are given a vacant seat to hold at once, and the seat asks as a player at the place they left. Once the squares that finding a place reads are there, they are let in as today. Without a held seat, more joins than vacant seats would take turns at asking, and none would have wanted its squares without a break. It also keeps the slots at four for each player.
- **The character is held with the seat.** Otherwise a newcomer could be given its place in a full table of characters while it waits. Its time of play starts only when it is let in.
- **The hold is part 1's,** by the player and not by the gate, for as long as they knock. Here everyone who comes back gets one, not only a player who takes over their own session.
- **The first squares there suffice.** The others of the view may still wait.

**Waits, in ticks.** The last of 4p squares is there (4p − 1) × P + K after they were asked for, and one tick more if a mob's was handed out just before.

| | Let in | One tick more, after a mob's | Stands after its last square, all six chunks a tick for joiners | DESIGN-map.md's bound until one stands |
|---|---|---|---|---|
| One who comes back to a corner of four squares | 12 | 13 | 7 | 23 |
| Eight, each at a corner, far apart | 68 | 69 | 38 | 110 |
| Eight new ones | 0 | 0 | 38 | 40 |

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

- So the slice's demand stays: joiners get the six, or a share. If a joiner in the run's second scene stands more than 40 ticks after its last square, a share is set aside. If none does, the demand has been shown to need nothing.
- The share is not built first, because in the model it doubles a driver's longest halt.
- **Found beside it:** two drivers at 20 m/s stop now and then on six chunks a tick with nobody joining, and so do eight walkers far apart. That is milestone/vehicles' to settle.

### Before the first tick
The server makes, on the starting thread, with the builder that the squares' thread then takes:
1. the spawn's squares
2. those that the content's mobs need to find a place, and those the content's or the save's mobs ask for, so a horde walks on after a restart instead of standing
3. those of edited columns. A save has the edits and not the heights of the sky over them, so their columns are read again. Each such square not in the table is made once in a spare slot, used for all its columns, and dropped

- That is at most 1024 squares for 256 mobs and 1024 for the edits, and in play a few dozen: a square of 1024 m holds a whole camp. At the 5 ms that a usual square takes, even the most is some ten seconds.
- To keep the heights in the save instead would change its format for a start that is seldom slow. *Shown wrong* by a real save that starts more than a few seconds later.
- The save's watch starts with the first tick, so a long start does not trip it. The server says that it listens only after this, and logs one line with how many squares it made and how long that took.

### The ground on the branch
**The chunks are today's, with the height of the surface taken from `List::foot`,** and without buildings, wherever content has a map. It is thrown away with the first real chunk. Every reader then really needs its square, the server, the far tier and the client must agree through it, and a wrong or missing list shows as a wrong hash.
- *The first piece of the real chunk* instead would wait for task/facet-body, and an error in it would look like one of the table.
- *Today's ground with a square's number mixed in* is cheaper, but would not show a list that is wrong inside.

Readers that have to wait refuse a content with a map until their part is built.

### The run that counts
DESIGN.md's run again, with what it leaves out: now the joins wait for their squares, chunks are made from lists, and the far mobs read through the table. It has two scenes, five passes of each.
- **Scene A:** eight come back at one tick.
- **Scene B:** four are in and move, once at 7 m/s and once at 20, and four come back at one tick.

Beside that run's limits: each who comes back is let in within 70 ticks and stands within 40 ticks of its last needed square, and no request runs out. The movers' halts in scene B are written down beside the same drive with nobody joining, for milestone/vehicles, and are no limit here. If only the 40 ticks fail, in scene B, joiners get a share of the six.

### Tests

| Test | What would disprove it | s |
|---|---|---|
| Eight come back far apart in the sim, with mobs, prompt and slow, and some leave again | after any tick that ran, a pose, a character, a held chunk or an admission that differs; one let in after tick 70 or standing after 110; not every square counted late in the slow run | 0.8 |
| A player turns back and forth at the border of asking and of letting go | a second asking for one square | 0.1 |
| Joins with every character taken: one waits while a newcomer comes, one player knocks at two gates, one gives up while its square waits and while it is built, and a gate is taken again by another | the character lost; two seats held for one; a tick after giving up, a seat, a character or an ask still held, or a waiting square's slot; a slot whose square is being built that is given up before D+K, or kept after it unasked | 0.1 |
| A client's want before its square is there, one whose square goes while the answer is made, and a player moved off and back who stands still | a chunk followed and never answered; one behind it that waited; a residency that settles without its chunks, or keeps tops of a square that is gone | 0.2 |
| The voxel, the chunk, the column and the far reader agree over a border; the desk refuses where no square is | any block that differs; a refusal that names nothing | 0.2 |

The third row had a fault the check found: it held that a slot is free a tick after a join is given up. A square that is being built keeps its slot until D+K. It is mended above. The tests for what is owed are still to be added, as asked under **Open**.

## Part 3: far mobs
**A far mob reads no farther than 16 m from where it stood when its turn began,** and nothing in a square that is not there. The table is asked before the store's edits. The first point past either ends the way, and the mob asks again at its next turn. A falling one hangs and keeps its speed.
- Neither may count as "past the allowance": that would give the mob the whole tick alone, and then the next, for ground that no allowance brings.
- Since a mob asks for squares out to 48 m, all it reads and walks until its next turn lies in squares of its own. Without the 16 m, a fast mob could walk on ground that only another's asking brought.

*Test, 0.2 s:* a mob falls where four squares meet, and a far mob is saved in the air at a border and restored. Disproved by a fall that goes on or ends elsewhere than on the ground, and by a hunter that passes the border before its tick or reads past 16 m.

## Part 4: the client's squares
- **Its squares are a small cache that only the making of ground reads,** a chunk's blocks or a column's tops. A chunk that is held needs none. So nothing is refused, nothing is let go for a square's sake, and it does not matter how many squares the wanted chunks lie in.
- **What lacks its square waits in a list of its own,** oldest first. The retry lists of today stop at the first that fails, and one late square would hold up everything behind it.
- **One is made at a time,** in five slots: four for a view, which never touches more, and one more to be written. A slot is taken again when no job uses it, the longest unused first.
- **Open (high): what wakes the list.** The text had the list gone through once when a square lands, and the first that still lacks one ask for the next. That does not always go on. All five slots can be in use, or the workers' queue full, so that no next square is sent and none lands to wake the list. And a square that lands may start nothing, because no chunk slot is free. *The check asks:* at each pump, after the finished jobs are taken in, try again for the square that has been missing longest; keep its place; and keep a square that landed until something that waits for it has started or gone away. Test it with every slot in use, with a full queue, with letting go, and that it recovers.
- **Cost for a view:** four squares at the start or after a leap, and one or two at a border. **For chunks wanted one by one** far apart, as only tests and tools do: a square each, made again if a chunk there has to be made anew after five others. It costs time and is never wrong.
- **No margin, no ticks.** The server's margin is there because the sim may not wait. For the client a square starts when the view's edge, 184 m off, comes to it, and shows that much later: some 5 to 24 ms on the reference machine, a few frames on a slower one.
- **Memory:** 63 KB of lists and one builder of 61 KB, both in the session's block and only for content with a map. The builder is lent to the one task that is out. The workers' own scratch is made before any content is known, so to put it there would charge every game, once for each worker.
- **The workers it has.** A square is one more kind of task. Only one is out at a time, so with two workers one is always left for meshes. A thread of its own would sleep all but a few milliseconds of a walk of a kilometre. *Shown wrong* on a machine with one worker if a player's own block shows late there at a border of squares.
- **A square that is late** looks like chunks that have not come: nothing is drawn there. The prediction has its case already: it shows the server's own pose until the ground is held.

*Tests, 0.5 s:* the replica with its workers over a corner of four squares, after a leap far off, and with chunks wanted in nine squares far apart, slow. Disproved by fewer chunks than the counted number wanted, a hash that is not the server's, or a list that stops getting shorter. The client's block with a map and without, and a session let go while a square is made, and the next one. Disproved by an allocation past the count, or a byte more for content without a map. *By hand:* a real client on a server with a map walks over a border, and no chunk differs from the server's.

*Refused:* a client that keeps its squares as long as it holds chunks of them. A view has at most four and would do. Chunks wanted one by one could lie in any number, so it needs a bound, a refusal past it, and a rule for what to let go. All it saves is a few milliseconds now and then.

## Alternatives refused for these parts
- **One order for chunks and squares,** where a chunk's job makes the square it lacks. It puts milliseconds into a job that has two ticks, and which job pays would depend on the order.
- **A join that is let in at once and stands in the dark.** The sim would need a body without a place, which every reader of a player would have to know.

## What DESIGN-map.md will need then
Lines as of the commit this branch starts from. The numbers are those of the design as it was. The 16 m rule (237, 418) stays.
1. **268 and 439, joiners and the six chunks.** After the demand: "Today the residency shares the six ring by ring over all players, and nobody comes first for having joined. A model that counted ticks had a joiner on its chunks 16 ticks after its last square at most, beside four who drive at 20 m/s. The run of the server on the table decides whether a share has to be set aside."
2. **270 and 440, the join's 5 s, its first half.** "The answer to a join waits for squares and not for chunks: 12 ticks for one and 68 for eight, and one more if a mob's square was handed out just before. With K = 3P, eight are let in after 102 to 104 at P = 3, and after 136 to 139 at P = 4."
3. **253 and 281, the slots.** "4 × (players + mobs) + K/P + the squares that the search for a place at the spawn can read. With 8 players, 256 mobs and the base game's spawn that is 1063."
4. **254 and 431, a list that outlives its slot.** "No list outlives its slot. A job whose square is gone makes nothing: the sim did not want it any more, and a client's answer is owed again."
5. **274, after a restart.** "Before its first tick the server builds the squares of the spawn, those its mobs ask for or need to find a place, and, one after the other, those of the edited columns."
6. **Someone who joins "is not placed yet".** "One who comes back is not placed yet, and holds a seat and the character while they wait. A new player and a respawn at the spawn never wait, since the spawn's squares are always there."
7. **247, "the server makes every chunk a client asks for".** "… and one in a square that is not there is answered when it is."
8. **260, "an edit waits with its chunk".** "A player's edit needs a held chunk, so it never meets a square that is not there. The desk's is refused by name."
9. **261, the client** (part 4). "The client makes its squares one at a time and keeps the last few. What it makes of the seed's ground waits for them."

## Risks
- **The six chunks a tick,** beside players who drive.
- **The pass over what is owed** when a whole view of up to 16 000 chunks waits for squares.
- **The start of an old save** with edits all over the world.
- **The far tier, the joins and the desk are in the horde's code,** which changes on main meanwhile.
