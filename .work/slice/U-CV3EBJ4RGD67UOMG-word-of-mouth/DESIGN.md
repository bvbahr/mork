# Design: word-of-mouth

Who saw it, who heard it, and from whom. The milestone's DESIGN.md has the shapes ("What people know", "Goods",
"Things"). This page rests on slice/reasons (U-PDWJPV73BZYDA6W5) for the one clock, the turns and the deeds, on the
goods (U-C5XC7PZUHGLMREWF) and on one-day (U-F2JVAWLZO5JJKX42). None of them is built, and nothing here was run. Every
figure is reckoned.

## The shape in short

1. **A deed is written once, and known by words.** Whoever did it has a word of it, whoever saw it has one, and all
   others only from somebody who had one.
2. **One function lets anybody learn anything.** Seeing, doing and being told all go through it. So what a memory holds,
   what a regard becomes and what asks for a turn is decided in one place.
3. **Sight is asked for a deed, once.** Between two bodies it is the mobs' rule, and else it is place.
4. **Telling has its own hours.** Every so often somebody tells one who is there the word that weighs most.
5. **What was taken carries a mark.** The mark is a fact and no knowledge. Who may think so follows from words.
6. **A name goes only where somebody knew it.** Without it there are looks, and they can fit the wrong person.

## Deeds, and who can see them

Content's deed kinds, from slice/reasons, get:

| Field | |
|---|---|
| `seen` | whether others can see it. Waiting in vain isn't seen by anybody |
| `weight` | how long it is remembered, see "Memory" |
| `tells` | a rule: whether somebody tells it to whoever is there |
| `minds` | a rule: what learning of it does to the regard for the doer |
| `introduces` | whether those who see it and those in it know each other by sight from then on |

**Whoever did it knows it.** They get a word with themselves as the witness. So a person who waited in vain can tell of
it, and one who took something knows that, and content's rule says that they don't tell. Players hold no words.

**Who sees it.** For a deed that can be seen, each living person run by rules is asked, by number, at the moment of the
deed. Slice 10 says what holds for characters. There are two answers, for each pair of doer and witness:

- *Both have a body, and the light on the doer can be worked out:* the mobs' rule of sight (`perception.rs#Viewer`),
  with the eye, the facing, the field of view and the ranges of the witness's kind. The light on the doer is worked out
  once for the deed, or taken from the mobs' cache if it has that body on this tick.
- *Else by place:* they are at the same spot, or no further apart than content's `near_m` in a straight line. A spot
  that content calls `indoors` is seen only by those at it, and nobody there sees out.

`advance` asks the first through a small interface, `Eyes::sees(doer, witness) -> Option<bool>`. None is the second
answer. The long run has no bodies and gives none.

**This is the one place where being watched makes a difference.** Somebody with a body can have their back turned, or a
wall between. The day, the steps and the goods are the same seen and unseen, and only who saw something may differ. The
test course says by how much, and `near_m` is where to turn. The loader wants it no larger than the persons' own range
of sight in full light.

**What a witness gets.** Whether they knew the doer: they know them by sight, and by the look the doer has at that
moment. If not, the word has the doer's look and no name. In both cases it has the look of the thing it was about, if it
was one. A person's look is the actor's kind and look today. Once people wear clothes it is what one can see of them,
and that is a change of one type.

## Words

Each person run by rules has room for `words_each` words, content's, 32 for the first game. A row, 48 bytes:

| | |
|---|---|
| deed, witness | the two name it: one who saw it is one word |
| from | who told it, nobody if seen or done |
| hands | how many it came through, 0 for the witness |
| known | whether the witness knew the doer |
| look of the doer, look of the thing | as they were then |
| otherwise | who first told it differently |
| fits | whom they took for the doer by the looks |
| when | when they learned it |

The words of a person are in the order of deed and witness. The deed's row has the doer, and **no rule gets it from
there unless `known` is set.** One function answers "who did it, as far as this word says", and nothing else in the
rules' code reads a deed's doer.

**Learning** is one function, `learn(person, word)`:
1. *They have a word of this deed by this witness.* If it says something else, and `otherwise` is empty, the teller goes
   there and `otherwise` asks. Then the one through fewer hands stays, and of two alike the one that was there.
