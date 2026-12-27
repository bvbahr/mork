# Design: goods

Who has what, how it changes hands, and how a world shows that nothing got lost. The milestone's DESIGN.md has the
shapes ("Goods", "Things", "An end", "What the loader checks"), and U-F2JVAWLZO5JJKX42's has the persons. This page says
how the goods are kept, moved, saved and tested.

How to read it. What it says of today's code was read at 55f8a2acd, not run. [probe] marks a throwaway program of some
150 lines, run for this page on the loaded build host: the table and the two functions below against a simple account.
Its times are an order of magnitude and no more. Everything else that has a figure is reckoned.

## The shape in short

1. **One sorted array of stacks.** A row is holder, item and amount, and the array is in the order of holder and item.
   So a holder's goods lie side by side, two rows for one stack can't both be in order, and saving is writing it out.
2. **The exchange works out the outcome before it writes.** After the last check nothing can fail, so "all or none"
   needs no copy of the table and no way back.
3. **The settlement hands over whole rows,** and can't fail for want of a row, of room, or of a larger number.
4. **One type owns all of it.** `Society` holds the persons, the things, the stacks and the book. Only its functions
   move goods, and each of them puts the kits right before it returns.
5. **Newcomers have rows and amounts kept back for them,** which no exchange can use up.
6. **The engine knows sizes, rooms and ways as numbers.** What they stand for is content.

## Holders

| Holder | Named by | Can hold | In this slice |
|---|---|---|---|
| a person, a player's character too | `PersonId` | `person_room`, one figure for all | alive, or dead with their goods on them |
| a thing: a chest, a load bed | `ThingId` | its kind's `room` | content places it in a new world. It stays |
| a spot: a counter, a shelf | the rank of its key | its own `room`, or none, and then it is no holder | one-day's spots, with one more field |

- `Holder` is an enum of these three. Its order is the order of the table: kind first, then number. Jobs and works add
  their variants with their slices.
- **One figure for all persons,** as players and persons carry alike (the owner, 2026-12-26). One by actor kind would be
  a field of `actors.json`, and nothing asks for it yet.
- **A thing's row** is number, kind and place, the place in one-day's whole micrometres. Owner, look, condition and
  `numbers` come with the slices that read them. `server/src/society/things.rs` has a fixed array and the next number.
  Nobody makes or takes away a thing here, so there are no functions for that.

## Size and room

Each item has a `size`, a whole number from 0 to 65,535. A holder is as full as the sum of size times amount. Content
picks the unit. Whole numbers, because "filled to the last unit" has to mean the same on every machine.

**The rule: an exchange is refused for room when it leaves a living holder further over their limit than they were.**

> over = the larger of 0 and (sum of size × amount − limit). Refused when over *after* > over *before*
>
> limit = the holder's room, and for a person also the `adds_room` of the one good they have that adds most

It is asked of the whole outcome, for givers as for takers, and never leg by leg. All else follows from it. Here for a
person with a room of 100 and packs of size 1 that add 100:

| Case | Full before, after | Over before, after | Outcome |
|---|---|---|---|
| Swaps ten small things for one as large as the ten | 100 of 100, 100 of 100 | 0, 0 | taken |
| Gives 5 | 110 of 100, 105 of 100 | 10, 5 | taken |
| Swaps for something of the same size | 110 of 100, 110 of 100 | 10, 10 | taken |
| Is given a good of size 0, such as money | 110 of 100, 110 of 100 | 10, 10 | taken. It takes a row and no room |
| Is given 1 | 110 of 100, 111 of 100 | 10, 11 | refused |
| Is given their first pack | 100 of 100, 101 of 200 | 0, 0 | taken |
| Gives one of two packs | 200 of 200, 199 of 200 | 0, 0 | taken |
| Gives their only pack | 150 of 200, 149 of 100 | 0, 49 | refused |
| Gives it with 49 of what they carry | 150 of 200, 100 of 100 | 0, 0 | taken |
| Is over already, and gives their only pack | 210 of 200, 209 of 100 | 10, 109 | refused |

If content lowers a limit, a save with somebody over it loads, and they are asked by the same rule.

