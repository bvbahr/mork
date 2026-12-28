# first-game: what the world remembers of people, property and work

A game of people needs a world that remembers who they are, what is whose, who owes whom, who promised what and who
saw it. mork saves ground, characters, mobs and hordes. This page gives the rest its shapes, all of them together and
before any is built, because they point at each other. PLAN.md says which slice builds which part. A table enters the
save with the slice that first uses it, never ahead of it.

Everything here is a mechanism. What a game calls it, how much of it there is and what follows from it is content
(D-3POLEMZNRYHNLS6C), and a private game's content is not described here (D-GL3QX5ZY5AVEO5GA).

## What was asked

- The owner's answer of 2026-12-26: a character stays in the world while its player is away. In a room with a lock, it
  and what is in the room are left alone. Elsewhere it can be robbed, and what it left outside can be taken. It is
  never killed while its player is away.
- The owner's answers of 2026-12-26 on how it plays: players have the needs that everybody has. Size limits what anybody
  can carry. People also say something by themselves when a player is near. What a player was told is kept for them. A
  person's body may stay longer than a mob's.
- The owner's answers of 2026-12-27 on the people. Only those whom content names for it say on purpose what isn't so.
  Everybody else says what they believe. Whoever is gone stays gone, and after a while somebody else can take up their
  work. A few whom content names answer a player's success, each in their own way, and not everybody does.
- What binds: one image for the whole save (D-AFK5LZ6EBNA5JZ4Z), no compatibility before 1.0 (D-D6P6OYIFXHKOTV7Z),
  declared capacities (D-PSG42SGCEEZ762OS), one set of rules for all actors (D-PEN2IMC2LDAPWBO2), death for good and
  how long a body stays (D-HQ4LCC5R2F3YULII), and time that neither stops nor hurries (D-ACRGUUGY43XFEXGW).

## The shape in short

1. **A person** is whoever can own, owe, know and be known. A player's character is one, and so is everybody the game
   runs. A person is a row, and has a body in the world only while a player is near enough to see one.
2. **The dead keep their row** until their body goes. So a death moves no goods, needs no room, and can't be refused.
3. **Every good is in exactly one place, and money is a good.** Goods change place through two functions. The
   *exchange* is asked for and may be refused. The *settlement* ends something, needs no room and never fails.
4. **Holding is not owning.** What you carry for somebody, and what you took from them, is in your hands and theirs.
5. **Every choice, debt, job and word points at the deed it came from,** so that somebody can say why.
6. **A person's number is never used again.** Whatever points at a person points at that number.

## The tables

Times are `game_ms`, never ticks, so a save doesn't depend on the tick rate (L-GX5ZKLXHTUFOKJFP). Amounts are whole
numbers. Each table is a fixed array, and `world.society` in the server's content declares its capacity.

