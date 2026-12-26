# first-game: what the world remembers of people, property and work

A game of people needs a world that remembers who they are, what is whose, who owes whom, who promised what and who
saw it. mork saves ground, characters, mobs and hordes. This page gives the rest its shapes, all of them together and
before any is built, because they point at each other. PLAN.md says which slice builds which part. A table enters the
save with the slice that first uses it, never ahead of it.

Everything here is a mechanism. What a game calls it, how much of it there is and what follows from it is content
(D-3POLEMZNRYHNLS6C).

## What was asked

- The owner's answers of 2026-12-26: the first version has its full size from the start, and a character stays in the
  world while its player is away. In a locked room it and what is in the room are left alone. Elsewhere it can be
  robbed, and what it left outside can be taken. It is never killed while its player is away.
- What binds: one image for the whole save (D-AFK5LZ6EBNA5JZ4Z), no compatibility before 1.0 (D-D6P6OYIFXHKOTV7Z),
  declared capacities (D-PSG42SGCEEZ762OS), one set of rules for all actors (D-PEN2IMC2LDAPWBO2), death for good
  (D-HQ4LCC5R2F3YULII), and time that neither stops nor hurries (D-ACRGUUGY43XFEXGW).

## The shape in short

1. **A person** is whoever can own, owe, know and be known. A player's character is one, and so is everybody the game
   runs. A person is a row, and has a body in the world only while a player is near enough to see one.
2. **Every good is in exactly one place, and money is a good.** Goods change place through one function, the
   exchange. What enters or leaves the world does so by a way that content names, and is counted.
3. **Holding is not owning.** What you carry for somebody, and what you took from them, is in your hands and theirs.
4. **Every choice and every debt, job and word points at the deed it came from,** so that somebody can say why.
5. **A person's number is never used again.** Whatever points at a person points at that number.
6. **An end is one function,** whichever way it came: it settles goods, rooms, debts, jobs and regard in one tick.

## The tables

Times are `game_ms`, never ticks, so a save doesn't depend on the tick rate (L-GX5ZKLXHTUFOKJFP). Amounts are whole
numbers. Each table is a fixed array, and `world.society` in the server's content declares its capacity.

| Table | A row holds | Named by |
|---|---|---|
| **persons** | who runs it (rules, or a character's player), kind, name, role, group, home, work, where it is or its trip, what it is doing and why, health, look, `numbers`, its kit and the slot in hand | `PersonId` |
| **stacks** | item, amount, holder, and whose it is where that isn't the holder's | holder, item and whose |
| **things** | kind, place, owner, whom people take for its owner, condition, `numbers`, when it goes | `ThingId` |
| **debts** | debtor, creditor, amount, instalment, when next due, kind, the deed it came from | `DebtId` |
| **claims** | room, who has it, whether it is locked, until when | the room |
| **jobs** | kind, giver, where it is posted, from, to, item and amount or the person or thing it is about, fee, taker, how far it is, when it lapses, the deed it came from | `JobId` |
| **deeds** | kind, who did it, to whom or what, where, when, the deed it came from | `DeedId` |
| **words** | who knows, which deed, from whom they have it, whether they knew the doer, when | knower and deed |
| **regards** | who, about whom, how much, by which deed, whether they know them by sight | the pair |
| **limits** | what a holder has traded of an item in the running day | holder and item |
| **book** | for each item and each way in or out, the sum so far | item and way |

`PersonId`, `ThingId`, `DebtId`, `JobId` and `DeedId` are nonzero 32-bit numbers handed out in rising order. Each
table saves its next one, as the hordes' does (D-DHDMDPN52CKK33XM). Rows are saved in rising order of their name, so a
row that is there twice can't be written unseen, and the reader refuses it.

What follows from other rows is not saved (D-L57USXSFP6PPXDAT): which stacks a holder has, which person has a body,
who is next to choose, what a thing costs, whether a character is away.

### Persons, and what becomes of the characters' table

The characters' table keeps what belongs to the *player*: the key's fingerprint, the time played, and now the person
it plays and when its player left. Place, facing, kit and hand move to the person. So a rule that robs, feeds or
remembers somebody is written once and holds for players too, which D-PEN2IMC2LDAPWBO2 asks for.

A character's place in its table is used again when a newcomer replaces it. That's why nothing may point at a
character, only at a person.

- **`numbers`** are up to 16 whole numbers for a person that content names and bounds, such as hunger or courage in a
  test pack. Rules read and set them. The engine reads none. This keeps a game's traits out of Rust.
- **Names.** Most persons have a text from content. Newcomers draw one from content's list. A player types theirs once,
  as nothing in mork has a player's name yet. It is told to others as data and never read as a text id.
- **The kit stays as it is** (D-P4LVRTC4GUFM4IHU): a slot is one byte, an item number. It says which goods are at hand,
  and a stack says how many there are. When the last one goes, the exchange empties the slot.

### Where a person is

A row is in one of three states:
- **at a place**, with an exact position in whole micrometres and a facing, as a horde's line has it, with height added
- **on a trip**: from where, to where, when it left, when it arrives, in or on which thing
- **with a body**, when an actor stands for it near a player. The save takes its pose from the actor at the cut, as it
  does for a seated character today

The body is never a second truth. A person's actor isn't written among the mobs, and after a load everybody begins
without a body, where the row says. No player is there to see it, as nobody has joined yet.

Persons come out and fold back by the hordes' own bounds and rules of sight (`server/src/sim/herds/unfold.rs`,
`fold.rs`). Two things differ: a person comes out as *that* person at the place its trip has reached, and folding
keeps what it was doing.