2. *They have none.* It needs a place, see "Memory". If it gets none, that is the end of it.
3. *It is their first word of this deed that has a name.* `minds` gives by how much the regard changes, once for a deed,
   however many saw it.
4. *It is their first of this deed.* `saw` or `heard` asks. Whoever did it isn't asked for that.
5. If the kind `introduces`, the doer and whom it was done to, and each who saw it with both, now know each other by
   sight.

## Memory

A word weighs its kind's `weight` less content's `fades_per_day` for each day since the *deed*. At nought it is
forgotten, at that millisecond. If a person's room is full, the least weighty word goes, or the new one isn't kept if
that is the least. Of equal ones the older deed's goes, then the higher witness's.

The weight depends on the deed only, and not on who learned it when. So whoever has forgotten something doesn't learn it
anew from the next one, and isn't made angry twice by one deed. In a room that is full, only a weightier one gets in.

**When the deeds' table is full,** the milestone's order holds: first all that nothing names. A row's why, what asks, an
errand, a mark, a regard and a word are what can name one. Then the oldest that only words name, with its words. Then
the oldest. A mark, a regard and a why stay without it. So no word names a deed that isn't there. This takes the place
of the loader's bound in slice/reasons, where only rows named one. What a loss does shows in the stats.

## Telling

**When.** Each person has a moment every `talk_every_ms` of game time, spread by their number, so not all talk at once.
It follows from the clock and nothing is saved. If they are at a spot, one of the other persons there is drawn, from the
world's secret seed, the teller's number and the moment. Players are slice 6's.

**What.** Of the teller's words those are weighed, by their kind's `tells`, from which that listener would learn
something: they have none by that witness, or theirs says something else and nobody has told them so yet, or theirs came
through more hands than this one would. The largest is told, of equal ones the first. 0 or less is not told. It arrives
with the teller as `from` and one hand more. One word at a time.

The engine passes over what would tell the listener nothing. That isn't knowledge of the teller's: no rule gets it, and
it only saves a sentence.

**Where somebody is** is told along with it: if the word has a name, and the teller has seen or heard of that person's
place later than the listener, the listener gets the place and its time.

**On the way** nobody tells anything. Two who pass each other see each other, and that is all.

**An errand's stop** can be `tell`: whoever is found is told the errand's deed, whatever `tells` says.

## Regards

Each person has room for `regards_each` others, content's, 40 for the first game. A row, 40 bytes: about whom, how much
from -100 to 100, the deed that did most for it and by how much, the look they know them by or none, and the spot where
they were last seen as far as this one knows, and when.

- *Content's acquaintances* are written into a new world: groups who know each other by sight, and a regard to begin
  with. These rows stay. The loader wants fewer of them than there is room for.
- *A new one* comes when they know somebody by sight or `minds` gives something. If there is no room, the one nearest to
  0 goes that isn't content's, of equal ones the one seen longest ago, then the higher number. If all are content's, the
  new one isn't written.
- **By sight is by a look.** If somebody changes theirs, those who knew the old one don't know them until something
  introduces them again. The regard stays, and is theirs again then.

**Looking about.** Each person looks every `look_every_ms`, spread by number like the talking, and as they come to a
spot. Whoever they see by "Who sees it", for a player as well, is in one of two cases:
- *They know them by sight:* the regard keeps the nearest spot and the moment. On a way that is its nearer end.
- *They don't, and have a word without a name whose look of the doer is this one's,* and whose `fits` is empty: this
  person goes there, and `fits` asks. They may be the wrong one. Nothing compares them with who did it.

## Finding somebody

A stop of an errand can be a person instead of a spot: `them`, or the holder of a role whom they know by sight, the
lowest number first. What is done there is `meet` or `tell`.

**`them`** is one person, written into the row as the reason wins, and it stays the same for the errand. The reason says
which: the `doer` as far as the word says, the `witness`, the `teller`, or `otherwise`, the other teller. If there is
none, the stop fails at once.