**A good that lets somebody carry more** has `adds_room`: a bigger pack.
- It counts for *persons* only. In a chest it is a good like any other. Otherwise a chest full of packs is bottomless.
- *Only the largest one counts.* If they added up, packs in packs would carry everything.
- **Who needs it can't give it away alone.** Else one pack handed round would fill everybody in turn. What was in it
  can go along with it, in the same exchange. That is seven other goods at most, and whoever has more puts some down
  first.
- *A settlement can take it,* and then they are over.
- *A dead person is not asked about room.* Otherwise nobody could take the pack off a full body.

## The table

`server/src/society/goods.rs#Stacks`: a boxed array of `world.society.capacity.stacks` rows, and how many are used. A
row is 16 bytes: holder 8, item 1 and three of padding, amount 4. An amount is a u32, and never 0 in a row.

- *A holder's rows* are one slice, found by two bisections. One stack is found by one.
- *A row that comes or goes* moves those behind it by one place.
- **Alike bit for bit.** The array depends on who has what, and not on how it came about. Two runs with the same outcome
  have the same bytes. Nothing in it is hashed or drawn.
- *The mark* becomes the last part of the order when slices 5 and 9 bring it. The row then grows to the milestone's 48.

**What it costs** [probe], with some 4,000 rows used, on the loaded build host:

| Work | Row of 16 bytes | Row of 48 bytes |
|---|---|---|
| The dearest exchange: eight legs, eight rows go and eight come, all at the front of the table | 14 µs, 26 at p99 | 38 to 58 µs, 93 at p99 |
| A settlement of 30 rows that moves them across the table | 26 µs, 36 at p99 | 67 to 103 µs, 177 at p99 |
| A copy of the whole table, as the cut makes it | 1.2 µs | 4 to 6 µs |

A common exchange is two legs that change amounts and move no row. The dearest one, by all of 64 persons in one tick, is
about 1 ms here, and with marks 3 to 4 ms. So the first is good enough as it is. Before marks come, slice 5 looks at the
measured figure. If it is too much, the changes of one exchange go in with one pass over the table, and nothing outside
`Stacks` notices.

## How large

| Capacity | First game | Why | Limit in code |
|---|---|---|---|
| `stacks` | 4,096 | 320 persons with 10 kinds each and 100 other holders with 8 are 4,000 | 65,536 |
| `things` | 128 | the 100 holders that aren't persons are things or spots | 4,096 |
| ways | 8 | brought in, gone, used up, made, and a few of the game's | 32 |
| spots, persons | as in one-day | | |

That is 64 kB for the stacks, 5 kB for the things and 2 kB for the book, once live and once more for each image of the
save. The milestone counts on somewhat over 1 MB for everything.

Two declared capacities bound the persons: 64 run by rules (`world.society.capacity.persons`) and 256 characters
(`capacity.characters`). Slice 12 adds bodies. All 420 holders with all 30 kinds would be 12,600 rows, which a game
doesn't reach. If one comes near, the exchange is refused and the stats show it.

## What is kept back for newcomers

A newcomer needs rows, and the world must have room for their amounts. Both have two lines:

| | An exchange keeps to | A join and the loader keep to |
|---|---|---|
| Rows | `capacity − seats × the kinds a newcomer begins with` | `capacity` |
| Amount of each item in the whole world | `u32::MAX − seats × what a newcomer begins with of it` | `u32::MAX` |

- *An exchange* is refused only when it makes the number larger *and* would end past its line. So with a full table a
  swap of whole stacks still goes. Persons run by rules who come later (slice 12) keep to the same line.
- *A join* that replaces a character takes that one's rows and amounts off first, then adds the newcomer's.
- The lines are fixed at the start. Newcomers can use up what is kept back, one after the other. Then joins are declined
  until goods are gone.

With k starting kinds the first game's exchange line is 4,096 − 8k, which holds the 4,000 for up to 12 kinds. The base
game has 256 characters who begin with two items: 512 rows, a capacity of 1,024, and with 8 seats a line at 1,008.

**Of content the loader wants,** for rows and for each item: what a new world begins with + `capacity.characters` × what
a newcomer begins with fits the full line. So in a new world without trade no join is ever declined for goods. It
refuses the content otherwise, and names the capacity to raise, or the item and its starting amount to lower.