### What a person does, and why

Content gives a role a day: from which hour, at which spot, doing what. The row keeps where in that day the person is
(plan, step, until when) and, if something has come between, the errand instead and a **why**: one of content's reasons
and the deed behind it. A person weighs anew only when one of content's reasons to break a plan comes up. So most
persons cost nothing on most ticks, and the row that a screen or a neighbour asks for the why is the one that decided.

At most `choices_per_tick` persons choose in one tick, those due longest first and equal ones by number. Persons
*step by game time*: the step takes `game_ms` and asks the world through a small interface. So the same code runs
thirty days without a world in a minute, which is how the long runs are made (PLAN.md, "How it is judged").

### Goods

A **holder** is a person, a thing (a chest, a load bed, a dead body), a spot (a counter, a shelf), or a job, which holds
its fee. Every stack has one holder, so "two people have it" can't be written down.

**The exchange** is the only function that changes a stack. It takes up to eight legs (item, amount, from, to), checks
all of them, and then does all or none, within a tick:
- each giver has the amount, and may give it
- each taker has room, by content's weight or slots
- for every item, what goes out comes in, unless a leg names a **way**
- the stacks' table has room for the outcome

A refusal says which of these it was, and is what the player's screen shows.

**Ways** are content's list of how goods enter and leave the world: brought by a trader, eaten, burnt, made, gone with
a body. The book adds up each. So for each item, at every moment:

> what the world began with + all that came in − all that went out = the sum of its stacks

The loader checks it for every item and refuses a save that fails, naming the item and by how much it is off. Goods
lost to a fault then show at the next start rather than as a slow leak.

**Whose it is.** A stack belongs to its holder unless it says otherwise: whose, since when, and by which deed. Goods
carried for a job and goods stolen are the same shape with another deed. Two stacks of one item merge only when they
agree in this. After content's time the mark falls off, and the goods are the holder's own.

**A deposit is a debt.** The money lies with the holder who took it in, once, and the depositor is a creditor. This
gives the game's rule for free that at a death the money stays where it was handed in, because debts end.

### Things

What isn't alike and countable is a thing: a chest somebody placed, a dead body, a vehicle. It has an owner, a place, a
condition and, if content says so, holds goods. How a vehicle moves, and what of that is saved, is milestone/vehicles'
to add. Its owner, load, fuel and faults are here. **Whom people take for its owner** is
kept beside the true owner, and content's rules may read only what people take for true: nobody knows of a theft they
haven't heard of.

A dead body is a thing with a time at which it goes (D-HQ4LCC5R2F3YULII). What is still on it goes by a named way.

### Places, spots and rooms

- A **spot** is where a thing is done: a bed, a counter, a board. It is written in a building's plan, or placed by
  content in a hand-built course.
- A **room** is what a door can lock. A plan says which cells are one.
- **Their names** are the map's square, the building in it, and the spot or room in its plan. A place's square never
  moves, and what a square holds follows from the seed and the content (D-TE7AWNQDQ62GY3AB). A save already refuses
  another seed, generator or structure, so such a name can't come to mean something else.

On main there are no plans yet, so the first slices use only spots that content places, each under a key. The type has
both forms from the start. That a plan names its spots and rooms is asked of slice/buildings (PLAN.md, slice 9).

### What people know

A **deed** is something that happened and may matter to somebody: a theft, a delivery that didn't come, a debt sold. It
is written once. A **word** is one person's knowledge of one deed: seen or heard, from whom, and whether they knew the
doer or only saw a coat. When two persons meet, some words pass from one to the other.