**They go to the spot in their regard for that person.** Without one, to that person's home if they know them by sight.
Else the stop fails. When their regard gets a newer place, by looking or by being told, they go there from where they
are. An older one never gets in. At the spot they look. If they see the one they want, the stop goes on to what is done
there. If not, they stay, and look and listen like anybody, until the stop's time is over. That time runs from the start
of the stop here, with the walking in it, so it ends however often they are sent on.

Nothing here reads the other's row, but for the look at the spot. So in two runs in which that one turned off
differently, they do the same until somebody has seen something.

`failed` then asks, with a deed whose kind is content's `not_found`.

## What was taken

A stack's row gets its **mark**: own, or taken from a person, since when and by which deed. Entrusted goods are slice
9's. The mark is the last part of the table's order. For *taken* that is the person, so there is one row for each person
they were taken from.

**Whose goods in a chest or at a spot are.** Content gives a thing or a spot an `owner`, or none, and says to which
roles it is `open`. Goods with the mark *own* there are the owner's.

**A taking** is an exchange in which goods leave a holder with an owner, for somebody who is neither the owner nor of a
role it is open to. It is decided there, and by nothing the caller says, so an errand's `fetch` can be one too. The
goods get the mark and the deed `taking` is written, done to the owner. If the exchange is refused, neither is.

**What becomes of a mark:**
- It goes along with the goods, whoever gets them and wherever they lie.
- With the person they were taken from, or in a holder that is theirs, they are own.
- Two rows with one mark become one, with the later moment and its deed. Of two moments alike, the higher deed.
- `wears_off_ms` after its moment it is own, at that millisecond.

**Which goods are meant.** A leg says *own*, *taken* or *any*, and *any* means own first and then by the person's
number. A rule's `person.goods.*` is own ones, and `person.taken.*` the others. A stop says which it means, own if
nothing is said. So nobody pays with another's goods by mistake. An exchange touches 32 rows at most, else it is refused
as `TooMixed`.

## Whose a thing seems to be

A thing's row gets its owner, `known_as` and its look. `whose(viewer, thing)` is the milestone's rule: the last word the
viewer has of it changing hands, if the look in that word is the one it has now. Without one, whom it is known as, if
they know that person by sight. Else nobody. With another look it is known as nobody's.

A thing changes hands by a taking, which gives it no new owner. This slice has the function, a look that a test changes,
and a line at the desk. What rules do about it comes with vehicles (slice 13).

## Counts

`counts`, up to 8: a key, a deed's kind, *by them* or *to me*, and a span. It is how many different deeds of that kind
the person has a word of that names them, or that was done to the person, and that are less than the span ago. It is
worked out from the words when a rule asks and never kept. So people count as far as they remember.

## What asks, and what a rule may read

Four more things ask, beside the seven of slice/reasons:

| Asks | When | Its deed |
|---|---|---|
| `saw` | they saw a deed, first of all their words of it | that one |
| `heard` | they were told of one, first of all | that one |
| `otherwise` | they were told differently what one witness saw | that one |
| `fits` | they saw somebody who looks like a doer without a name | that one |


A reason names the kind it means. The row has one deed for each. If a second comes before the turn, the one of the
weightier kind stays, and of two alike the later. The other word is known all the same, and only this turn doesn't ask
for it. Whether a deed was done to them is `word.to_me`, for the reason's rule.

| Name | What | Who may read it |
|---|---|---|
| `them.known` | whether there is a name, or for `fits` a person | `Weighing`, `Minding`, `Telling` |
| `them.regard` | how they stand to them, 0 for nobody | the same |
| `word.hands`, `word.witnesses`, `word.to_me`, `word.minutes` | how near, how many saw it as far as they know, whether it was done to them, how long ago | the same |
| `to.regard`, `to.did_it`, `to.suffered_it` | the listener. The second only by a name in the word | `Telling` |
| `counts.*` | content's counts, about them | `Weighing`, `Telling` |
| `person.taken.*` | goods they carry with a mark | all of slice/reasons but `Daily` |

`Minding` and `Telling` are new envelopes, both int, and give 0 if they fail. They may read `person.numbers.*` and
`chance` too. An envelope has at most 64 names, so the loader adds up what content's own come to and refuses more, by
the name of the envelope.

## In the order of a millisecond

Slice/reasons has five lines and "whoever is ready tries". Three come in:

