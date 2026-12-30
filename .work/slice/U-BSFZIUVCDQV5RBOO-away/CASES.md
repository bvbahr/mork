# Cases: what can happen while the player is away

**Since 2026-12-28 the character is removed as its player leaves** (the owner). The rows in which somebody takes from
it, kills it or comes on it are taken out, and nothing else is changed: the others stand as they were written, with
their numbers. "In its own room" and "Elsewhere" now say where the player left. Where a row says "from the character or
the room", only the room is left to try. DESIGN.md has settled since: U1 as a, so nothing is taken in case 7, and U2 as
b, so in case 10 it can be taken. Both are to be tried as cases 2 and 12 are.

Written on 2026-12-27 from the owner's answer of 2026-12-26 (`while-away`, option `locked-room`) and nothing else, by
somebody who hadn't seen the design. How the second table's cases come out is DESIGN.md's to say.

- Label: "In a room with a lock, you and what is in it are left alone"
- Why: "A holiday doesn't ruin you, and the room is worth saving for. Without one you can be robbed where you lie, and
  what you leave outside, a vehicle too, can be stolen."
- Context, not objected to: "nobody kills you in your sleep"

How to read the tables:

- "Away" means the player has left. Every case is away unless it says otherwise.
- "Either" means a player or a person run by the computer. The words give no ground to treat them apart. A tester should
  still try both.
- "Can be taken" means a theft must be possible, not that one must happen.
- "Not settled" points to the second table (U numbers).

## 1. Cases

| No. | Where the absent character is | State of its own room | What somebody tries | Who tries | What must happen | Words it follows from |
|---|---|---|---|---|---|---|
| 2 | In its own room | Own, locked | Take something lying or stored in the room | Either | It is not taken | "you and what is in it are left alone" |
| 4 | In its own room | Own, locked | Take a thing it left outside | Either | Can be taken | "what you leave outside ... can be stolen" |
| 5 | In its own room | Own, locked | Take its vehicle left outside | Either | Can be taken | "what you leave outside, a vehicle too, can be stolen" |
| 7 | Elsewhere | Own, locked | Take something from inside the room | Either | Not settled (U1) | "you and what is in it are left alone" |
| 9 | Elsewhere | Own, locked | Take its thing or vehicle left outside | Either | Can be taken | "what you leave outside, a vehicle too, can be stolen" |
| 10 | In its own room | Own, has a lock, left open | Take from the character or the room | Either | Not settled (U2) | "In a room with a lock" |
| 12 | In its own room | Own, has no lock | Take from the character or the room | Either | Can be taken | "Without one you can be robbed where you lie" |
| 15 | Anywhere | None | Take a thing it left outside | Either | Can be taken | "what you leave outside ... can be stolen" |
| 16 | Anywhere | None | Take its vehicle left outside | Either | Can be taken | "what you leave outside, a vehicle too, can be stolen" |
| 18 | In its own room, the player has only just left | Own, locked | Take from the character or the room | Either | Nothing is taken, from the first moment of being away | "while you are away"; "you and what is in it are left alone" |
| 19 | In its own room, the player has just come back | Own, locked for the whole absence | Nothing new; the player looks over what there is | Either tried during the absence | Character alive; all it had on it and all in the room is still there | "you and what is in it are left alone"; "A holiday doesn't ruin you" |

## 2. The words don't say

| No. | Case | Readings |
|---|---|---|
| U1 | The character is elsewhere; things are in its locked room | a) The room's contents are safe whether or not the owner is in it. b) The contents are safe only while the owner is in the room with them. |
| U2 | A room that has a lock but was left open | a) Having a lock is enough. b) The lock must be locked. |
| U3 | The player is present, not away | a) The room protects only while the player is away. b) It protects at all times. Also open: whether "nobody kills you in your sleep" covers a present player whose character sleeps. |
| U6 | A guest's things left in somebody else's locked room | a) Safe as "what is in it". b) Safe only if they belong to the owner. c) "left outside" counts them as unprotected. |
| U8 | A person with a key or a right to enter: a co-owner, a housemate, a landlord, a friend | a) "left alone" holds against them too. b) Whoever can open the lock can take. |
| U9 | A shared room, or a room rented and then lost while away (unpaid, ended, sold) | a) Protection lasts for the whole absence. b) It ends with the right to the room. Then: what happens to the character and the contents. |
| U10 | Breaking the lock, the door or a wall; picking the lock | a) A locked room cannot be broken into while its owner is away. b) "left alone" is only as strong as the lock or wall. |
| U15 | A vehicle or thing that is locked but outside | a) Stealable, being outside. b) Its own lock protects it. |
| U17 | A vehicle inside a locked room or a locked garage | a) It is in "a room with a lock" and safe. b) Only the room the owner lives or lies in counts. |
| U18 | A second locked room of the same owner, where the character is not | a) Protected like the first. b) Protected only if the character is in it (see U1). c) Only one room counts. |
| U21 | What counts as away: a chosen leave, a lost link, a crash, standing idle; and leaving in the middle of a fight or theft | a) Away starts as soon as the player is gone. b) Only a proper or settled leave counts, after some delay. |
| U22 | A theft started before the player left, or a room left locked too late | a) Protection stops it at the moment of leaving. b) What was started may finish. |
| U23 | Taking by means that are not theft: debts, fees, rent, law, seizure, spoiling, decay | a) "left alone" covers these. b) It covers only what others take on their own account. |
| U24 | After return: things lawfully stolen during the absence | a) They stay gone with no notice. b) The player must be able to find out what happened. The words of the chosen option say neither. |
| U25 | A world of one player, closed | The context says it stands still. Open for a shared server that nobody is on, and for a one-player world left running: a) same rules. b) nothing happens. |

## 3. How to check each case

| No. | To pass, the tester must see | How it could look passed while broken |
|---|---|---|
| 2 | A real try at each kind of place a thing can be in the room; all refused, all things still there | Only loose things were tried, and things inside boxes can still be taken |
| 4 | The taker picks up the outside thing and keeps it; it is still gone when the player returns | It seems gone but comes back on the owner's return |
| 5 | The taker gets the vehicle and can use or move it; the owner does not have it on return | It can be moved a little or emptied, but not really taken |
| 7 | Nothing to pass until U1 is answered | A test written now would fix one reading without the owner |
| 9 | The thing and the vehicle are both taken and stay taken | Only one of the two was tried |
| 10 | Nothing to pass until U2 is answered | The door looks open but the game still treats it as locked, or the reverse |
| 12 | A theft from the character and from the room both succeed | The game counts every owned room as protected, but the test only took from the character in a place that is not the room |
| 15 | The thing is taken and stays taken | It vanished through clean-up or decay, not theft |
| 16 | The vehicle is taken and stays taken | It vanished or was reset by the server, not taken by anybody |
| 18 | A try made at once after leaving is refused | The test waited before trying, and there is a gap right after leaving |
| 19 | After a long absence with real tries, also across a server restart, a full list of things matches the one made on leaving | The list is restored from a copy on return, while the takers still hold the same things (doubled goods) |

In all rows where something must be refused: the room, its owner and its lock must still be so after a server restart,
and the check should be made again then.