So a rule that acts on a deed asks for a word, never for the deed. This is what makes "nobody saw it" true, and a test
can walk each word back to a witness. Only persons run by rules hold words: a player remembers for themself, and is told at
the return which deeds touched their character.

A deed goes when nobody has a word of it and no row names it. What is *remembered of a person* for good isn't a word
but a **regard**: how A stands to B, and the deed that did most for it. Regards last as long as both persons.

### Debts, jobs and prices

- **A debt** falls due by game time. Paying is an exchange. Who can't pay goes on owing, and that is a reason to break
  a plan. Selling a debt changes its creditor and nothing else.
- **A job**'s fee is set aside when it is posted, held by the job. So a giver can't promise what they don't have, and a
  taker can't be cheated by a giver who went broke meanwhile. A job is open, taken, or under way. It ends in one step
  that pays or gives back the fee, writes the deed of how it ended, and takes the row away. **A row that is gone can't
  pay again**, and no flag has to be remembered.
- **Prices are worked out**, from the stock and content's steps, and never saved. Only what was traded today is.

## An end

A person ends by death, by going away for good, or by being replaced at a full table. One function does all of it in
one tick:

| What | Becomes |
|---|---|
| Goods on them | on the body, if there is one, else gone by a named way |
| Goods carried for others | the same, still marked as the others' |
| Their things and what they left | nobody's, and whoever finds them may take them |
| Their rooms | free, and open |
| Debts both ways | ended, so a deposit stays with whoever holds it |
| Jobs they gave | ended with "giver gone". The fee goes with their goods |
| Jobs they had taken | open again if the goods weren't fetched, else ended with "goods gone" |
| Regards | gone, theirs and those about them |
| Deeds and words | stay. The number still names them, and nobody else ever will |
| The list of the dead | a row with name, when and what they owned. The oldest goes when it is full |

A pointer is one of two kinds, and the design says which for each. One **must hold**: a stack's holder, a job's giver.
The other **may name somebody gone**: a deed's doer, whose goods they were, why somebody did something. The loader
refuses a broken one of the first kind and leaves the second alone.

**Replacement at a full table** stays as it is (D-U5OHKI2VEOLJ6MUD) and goes through the same function, without a body.
It meets only characters who have hardly played.

## While a player is away

A character whose player has left is a person nobody runs. The row stays, and it comes out as a body when somebody is
near, like any other.

- **Left alone** is one question, `left_alone(person)` or `left_alone(holder)`: is this character's player away, and is
  it, or the holder, in a room that this character has a claim on and has locked? The exchange asks it, and so does
  harm. The answer refuses, for everyone, players included.
- **Elsewhere** goods on it and near it can be taken by the rules that hold for everybody.
- **Never killed.** While its player is away no blow takes a character below content's lowest health, and nothing hunts
  it once it is there. Otherwise a crowd would stand round it for days.
- **Leaving in a fight.** The same rule covers it: who pulls the plug can be struck down and robbed, and keeps their
  life. So leaving saves you no more than that.
- **Walls.** The claim and the lock decide, not whether the walls are whole. A broken wall doesn't open the room to
  others. It is simple to say and to test, and an absent player can't mend a wall.
- **Debts and rent run on,** and are owed at the return. But a claim doesn't lapse while its player is away. Otherwise a
  long absence would open the room without a word, and the owner's answer sets no limit in time.
- **Coming back** is a join as today (D-O6BDOCIVQ4Z5N5CU), at the place the person is, with what it still has. What
  happened to it is told from the deeds.

This is a rule for players only, and D-PEN2IMC2LDAPWBO2 says there are none. The owner's answer makes the exception. It
is recorded as a decision with the slice that builds it, bounded to absence.

On a server that stops when its player leaves, no time passes, and none of this comes up.

How a leaving player is taken out in the right order is task/leave-and-rejoin's (U-UGJG5DT4R5HDMPDT), and stays so.

## Nothing twice

- All tables are in the one image, cut at one tick. After a crash goods and money go back together.
- An intent lives as long as its session. A client never sends one again after a rejoin. It asks what is so.
- An intent says what it was shown: the price, the amount, the job's state. If that no longer holds it is refused, and
  the screen shows the new state.
- Ending a job or a debt removes its row in the step that pays.

## Rules in content

Content's rules are CEL (D-KLDRXVXUNT5YLWRL), and the engine has none yet. A rule sits in an **envelope** that names
what it may read and what it must give, such as "may this person take this job: yes or no". The loader checks the types
and turns each rule into a flat list of steps. Running one takes a fixed stack and no heap, as the sim thread needs
(D-NQZOY45L24TQMRQ7).