| | Event |
|---|---|
| before 1 | a mark wears off, a word is forgotten |
| after 4, the hours | somebody looks about, then somebody tells |
| at once, wherever a deed is written | those who see it learn it, by number, before the next one tries |

A look and a telling take no turn. So what somebody learns is known at once, and what they do about it has its turn.

## Content

All in `society.json`:

| Field | Kind |
|---|---|
| a deed kind's `seen`, `weight`, `tells`, `minds`, `introduces`; the kinds `taking` and `not_found`; `fades_per_day` | tuning |
| `near_m`, `look_every_ms`, `talk_every_ms`, `wears_off_ms` | tuning |
| `words_each`, `regards_each`, `capacity.deeds` | tuning, in `server.json` |
| `counts`: key → kind, by whom, span | tuning |
| a spot's `indoors`, `owner`, `open` | tuning |
| a thing's `owner`, `known_as`, look | new worlds only |
| `acquainted`: groups with a regard | new worlds only |
| a stop at a person, and `meet` or `tell` there | structural, as stops are |
| a reason's `them` | tuning |

`owner` is a person content names. A house comes with slice 9. The loader refuses a kind that can be seen and weighs
nothing, a spot that is open to a role without an owner, `look_every_ms` or `talk_every_ms` under a game minute, and
what slice/reasons refuses of names and rules.

A changed start (slice/reasons, "A start") needs nothing of its own. Whatever a new `fades_per_day` or `wears_off_ms`
makes overdue happens at the first millisecond.

## The save, and how large

`FORMAT` rises. Words and regards are sections of their own, by person. The reader refuses a word whose deed isn't
there, two with one deed and witness, one learned before its deed, hands of 0 with a teller, a regard about oneself, two
about one person, a mark of a person that isn't there, a mark on goods that are with that person, and rows out of order.

| Table | Rows | Size |
|---|---|---|
| words | 64 × 32 of 48 bytes | 98 kB |
| regards | 64 × 40 of 40 bytes | 102 kB |
| stacks, at 48 bytes instead of 16 | 4,096 | 196 kB |
| deeds | 1,024 of 64 bytes | 65 kB |

A person's row grows by some 30 bytes, so it is over the 256 the milestone reckons with, by about as many.

## What it costs

| | Reckoned |
|---|---|
| A look: one's 40 regards by distance, and one's words for a look | 0.2 µs. With a body, and a player or person near, one walk of sight for each |
| A telling: up to 32 rules | 13 µs, and 64 of them in `talk_every_ms` |
| A deed that is seen: 64 distances, a light if the doer has a body, a walk of sight for each witness with one | the light is the dear part, some tenths of a millisecond. One for each player that takes something in a tick |
| Thirty days, looking and talking every ten game minutes | 280,000 looks and as many tellings, so 4 s at most, as rooms are rarely full |

So the long run stays far under its minute, and one seed may no longer fit into the suite's 2 s. Then the suite's runs
ten days. The light is measured before the first merge that asks for it, on the reference machine, with eight players
taking something on one tick beside 128 hunters.

## What else was weighed

| Way | Why it lost |
|---|---|
| All who are near hear everything at once | a district knows within an hour, and nothing can be kept from anybody |
| News spreads as a figure for each place | cheap, and nobody could say from whom they have it |
| A rule weighs every word against every listener | 32 × 63 rules for one telling in a full room, 0.8 ms |
| Words in one table for all | who talks a lot would push out what others know |
| A word's weight goes by when it was learned | who forgets would learn it anew, and be angry anew |
| Sight only by place, for bodies too | somebody would see through a wall while the player looks on |
| Sight for bodies all the time, as for mobs | the light on each body every fourth tick, for deeds that come a few times an hour |
| The mark as what people know | then goods would turn into stolen ones when somebody talks |

## Tests, and what would disprove it

`mork.test.society` gets a taker, a keeper with a shelf that is hers and open to one role, a constable's role, three who
stand about, a stranger nobody knows, a spot indoors, and two looks for a thing.

