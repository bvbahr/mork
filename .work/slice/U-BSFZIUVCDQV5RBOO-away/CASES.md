# Cases: what can happen while the player is away

Written on 2026-12-27 from the owner's answer of 2026-12-26 (`while-away`, option `locked-room`) and nothing else, by
somebody who hadn't seen the design. How the second table's cases come out is DESIGN.md's to say.

- Label: "In a room with a lock, you and what is in it are left alone"
- Why: "A holiday doesn't ruin you, and the room is worth saving for. Without one you can be robbed where you lie, and
  what you leave outside, a vehicle too, can be stolen."
- Context, not objected to: "nobody kills you in your sleep"

How to read the tables:

- "Away" means the player has left and the character stays in the world. Every case is away unless it says otherwise.
- "Either" means a player or a person run by the computer. The words give no ground to treat them apart. A tester should
  still try both.
- "Can be taken" means a theft must be possible, not that one must happen.
- "Not settled" points to the second table (U numbers).

## 1. Cases

| No. | Where the absent character is | State of its own room | What somebody tries | Who tries | What must happen | Words it follows from |
|---|---|---|---|---|---|---|
| 1 | In its own room | Own, has a lock, locked | Take something the character has on it | Either | It is not taken | "In a room with a lock, you ... are left alone" |
| 2 | In its own room | Own, locked | Take something lying or stored in the room | Either | It is not taken | "you and what is in it are left alone" |
| 3 | In its own room | Own, locked | Kill the character | Either | It stays alive | "nobody kills you in your sleep" |
| 4 | In its own room | Own, locked | Take a thing it left outside | Either | Can be taken | "what you leave outside ... can be stolen" |
| 5 | In its own room | Own, locked | Take its vehicle left outside | Either | Can be taken | "what you leave outside, a vehicle too, can be stolen" |
| 6 | Elsewhere | Own, locked | Rob the character | Either | Can be robbed; the room gives it no cover | "In a room with a lock, you ..."; "you can be robbed where you lie" |
| 7 | Elsewhere | Own, locked | Take something from inside the room | Either | Not settled (U1) | "you and what is in it are left alone" |
| 8 | Elsewhere | Own, locked | Kill the character | Either | It stays alive | "nobody kills you in your sleep" |
| 9 | Elsewhere | Own, locked | Take its thing or vehicle left outside | Either | Can be taken | "what you leave outside, a vehicle too, can be stolen" |
| 10 | In its own room | Own, has a lock, left open | Take from the character or the room | Either | Not settled (U2) | "In a room with a lock" |
| 11 | In its own room | Own, has a lock, left open | Kill the character | Either | It stays alive | "nobody kills you in your sleep" |
| 12 | In its own room | Own, has no lock | Take from the character or the room | Either | Can be taken | "Without one you can be robbed where you lie" |
| 13 | In its own room | Own, has no lock | Kill the character | Either | It stays alive | "nobody kills you in your sleep" |
| 14 | Anywhere not protected by another rule (see U4) | None | Rob the character | Either | Can be robbed | "Without one you can be robbed where you lie" |
| 15 | Anywhere | None | Take a thing it left outside | Either | Can be taken | "what you leave outside ... can be stolen" |
| 16 | Anywhere | None | Take its vehicle left outside | Either | Can be taken | "what you leave outside, a vehicle too, can be stolen" |
| 17 | Anywhere | None | Kill the character | Either | It stays alive | "nobody kills you in your sleep" |
| 18 | In its own room, the player has only just left | Own, locked | Take from the character or the room | Either | Nothing is taken, from the first moment of being away | "while you are away"; "you and what is in it are left alone" |
| 19 | In its own room, the player has just come back | Own, locked for the whole absence | Nothing new; the player looks over what there is | Either tried during the absence | Character alive; all it had on it and all in the room is still there | "you and what is in it are left alone"; "A holiday doesn't ruin you" |
| 20 | In its own room, before the player leaves | Own, locked | Take or kill while the player is still there | Either | Not settled (U3) | "What can happen to you while you are away" |

## 2. The words don't say