**Of a save it reckons the same,** with what the save has: the rows of all other holders, and for each place in the
characters' table the larger of what its character has and what a newcomer begins with. The same goes for amounts. If
that doesn't fit, the save loads, and the log says so: "Newcomers can be declined for goods: with every character's
place taken this world needs {n} stacks, and capacity is {c}. Increase world.society.capacity.stacks to {n}." This can't
be a refusal. A game with trade fills its table up to the line by itself, and must be able to load what it saved.

**Why two stacks can always merge.** A settlement adds stacks up and may not fail. No stack is larger than what the
whole world has of its item, and that never passes `u32::MAX`. The book knows it without counting: began + in − out. It
only grows by an exchange, a join or a load, and each of them asks. This bounds a game's money at some 4,290 million,
which content can live with by picking a larger unit.

## The exchange

`Society::exchange(legs)` takes one to eight legs. A leg is item, amount, from and to, and each end is a holder or a
way. It has one amount and two ends, so what goes out comes in without a check.

The checks run in this order. The first that fails is the refusal, with the first leg it fails for:

| # | Refusal | When |
|---|---|---|
| 1 | `Malformed` | no leg or more than eight, amount nought, both ends the same or both ways, a way used against its direction |
| 2 | `Gone` | an end that isn't there or holds nothing in content, or a taker who is dead. A dead giver is fine |
| 3 | `NotEnough` | a holder has less of an item than *all its outgoing legs together* ask for |
| 4 | `NoRoom` | the rule in "Size and room", for any holder in it, giver or taker |
| 5 | `TooMany` | the world's amount of an item would grow past the exchange's line, or all of it that ever came in past a u64 |
| 6 | `StacksFull` | the rows would grow past the exchange's line. It names no leg, as it is about all of them |

Then it writes: rows that go, amounts that change, rows that come, the book, the kits.

- **What comes in can't go out again in the same exchange.** Check 3 asks what a holder had *before*. So the order of
  legs never matters, and nobody pays with money they are only about to get.
- **One holder or one item in several legs** is added up first. Eight legs name at most 16 pairs of holder and item,
  kept in an array on the stack. All sums are u64: eight times the largest amount, and size × amount over 255 items,
  fit.
- **Two exchanges in one tick** run one after the other, in the order their callers have. The second sees what the first
  left. If both want the last one, the second is refused with `NotEnough`. What decides the order is the caller's to
  settle by a stable number, never by when a message came in.
- **No heap,** as the sim thread needs (D-NQZOY45L24TQMRQ7).
- Refusals are counted by reason in `ServerStats`, with rows used and the most ever used, as a full table changes the
  game without a word.

**What a player may be told of it.** These reasons are exact, and are for the server's own code. Asked often enough they
would tell what somebody has, how full they are and that they are dead (D-FM5HROUS7T3JWQNK). So a player's request never
gets to the exchange by itself. Whoever delivers one asks first, on the tick it is carried out and for every holder in
it: is it the asker, or is it open to them, in reach *and in sight at this moment*, and may they take from it or give to
it? If not there is **one refusal**. It says that this can't be done, and nothing more, and it is the same for a holder
who is dead, empty, full, far away or not there at all, and for a chest that was open and has gone behind a door since.
Only after that the exchange's reason may go to the screen. The server builds the legs, and a request has no form for a
way.

*This slice delivers no client's request.* No message names a holder, and the callers are the server's own. Slice 6
builds that check with the first request, and tests it, also with a holder that goes out of sight and stays in reach.

## The settlement

`Society::settle(from, to)` hands every row of one holder to another, or out by a way.
- *The receiver has such a stack already:* the amounts are added, and a row falls away. So the number of rows never
  rises.
- *To itself* it does nothing.
- It asks neither for room nor whether the receiver is alive. A receiver who isn't there is a fault in the code and
  panics, like any broken index. All callers take it from the same tick's tables.
- **This slice has one kind: all rows of one holder.** By person or job named in a mark, or changing a mark only, come
  with slices 5, 9 and 15.

## Ways and the book

`goods_ways` in content is a keyed map (D-KXNRJ3JUHPPXMNEZ): a namespaced key, and an entry whose `direction` is `in` or
`out`. A way's number is its key's rank, as an item's is. The field isn't called `ways`, as the same file has the ways
that people walk. Two of them have a job that the engine itself needs, and content says which: `newcomer`, by which
newcomers' goods come in, and `gone`, by which goods leave with a person. The loader refuses a job without a way, or
with one of the wrong direction.