The first form is a strict part of CEL: numbers, truth values and texts, names with dots, arithmetic, comparison, and,
or, not, and the choice with `? :`. No calls, no lists. The first game's rules were written and run in that part.
Anything else is refused at load, by file, key and place. A rule that fails while it runs (a division by zero, an
overflow) gives the envelope's stated answer and is counted.

## How large

The first game's content ran in a throwaway simulation without a world. The most rows at any time, over 12 runs of 30
days and 6 of 112, with some 45 persons alive:

| Rows | Most | Proposed for that game | Bytes a row, about | Together |
|---|---|---|---|---|
| persons | 45 alive | 384: 128 run by rules, 256 characters | 256 | 98 kB |
| stacks | 89, players' own stores not counted | 2,048 | 40 | 82 kB |
| things | 11 vehicles, 50 bodies that nobody cleared | 512 | 128 | 66 kB |
| debts | 86 | 512 | 64 | 33 kB |
| claims | not counted | 128 | 48 | 6 kB |
| jobs, open or taken | 13 | 64 | 128 | 8 kB |
| deeds somebody knew | 417 | 2,048 | 64 | 131 kB |
| words | 60 a person, where the simulation cut them | 8,192, at most 64 a person | 24 | 197 kB |
| regards | 1,571 pairs who knew each other by sight | 4,096 | 24 | 98 kB |
| limits | not counted | 256 | 32 | 8 kB |

Together some 730 kB, a sum of estimates. A cut copies it on the sim thread. What that costs is measured in the first
slice and again at these sizes.

The simulation cut a person's memory to 45 entries whenever it passed 60. So it never showed what ten full days of
memory take, and 64 a person is a bound to try, not a finding.

**When a table is full** it refuses (D-PSG42SGCEEZ762OS), and what is refused is fixed here:
- stacks: the whole exchange, with that reason
- jobs: nobody posts, and the lack goes on
- debts: no credit is given
- things: nothing is placed, and a dead body takes the place of the oldest body
- words: the person forgets their least weighty one, which is the game's own rule of forgetting
- regards: the weakest goes, but never one content keeps for good; if all are kept, the new one is refused
- deeds: the oldest that no job, debt or stack names goes, with its words

Each is counted and shown in the server's stats, since a full table changes the game without a word.

## What the loader checks

A save is refused, with the table, the row and the content field to raise, when:
- a table has more rows than its capacity, or its rows aren't in rising order
- a number isn't below the table's next one, or a pointer that must hold names nothing
- a kind, role, group, reason, way or text is beyond what content has
- an amount is zero, a stack could merge with another, or a kit names an item its person has none of
- two characters play one person, or a character plays one run by rules
- a trip arrives before it leaves, a room is claimed twice, a job's fee isn't held
- for any item the book doesn't balance

**Identity** (D-2SMYAVH65PNJUJ37). Structural: the names of kinds of things, jobs, debts and deeds, of roles, groups,
reasons, ways and `numbers`, the steps of each day by count and order, and each plan's spots and rooms. Tuning: hours,
prices, fees, weights, rules, limits, capacities. So a price or a rule can change daily without a new world.

The save's `FORMAT` rises with each slice that adds a table.

## What a client is told

Only what its character perceives or is told by somebody (D-FM5HROUS7T3JWQNK). Nobody's goods, words, debts or regards
go out because they are near. A holder's goods go to whoever has it open and stands in reach, a person's words when
they say them, a board's jobs at the board. All of it goes over the reliable stream, so the actors' records don't grow
(D-PLHL4VJV6T22U665). A person's look is the actor's kind and look, as for any actor.

## Weighed against it

- **Keep characters and the game's persons apart.** Smaller now. Every rule about robbing, owing and knowing would then
  be written twice, or for one of them only.
- **Money as a number on the person.** Quicker to read. But then theft, search, deposit, fee and end each need a second
  form for money, and those are the places where money gets lost.
- **A log of everything that happened, and the state worked out from it.** It answers every "why". It grows without
  bound and needs a second commit point beside the one image.
- **A free table of names and values for each person.** Flexible for mods. Nothing could check it at load, and its size
  has no bound. The 16 named `numbers` give the useful part.
- **Protect an absent player's room by its walls.** Closer to a world where everything breaks. It turns "left alone"
  into a question about every block, asked while the one who could mend it is away.

## Decisions to record when they are built

- A person is one row for players and others, with a number never used again (amends D-P4LVRTC4GUFM4IHU on where the kit lies)
- Goods and money are stacks with one holder, moved only by the exchange, and the book must balance at load
- A character whose player is away: left alone in its locked room, never killed (an exception to D-PEN2IMC2LDAPWBO2)
- Rules are a strict part of CEL, run without heap