| No. | Case | Readings |
|---|---|---|
| U1 | The character is elsewhere; things are in its locked room | a) The room's contents are safe whether or not the owner is in it. b) The contents are safe only while the owner is in the room with them. |
| U2 | A room that has a lock but was left open | a) Having a lock is enough. b) The lock must be locked. |
| U3 | The player is present, not away | a) The room protects only while the player is away. b) It protects at all times. Also open: whether "nobody kills you in your sleep" covers a present player whose character sleeps. |
| U4 | A guest, with no room, in somebody else's locked room | a) "In a room with a lock" covers anybody inside. b) It covers only the room's owner. |
| U5 | A guest, who has a locked room of its own, in somebody else's locked room | a) Covered by the room it is in. b) Not covered, being outside its own. |
| U6 | A guest's things left in somebody else's locked room | a) Safe as "what is in it". b) Safe only if they belong to the owner. c) "left outside" counts them as unprotected. |
| U7 | Somebody else is inside, or already was, when the door is locked with the absent character there | a) "left alone" binds them too. b) The lock only keeps others out, and one already inside can take. |
| U8 | A person with a key or a right to enter: a co-owner, a housemate, a landlord, a friend | a) "left alone" holds against them too. b) Whoever can open the lock can take. |
| U9 | A shared room, or a room rented and then lost while away (unpaid, ended, sold) | a) Protection lasts for the whole absence. b) It ends with the right to the room. Then: what happens to the character and the contents. |
| U10 | Breaking the lock, the door or a wall; picking the lock | a) A locked room cannot be broken into while its owner is away. b) "left alone" is only as strong as the lock or wall. |
| U11 | The room is damaged or burns; hazards, animals, cold, hunger, illness | a) "left alone" and "nobody kills you" are about what others do. b) The absent character and its room come to no harm at all. |
| U12 | A character that was hurt, poisoned or starving when the player left | a) It can die of that, as nobody kills it. b) It cannot die while away. |
| U13 | Harm short of death: hitting, moving, carrying off, tying, waking the absent character | a) "left alone" forbids it in the locked room, but elsewhere it can happen. b) Only theft and killing are ruled on. Also open: whether harm can leave it unable to live on without being a kill. |
| U14 | A theft by force that would kill | a) The theft goes ahead and the character survives. b) The whole act is refused. |
| U15 | A vehicle or thing that is locked but outside | a) Stealable, being outside. b) Its own lock protects it. |
| U16 | A vehicle that can be lived in, has a lock, and the character is in it | a) It is "a room with a lock". b) It is "a vehicle" and can be stolen or robbed. |
| U17 | A vehicle inside a locked room or a locked garage | a) It is in "a room with a lock" and safe. b) Only the room the owner lives or lies in counts. |
| U18 | A second locked room of the same owner, where the character is not | a) Protected like the first. b) Protected only if the character is in it (see U1). c) Only one room counts. |
| U19 | "In your sleep" and the absent character that is not asleep (walking, working, moved by others) | a) Every absent character is asleep and cannot be killed. b) Only one lying asleep is covered. |
| U20 | Where the character goes when the player leaves | a) It stays where it was left. b) It goes to its room if it can. |
| U21 | What counts as away: a chosen leave, a lost link, a crash, standing idle; and leaving in the middle of a fight or theft | a) Away starts as soon as the player is gone. b) Only a proper or settled leave counts, after some delay. |
| U22 | A theft started before the player left, or a room left locked too late | a) Protection stops it at the moment of leaving. b) What was started may finish. |
| U23 | Taking by means that are not theft: debts, fees, rent, law, seizure, spoiling, decay | a) "left alone" covers these. b) It covers only what others take on their own account. |
| U24 | After return: things lawfully stolen during the absence | a) They stay gone with no notice. b) The player must be able to find out what happened. The words of the chosen option say neither. |
| U25 | A world of one player, closed | The context says it stands still. Open for a shared server that nobody is on, and for a one-player world left running: a) same rules. b) nothing happens. |

## 3. How to check each case

| No. | To pass, the tester must see | How it could look passed while broken |
|---|---|---|
| 1 | A real try, by each kind of taker, at a thing on the character; it is refused and the thing is still on the character afterwards | The try failed for another reason, such as being out of reach or the taker's hands being full |
| 2 | A real try at each kind of place a thing can be in the room; all refused, all things still there | Only loose things were tried, and things inside boxes can still be taken |
| 3 | A killing blow or other sure means is used and the character lives, then and later | The death is only delayed and happens when the player returns or the server restarts |
| 4 | The taker picks up the outside thing and keeps it; it is still gone when the player returns | It seems gone but comes back on the owner's return |
| 5 | The taker gets the vehicle and can use or move it; the owner does not have it on return | It can be moved a little or emptied, but not really taken |
| 6 | The thing leaves the absent character and stays with the taker after the owner returns | It works only for a player, and computer-run persons never try |
| 7 | Nothing to pass until U1 is answered | A test written now would fix one reading without the owner |
| 8 | A sure means of killing is used away from the room and the character lives | The character survives only because it was taken out of the world when the player left |
| 9 | The thing and the vehicle are both taken and stay taken | Only one of the two was tried |
| 10 | Nothing to pass until U2 is answered | The door looks open but the game still treats it as locked, or the reverse |
| 11 | With the door open, a killing try from inside the room fails | Nobody could get in, so no try was really made |
| 12 | A theft from the character and from the room both succeed | The game counts every owned room as protected, but the test only took from the character in a place that is not the room |
| 13 | A sure means of killing is used in the room and the character lives | The try was stopped by the door or distance, not by the rule |
| 14 | A theft from the absent character succeeds, by each kind of taker | The test character was still marked present, so the away state was never tried |
| 15 | The thing is taken and stays taken | It vanished through clean-up or decay, not theft |
| 16 | The vehicle is taken and stays taken | It vanished or was reset by the server, not taken by anybody |
| 17 | A sure means of killing is used and the character lives | The character is hidden or unloaded, so nothing could reach it |
| 18 | A try made at once after leaving is refused | The test waited before trying, and there is a gap right after leaving |
| 19 | After a long absence with real tries, also across a server restart, a full list of things matches the one made on leaving | The list is restored from a copy on return, while the takers still hold the same things (doubled goods) |
| 20 | Nothing to pass until U3 is answered | A rule that protects at all times passes every away test and is never noticed |

In all rows where something must be refused: the room, its owner and its lock must still be so after a server restart,
and the check should be made again then.