The **book** has for each item what the world began with and one sum for each way, all u64. The array has a place for
every pair, so it has no capacity of its own and is never full.

**Why no sum in it can overflow.** One check is enough: *began + all that came in* fits a u64. An exchange, a join and
the loader ask it.
- Each incoming sum is a part of that total, so it fits.
- What the world has is that total less all that went out, and is never below 0. So all that went out is at most the
  total, and so is each outgoing sum.
- A settlement by a way adds nothing to the total. It takes out what its holder has, which is part of what the world
  has. So what has gone out afterwards is still at most the total, also when it is everything the holder had at their
  end.

No game played comes near the total: at a million a second it takes over 500,000 years.

`Book::balance(stacks)` is one function: for each item, began + in − out against the sum of its stacks. The loader calls
it and so do the tests, after every draw. The running server doesn't.

It can't see goods with the wrong holder. The tests' second account does.

## The kit

D-P4LVRTC4GUFM4IHU stays: a slot is an item number, 0 is empty. The rules that tie it to the goods:

- An item says `to_hand`: whether it belongs in a slot at all. Money and sacks of grain don't.
- **A new character's kit is `spawn_kit`, written whole,** in content's order and with slot 0 in the hand. All other
  starting goods arrive after it, by the next rule. The loader refuses an item in `spawn_kit` that isn't `to_hand`.
- **When the last one goes,** its slot is emptied. The slot in hand stays chosen, so the hand is empty.
- **When some of a `to_hand` item arrives** and no slot has it, it takes the lowest empty slot. If none is empty it is
  carried without one. That holds for more of the same, too.
- **One exchange is one change:** first every slot is emptied whose item is gone in the outcome, then what arrived goes
  into the slots that are left, the lower item number first. So whoever swaps the lamp in their hand for another, with
  every slot full, has the other one in the hand, whichever leg came first.
- *An emptied slot isn't refilled* from what is carried without one. Else something else jumps into a hand by itself. A
  good that newly arrives may land in the empty slot in hand. That one was just taken.
- *An item is in one slot at most,* since one stack is behind it. `spawn_kit` may name an item twice today
  (`items/validate.rs`). No set does, and the loader now refuses it.

**The hand that others see.** An actor's `wielded` is written at two places today, `Sim::admit` and a hand input
(`Sim::step_player`). It has to follow the kit at three moments, all by one function that reads the person's row:
- *Whenever an actor is made for a person:* a join, a body that comes out, and the first ones after a load. A new
  actor's hand is empty (`Actor::new`), and the kit needn't have changed for that to be wrong.
- *A hand input,* as today.
- *When goods change what is in the hand.* `Society` notes whose hand its functions changed, and the tick writes those
  who have an actor, after the persons' part and before the mobs look and the clients are told.

It isn't written for everybody on every tick, as many tests of the sim put an item into an actor's hand without a kit.
**What clients are told** stays: the number of slots through content, and the item in each actor's hand.

## Newcomers

**What they begin with.** `spawn_kit` stays, and each item in it brings one of itself. So the sets that override it
change nothing. `starting_goods` adds amounts of any item. It is in `society.json` and not beside `spawn_kit`, as
`items.json` goes to every client, and nobody is told amounts before slice 6. The loader wants all of it together to
leave a person within their limit. It comes in by the way `newcomer`.

**The join** looks for everything before it changes anything:
1. seat, place to stand and slot, as `Sim::admit` does today
2. a place in the characters' table. `Characters::create` finds the place and takes it in one go. It is split in two:
   one that finds, and one that takes what was found
3. rows, and the amount of each item, against the full lines, and the book's total

If 3 fails, the join is declined. `gate.rs#Full` gets two more: `Stacks` and `Amounts`, with their words in
`session.rs#full_detail`: "no room for what a newcomer begins with: world.society.capacity.stacks is 4096", and "the
world has as much as it can of something a newcomer begins with". Which item that is goes to the server's log and not to
the client. On the wire both are `Decline::ServerFull`, as for the others, so the protocol stays.

Only then the replaced person ends, and the new one gets number, row, goods and kit.

**A player who comes back** needs no rows and is never declined for goods.

## The two ends