| Test | Disproved by |
|---|---|
| Taken with nobody by, in a hundred seeds of thirty days | a word of it with anybody but the taker; the taker's own told on |
| Every word of the long run, followed back in its log | a telling that isn't there, one between two who weren't at one spot, a witness who wasn't where they could see it, hands that don't agree with the steps |
| The witness doesn't know the doer. Every name an envelope has is read, in two runs in which the doer is another person of the same look | any answer that differs between the two |
| The same, then the doer changes looks, and somebody else has the old ones | `fits` for the doer, or none for the other |
| The thing in the taker's hands before two viewers, with the look it had and with another | an answer other than the milestone's rule gives |
| Words, marks and regards against a simple second account of the test's own, over a million drawn steps: learning, telling, taking, swapping, wearing off, forgetting | any row that differs |
| A memory full of weightier and of lighter ones, and one of equal weight; told the forgotten again | another one gone than the test lists; a regard changed twice by one deed |
| The deeds' table full with each kind of thing that can name one, down to the last | a word without its deed; a why that changed |
| A hundred takings from one, swapped, through a chest, an end and a save; from two; two lots joined in both orders; back with the owner and into the owner's chest | another number of rows, another end than `wears_off_ms` after the last, a mark on the owner's own |
| The same goods taken by the owner, by the role it is open to, and by an errand's `fetch` of another | a mark or deed for the first two, or none for the third |
| Three who saw it tell a fourth; one tells it three times | other than three words, or than one; a reason that wants two witnesses won in the second |
| Two accounts in both orders, nearer and equal, told ten times each | another one that stays; `otherwise` asked more than once |
| Sent to somebody who then goes one way or another; told something older and something newer on the way; the one who tells it with a restart in between | a difference before anybody saw anything; a turn for the older, none for the newer; a stop that outlasts its time |
| A count one millisecond before and at the end of its span, over a restart, and with a word forgotten | another figure than the words give |
| One deed on the test course, a hundred times with a player who stands by and a hundred times without | on average more than one witness of six apart; anybody through a wall |
| Runs by ticks, by odd spans, by hours and with cuts, as in slice/reasons | any bit that differs |
| Each of the reader's and the loader's refusals | one that loads |

**Planted faults,** each of which must turn a test red: a rule that reads the deed's doer; the look compared with the
doer's now and not with the word's; the weight by when it was learned; the regard changed for each witness; `hands` not
counted up; a place that is kept though it is older; the place read from the other's row; a mark joined with the earlier
moment; the taking's deed written though the exchange was refused; telling on the way.

**No heap** in a telling, a look and a taking, under the counting allocator.

## Steps

Each is one merge that builds and passes.

1. **marks:** the stack's mark, owners, taking, wearing off, `any`. After goods-of-persons. The goods' table is measured
   with the longer row first.
2. **words:** learning, memory, sight by place, the deeds' table full, `saw`, counts. After slice/reasons' step 2.
3. **telling-and-regards:** the hours of telling and looking, regards, by sight, `heard`, `otherwise`, `fits`.
4. **finding:** a person as a stop, `not_found`, and whose a thing seems to be.
5. **eyes:** sight between bodies, its light and its measurement, the pair seen and unseen, the demo's course.
6. **words-saved:** the sections and the reader's refusals. It comes with each of the steps before for its own rows, and
   this one has the cuts at drawn moments and the hundred seeds in the daily run.

## What it asks of others

- *Slice/reasons:* the loader's bound on deeds goes, and a deed's own doer gets a word.
- *Goods:* the row of 48 bytes, legs that say which mark, and one more refusal.
- *mork-core's sight:* `Viewer` and the light for a body, asked by something that isn't a mob. The persons' kinds need a
  sight in content, which only mobs' kinds have today.
- *The milestone's page:* words and regards have room for each person and not together.

## What could still go wrong

- *Looks.* As long as people of one kind look alike, `fits` accuses the first who comes by. Until there are clothed
  people the game's content leaves reasons for `fits` out.
- *Too much or too little talk.* How fast news travels hangs on `talk_every_ms` and on who stands where in the evening.
  The long run counts how many know a deed after a day.
- *Nobody finds what is left behind.* An empty shelf or a cart on its side is no deed of anybody who comes past. That
  the shelf is empty a rule can see. Finding a trace and telling of it is asked for by the game and is in no slice yet.