| Table | A row holds | Named by |
|---|---|---|
| **persons** | who runs it (rules, a character's player, or nobody: a firm), alive or dead, and since when no player holds the chunk a dead one lies in, kind, name, role, group, home, work, its place or its trip, what it is doing and why, health, look, `numbers`, its kit and the slot in hand | `PersonId` |
| **posts** | who has it, or since when it is free | content's name for it |
| **stacks** | item, amount, holder, and its mark: the holder's own, entrusted, or taken | holder, item and mark |
| **things** | kind, place, owner, whose it is known as, look, condition, `numbers` | `ThingId` |
| **debts** | debtor, creditor, amount, instalment, when next due, kind, the deed it came from | `DebtId` |
| **claims** | room, who has it, whether it is locked, until when it is paid | the room |
| **jobs** | kind, giver, the fee as agreed, where it is posted, from, to, what it is about (item and amount, a person, a thing or a debt), taker, how far it is and how much was fetched, when it lapses, the deed it came from | `JobId` |
| **works** | recipe, whose it is, at which bench, who is at it, how much time is left, and since when it runs if it does | the bench |
| **deeds** | kind, who did it, to whom or what, where, when, the deed it came from | `DeedId` |
| **pacts** | who offered it, to whom, kind, terms, whether it is offered or holds, when it is next due, the deed it came from | `PactId` |
| **words** | who knows, which deed, from whom they have it and through how many hands, from whom they first heard it otherwise, who saw it, whether that one knew the doer, the looks they saw, when | knower, deed and witness |
| **regards** | who, about whom, how much, by which deed, whether they know them by sight, where and when they were last seen as far as this one knows | the pair |
| **allowances** | how much of it is used, and since when it runs | content's name for it |
| **notes** | whose character, who told it, which line with what filled in, when | character and order |
| **ended** | name, when, how, and what they owned | the order of ending |
| **book** | for each item what the world began with, and for each way in or out the sum so far | item and way |

`PersonId`, `ThingId`, `DebtId`, `JobId`, `PactId` and `DeedId` are nonzero 32-bit numbers handed out in rising order.
Each table saves its next one, as the hordes' does (D-DHDMDPN52CKK33XM). Rows are saved in rising order of their name,
so a row that is there twice can't be written unseen, and the reader refuses it.

What follows from other rows is not saved (D-L57USXSFP6PPXDAT): which stacks a holder has, which person has a body,
which jobs are about whom, who is next to choose, what a thing costs, whether a character's player is away.

### Persons, and what becomes of the characters' table

The characters' table keeps what belongs to the *player*: the key's fingerprint, the time played, and now the person
it plays, when its player left, and what was done to it since (see "While a player is away"). Place, facing, kit and
hand move to the person. So a rule that robs, feeds or remembers somebody is written once and holds for players too,
which D-PEN2IMC2LDAPWBO2 asks for.

A character's place in its table is used again when a newcomer replaces it. That's why nothing may point at a
character, only at a person.

- **`numbers`** are up to 16 whole numbers for a person that content names and bounds. Rules read them, and an
  envelope can say which one its answer sets. The engine reads none. This keeps a game's traits out of Rust.
- **A need** is one of these numbers that content lets run on by game time, up to a bound, and that using up a good
  brings down. It runs for players' characters as for everybody else, by the same function (the owner, 2026-12-26).
  What an unmet one does is content's.
- **Names.** Most persons have a text from content. Newcomers draw one from content's list. A player types theirs once,
  as nothing in mork has a player's name yet. It is told to others as data and never read as a text id.
- **The kit stays as it is** (D-P4LVRTC4GUFM4IHU): a slot is one byte, an item number. It says which goods are at hand,
  and a stack says how many there are. When the last one goes, the slot is emptied. The slots don't limit what somebody
  carries, size does (see "Goods").
- **A post** is work that one person has and another can take over. Content names it, with its role, its spot of work
  and its firm, if it has one. Every firm has exactly one post, and the loader refuses any other content. Its row says
  who has it, or since when it is free. Nobody has two. Whoever ends or goes over to other work leaves it free on that
  tick.
- **A firm** is a person whom nobody ever sees: a shop, a common chest, whatever is to own and owe apart from who keeps
  it. Content names them, and their rows are a range of their own after the characters', one for each. They count for no
  slot in the actors' table and no character's place, and no step walks them. A firm has debts, claims and jobs like
  anybody. It has no goods on it: they lie in chests that are its own. Content names one of them for whatever a
  settlement gives back to the firm, such as the fee of a job that lapsed. That one takes it without a keeper and
  without being asked for room, and stays as long as the firm. A firm has no place, kit, day, need, pact or word, and it
  doesn't end.
- **A firm is no building.** A *house* on these pages always is one, which the generator put up and content names by
  place and plan. The two have keys of their own, and neither follows from the other: a firm's chests and rooms can be
  in several houses, and a house can have none of any firm's. Content ties them together by naming a spot or a room of a
  house where a firm's post, chest or claim wants one.
- **Its keeper** is whoever has its post, and acts for it as far as content's rules let them. The right to its goods,
  rooms and locks goes with the post and is asked for each time, so whoever had it before has none. Who deals with the
  firm deals with the keeper: whether it is open, in reach and in sight is asked of the keeper, on the tick it is
  carried out, and the goods go in and out of the firm's chest. *Without a keeper* nobody acts for it, however long
  that is. Its rooms stay as they are, jobs it gave go on and are paid from the fee set aside, and what falls due is
  owed. So what was lent or handed in for keeping is there when the next one comes.

### Where a person is

The row says one of two things: **at a place**, with an exact position in whole micrometres and a facing, or **on a
trip**, with which way it is on, how far along it was, and since when; and in or on which thing. The clock moves it on.

**A body is not a third.** It is an actor that stands for the row near a player, and isn't saved. It takes the place the
clock has the person at, and never changes the row. So a day that somebody watches is the same as one that nobody does.


**What bars a way holds them up, seen or not.** The server knows where each way can be walked: it looks at the ground
along all of them as it starts, and again where the ground changes. Whoever comes to a barred place is held there, and
the row keeps since when, also over a restart. After content's time they give up, with "no way through" for the row to
say. The day goes on with its next step, and once there are reasons to choose anew, this is one. A locked room holds
people up by its claim and not by its ground. A wall that somebody builds across a way isn't play
(D-NVOJ2FN3W5UURZRF), so nothing is balanced around it.

**Coming out follows a rule of its own, not the hordes'.** A horde looks for a spot that no player can see, away from
ground anybody changed (`server/src/sim/herds/unfold.rs`). A person has one place and must be there, before a player is
near enough to be told of it, and on the tick of a join right beside it. It takes the place its row says and looks for
no other. An absent player's character is not moved at all (see "While a player is away"). Everybody run by rules but
the firms has a slot of their own in the actors' table, so there always is one, and the hordes and the players share
the rest as they do today.

U-F2JVAWLZO5JJKX42's DESIGN.md has how a trip is counted, how a way is looked at and when a body comes and goes.

**A body is neither a mob nor a player.** The cut saves every mob, and a body isn't saved. And a player is whoever has a
seat. Three places on main go by something else, and would take bodies and absent characters for players:
- which players a horde comes out and folds for goes by the actor's kind (`PlayerPositions::gather`), and stops the
  server above 64 of them
- whom the mobs look at goes by the kind too (`take_looks`), with one entry for each seat, so bodies could take a seated
  player's
- whom a client is told of first goes by not being a mob (`Stance::Player`), so bodies near by would push out hunters

All three are to go by the slot, as persons run by rules have slots of their own. Absent characters share the players'
range, and there it goes by the seat (U-BSFZIUVCDQV5RBOO's DESIGN.md).

**One person, one body.** A player who leaves gives up the seat and not the body: the actor goes on as the person's.
A player who comes back takes over the body that stands there, and only if there is none is one made.

### What a person does, and why

Content gives a role a day: from which hour, at which spot, doing what. The row keeps where in that day the person is
(plan, step, until when) and, if something has come between, the errand instead and a **why**: one of content's reasons
and the deed behind it. A person weighs anew only when one of content's reasons to break a plan comes up. So most
persons cost nothing on most ticks, and what a screen or a neighbour is told as the why is what decided.

**Days come in a cycle.** Content says how many days it has, one if it says nothing, and a step may name the days on
which it holds. When a debt is due and when an allowance starts anew may be a day of the cycle too. Which day it is
follows from game time.

**A step may have a rule.** It is asked once each time the step's hour comes, when it is that person's turn. If it says
no, the person stays with the step they have. The row keeps both, the step they have and the one last asked about. When
the server starts it is the second that is held against the clock. So after a restart nobody is asked twice, and
nobody is given a step they refused. Every role has a step without a rule, and the loader refuses one that hasn't.

**An errand** is up to eight stops, each a spot or a person, with what to do there and how long to wait. The row keeps
which stop it is at. *A person as a stop* is where the one who goes last saw them or was told they were (see "Where
somebody is"). If they aren't there, that is a reason to go to the next stop or to give up, as content has it. The
hours of the day go on under an errand: a step is taken up or refused at its own, and only the walking waits. After the
last stop the person goes on with the step they have, and nothing is asked again.

**Following** is an errand whose one stop moves. Who follows sees the other anew as long as the rule of sight holds,
keeps content's distance, and goes along ways only. The errand keeps where it is bound and when this one last saw the
other with their own eyes. Word of where the other is changes the first and never the second. Once content's time has
passed since then they give up. So whoever leaves the ways is lost as soon as they are out of sight.

**Other work.** A person can leave a post and take another, or one without a post. That somebody earned is a deed, with
the role and the amount. So whoever has a word of it can weigh it against what they earn themselves. Content says who
may take up which role. They decide at any time, and begin at the next daily hour at which they have no job in hand.
Then they get the new role's last step without a rule whose hour has come. So does somebody new, and no row ever points
into the day of a role it no longer has.

**Work that has fallen free** is taken up again (the owner, 2026-12-27). Content says for each post how long it stays
free at least. After that a rule weighs, once a day, who of those there takes it. If nobody does, somebody new can come:
they get a free row and a number of their own, begin at a spot that content names for it, and what they have on them
enters by a way of the book. Without a free row nobody comes. Until somebody does the post is free, for ever if need be.
It is always another person, and nothing goes over that was the other's own: no word, regard, debt, job or errand.

**A wish** is no mechanism of its own. It is one of the `numbers`, and a rule that content asks once a day says what it
is from now on: the same, or the next one, as this one is reached or can't be any more.

One person chooses at a time, with a short span of game time between two, those due longest first and equal ones by
number. A count for each tick would make a run by hours another one than a run by ticks. Persons *step by game time*:
the step takes `game_ms` and asks the world through a small interface. So the same code runs thirty days without a
world, which is how the long runs are made (PLAN.md, "How it is judged").

### Goods

A **holder** is a person, alive or dead, a thing (a chest, a load bed), a spot (a counter, a shelf), a job, which
holds its fee, or a work, which holds what goes into it. Every stack has one holder, so "two people have it" can't be
written down.

**A stack's mark** says whose it is:
- *own*: the holder's
- *entrusted for one job*: it is the giver's. This never wears off. It ends with the job
- *taken from one person*, since when and by which deed. After content's time it wears off, and the goods are the
  holder's

The job and the person belong to the mark. So what is fetched for two jobs is two rows, and so is what was taken from
two persons. Under one mark a holder has at most one stack of an item: what is taken from the same person later is added
to the first. Wherever two such stacks meet, in whichever order, the later of the two times counts, with its deed. A
hundred small thefts take one row, and each is still a deed of its own. Where goods are asked for, the mark is named
with them: nobody sells another's goods by mistake.

What becomes of a mark when goods change hands is one rule for theft, sale and gift:
- *Entrusted* goods stay so while they are on the taker, or in a thing or at a spot where the taker put them. With
  anybody else they are taken from the giver.
- *Taken* goods stay taken from the same person, with their time and deed, whoever gets them, until somebody takes them
  anew.
- With the person whose they are they are that person's own again.

**The exchange** is how goods change hands when somebody wants them to. It takes up to eight legs (item, mark, amount,
from, to), checks all of them, and then does all or none, within a tick:
- each giver has what all their legs ask for before the exchange, and may give it. Nothing passes through
- no living holder, giver or taker, is left further over their limit than they were. Content gives each item a size and
  each kind of holder how much it takes, so one figure says how full a person, a chest or a load bed is (the owner,
  2026-12-26). A good may add room for a person who has it. Only the largest counts. The dead are not asked
- the world has no more of an item than one amount can say
- the stacks' table has room for the outcome

A leg has one amount and two ends, so what goes out comes in. One of its ends may be a **way**.

A refusal says which of these it was. A player is told so only when every holder in it is their own, or open to them,
in reach and in sight at that moment, and they may do there what they ask for. Else there is one refusal, the same for
all, that gives nothing away.

**The settlement** is how goods change hands because something has ended: a job, a work, a person, a body. It hands
over *whole rows*, by writing another holder or another mark into them, or takes them out by a way. Rows only merge or
go, so it needs no free one, has no limit of legs, and doesn't ask whether there is room. Whoever is over their limit
afterwards is asked by the same rule as everybody. Of each item the world has at most what one amount can say, and what
ever came in has a bound too, so no sum it makes is too large. Whatever brings goods in asks for both.

**Ways** are content's list of how goods enter and leave the world: brought in, used up, made, gone with a body. The
book adds up each. So for each item, at every moment:

> what the world began with + all that came in − all that went out = the sum of its stacks

The loader checks it for every item and refuses a save that fails, naming the item and by how much it is off. Goods
lost to a fault then show at the next start rather than as a slow leak. The sum can't see goods that went to the
*wrong* holder. The tests check that against a second, simple account of who should have what.

**A round of stakes is one exchange.** Whoever plays must have the stake on them and be free to give it, else they are
not in the round. Then who wins is drawn, and each of the others gives them their stake, up to eight legs together. So
nothing ever lies on the table, nobody wins who couldn't have lost, and if the exchange is refused nobody has played.

**A deposit is a debt.** The money lies with the holder who took it in, once, and the depositor is a creditor.

### Things

What isn't alike and countable is a thing: a chest somebody placed, a vehicle. It has an owner, a place, a condition
and, if content says so, holds goods. How a vehicle moves, and what of that is saved, is milestone/vehicles' to add.

**What is done at a spot may change a look.** A step or a stop can give a thing there another of the looks that content
has for it, and a later one can take it back: a sign turned round, a light, another colour. It stands in the thing's
row, so everybody sees it, and it is there after a restart.

**Whose people think it is** depends on who is asked, and is worked out from what that person knows: the last word they
have of it changing hands, if the look in that word is the look it has now; without one, whomever it is *known as*
belonging to, if they know that person by sight; else nobody. With another look a thing is known as nobody's, and no
older word fits it. That it seems to be somebody else's accuses nobody. A rule that accuses asks for a word of the
taking.

### Places, spots and rooms

- A **spot** is where a thing is done: a bed, a counter, a board. It is written in a building's plan, or placed by
  content in a hand-built course.
- A **room** is what a door can lock. A plan says which cells are one, or content does for a hand-built course.
- **Their names** are content's keys. Content names the houses it needs, by place and plan, and the server finds them
  from the seed. A spot in one is then `house.spot`, and is in all else what one placed by hand is. What a square holds
  follows from the seed and the content (D-TE7AWNQDQ62GY3AB), a save brings its own seeds, and is refused under another
  generator or another structure. It also keeps where each named house was found. Key and place are structure, as goods
  and claims hang on them. slice/spots has the rest.

On main there are no plans yet, so the first slices use only spots and rooms placed by hand.

**Ways.** A trip follows a way: a line with its length. The map gives its roads only for squares that are held, and only
actors with a body ask for squares. A person out of sight has none. So the ways between all spots are worked out once
when the world is loaded, as a net, and kept beside the tables without being saved, as it follows from seed and content.
Then a trip out of sight reads no square, and how many there are at once doesn't matter. Whether a way can be walked is
looked at ahead as well, along the whole of it, and kept with it. slice/spots reckons what this costs at load, some
1.5 s that nobody has measured yet, and holds it against ways asked for when a trip begins.

**Barred for some.** A thing that lies across a way can bar it for those content names, such as whoever comes on wheels.
Who knows of it, by a word or from being held there, sets out by the shortest way without that piece. That one is worked
out when they choose, from the list of ways and in memory set aside at the start. If there is none, or they don't know,
they are held there like at any barred place.

### What people know

A **deed** is something that happened and may matter to somebody. It is written once. A **word** is one person's
knowledge of one deed: who saw it, from whom they have it, and what was seen. If the witness didn't know the doer, the
word holds the looks of the doer and of the thing *as they were then*. A change of clothes or colour later doesn't
change what was seen, and somebody is recognized when a look agrees with a word.

So a rule that acts on a deed asks for a word, never for the deed. This is what makes "nobody saw it" true.

**One who saw it is one word.** Whoever hears of a deed from three who were there has three words of it. Whoever hears
three times what one of them saw has one. So a rule can ask how many saw it. If the same witness's account comes again
and says something else, the one that came through fewer hands stays, and of two alike the first.

**That two accounts differ** is something the listener notices, and no deed of anybody's. The word keeps from whom it
was first heard otherwise, once and not again at the next meeting, and that is a reason to ask further. It accuses
nobody, as who told it may only have passed on what they heard. Whoever then asks goes from one to the next, as far as
each still has the account they passed on. At best they come to two neighbours whose accounts differ, and it changed
between them. If one of them has heard it better since, has forgotten it or is gone, it ends there. No rule gets the
name of who changed it, except from a word of the change itself.

**Where somebody is** nobody reads from the other's row. Whoever sees somebody they know by sight keeps the place and
the time in their regard, and only the newest. Whoever tells of it tells the time too, and the newer one stays. Between
persons that goes by place: who is at the same spot, or no further off along the ways than content says. A player is
seen by the rule of sight that mobs have. Whoever wants to find somebody goes to where that was. If they have nothing,
they go to the home of whom they know by sight, and else give up.

**A count** that content names says how many deeds of a kind, by somebody or to them, a person has words of within a
span of time, such as the third in one cycle. It is worked out from the words, so people count as far as they remember.

**Saying what isn't so.** Everybody tells what they believe, except whom content names for it (the owner, 2026-12-27).
There are two ways, and no third:
- *Another account of a deed.* They pass a word on with other looks in it, if the witness didn't know the doer. Whom a
  witness knew stays in the word, and so does who the witness was. So nobody can take away a name, or make up somebody
  who was there. Doing it is a deed, which others may see.
- *Another reason for what they do.* Content gives that reason a second text, for whoever they don't trust.

Neither is marked as untrue for a player or for a rule.

Only persons run by rules hold words. For a player the game keeps **notes** instead (the owner, 2026-12-26): what
somebody told them, who that was, and when. A note holds what was said, whether or not it was so. It points at no word
and no deed, so it stays when the others have forgotten, and it keeps the names in it, as those people may be gone. No
rule reads one. A character has content's number of notes, the oldest goes first, and all go with the character.

**What lasts.** Memory is bounded, so nothing here is promised for ever:
- Words go when the person forgets them, by content's weight, and with the person's end. Whoever had it from them
  keeps theirs, with the name of who saw it.
- A deed goes when the table is full, first those that nobody has a word of and no row names.
- What is kept of a person for longer is a **regard**: how A stands to B, and the deed that did most for it.
- Where a row's deed is gone, its reason stays, and is told without the story behind it.

### Debts, jobs, works and allowances

- **A debt** falls due by game time. Paying is an exchange. Who can't pay goes on owing, and that is a reason to break
  a plan. *A sale* ends the debt and writes another in its place, with the new creditor and whatever amount and terms
  the content's kind of sale gives it.
- **A job** is written where the giver's money is, and then hung at a board. Its fee is set aside as it is written, held
  by the job, and beside it what the goods may cost if they are to be bought. So a giver can't promise what they don't
  have, and a taker can't be cheated by a giver who went broke meanwhile. What the taker fetches for it is entrusted to
  them.
- **A job ends once,** in one settlement that hands over the goods and the fee, writes the deed of how it ended, and
  takes the row away. A row that is gone can't pay again, and no flag has to be remembered.

  | Ending | Fee | Goods on the way |
  |---|---|---|
  | done, by its taker | to the taker | to where they were wanted, whether there is room or not |
  | too late, or given up | back to the giver | *taken* from the giver, from now on |
  | goods gone: as it ends so, less is left than was fetched | back to the giver | what is left, as above |
  | giver gone | stays with the giver's goods | the holder's own |
  | nothing left to do: what it is about is gone | back to the giver | as with "too late" |

  A job is *done* only by its taker at the place where it is to be done, with all its goods at hand: on them, or in the
  thing they came with. So this ending moves nothing that lies elsewhere. If some are missing it is refused, and nothing
  ends. The other endings find the goods by the job's number wherever they lie, and change only the mark. Goods are
  fetched all at once.
- **What a job is about can go:** a debt that is paid or sold, a thing that is no more, a person who dies or whose body
  goes. *Doing the job comes first.* Content says for each kind what counts as doing it. The function that takes the
  target away asks of each job about it whether this very thing, done by its taker, was the job. If so it is done, and
  only else is there nothing left to do. Whether a job outlasts its person's death as long as the body is there, content
  says too.
- **The fee is the one agreed.** The job's row has it, so another fee in the content is one for new jobs.
- **A work** is something being made: it holds what goes in, and runs down its time. Content says for each recipe
  whether it runs by itself or only while somebody is at it. If they walk off, or their player leaves, it stands still
  and keeps the time that is left. Until it is done it can be broken off, and what went in is handed to the bench, which
  is a thing. After that it waits to be emptied: an exchange brings what was made, eight goods at most. If that is
  refused the work stays as it is. Only if it is taken a settlement takes out what went in, in the same step, as that
  can lie there under many marks. So neither a restart nor a full table makes anything twice, or loses it.
- **Whose a work is:** at a bench that has an owner the owner's, else its maker's. That is settled as it begins, and a
  maker whose it isn't is in no row but as who is at it. It ends with the person, and then it is nobody's: whoever
  empties it or breaks it off has the goods as their own. If somebody else does so while it is still a person's, the
  goods are taken from that person.
- **An allowance** is a bound on trade that content names: which goods or how much money, in how long a time, and which
  holders share it. So one can stand for a shop's day and another for the common purse of several.
- **Prices are worked out**, from the stock and content's steps, and never saved.
- **A pact** is what two have agreed, or one has offered the other: content's kind, up to four numbers as its terms, and
  a time. An offer that isn't taken in time lapses. What a pact asks for falls due as a debt does. Content names the
  deeds that break one. It is broken on the tick on which the other side sees such a deed or is told of it, not before,
  and that is asked only then. So it holds for a player too, whose notes no rule reads. However it ends, its row goes,
  and what stays is a regard. Two persons have at most one pact of a kind.

## An end

A person ends by death, by going away for good, or by being replaced at a full table. One function does all of it in
one tick, by settlements only:

| What | At a death | Without a body |
|---|---|---|
| The row | stays, dead, until the body goes | goes |
| Goods on them, their own or not | stay where they are, on them | gone by a named way |
| Their things, and goods of theirs in others' hands | nobody's, and the holder's own | the same |
| Their rooms | free, and open | the same |
| Debts both ways | end, so what was handed in for keeping stays with its holder | the same |
| Jobs they gave | end with "giver gone" | the same |
| Jobs they had taken | open again if nothing was fetched, else end with "goods gone" | the same |
| Works of theirs | nobody's, for whoever finds them | the same |
| Pacts they were in, or had been offered | end | the same |
| Their post | free from this moment on, and what its firm has stays with it | the same |
| Words they had, and regards both ways | gone | the same |
| Deeds | stay, and still name them | the same |
| The ended | a row, and the oldest one goes when the table is full | the same, if content wants it |

**The body** is the person's row and goes when D-HQ4LCC5R2F3YULII says so: it stays while a player holds its chunk, and
content's time after that, in game time. Persons, players' characters among them, may have another time there than mobs
(the owner, 2026-12-26). The row keeps since when nobody has held the chunk, so a restart neither ends
that time nor begins it anew. Then what is left on it goes by a named way, and so does the row. No other body ever
pushes it out. For the body of a mob slice/harm proposes a bound, as it holds a slot, and the owner is asked.

So a death changes the number of rows not at all, and **room is asked for when somebody comes, never when somebody
goes**:
- Somebody new who is run by rules needs a free row among those for them, and keeps to the exchange's lines for stacks
  and amounts.
- A player's new character needs a row, and rows for its starting goods. Both are looked for before anything is
  changed. As many stacks, and as much of each item, as the newcomers of all seats begin with are kept back from the
  exchange for them. A join may use both. Beyond one for each character there are 16 more rows, for the bodies of
  players' characters (slice/harm).
- Newcomers can use that up, one after the other. Then, or without a free row, the join is declined as at any full table
  today, and nothing is changed. It passes as bodies go and stacks are used up.

**Replacement at a full table** stays as it is (D-U5OHKI2VEOLJ6MUD) and goes through the same function, without a body.
It meets only characters who have hardly played.

A pointer is one of two kinds. One **must hold**, and whatever takes its target away has to deal with it: a stack's
holder, the job of an entrusted stack, a job's giver, taker and target, a debt's two sides, a claim's person, a word's
knower and deed, both sides of a regard or a pact, the thing somebody travels in, a post's holder and whose a work is,
unless it is nobody's. The other **may name what is gone**: a deed's doer, from whom something was taken, who saw it,
and every "deed it came from". The loader refuses a broken one of the first kind and leaves the second alone.

## While a player is away

A character whose player has left is a person nobody runs. It stays where it is, and has a body when somebody is near.

**From when to when.** The player is away from the step of the tick in which their departure is taken
(D-G7T6KRHCL4YTRXLC), whether the seat is held for them or free, until a join of theirs is
answered. A blow of an earlier tick has been settled by then and stands. A link that has dropped without the server
knowing yet is still a player who is there. Today the actor is taken out on that tick. Slice 10 leaves it standing.

**Left alone**, by everybody, players included:

| | Left alone | From where |
|---|---|---|
| The character, and what is on it | while it is in a locked room of its own | the owner's answer |
| The same | while it is in somebody else's locked room | ours: the answer says "a room with a lock" and not whose |
| What is in a room that it has a claim on and has locked | wherever the character itself is. All goods and things there count, whoever's they are, as nobody can tell by looking | the answer says "what is in it"; that it needn't lie there is ours |
| Anybody else in that room | no | the answer is about the one who is away |
| Everything else of theirs | no | the owner's answer |

- *The claim and the lock decide,* not whether the walls are whole: a broken wall or door lets others in and gives them
  nothing. It is simple to say and to test, and an absent player can't mend a wall.
- *Never killed.* Health changes in one function, whatever the cause: a blow, a wound that goes on, hunger, a fall. For
  a character whose player is away it stops at content's lowest health. The end by death refuses such a character, and
  counts it, as no path should lead there. Nothing hunts it at its lowest health. Otherwise a crowd would stand round it
  for days. Nor does anything hunt one that is left alone, or hunters would break the walls to get to it, as they do for
  a player.
- *Leaving in a fight* needs no rule of its own: who pulls the plug can be struck down and robbed, and keeps their life.
- *It stays exactly where it is.* Others pass through the body, so it bars no way. Nobody can build into its place,
  which today they could. An edit asks the rows for that and not the bodies, as there may be more characters near than
  may have one. And coming out never moves it. So nothing can shift it out of its room. Only a door's leaf may shut over
  it, or it could keep somebody's room open.
- *What ends by itself still ends.* The exchange asks whether something is left alone, a settlement doesn't: that is
  about being taken from, not about a debt or a job of one's own. No settlement takes anything out of a protected room
  or off an absent character. A job is done only with goods its taker has at hand, and any other ending leaves them
  where they lie, under another mark. The one exception is replacement at a full table, which ends the whole character
  by the owner's earlier rule (D-U5OHKI2VEOLJ6MUD).
- *Debts and rent run on,* and are owed at the return. A claim doesn't lapse while its player is away: the answer sets
  no limit in time. What rent is late costs the room only by time its player was there. Content bounds how many rooms
  one character may have, so an absent one can't hold more.
- *What was done to it* is told at the return: what was taken off it, and blows. The characters' row keeps the newest
  eight, each with kind, item, amount and time, and counts the rest. Not by whom, as it slept. It is a page of its own
  and no note. What it left elsewhere it must go and see, and ask about (D-FM5HROUS7T3JWQNK).

D-PEN2IMC2LDAPWBO2 says there is no special case for players. The owner's answer makes this one. It is recorded as a
decision with the slice that builds it, bounded to absence.

On a server that stops when its player leaves, no time passes, and none of this comes up.

## Nothing twice

- All tables are in the one image, cut at one tick. After a crash goods and money go back together.
- An intent lives as long as its session. A client never sends one again after a rejoin. It asks what is so.
- An intent says what it was shown: the price, the amount, the job's state. If that no longer holds it is refused, and
  the screen shows the new state.
- Ending a job, a debt or a work removes its row in the step that settles it.

## Rules in content

Content's rules are CEL (D-KLDRXVXUNT5YLWRL), and the engine has none yet. A rule sits in an **envelope** that names
what it may read and what it must give, such as "may this person take this job: yes or no". The loader checks the types
and turns each rule into a flat list of steps. Running one takes a fixed stack and no heap, as the sim thread needs
(D-NQZOY45L24TQMRQ7).

The first form is a strict part of CEL: numbers, truth values and texts, names with dots, arithmetic, comparison, and,
or, not, and the choice with `? :`. No calls, no lists. Anything else is refused at load, by file, key and place. A
rule that fails while it runs (a whole number divided by zero, an overflow) gives the envelope's stated answer and is
counted. U-H6ENG7RWTVIE7KFY's DESIGN.md has the language, the envelopes and how a rule runs.

## How large

About, for one row: a person 256 bytes, a thing or a job 128, a debt, deed, work, pact or ended 64, a stack or claim 48,
a word or a note 48, a regard 40, a post or allowance 24, and 200 more for a character. At the capacities proposed for
the first game that is somewhat over 1 MB. These are estimates. A cut copies all of it on the sim thread. What that
costs is measured with the first table, for its own rows and for a block of 1 MB, and again with each table that comes.

**When a table is full**, what gives way is fixed here (D-PSG42SGCEEZ762OS):
- persons: nobody new comes (see "An end")
- stacks: the exchange is refused, with that reason. Marks have room of their own, where the earliest gives way
- jobs and works: none is begun, and the lack goes on
- debts: no credit is given and nothing taken in for keeping. What is imposed on somebody is one step with the debt for
  the rest: if that can't be written nothing is taken, and what was held against them stands
- things: nothing is placed
- pacts: nothing is offered
- words: each person has room for content's number of them, and forgets the least weighty, by content's weight
- regards: each person has room for content's number of them. The weakest goes, but never one content keeps; if all are
  kept, the new one isn't written
- notes: the character's oldest goes
- deeds: first all that no row and no word names; if there is none, the oldest that only words name, with its words; and
  else the oldest

Each is counted and shown in the server's stats, since a full table changes the game without a word.

## What the loader checks

A save is refused, with the table, the row and the content field to raise, when:
- a table has more rows than its capacity, or its rows aren't in rising order
- a number isn't below the table's next one, or a pointer that must hold names nothing
- a kind, role, group, reason, way, recipe, allowance or text is beyond what content has
- an amount is zero, or a kit names an item its person has none of
- two characters play one person, a character plays one run by rules, or a dead one
- a dead person has a claim, a debt, a job, a work, a pact, a word or a post
- somebody has two posts, or another role than their post
- a firm is dead or played, or has a place, a day, a kit, goods on it, a post, a pact or a word
- a trip arrives before it leaves, or a job doesn't hold the fee in its row
- for any item the book doesn't balance

**Identity** (D-2SMYAVH65PNJUJ37). Capacities are in `server.json`. All else is in `society.json`, a local file as well,
since no client is to read it. A local file enters neither of the two identities, so what is structural in this one and
the structural identity make a third, the *save identity*, which the server's saves are held to and nothing else.
Structural: the names of kinds of things, jobs, debts, pacts and deeds, of roles, posts, firms, named houses, groups,
reasons, ways with their direction, recipes, allowances and `numbers`; the steps of each role and the looks of each kind
of thing, by count and order; each post's role, spot of work and firm; each plan's spots and rooms; and each spot and
room placed by hand, with key and place. Tuning: hours, the days of the cycle, prices, fees, weights, counts, rules,
capacities, and how large an allowance is. So a price or a rule can change daily without a new world.

The save's `FORMAT` rises with each slice that adds a table.

## What a client is told

Only what its character perceives or is told by somebody (D-FM5HROUS7T3JWQNK). Nobody's goods, words, debts or regards
go out because they are near. A holder's goods go to whoever has it open and stands in reach, a person's words when
they say them, a board's jobs at the board. All of it goes over the reliable stream, so the actors' records don't grow
(D-PLHL4VJV6T22U665). A person's look is the actor's kind and look, as for any actor.

**A person also speaks up** (the owner, 2026-12-26). Whoever's day has changed for a reason says content's short line
for that reason when a player is near enough to hear it, unasked, and every player who is near enough gets the same
line. It says what is the matter and not the story: no doer, no amount and nobody's name. For that one has to ask. A
line that was only overheard makes no note. Content bounds how often one person says something and how many lines a
player gets at once, so a crowd doesn't talk all at the same time.

**The standings** are persons by a sum that content names, over what they own and owe, with the ended beside them. They
are written up at content's hours, and what one reads is the last write-up. If they showed what is true at the moment,
they would tell anybody at once when somebody far away is robbed. A firm is never among them. Whether what it has
counts for its keeper is content's to say. They are read where content puts them, as a board is.

## Weighed against it

- **Keep characters and the game's persons apart.** Smaller now. Every rule about robbing, owing and knowing would then
  be written twice, or for one of them only.
- **A dead body as a thing of its own.** It is what one expects. But then each death moves goods, needs a row at the
  worst moment, and must push out another body when there is none.
- **Money as a number on the person.** Quicker to read. But then theft, search, deposit, fee and end each need a second
  form for money, and those are the places where money gets lost.
- **A firm as a holder of goods and no more.** A spot can hold goods already. But it can't owe, lend, give a job or be
  thought of, and each of those tables would need a second kind of party.
- **Follow somebody wherever they go.** Whoever is out of sight moves by the clock along ways. Off them they would walk
  on ground that nobody holds, to a place their row can't say.
- **Mark a word that was changed.** A rule could then read that it is untrue, which nobody in the world knows. Two
  accounts that differ say as much as somebody can find out.
- **A number for each stack.** Then two lots of one good can differ in anything. But a hundred small thefts would fill
  the table, and a player would have to choose among lots that look alike.
- **A log of everything that happened, and the state worked out from it.** It answers every "why". It grows without
  bound and needs a second commit point beside the one image.
- **A free table of names and values for each person.** Flexible for mods. Nothing could check it at load, and its size
  has no bound. The 16 named `numbers` give the useful part.
- **Protect an absent player's room by its walls.** Closer to a world where everything breaks. It turns "left alone"
  into a question about every block, asked while the one who could mend it is away.

## Decisions to record when they are built

- A person is one row for players and others, with a number never used again, and keeps it until its body goes (amends
  D-P4LVRTC4GUFM4IHU on where the kit lies)
- Goods and money are stacks with one holder, moved by the exchange or by a settlement that can't fail, and the book
  must balance at load
- A character whose player is away: left alone in a locked room, never killed (an exception to D-PEN2IMC2LDAPWBO2)
- Rules are a strict part of CEL, run without heap
- Only whom content names says what they don't believe, and never about who was there or whom a witness knew
- A firm is a person without a body, so what belongs to a post outlasts who has it
- That two accounts differ accuses nobody, and who follows or seeks somebody goes by what they last saw or heard