| | `Society::die(person)` | `Society::remove(person)` |
|---|---|---|
| Who | alive | alive, which is "without a body", or dead, which is the body going |
| Row | stays, marked dead | goes. The number is never used again |
| Goods | stay on them. Others may take them, by an exchange | out by the way `gone` |
| Kit | stays, and empties as goods are taken | goes |
| Rows of the table | the same number | fewer |

- *Marked dead* is a field that one-day's row doesn't have. It comes here.
- A dead person isn't stepped. `die` writes their place, as a trip's clock would carry them on. The body stands there
  and folds by one-day's rules, so its slot needs nothing new. Lying down, and when the body goes, are slice 12's.
- **Only persons run by rules die in this slice.** A dead person whom a player played keeps a row, while the player's
  next character needs one. One-day has one row for each character. How many more there are is slice 12's to say, and
  `die` refuses a played person until then.
- *Who calls them here:* `remove` is called by the join that replaces a character, and by the operator's removal
  (`operator.rs#remove_character`). `die` is called by tests alone.
- The operator's removal works on the image. So **the image holds the same `Society` type as the sim,** and a cut copies
  the arrays into it. No second function takes a character's goods away and forgets the book.

## Content

| File | Field | Kind | Meaning |
|---|---|---|---|
| `items.json`, each item | `size` | tuning | how much room one takes |
| | `adds_room` | tuning | what the largest one adds to a person's room, or `null` |
| | `to_hand` | tuning | whether it goes into a kit's slot |
| `society.json` | `person_room` | tuning | how much a person carries |
| | `starting_goods` | tuning | item → amount, beside what `spawn_kit` brings |
| | `goods_ways` | key and direction structural | see "Ways and the book" |
| | `newcomer`, `gone` | tuning | the ways for these two jobs |
| | `thing_kinds` | keys structural, `room` tuning | |
| | `things` | not in an identity, new worlds only | key → kind, place and goods |
| | a spot's `room` and `goods` | tuning; `goods` for new worlds only | beside one-day's key and place |
| | a person's `goods` | new worlds only | beside one-day's fields |
| `server.json` | `world.society.capacity.stacks`, `.things` | tuning | with the persons' |

All fields must be written, `null` and empty lists too, as `light` must be today. `items.rs` is a protocol source, so
its new fields move the protocol's digest. Goods of a new world are what it *began with*, and fill the kits of its
persons by the rules above. The loader holds them to every room and to the table. Things are numbered in the order of
their keys, and like `world.mobs` they are for new worlds: a save has its own.

**Why a new file.** Names of ways, of kinds of things and one-day's roles and spots are structure: a save read with
others means something else. In `server.json`, where `world.society` lies, a renamed way would load without a word, as a
local file enters neither identity (D-2SMYAVH65PNJUJ37). A shared file would send every client all persons, their days
and their goods, against D-FM5HROUS7T3JWQNK. So `society.json` is a local file of the server, a second field of
`ServerLocal`. Capacities stay in `server.json`.

**One identity for the save.** The save has the structural identity in its head today. In its place comes the *save
identity*: a digest over the structural identity, over the source that declares `society.json`, as
`STRUCTURAL_SCHEMA_DIGEST` is made, and over **every structural fact** in that file, not only names:
- each goods way's key and direction, and each kind of thing's key
- each spot's key and place, and the key and two spots of each walked way that is drawn by hand
- each role's key, and its day's steps by count and order

It takes the file's type apart without `..`, as `MorkContentIdentity::of` does, so a new field doesn't compile until
somebody has said what it is. `codec.rs#check` still compares one number. No client ever sees it, and the two identities
that clients share stay as they are, the one their caches go by among them. One-day needs this first, for its roles and
spots, and builds it with its persons-saved.

**Test content.** `mork.test.society` has three goods: `token` (size 0), `sack` (adds room), `lamp` (`to_hand`, gives
light). And two kinds of things, `chest` and `load_bed`, one of each, a shelf that is a spot, and four goods ways. The
packs `mork.deadvox` and `mork.test` get sizes for their items, a `person_room`, two goods ways and nothing else.

## The save

`FORMAT` rises with each step that changes what is saved. After the persons come:
1. the things: next number, count, rows
2. the stacks: count, and for each holder's kind, holder's number, item and amount, 10 bytes
3. the book: for each item what it began with and each way's sum. Their count follows from content

The dead flag is in the person's row. The reader refuses, each prefixed with "Cannot load {path}: " as today:

| Fault | Words |
|---|---|
| too many rows | "Save needs {n} stacks; capacity is {c}. Increase world.society.capacity.stacks." and the same for things |
| a row there twice | "duplicate stack: {holder} has {item} twice" |
| out of order | "stack of {holder} and {item} is out of order after {holder} and {item}" |
| no such holder | "stack of {item} belongs to missing {person 7, thing 7 or spot 7}" |
| a kind of thing or a spot without room | "stack of {item} belongs to {spot key}, which holds nothing. Restore its room in society.json." |
| amount nought, or an item beyond content's | "stack of {holder} has no amount", "stack of {holder} has unknown item {n}" |
| a thing's number or kind | "thing id {n} is not below next thing id {m}", "duplicate thing id {n}", "unknown thing kind" |
| a kit against the goods | "kit of person {n} names {item}, which they have none of", or "... twice" |
| a character who plays a dead person | "character {fingerprint} plays person {n}, who is dead" |
| the book's total | "more {item} came in than the book can say" |
| the book | "The goods don't balance: the book has {a} of {item} and the stacks have {b}, {d} too many." or "too few" |
| more than an amount can say | "there are {a} of {item}, more than {most}" |

- **The book is judged after the checksum,** all else while reading, as today. A flipped bit in an amount is then "world
  checksum mismatch", which it is, and not an accusation of the book.
- Sums while checking are checked additions, so a save made by hand can't overflow the reader.
- *Over the limit isn't a fault.* Sizes are tuning, and D-2SMYAVH65PNJUJ37 wants a tuned world to load.
- `to_hand` is tuning too: a kit keeps an item that no longer goes to hand until it runs out.
- *Holders are named by number* in these words, but spots and items by key.

## What else was weighed

| Way | Why it lost |
|---|---|
| Rows in no order, with a free list | quicker to add to. Then a holder's goods need an index that isn't saved, and the bytes depend on history |
| A row of fixed places for each holder | no moving at all. 420 holders × 30 kinds, and with marks no fixed number is enough |
| Write leg by leg, and take it back at a refusal | needs an undo that is only used when something is wrong already, and a leg could then pass on what it just got |
| Copy the table, change the copy, swap | simple and right. It needs the table twice, and copies it for every refusal |
| Packs that add up, or a pack as a thing with its own goods | the first has no end. The second makes "who has it" a chain, and every rule about holding has to follow it |
| A digest of `society.json` beside the structural identity | two numbers and two checks for one question: does this save mean what it says |

## Tests, and what would disprove it

**The second account** is a map from (holder, item) to an amount, and two sums for each item. It knows no rows, order or
kits. **It also judges.** Before each draw it works out for itself whether the draw is legal and which check fails
first: it applies the legs to a copy of its map, then adds up sizes, limits, amounts and entries over the whole map, by
the rules on this page and with none of the table's code. The exchange must say the same. So one that refuses what is
legal is caught like one that takes what isn't. After every draw, table and account are compared whole, and the book is
balanced. After every refusal the table, the book and the kits must be what they were, byte for byte.

**The draws must be steered.** In the probe, legs drawn blindly were refused in 96 of 100 draws, half of them for
`NotEnough`. So three quarters are made from what somebody has. Then some 55 to 66 of 100 are taken [probe], and with 60
places in the table 16 of 100 fail for rows. The test counts each refusal and fails when one other than `TooMany` comes
up less than 500 times. `TooMany` has fixed cases, as drawing it hardly works.

In the module's own tests (`society/goods/tests.rs`), without a server:

| Test | A wrong build that it catches |
|---|---|
| 100,000 draws from one seed: 12 persons, 6 things, 6 spots, 8 items, a table of 60 and one of 200. Among them settlements, deaths and removals, newcomers in their place, packs, amounts at both ends of a u32 | one that loses, doubles or misplaces goods, refuses a legal draw, takes an illegal one, writes before its last check, or leaves a kit that names what isn't there |
| Each refusal alone, at the first, a middle and the last leg, with later checks failing too | one that asks in another order, or names another leg |
| One holder in several legs, two ways round; a swap at a full table, *taken*; paying with what the same exchange brings, *`NotEnough`* | one that goes leg by leg, and so refuses the swap or passes goods through |
| A person, a chest and a load bed, each filled to the last unit in 1,000 drawn mixtures, then one more of each item. It is taken exactly when its size is no more than what it adds to that holder's limit, which for a chest and a load bed is always 0. For the person also a first pack, a like one and a larger one, and one that is larger than what it adds. Rows and amounts stay free | one that counts rows or amounts and not sizes, is off by one, or counts a pack's room in a chest |
| Each line of the table in "Size and room", and a pack taken off a dead body and by a settlement | one that asks takers only, asks "over" and not "further over", or adds packs up |
| Rows at the exchange's line, every holder at the limit. One person dies, another is removed, and an exchange fills the freed rows again. As many newcomers come as there are seats, and one more. The persons' and characters' rows are twice as many, so only stacks can run out. Then the same with one item's amount at its line, and with newcomers who replace somebody | one that has one line for both, so that the first newcomer is declined; forgets what the replaced one frees; declines the last one for another reason, or changes something first |
| Settlements into a stack that is there, at the most there may be; a person's end by a way whose sum is near the most a u64 can say; goods that come in by one way when another has taken all but one of the total | one that checks each way's sum alone, so that it takes the last draw and its settlement overflows |
| A newcomer with a `spawn_kit` against the order of item numbers, and starting goods that go to hand | one that sorts the spawn kit, or puts something else in the hand |
| The last of the item in hand swapped for another, with every slot full and with one empty, the legs both ways round. The slots, the chosen one and what is in it are said by the test | one that lets things arrive before others have gone, and so leaves the hand empty. The account knows no kits and can't see it |

**Planted faults.** They stay in the suite as tests that the checks *do* fail:

| Fault | Planted how | Caught by |
|---|---|---|
| a leg skipped | the table gets a draw without one of its legs, the account gets all | the account |
| a write skipped | a row of the table is changed behind the exchange | the book |
| a settlement to the wrong holder | the table gets another receiver than the account | the account, while the book balances. The test says both |
| an amount raised by one in the save | written with the right checksum (`storage/tests.rs#put_resigned`) | the reader, by the book's words |
| a row there twice, a holder that isn't there, and each other line of the table above | the same way | the reader, by its words |

**In the tests of the sim and the save:**
- *The join:* `sim/leaving.rs` has a world whose joins a test steps. There, with a seat and a character's place free, a
  full table declines with `Full::Stacks`, and characters, persons, stacks, book and stats are as before. A replaced
  character's goods leave by `gone`. *Catches* a join that takes the character's place before it asks for the goods.
- *The hand:* the last lamp goes, and on the same tick the actor's `wielded` is 0 and no mob sees by its light. A new
  one arrives and is in the hand. And with a kit that never changes: somebody with a lit lamp comes out, folds and comes
  out again, is loaded, and joins. Each time the lamp is in the hand in the first word of them. *Catches* a hand written
  only when a kit changes.
- *Save and load* of everything full: the same bytes when saved again, and nothing allocated in the capture.
- *The operator's removal* leaves a save that loads, every other holder's rows as they were, and `gone` higher by
  exactly what the character had. *Catches* goods that are handed to somebody else, which a balanced book doesn't show.
- *The save identity:* each structural fact in the list above is changed alone. The save identity moves, the two shared
  ones don't, and the save is refused. Each tuning field of `society.json` is changed alone: no identity moves, and the
  save loads. `size`, `adds_room` and `to_hand` are in a file that clients have, so a change of one moves the full
  shared identity and nothing else, and the save loads. *Catches* a digest of names only, and a client that keeps old
  items in its cache.
- *A save under other content:* 200 characters with four kinds, a kit of three now, and 800 stacks. It loads, and the
  log names 968. *Catches* a loader that goes by the new world's figures.
- *Exact sizes:* `stacks` and `things` join `block.rs#CAPACITIES`.
- *No heap:* an exchange, a refusal and a settlement under the counting allocator.

**Today's kit tests hold in what they assert, not in how they set up.** `characters.rs#change_kit`, the storage tests'
and `operator.rs#full_world` write kits with nothing behind them, and some name an item twice. The reader refuses that
now. They get goods to match. `the_kits_slots_change_the_declared_bytes_by_a_byte_a_character_each...` in `block.rs`
counts by person, which one-day's step may have done by then.

**Time.** 100,000 draws, each judged by the account and compared whole, took 0.9 to 1.1 s, optimized as the dev build
does the server, and table and account never disagreed [probe]. Two tables and the rest are under 4 s. No test starts a
server or a client.

**Measured on the reference machine,** with the first game's capacities and all tables full. By a bench beside the
others in `server/tests/world.rs`:

| What | Limit |
|---|---|
| 64 exchanges of two legs that move no row, in one tick | 0.2 ms at p99 |
| 64 of the dearest exchange in one tick | 2 ms at p99. Past that, the one pass over the table is built |
| copying the stacks, the things and the book for a cut | 0.05 ms at p99 |

And **one phase of `scenario-world` that carries it all at once:** one-day's 64 bodies beside the horde's standing load,
64 exchanges on every tick, 8 of them the dearest, one for each seat, and cuts as often as content allows (10 s).
- Nobody in the game asks for an exchange yet, so a hook under `test-hooks` makes them, as `herd_bench` is opened.
- A cut is made after its tick has been recorded (`sim.rs`), so the tick's figure doesn't have it, and one tick in 300
  wouldn't show at p99. The limit is therefore on the sum: **the tick's CPU at p99 and the dearest cut of the phase
  together are at most 8 ms.**

## Steps

Each is one merge that builds and passes.

1. **goods-table:** `society/goods.rs` with stacks, book, exchange and settlement. Who is there, who is dead, each
   holder's room and the two lines are given to it as plain values, so it needs nothing of one-day. The second account,
   the drawn test on made-up holders, the refusals, the planted faults that need no save. *Shows:* criterion 2 for rows
   and book, and the arithmetic under 1 and 5. Not yet that the server's own holders are handed over rightly. Until
   step 2 uses the module it carries an `expect(dead_code)`, which fails when it is forgotten.
2. **goods-saved:** `size` and `adds_room`, the goods ways, kinds and things in `society.json`, things and spots with
   goods in a new world, the save's three sections and all refusals that need no person. After one-day's persons-saved.
   *Shows:* a new world with goods in its chest comes back the same, criterion 4 together with step 1, and criterion 5
   for a chest and a load bed.
3. **goods-of-persons:** `to_hand`, `person_room`, `starting_goods`, persons' goods in a new world, the kit's rules and
   the reader's line for them, the hand, what is kept back, the join that is declined, `remove` for replacement and for
   the operator. After one-day's characters-as-persons. *Shows:* criterion 6, the rest of 2 and 5, and that a player has
   what is in their hand. A save of step 2 has characters without goods, so `FORMAT` rises here too.
4. **goods-at-an-end:** `die`, the dead flag and the reader's line for it, the draws run through `Society` with persons
   who end among them, everything full. *Shows:* criteria 1 and 3.
5. **goods-measured:** the bench, the phase in `scenario-world`, criterion 7, and the decisions to record.

Step 1 can be built beside any of one-day's.

## What it asks of others

The milestone's page, its plan for slice 6 and one-day's page have been brought in line with this one. Two decisions
change with the step that makes it true, and not before:
- *D-2SMYAVH65PNJUJ37,* with one-day's persons-saved: a server's local file may have structural facts. They enter a
  third identity, which only its saves have.
- *D-P4LVRTC4GUFM4IHU,* with step 3: a kit is still written whole from the spawn kit. After that its slots follow the
  goods.

## What stays open

- **Robbing somebody of their pack** (slice 5). By the rule here a full, living person can't lose it alone. Whether a
  taker may leave them over their limit is for the slice that has takers.
- **Goods from throwaway keys.** A stranger joins, puts what they begin with into a chest, and comes back with another
  key. Each time more comes in. The book shows it under `newcomer`, and nothing stops it. It matters from the first
  slice in which players can put things down (6). A game can begin its characters with little.
- **What a client is told of its own goods,** and the slots a player picks (slice 6).
- **Things that come and go,** and what becomes of their goods, with the slices that place and take them.

**Least sure:**
- *How many rows a game uses.* The holders are bounded, but 8 to 10 kinds for each is a guess. With marks there are
  more. The stats have the most ever used, and the capacity is content's.
- *One-day isn't built.* If its rows or `society.json` turn out otherwise, steps 2 to 4 follow it. Step 1 doesn't care.
